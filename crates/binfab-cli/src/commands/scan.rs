use std::path::PathBuf;

use serde_json::Value;
use trove_binfab::{Options, parse, to_json};

use crate::args::Args;

pub fn run(args: &Args) -> Result<(), String> {
    let dir = args.arg(0, "folder")?;
    let (mut files, mut failed, mut named, mut total) = (0u64, 0u64, 0u64, 0u64);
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
                    let v = to_json(&b, &Options { named: true, path: Some(p.to_string_lossy().into_owned()) });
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
