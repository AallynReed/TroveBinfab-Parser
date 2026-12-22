//! A parsed binfab written back as a prefab source: the YAML the game compiles from.
//! Entities are `type:` plus one map per component (by name, or by id where the table
//! has none); data tables are `schema:` plus their fields. [`crate::from_yaml`] reads it back.

use std::fmt::Write;

use serde_json::{Map, Value};

use crate::{Binfab, Options, to_json};

/// `path` is the file's client path (`prefabs/...`); data tables need it for their class.
pub fn to_prefab(b: &Binfab, path: Option<&str>) -> String {
    let opts = Options { named: true, path: path.map(str::to_owned) };
    let j = to_json(b, &opts);
    let mut out = String::from("---\n");
    match j.get("kind").and_then(Value::as_str) {
        Some("entity") => {
            let ty = j.get("type").cloned().unwrap_or_else(|| j["type_id"].clone());
            line(&mut out, 0, "type", &ty);
            let mut used = std::collections::HashSet::new();
            for c in j["components"].as_array().into_iter().flatten() {
                let id = c["id"].to_string();
                let name = c.get("name").and_then(Value::as_str).filter(|n| !used.contains(*n));
                let key = name.map_or(id, str::to_owned);
                used.insert(key.clone());
                line(&mut out, 0, &key, &c["fields"]);
            }
        }
        _ => {
            if let Some(class) = j.get("class") {
                line(&mut out, 0, "schema", class);
            }
            if let Some(f) = j["fields"].as_object() {
                fields(&mut out, 0, f);
            }
        }
    }
    out.push_str("...\n");
    out
}

fn fields(out: &mut String, ind: usize, m: &Map<String, Value>) {
    for (k, v) in m {
        line(out, ind, k, v);
    }
}

/// `key: value`, or `key:` followed by a nested block.
fn line(out: &mut String, ind: usize, k: &str, v: &Value) {
    let pad = " ".repeat(ind);
    let key = key_text(k);
    match v {
        Value::Object(m) if !m.is_empty() => {
            let _ = writeln!(out, "{pad}{key}:");
            fields(out, ind + 2, m);
        }
        Value::Array(a) if !a.is_empty() && !flow_ok(a) => {
            let _ = writeln!(out, "{pad}{key}:");
            items(out, ind, a);
        }
        _ => {
            let _ = writeln!(out, "{pad}{key}: {}", inline(v));
        }
    }
}

/// Block list items, at the parent key's indent like the game's sources.
fn items(out: &mut String, ind: usize, a: &[Value]) {
    let pad = " ".repeat(ind);
    for v in a {
        match v {
            Value::Object(m) if !m.is_empty() => {
                let mut first = true;
                for (k, x) in m {
                    let mut sub = String::new();
                    line(&mut sub, ind + 2, k, x);
                    if first {
                        let _ = write!(out, "{pad}- {}", &sub[ind + 2..]);
                        first = false;
                    } else {
                        out.push_str(&sub);
                    }
                }
            }
            Value::Array(inner) if !inner.is_empty() && !flow_ok(inner) => {
                let _ = writeln!(out, "{pad}-");
                items(out, ind + 2, inner);
            }
            _ => {
                let _ = writeln!(out, "{pad}- {}", inline(v));
            }
        }
    }
}

/// Short lists of plain values print on one line: `[0.0, 1.0, 0.0]`.
fn flow_ok(a: &[Value]) -> bool {
    a.len() <= 16 && a.iter().all(|v| !v.is_object() && !v.is_array())
}

fn inline(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() => float_text(f),
            _ => n.to_string(),
        },
        Value::String(s) => scalar(s),
        Value::Array(a) => format!("[{}]", a.iter().map(inline).collect::<Vec<_>>().join(", ")),
        Value::Object(m) if m.is_empty() => "{}".into(),
        Value::Object(_) => serde_json::to_string(v).unwrap_or_default(),
    }
}

fn float_text(f: f64) -> String {
    if !f.is_finite() {
        return if f.is_nan() {
            ".nan".into()
        } else if f > 0.0 {
            ".inf".into()
        } else {
            "-.inf".into()
        };
    }
    if f != 0.0 && !(1e-4..1e15).contains(&f.abs()) {
        return format!("{f:e}");
    }
    if f.fract() == 0.0 {
        return format!("{f:.1}");
    }
    format!("{f}")
}

fn key_text(k: &str) -> String {
    if !k.is_empty()
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !k.chars().next().unwrap().is_ascii_digit()
    {
        k.to_owned()
    } else {
        quote(k)
    }
}

/// A string as YAML: bare when that reads back as the same string, otherwise double-quoted.
fn scalar(s: &str) -> String {
    let special = s.is_empty()
        || s.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@` ".contains(c))
        || s.ends_with(' ')
        || s.contains(": ")
        || s.contains(" #")
        || s.ends_with(':')
        || s.chars().any(|c| c.is_control())
        || matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off" | "y" | "n"
        )
        || s.parse::<f64>().is_ok()
        || s.starts_with("0x")
        || s.starts_with('.');
    if special { quote(s) } else { s.to_owned() }
}

/// Double-quoted, escaping the line breaks YAML reads that JSON leaves bare (NEL, LS, PS)
/// and the C1 controls YAML doesn't allow raw.
fn quote(s: &str) -> String {
    let json = serde_json::to_string(s).unwrap_or_default();
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        match c {
            '\u{80}'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{feff}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out
}
