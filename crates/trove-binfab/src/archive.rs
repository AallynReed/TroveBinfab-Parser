//! Trove `.tfi`/`.tfa` archives: `index.tfi` lists entries, each `archiveN.tfa`
//! is one zlib stream and entry offsets point into its inflated bytes.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub archive: u32,
    pub offset: u32,
    pub size: u32,
    pub hash: u32,
}

fn leb128(buf: &[u8], mut pos: usize) -> Option<(u32, usize)> {
    let mut result: u64 = 0;
    let mut shift = 0;
    loop {
        let b = *buf.get(pos)?;
        pos += 1;
        result |= u64::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Some((result as u32, pos));
        }
        shift += 7;
        if shift >= 64 {
            return None;
        }
    }
}

/// Parse an `index.tfi`.
pub fn parse_index(data: &[u8]) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let (len, p) = leb128(data, pos)?;
        let end = p.checked_add(len as usize)?;
        let raw = data.get(p..end)?;
        let raw = raw.split(|&b| b == 0).next().unwrap_or(&[]);
        let name = String::from_utf8_lossy(raw).replace('\\', "/");
        let (archive, p) = leb128(data, end)?;
        let (offset, p) = leb128(data, p)?;
        let (size, p) = leb128(data, p)?;
        let (hash, p) = leb128(data, p)?;
        pos = p;
        out.push(Entry { name, archive, offset, size, hash });
    }
    Some(out)
}

/// Inflates a whole `.tfa`. Live archives end on a sync flush with no final block, so
/// running out of input counts as the end.
pub fn inflate(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    use flate2::{Decompress, FlushDecompress, Status};
    let mut d = Decompress::new(true);
    let mut out = Vec::with_capacity(raw.len().saturating_mul(4).max(4096));
    loop {
        if out.len() == out.capacity() {
            out.reserve(out.capacity());
        }
        let before = (d.total_in(), out.len());
        let rest = &raw[(d.total_in() as usize).min(raw.len())..];
        let status = d.decompress_vec(rest, &mut out, FlushDecompress::None).map_err(std::io::Error::other)?;
        if status == Status::StreamEnd || (d.total_in() as usize >= raw.len() && out.len() < out.capacity()) {
            return Ok(out);
        }
        if (d.total_in(), out.len()) == before {
            return Err(std::io::Error::other("archive stopped inflating before its end"));
        }
    }
}

/// One archive directory (the folder holding `index.tfi`).
pub struct Archive {
    dir: PathBuf,
    pub entries: Vec<Entry>,
    inflated: HashMap<u32, Vec<u8>>,
}

impl Archive {
    pub fn open(dir: impl AsRef<Path>) -> std::io::Result<Archive> {
        let dir = dir.as_ref().to_path_buf();
        let index = std::fs::read(dir.join("index.tfi"))?;
        let entries = parse_index(&index).ok_or_else(|| std::io::Error::other("malformed index.tfi"))?;
        Ok(Archive { dir, entries, inflated: HashMap::new() })
    }

    /// The bytes of one entry (inflates its `.tfa` once and keeps it).
    pub fn read(&mut self, e: &Entry) -> std::io::Result<Vec<u8>> {
        if !self.inflated.contains_key(&e.archive) {
            let raw = std::fs::read(self.dir.join(format!("archive{}.tfa", e.archive)))?;
            self.inflated.insert(e.archive, inflate(&raw)?);
        }
        let data = &self.inflated[&e.archive];
        let (start, end) = (e.offset as usize, e.offset as usize + e.size as usize);
        data.get(start..end)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| std::io::Error::other(format!("{} lies past the end of archive{}.tfa", e.name, e.archive)))
    }

    pub fn find(&self, name: &str) -> Option<Entry> {
        let want = name.replace('\\', "/");
        self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(&want)).cloned()
    }
}
