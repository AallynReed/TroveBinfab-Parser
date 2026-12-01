//! Dev tool: parse -> JSON -> build; print where the rebuilt value tree differs (wire types, headers, ops).
use trove_binfab::{
    Binfab, Options,
    encode::wire_type,
    from_json, parse, to_json,
    wire::{self, Val},
};
fn desc(v: &Val) -> String {
    match v {
        Val::List(c, h) => format!("list wt {:#x} count {} ops {}", h.wt, h.count, wire::list_ops(c).len()),
        Val::Map(c, h) => format!(
            "map {:#x} count {} ops {:?}",
            h.kind,
            h.count,
            wire::map_ops(c).iter().map(|(_, o, x)| (*o, x.is_some())).collect::<Vec<_>>()
        ),
        Val::Obj(c) => format!("obj {} secs", wire::obj_sections(c).len()),
        Val::Packed(xs) => format!("packed {} x wt {}", xs.len(), xs.first().map_or(-1, wire_type)),
        other => format!(
            "wt {:#x} {:?}",
            wire_type(other),
            match other {
                Val::Int(i) | Val::UInt(i) | Val::Long(i) => i.to_string(),
                Val::Float(f) => f.to_string(),
                Val::Double(f) => f.to_string(),
                Val::Str(s) => s.to_string(),
                _ => String::new(),
            }
        ),
    }
}
fn cmp(a: &Val, b: &Val, p: &str, n: &mut u32) {
    if *n >= 6 {
        return;
    }
    if desc(a) != desc(b) {
        *n += 1;
        println!("{p}: {} -> {}", desc(a), desc(b));
        return;
    }
    match (a, b) {
        (Val::Obj(x), Val::Obj(y)) => {
            for (i, (s, t)) in wire::obj_sections(x).iter().zip(wire::obj_sections(y).iter()).enumerate() {
                cmp(s, t, &format!("{p}/s{i}"), n)
            }
        }
        (Val::Sec(x), Val::Sec(y)) => {
            let (fx, fy) = (wire::section_ops(x), wire::section_ops(y));
            let kx: Vec<i128> = fx.iter().map(|f| f.0).collect();
            let ky: Vec<i128> = fy.iter().map(|f| f.0).collect();
            if kx != ky {
                *n += 1;
                println!("{p}: field order {kx:?} -> {ky:?}");
                return;
            }
            for ((i, u), (_, v)) in fx.iter().zip(fy.iter()) {
                cmp(u, v, &format!("{p}.{i}"), n)
            }
        }
        (Val::List(x, _), Val::List(y, _)) => {
            let (ox, oy) = (wire::list_ops(x), wire::list_ops(y));
            let sx: Vec<_> = ox.iter().map(|(s, v)| (*s, v.is_some())).collect();
            let sy: Vec<_> = oy.iter().map(|(s, v)| (*s, v.is_some())).collect();
            if sx != sy {
                *n += 1;
                println!("{p}: list ops {sx:?} -> {sy:?}");
                return;
            }
            for ((i, u), (_, v)) in ox.iter().zip(oy.iter()) {
                if let (Some(u), Some(v)) = (u, v) {
                    cmp(u, v, &format!("{p}[{i}]"), n)
                }
            }
        }
        (Val::Map(x, _), Val::Map(y, _)) => {
            for ((k, _, u), (_, _, v)) in wire::map_ops(x).iter().zip(wire::map_ops(y).iter()) {
                if let (Some(u), Some(v)) = (u, v) {
                    cmp(u, v, &format!("{p}{{{k:?}}}"), n)
                }
            }
        }
        _ => {}
    }
}
fn main() {
    let named = std::env::args().nth(2).is_none();
    for line in std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap().lines() {
        let p = line.trim();
        let b = parse(&std::fs::read(p).unwrap()).unwrap();
        let j = to_json(&b, &Options { named, path: Some(p.to_owned()) });
        let r = match from_json(&j, Some(p), false) {
            Ok((r, _)) => r,
            Err(e) => {
                println!("== {p}\n  BUILD ERROR {e}");
                continue;
            }
        };
        println!("== {}", &p[p.find("prefabs").unwrap_or(0)..]);
        let mut n = 0;
        match (&b, &r) {
            (Binfab::Entity { components: x, .. }, Binfab::Entity { components: y, .. }) => {
                if x.len() != y.len() {
                    println!("  components {} -> {}", x.len(), y.len())
                }
                for ((c, u), (_, v)) in x.iter().zip(y.iter()) {
                    cmp(u, v, &format!("  C{c}"), &mut n)
                }
            }
            (Binfab::Object(u), Binfab::Object(v)) => cmp(u, v, "  root", &mut n),
            _ => println!("  kind differs"),
        }
    }
}
