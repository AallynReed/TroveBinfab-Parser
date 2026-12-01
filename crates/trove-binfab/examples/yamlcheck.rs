//! Dev tool: build every `<name>.yaml`/`.prefab` source under a folder and compare it,
//! field by field, with the compiled `<name>.binfab` next to it (or under a second root).
use serde_json::Value;
use std::collections::BTreeMap;
use trove_binfab::{Binfab, Options, encode, from_yaml, parse, to_json};

#[derive(Default)]
struct T {
    same: u64,
    differ: u64,
    missing: u64,
    extra: u64,
    files: u64,
    exact: u64,
    failed: u64,
}

fn cmp(built: &Value, orig: &Value, p: &str, t: &mut T, ex: &mut BTreeMap<String, u64>) {
    match (built, orig) {
        (Value::Array(b), Value::Array(o)) if b.len() == o.len() && b.iter().all(|v| v.is_object() || v.is_array()) => {
            for (i, (x, y)) in b.iter().zip(o).enumerate() {
                cmp(x, y, &format!("{p}[{i}]"), t, ex)
            }
        }
        (Value::Object(b), Value::Object(o)) if !b.contains_key("bytes") && !b.contains_key("f32bits") => {
            for (k, x) in b {
                match o.get(k) {
                    Some(y) => cmp(x, y, &format!("{p}.{k}"), t, ex),
                    None => {
                        t.extra += 1;
                        let _ = &ex;
                    }
                }
            }
            t.missing += o.keys().filter(|k| !b.contains_key(*k)).count() as u64;
        }
        _ if built == orig => t.same += 1,
        _ => {
            t.differ += 1;
            *ex.entry(format!(
                "{p}: {} vs {}",
                built.to_string().chars().take(40).collect::<String>(),
                orig.to_string().chars().take(40).collect::<String>()
            ))
            .or_default() += 1;
        }
    }
}

fn main() {
    let src = std::env::args().nth(1).unwrap();
    let bin_root = std::env::args().nth(2);
    let (mut t, mut ex) = (T::default(), BTreeMap::new());
    let mut stack = vec![std::path::PathBuf::from(&src)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
            if ext != "yaml" && ext != "prefab" {
                continue;
            }
            let rel = p.strip_prefix(&src).unwrap().with_extension("binfab");
            let bin = match &bin_root {
                Some(r) => std::path::Path::new(r).join(&rel),
                None => p.with_extension("binfab"),
            };
            let Ok(bytes) = std::fs::read(&bin) else { continue };
            let Ok(orig) = parse(&bytes) else { continue };
            let client = rel.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
            t.files += 1;
            let text = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
            let built = match from_yaml(&text, Some(&client), false) {
                Ok((b, _)) => b,
                Err(e) => {
                    t.failed += 1;
                    *ex.entry(format!("BUILD {e}").chars().take(120).collect()).or_default() += 1;
                    continue;
                }
            };
            if encode(&built) == bytes {
                t.exact += 1;
            }
            let opts = Options { named: false, path: Some(client) };
            let (bj, oj) = (to_json(&built, &opts), to_json(&orig, &opts));
            match (&built, &orig) {
                (Binfab::Entity { .. }, Binfab::Entity { .. }) => {
                    let (bc, oc) = (bj["components"].as_array().unwrap(), oj["components"].as_array().unwrap());
                    for c in bc {
                        let id = &c["id"];
                        match oc.iter().find(|o| &o["id"] == id) {
                            Some(o) => cmp(&c["fields"], &o["fields"], &format!("C{id}"), &mut t, &mut ex),
                            None => t.extra += 1,
                        }
                    }
                }
                _ => cmp(&bj["fields"], &oj["fields"], "root", &mut t, &mut ex),
            }
        }
    }
    println!("{} sources, {} failed to build, {} byte-identical", t.files, t.failed, t.exact);
    println!(
        "fields written: {} equal, {} different, {} not in the compiled file; compiled fields the source omits: {}",
        t.same, t.differ, t.extra, t.missing
    );
    let mut v: Vec<_> = ex.into_iter().filter(|(_, n)| *n > 0).collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1));
    for (k, n) in v.iter().take(25) {
        println!("{n:>7}  {k}");
    }
}
