//! Round-trips every binfab under a client root through `to_prefab` and `from_yaml`:
//! `cargo run --release --example prefabcheck -- <client root> [sample out dir]`
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "binfab") {
            out.push(p);
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("client root"));
    let sample = std::env::args().nth(2).map(PathBuf::from);
    let mut files = Vec::new();
    walk(&root.join("prefabs"), &mut files);
    let (mut total, mut unreadable, mut yaml_err, mut identical, mut same_json) = (0, 0, 0, 0, 0);
    let mut fails = Vec::new();
    for p in &files {
        let rel = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let data = std::fs::read(p).unwrap();
        let Ok(b) = trove_binfab::parse(&data) else {
            unreadable += 1;
            continue;
        };
        total += 1;
        let text = trove_binfab::to_prefab(&b, Some(&rel));
        if let Some(dir) = &sample
            && total % 2000 == 1
        {
            let out = dir.join(rel.replace('/', "__") + ".prefab");
            std::fs::write(out, &text).unwrap();
        }
        match trove_binfab::from_yaml(&text, Some(&rel), false) {
            Ok((back, _)) => {
                let bytes = trove_binfab::encode(&back);
                if bytes == data {
                    identical += 1;
                    same_json += 1;
                } else {
                    let opts = trove_binfab::Options::named(rel.clone());
                    if trove_binfab::to_json(&back, &opts) == trove_binfab::to_json(&b, &opts) {
                        same_json += 1;
                    } else if fails.len() < 15 {
                        fails.push(rel.clone());
                    }
                }
            }
            Err(e) => {
                yaml_err += 1;
                if fails.len() < 15 {
                    fails.push(format!("{rel}: {e}"));
                }
            }
        }
    }
    println!(
        "{total} parsed ({unreadable} unreadable); YAML rebuild errors {yaml_err}; byte-identical {identical}; same named JSON {same_json}"
    );
    for f in fails {
        println!("  {f}");
    }
}
