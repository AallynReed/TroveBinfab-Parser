//! A parsed binfab as JSON, raw (`section.index` keys) or named.

use serde_json::{Map, Value, json};

use crate::{
    Binfab,
    schema::{self as names, Field},
    wire::{self, Val},
};

#[derive(Clone, Default)]
pub struct Options {
    /// Use component, field and enum names where the table knows them.
    pub named: bool,
    /// The file's client path (`prefabs/...`), used to find a data table's class.
    pub path: Option<String>,
}

impl Options {
    pub fn raw() -> Options {
        Options::default()
    }

    pub fn named(path: impl Into<String>) -> Options {
        Options { named: true, path: Some(path.into()) }
    }
}

pub fn to_json(b: &Binfab, opts: &Options) -> Value {
    let n = names::get();
    match b {
        Binfab::Entity { type_id, components } => {
            let comps: Vec<Value> = components
                .iter()
                .map(|(cid, v)| {
                    let mut c = Map::new();
                    c.insert("id".into(), num(*cid));
                    if opts.named
                        && let Some(name) = n.component_name(*cid)
                    {
                        c.insert("name".into(), json!(name));
                    }
                    let class = n.component_class(*cid);
                    c.insert("fields".into(), object(v, class, &format!("C{cid}"), opts));
                    Value::Object(c)
                })
                .collect();
            let mut out = Map::new();
            out.insert("kind".into(), json!("entity"));
            out.insert("type_id".into(), num(*type_id));
            if opts.named
                && let Some(t) = n.entity_type(*type_id)
            {
                out.insert("type".into(), json!(t));
            }
            out.insert("components".into(), Value::Array(comps));
            Value::Object(out)
        }
        Binfab::Object(v) => {
            let table = opts.path.as_deref().filter(|_| opts.named).and_then(|p| n.table_for(p));
            let (path, class) = match table {
                Some((schema, class)) => (table_path(schema, v), class),
                None => ("S:?".to_owned(), None),
            };
            let mut out = Map::new();
            out.insert("kind".into(), json!("object"));
            if let Some((schema, _)) = table {
                out.insert("class".into(), json!(schema));
            }
            out.insert("fields".into(), object(v, class, &path, opts));
            Value::Object(out)
        }
    }
}

fn num(i: i128) -> Value {
    match i64::try_from(i) {
        Ok(v) => json!(v),
        Err(_) => json!(i.to_string()),
    }
}

fn float(f: f64) -> Value {
    serde_json::Number::from_f64(f).map_or_else(|| json!(f.to_string()), Value::Number)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// An object: raw = one map per class section; named = one map, names where known.
fn object(v: &Val, class: Option<&str>, path: &str, opts: &Options) -> Value {
    let Val::Obj(chain) = v else { return value(v, &Field::default(), path, opts) };
    let secs = wire::obj_sections(chain);
    if !opts.named {
        return Value::Array(secs.iter().map(|s| section_raw(s, opts)).collect());
    }
    let n = names::get();
    let tag = holder_tag(&secs);
    let mut out = Map::new();
    for (s, sec) in secs.iter().enumerate() {
        let Val::Sec(c) = &**sec else { continue };
        for (idx, vals) in wire::section_fields(c) {
            let pos = format!("{s}.{idx}");
            let f = n.field(class, path, &pos);
            let mut key = f.name.map_or_else(|| pos.clone(), str::to_owned);
            if out.contains_key(&key) {
                key = format!("{key}@{pos}");
            }
            let child = match &tag {
                Some(t) if pos == "0.1" => format!("{path}/{pos}@{t}"),
                _ => format!("{path}/{pos}"),
            };
            let val = if vals.len() == 1 {
                value(&vals[0], &f, &child, opts)
            } else {
                Value::Array(vals.iter().map(|x| value(x, &f, &child, opts)).collect())
            };
            out.insert(key, val);
        }
    }
    Value::Object(out)
}

/// A polymorphic holder keeps its type name at `0.0` and the held object at `0.1`;
/// the held object's fields depend on that type, so its path carries `@<type>`.
pub fn holder_tag(secs: &[wire::V]) -> Option<String> {
    let Val::Sec(c) = &**secs.first()? else { return None };
    let fields = wire::section_fields(c);
    let ty = fields.iter().find(|(i, _)| *i == 0).and_then(|(_, v)| match &*v[0] {
        Val::Str(s) if !s.is_empty() => Some(s.to_string()),
        _ => None,
    })?;
    fields.iter().any(|(i, v)| *i == 1 && matches!(&*v[0], Val::Obj(_))).then_some(ty)
}

fn section_raw(sec: &Val, opts: &Options) -> Value {
    let Val::Sec(c) = sec else { return Value::Null };
    let mut out = Map::new();
    for (idx, vals) in wire::section_fields(c) {
        let f = Field::default();
        let val = if vals.len() == 1 {
            value(&vals[0], &f, "", opts)
        } else {
            Value::Array(vals.iter().map(|x| value(x, &f, "", opts)).collect())
        };
        out.insert(idx.to_string(), val);
    }
    Value::Object(out)
}

fn value(v: &Val, f: &Field<'_>, path: &str, opts: &Options) -> Value {
    let n = names::get();
    match v {
        Val::Int(i) | Val::UInt(i) | Val::Long(i) => {
            if opts.named {
                if f.ty == Some("bool") && (*i == 0 || *i == 1) {
                    return json!(*i == 1);
                }
                if let Some(name) = f.enum_name.and_then(|e| n.enum_value(e, *i)) {
                    return json!(name);
                }
            }
            num(*i)
        }
        // The shortest decimal that reads back as the same float32.
        // A colour is one float32 whose bits are r, g, b, a (high byte first).
        Val::Float(x) if opts.named && f.ty == Some("color") => {
            json!(x.to_bits().to_be_bytes().iter().map(|b| u32::from(*b)).collect::<Vec<_>>())
        }
        // The shortest decimal that reads back as the same float32.
        Val::Float(x) if !x.is_finite() => json!({ "f32bits": format!("{:08x}", x.to_bits()) }),
        Val::Float(x) => float(x.to_string().parse().unwrap_or(f64::from(*x))),
        Val::Double(x) if !x.is_finite() => json!({ "f64bits": format!("{:016x}", x.to_bits()) }),
        Val::Double(x) => float(*x),
        Val::Str(s) => json!(&**s),
        Val::Bytes(b) => json!({ "bytes": hex(b) }),
        Val::Packed(xs) => Value::Array(xs.iter().map(|x| value(x, &Field::default(), path, opts)).collect()),
        Val::Obj(_) => object(v, f.class, path, opts),
        Val::Sec(_) => section_raw(v, opts),
        Val::List(c, _) => {
            let elem = Field { class: f.class, enum_name: f.enum_name, ty: None, ..Field::default() };
            let p = format!("{path}[]");
            Value::Array(
                wire::list_values(c)
                    .iter()
                    .map(|x| x.as_ref().map_or(Value::Null, |x| value(x, &elem, &p, opts)))
                    .collect(),
            )
        }
        Val::Map(c, _) => {
            let elem = Field { class: f.class, ..Field::default() };
            let p = format!("{path}{{}}");
            let mut out = Map::new();
            for (k, x) in wire::map_items(c) {
                let key = match k {
                    wire::MapKey::Int(i) => i.to_string(),
                    wire::MapKey::Str(s) => s.to_string(),
                };
                out.insert(key, x.as_ref().map_or(Value::Null, |x| value(x, &elem, &p, opts)));
            }
            Value::Object(out)
        }
    }
}

/// A data table's path key; tables whose layout depends on their root `type`
/// (`0.0`, e.g. block template lists) are named per type.
pub fn table_path(schema: &str, root: &Val) -> String {
    let base = format!("S:{schema}");
    if let Val::Obj(chain) = root
        && let Some(first) = wire::obj_sections(chain).first()
        && let Val::Sec(c) = &**first
        && let Some((_, v)) = wire::section_ops(c).into_iter().find(|(i, _)| *i == 0)
        && let Val::Int(t) | Val::UInt(t) = &*v
    {
        let typed = format!("{base}#type={t}");
        if names::get().has_path(&typed) {
            return typed;
        }
    }
    base
}
