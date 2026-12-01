//! Generates `data/wire.json`: the wire type of every field the exe schema leaves
//! untyped, and the element type of every array, measured over a client tree. Reads only the
//! exe-declared types, so the existing `wire.json` does not feed back into a regeneration.
//! `cargo run --release -p trove-binfab --example gen_wire_hints -- <client>/prefabs > crates/trove-binfab/data/wire.json`
use std::collections::BTreeMap;
use trove_binfab::{
    Binfab,
    json::{holder_tag, table_path},
    parse, schema,
    wire::{self, Val},
};

type Stats = BTreeMap<String, BTreeMap<String, BTreeMap<String, u64>>>;

fn code(v: &Val) -> String {
    match v {
        Val::Int(_) => "int".into(),
        Val::UInt(_) => "uint".into(),
        Val::Float(_) => "float".into(),
        Val::Long(_) => "int64".into(),
        Val::Double(_) => "double".into(),
        Val::Str(_) => "string".into(),
        Val::Bytes(_) => "custom".into(),
        Val::Packed(xs) => match (xs.first(), xs.len()) {
            (Some(Val::Float(_)), n @ 2..=4) => format!("vector{n}"),
            (Some(Val::Int(_)), 2) => "intpair".into(),
            (Some(Val::Int(_)), 3) => "coordinate".into(),
            _ => "packed".into(),
        },
        Val::Obj(_) | Val::Sec(_) => "object".into(),
        Val::List(..) => "array".into(),
        Val::Map(_, h) => match h.kind {
            0x37 => "bigmap",
            0x3f => "stringmap",
            _ => "map",
        }
        .into(),
    }
}

fn note(st: &mut Stats, path: &str, pos: &str, what: String) {
    *st.entry(path.to_owned()).or_default().entry(pos.to_owned()).or_default().entry(what).or_default() += 1;
}

fn walk(v: &Val, class: Option<&str>, path: &str, st: &mut Stats) {
    let Val::Obj(chain) = v else { return };
    let n = schema::get();
    let secs = wire::obj_sections(chain);
    note(st, path, "#", secs.len().to_string());
    let tag = holder_tag(&secs);
    for (s, sec) in secs.iter().enumerate() {
        let Val::Sec(c) = &**sec else { continue };
        for (idx, x) in wire::section_ops(c) {
            let pos = format!("{s}.{idx}");
            let f = n.field(class, path, &pos);
            let child = match &tag {
                Some(t) if pos == "0.1" => format!("{path}/{pos}@{t}"),
                _ => format!("{path}/{pos}"),
            };
            if n.declared_type(class, &pos).is_none() {
                note(st, path, &pos, code(&x));
            }
            match &*x {
                Val::Obj(_) => walk(&x, f.class, &child, st),
                Val::List(lc, h) => {
                    note(st, path, &format!("{pos}[]wt"), h.wt.to_string());
                    for e in wire::list_values(lc).into_iter().flatten() {
                        note(st, path, &format!("{pos}[]"), code(&e));
                        walk(&e, f.class, &format!("{child}[]"), st);
                    }
                }
                Val::Map(mc, _) => {
                    for (_, e) in wire::map_items(mc) {
                        if let Some(e) = e {
                            walk(&e, f.class, &format!("{child}{{}}"), st)
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn main() {
    let root = std::env::args().nth(1).expect("client prefabs folder");
    let mut st = Stats::new();
    let mut stack = vec![std::path::PathBuf::from(&root)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "binfab") {
                continue;
            }
            match parse(&std::fs::read(&p).unwrap()) {
                Ok(Binfab::Entity { components, .. }) => {
                    for (cid, o) in &components {
                        walk(o, schema::get().component_class(*cid), &format!("C{cid}"), &mut st)
                    }
                }
                Ok(Binfab::Object(o)) => {
                    let n = schema::get();
                    if let Some((sch, class)) = n.table_for(&p.to_string_lossy()) {
                        walk(&o, class, &table_path(sch, &o), &mut st);
                    }
                }
                Err(_) => {}
            }
        }
    }
    let mut out = serde_json::Map::new();
    for (path, fields) in st {
        let mut m = serde_json::Map::new();
        for (pos, kinds) in fields {
            let total: u64 = kinds.values().sum();
            let (top, n) = kinds.iter().max_by_key(|(_, n)| **n).unwrap();
            // int64 and double share the 8-byte wire type; either encodes a whole number the same way.
            let eight: u64 = kinds.iter().filter(|(k, _)| *k == "int64" || *k == "double").map(|(_, n)| n).sum();
            let pick = if eight == total && kinds.contains_key("double") { "double".to_owned() } else { top.clone() };
            if *n * 2 > total || eight == total {
                m.insert(pos, serde_json::Value::String(pick));
            }
        }
        if !m.is_empty() {
            out.insert(path, serde_json::Value::Object(m));
        }
    }
    println!("{}", serde_json::to_string(&out).unwrap());
}
