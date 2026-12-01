use std::path::PathBuf;

use serde_json::Value;
use trove_binfab::{Options, encode, from_json, parse, to_json};

use crate::args::Args;

pub fn run(args: &Args) -> Result<(), String> {
    let dir = args.arg(0, "folder")?;
    let (mut files, mut failed, mut named, mut total) = (0u64, 0u64, 0u64, 0u64);
    let (mut exact, mut inexact) = (0u64, 0u64);
    let mut via_json = [(0u64, 0u64); 2];
    let mut stack = vec![PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| !x.eq_ignore_ascii_case("binfab")) {
                continue;
            }
            files += 1;
            let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
            match parse(&bytes) {
                Ok(b) => {
                    if args.roundtrip {
                        if encode(&b) == bytes {
                            exact += 1;
                        } else {
                            inexact += 1;
                            if inexact <= 20 {
                                eprintln!("{}: re-encoding differs", p.display());
                            }
                        }
                    }
                    let path = p.to_string_lossy().into_owned();
                    if args.roundtrip {
                        for (i, named) in [false, true].into_iter().enumerate() {
                            let j = to_json(&b, &Options { named, path: Some(path.clone()) });
                            let same = from_json(&j, Some(&path), true).is_ok_and(|(r, _)| encode(&r) == bytes);
                            if same {
                                via_json[i].0 += 1;
                            } else {
                                via_json[i].1 += 1;
                                if via_json[i].1 <= 20 {
                                    eprintln!(
                                        "{}: {} JSON does not rebuild the same bytes",
                                        p.display(),
                                        if named { "named" } else { "raw" }
                                    );
                                }
                            }
                        }
                    }
                    let v = to_json(&b, &Options { named: true, path: Some(path) });
                    count(&v, &mut named, &mut total);
                }
                Err(err) => {
                    failed += 1;
                    eprintln!("{}: {err}", p.display());
                }
            }
        }
    }
    println!("{files} files, {failed} failed; {named} of {total} field values carry a name");
    if args.roundtrip {
        println!("re-encoded byte-identical: {exact}, different: {inexact}");
        println!("raw JSON -> binfab identical: {}, different: {}", via_json[0].0, via_json[0].1);
        println!("named JSON -> binfab identical: {}, different: {}", via_json[1].0, via_json[1].1);
    }
    Ok(())
}

/// Counts field keys below every `fields` map: named ones start with a letter, unnamed ones are `section.index`.
fn count(v: &Value, named: &mut u64, total: &mut u64) {
    match v {
        Value::Object(m) => {
            if let Some(Value::Object(fields)) = m.get("fields") {
                tally(fields, named, total);
            }
            m.values().for_each(|x| count(x, named, total));
        }
        Value::Array(a) => a.iter().for_each(|x| count(x, named, total)),
        _ => {}
    }
}

fn tally(fields: &serde_json::Map<String, Value>, named: &mut u64, total: &mut u64) {
    for (k, x) in fields {
        *total += 1;
        if !k.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            *named += 1;
        }
        let objs: Vec<&serde_json::Map<String, Value>> = match x {
            Value::Object(o) => vec![o],
            Value::Array(a) => a.iter().filter_map(Value::as_object).collect(),
            _ => vec![],
        };
        for o in objs {
            tally(o, named, total);
        }
    }
}
