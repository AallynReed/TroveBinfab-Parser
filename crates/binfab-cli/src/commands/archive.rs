use std::path::{Path, PathBuf};

use trove_binfab::archive::{Archive, Entry};

use crate::args::Args;

fn open(dir: &str) -> Result<Archive, String> {
    Archive::open(dir).map_err(|e| format!("{dir}: {e}"))
}

fn matching<'a>(a: &'a Archive, filter: Option<&str>) -> impl Iterator<Item = &'a Entry> {
    let q = filter.map(str::to_ascii_lowercase);
    a.entries.iter().filter(move |e| q.as_ref().is_none_or(|q| e.name.to_ascii_lowercase().contains(q)))
}

/// The entry's client path, so data tables can be named (`.../prefabs/recipes` + `x.binfab`).
fn client_path(dir: &str, entry: &str) -> String {
    format!("{}/{entry}", Path::new(dir).to_string_lossy().replace('\\', "/"))
}

pub fn ls(args: &Args) -> Result<(), String> {
    let a = open(args.arg(0, "archive folder")?)?;
    for e in matching(&a, args.positional.get(1).map(String::as_str)) {
        println!("{:>10}  archive{}  {}", e.size, e.archive, e.name);
    }
    Ok(())
}

pub fn cat(args: &Args) -> Result<(), String> {
    let dir = args.arg(0, "archive folder")?;
    let name = args.arg(1, "entry name")?;
    let mut a = open(dir)?;
    let e = a.find(name).ok_or_else(|| format!("{name}: not in {dir}/index.tfi"))?;
    let bytes = a.read(&e).map_err(|e| e.to_string())?;
    let path = args.path.clone().unwrap_or_else(|| client_path(dir, &e.name));
    println!("{}", super::render(&bytes, Some(path), args)?);
    Ok(())
}

pub fn extract(args: &Args) -> Result<(), String> {
    let dir = args.arg(0, "archive folder")?;
    let dest = PathBuf::from(args.arg(1, "output folder")?);
    let mut a = open(dir)?;
    let entries: Vec<Entry> = matching(&a, args.positional.get(2).map(String::as_str)).cloned().collect();
    let (mut ok, mut failed) = (0, 0);
    for e in entries {
        let bytes = a.read(&e).map_err(|e| e.to_string())?;
        let mut target = dest.join(&e.name);
        let body = if args.json && e.name.ends_with(".binfab") {
            target.set_extension("json");
            match super::render(&bytes, Some(client_path(dir, &e.name)), args) {
                Ok(s) => s.into_bytes(),
                Err(err) => {
                    eprintln!("{}: {err}", e.name);
                    failed += 1;
                    continue;
                }
            }
        } else {
            bytes
        };
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&target, body).map_err(|e| format!("{}: {e}", target.display()))?;
        ok += 1;
    }
    eprintln!("{ok} written, {failed} failed");
    Ok(())
}
