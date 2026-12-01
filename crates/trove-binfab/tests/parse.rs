//! Built from hand-encoded bytes: the repository ships no game files.

use std::io::Write;

use serde_json::json;
use trove_binfab::{Binfab, Error, Options, archive, parse, to_json};

fn uv(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn zz(v: i64, out: &mut Vec<u8>) {
    uv(((v << 1) ^ (v >> 63)) as u64, out);
}

fn key(idx: u64, wt: u64, out: &mut Vec<u8>) {
    let k = if wt >= 7 { (idx << 6) | wt } else { (idx << 3) | wt };
    uv(k << 1, out);
}

fn int(idx: u64, v: i64, out: &mut Vec<u8>) {
    key(idx, 0, out);
    zz(v, out);
}

fn string(idx: u64, s: &str, out: &mut Vec<u8>) {
    key(idx, 4, out);
    uv(s.len() as u64, out);
    out.extend_from_slice(s.as_bytes());
}

fn end(out: &mut Vec<u8>) {
    key(0, 0x0F, out);
}

/// An entity with one `item` component (49): name, stackable, rarity.
fn item_entity() -> Vec<u8> {
    let mut obj = Vec::new();
    string(1, "$my_item_name", &mut obj);
    int(8, 0, &mut obj);
    int(9, 2, &mut obj);
    end(&mut obj);
    let mut body = Vec::new();
    zz(49, &mut body);
    uv(obj.len() as u64, &mut body);
    body.extend(obj);
    let mut out = Vec::new();
    zz(27, &mut out);
    zz(0, &mut out);
    uv(body.len() as u64, &mut out);
    out.extend(body);
    out
}

#[test]
fn entity_is_named() {
    let b = parse(&item_entity()).unwrap();
    assert!(matches!(b, Binfab::Entity { type_id: 27, .. }));
    let v = to_json(&b, &Options::named("prefabs/item/test.binfab"));
    assert_eq!(v["type"], "gameobject");
    let item = &v["components"][0];
    assert_eq!(item["name"], "item");
    assert_eq!(item["fields"]["name"], "$my_item_name");
    assert_eq!(item["fields"]["stackable"], false);
    assert_eq!(item["fields"]["rarity"], "Rare");
}

#[test]
fn raw_keeps_sections_and_numbers() {
    let v = to_json(&parse(&item_entity()).unwrap(), &Options::raw());
    assert_eq!(v["components"][0]["fields"], json!([{ "1": "$my_item_name", "8": 0, "9": 2 }]));
    assert!(v.get("type").is_none());
}

#[test]
fn bare_object() {
    let mut obj = Vec::new();
    int(1, 42, &mut obj);
    string(2, "hi", &mut obj);
    end(&mut obj);
    let b = parse(&obj).unwrap();
    assert!(matches!(b, Binfab::Object(_)));
    assert_eq!(to_json(&b, &Options::raw())["fields"], json!([{ "1": 42, "2": "hi" }]));
}

#[test]
fn garbage_is_rejected() {
    assert_eq!(parse(&[0xFF, 0xFF, 0xFF]).err(), Some(Error::NotBinfab));
}

#[test]
fn archive_round_trip() {
    let dir = std::env::temp_dir().join(format!("binfab-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let payload = item_entity();
    let mut blob = b"padding".to_vec();
    let offset = blob.len();
    blob.extend(&payload);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&blob).unwrap();
    std::fs::write(dir.join("archive0.tfa"), z.finish().unwrap()).unwrap();
    let name = b"test.binfab";
    let mut idx = vec![name.len() as u8];
    idx.extend(name);
    for v in [0u64, offset as u64, payload.len() as u64, 7] {
        uv(v, &mut idx);
    }
    std::fs::write(dir.join("index.tfi"), idx).unwrap();

    let mut a = archive::Archive::open(&dir).unwrap();
    let e = a.find("TEST.binfab").unwrap();
    assert_eq!((e.archive, e.offset as usize, e.size as usize, e.hash), (0, offset, payload.len(), 7));
    assert_eq!(a.read(&e).unwrap(), payload);
    std::fs::remove_dir_all(&dir).ok();
}
