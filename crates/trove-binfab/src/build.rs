//! Building binfabs from text: YAML prefab sources, and the JSON `to_json` prints
//! (named or raw). Field names, enum names and wire types come from the bundled
//! [`schema`](crate::schema); `section.index` keys work everywhere.

use std::rc::Rc;

use serde_json::{Map, Value};

use crate::{
    Binfab,
    encode::{BIGMAP, MAP, OBJ, STRMAP},
    schema::{self, Field},
    wire::{Chain, Link, ListHead, MapHead, MapKey, V, Val},
};

/// Where the input came from. Prefab sources write an empty list as `[]`, which the
/// game's compiler stores as an array holding only its reset op; JSON prints the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Yaml,
    Json,
}

/// What building produced besides the binfab: names it skipped (unknown components or
/// fields, e.g. editor- or server-only ones the client never stores).
#[derive(Default, Debug)]
pub struct Report {
    pub skipped: Vec<String>,
}

pub struct Builder {
    pub source: Source,
    /// The input is raw (`section.index`-free) JSON: objects are lists of section maps.
    pub raw: bool,
    /// Fail on unknown names instead of skipping them.
    pub strict: bool,
    /// The client path (`prefabs/...`), used to find a data table's class when the input has no `schema:`.
    pub path: Option<String>,
    pub report: Report,
}

type R<T> = Result<T, String>;

/// Parse YAML (one document; `---`/`...` markers allowed) and build it.
pub fn from_yaml(text: &str, path: Option<&str>, strict: bool) -> R<(Binfab, Report)> {
    let text = mark_null_literals(text);
    // The YAML value keeps `.inf`/`.nan`; sources with a key written twice (the later one wins) go through JSON values.
    let doc = match serde_norway::from_str::<serde_norway::Value>(&text) {
        Ok(y) => yaml_to_json(y),
        Err(e) if e.to_string().contains("duplicate entry") => {
            serde_norway::from_str::<Value>(&text).map_err(|e| format!("YAML: {e}"))?
        }
        Err(e) => return Err(format!("YAML: {e}")),
    };
    let mut b =
        Builder { source: Source::Yaml, raw: false, strict, path: path.map(str::to_owned), report: Report::default() };
    let out = b.build(&doc)?;
    Ok((out, b.report))
}

/// Build from JSON as printed by `to_json` (named or raw), or from a YAML-shaped JSON value.
pub fn from_json(v: &Value, path: Option<&str>, strict: bool) -> R<(Binfab, Report)> {
    let raw = is_raw(v);
    let mut b = Builder { source: Source::Json, raw, strict, path: path.map(str::to_owned), report: Report::default() };
    let out = b.build(v)?;
    Ok((out, b.report))
}

/// Stands for a literal `null` written in a source: text in string fields, nothing elsewhere.
const NULL_TEXT: &str = "\u{E000}null";

/// Prefab sources write `key: null` for the text "null" (an empty value is `key:`), and
/// sometimes integers longer than 64 bits.
fn mark_null_literals(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let rest = &line[body.len()..];
        let code = body.split(" #").next().unwrap_or(body);
        let t = code.trim_end();
        let number = t.rsplit_once(": ").map(|(_, v)| v.trim_start_matches('-'));
        if t.ends_with(": null") || t.trim_start() == "- null" {
            out.push_str(&t[..t.len() - 4]);
            out.push_str(r#""\uE000null""#);
            out.push_str(&body[t.len()..]);
        } else if number.is_some_and(|n| n.len() > 18 && n.bytes().all(|c| c.is_ascii_digit())) {
            // An integer too long for 64 bits (e.g. -FLT_MAX written out): read it as a float.
            out.push_str(t);
            out.push_str(".0");
            out.push_str(&body[t.len()..]);
        } else {
            out.push_str(body);
        }
        out.push_str(rest);
    }
    out
}

/// YAML to JSON; `.inf`/`.nan` (which JSON numbers cannot hold) become `{"nonfinite": "inf"}`.
fn yaml_to_json(y: serde_norway::Value) -> Value {
    use serde_norway::Value as Y;
    match y {
        Y::Null => Value::Null,
        Y::Bool(b) => Value::Bool(b),
        Y::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => Value::from(i),
            (_, Some(u), _) => Value::from(u),
            (_, _, Some(f)) if f.is_finite() => Value::from(f),
            (_, _, Some(f)) => {
                serde_json::json!({ "nonfinite": if f.is_nan() { "nan" } else if f > 0.0 { "inf" } else { "-inf" } })
            }
            _ => Value::Null,
        },
        Y::String(s) => Value::String(s),
        Y::Sequence(xs) => Value::Array(xs.into_iter().map(yaml_to_json).collect()),
        Y::Mapping(m) => Value::Object(
            m.into_iter()
                .map(|(k, v)| {
                    let key = match k {
                        Y::String(s) => s,
                        Y::Number(n) => n.to_string(),
                        Y::Bool(b) => b.to_string(),
                        other => serde_norway::to_string(&other).unwrap_or_default().trim().to_owned(),
                    };
                    (key, yaml_to_json(v))
                })
                .collect(),
        ),
        Y::Tagged(t) => yaml_to_json(t.value),
    }
}

fn nonfinite(v: &Value) -> Option<f64> {
    match v.get("nonfinite")?.as_str()? {
        "inf" => Some(f64::INFINITY),
        "-inf" => Some(f64::NEG_INFINITY),
        _ => Some(f64::NAN),
    }
}

fn is_null_text(v: &Value) -> bool {
    v.as_str() == Some(NULL_TEXT)
}

fn chain<K, T>(items: Vec<(K, T)>) -> Chain<K, T> {
    let mut c: Chain<K, T> = None;
    for (k, v) in items {
        c = Some(Rc::new(Link::new(c, k, v)));
    }
    c
}

fn is_pos(k: &str) -> Option<(usize, i128)> {
    let k = k.rsplit('@').next().unwrap_or(k);
    let (s, i) = k.split_once('.')?;
    Some((s.parse().ok()?, i.parse().ok()?))
}

fn num_i(v: &Value) -> Option<i128> {
    v.as_i64()
        .map(i128::from)
        .or_else(|| v.as_u64().map(i128::from))
        .or_else(|| v.as_bool().map(i128::from))
        .or_else(|| v.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i128))
}

impl Builder {
    pub fn build(&mut self, v: &Value) -> R<Binfab> {
        let o = v.as_object().ok_or("the document must be a map")?;
        let n = schema::get();
        match o.get("kind").and_then(Value::as_str) {
            Some("entity") => {
                let type_id = o
                    .get("type_id")
                    .and_then(num_i)
                    .or_else(|| o.get("type").and_then(Value::as_str).and_then(|t| n.entity_type_id(t)))
                    .ok_or("entity has no type_id")?;
                let mut components = Vec::new();
                for c in o.get("components").and_then(Value::as_array).ok_or("entity has no components")? {
                    let cid = c
                        .get("id")
                        .and_then(num_i)
                        .or_else(|| c.get("name").and_then(Value::as_str).and_then(|nm| n.component_id(nm)))
                        .ok_or("component without id")?;
                    let fields = c.get("fields").unwrap_or(&Value::Null);
                    components.push((cid, self.object(fields, n.component_class(cid), &format!("C{cid}"))?));
                }
                Ok(Binfab::Entity { type_id, components })
            }
            Some("object") => {
                let schema_name = o.get("class").and_then(Value::as_str).map(str::to_owned);
                let fields = o.get("fields").unwrap_or(&Value::Null);
                Ok(Binfab::Object(self.table_root(schema_name.as_deref(), fields)?))
            }
            _ if o.contains_key("schema")
                || !o.contains_key("type")
                || self.path_table().is_some() && !o.contains_key("entity") =>
            {
                let schema_name = o.get("schema").and_then(Value::as_str).map(str::to_owned);
                let body: Map<String, Value> =
                    o.iter().filter(|(k, _)| *k != "schema").map(|(k, v)| (k.clone(), v.clone())).collect();
                Ok(Binfab::Object(self.table_root(schema_name.as_deref(), &Value::Object(body))?))
            }
            _ => self.source_entity(o),
        }
    }

    fn path_table(&self) -> Option<(String, Option<String>)> {
        let (s, c) = schema::get().table_for(self.path.as_deref()?)?;
        Some((s.to_owned(), c.map(str::to_owned)))
    }

    /// A `.prefab` source: `type:` plus one map per component, by component name.
    fn source_entity(&mut self, o: &Map<String, Value>) -> R<Binfab> {
        let n = schema::get();
        let ty = o.get("type").ok_or("prefab source has no type")?;
        let type_id = num_i(ty)
            .or_else(|| ty.as_str().and_then(|t| n.entity_type_id(t)))
            .ok_or_else(|| format!("unknown entity type {ty}"))?;
        let mut components = Vec::new();
        for (name, body) in o.iter().filter(|(k, _)| *k != "type") {
            let Some(cid) = n.component_id(name).or_else(|| name.parse().ok()) else {
                self.skip(format!("component `{name}`"))?;
                continue;
            };
            components.push((cid, self.object(body, n.component_class(cid), &format!("C{cid}"))?));
        }
        Ok(Binfab::Entity { type_id, components })
    }

    fn table_root(&mut self, schema_name: Option<&str>, fields: &Value) -> R<V> {
        let n = schema::get();
        let (name, class) = match schema_name {
            Some(s) => (Some(s.to_owned()), n.class_by_name(s).map(str::to_owned)),
            None => self.path_table().map_or((None, None), |(s, c)| (Some(s), c)),
        };
        let mut path = name.as_deref().map_or("S:?".to_owned(), |s| format!("S:{s}"));
        if let Some(t) = fields.get("type").or_else(|| fields.get("0.0")).and_then(num_i) {
            let typed = format!("{path}#type={t}");
            if n.has_path(&typed) {
                path = typed;
            }
        }
        self.object(fields, class.as_deref(), &path)
    }

    fn skip(&mut self, what: String) -> R<()> {
        if self.strict {
            return Err(format!("unknown {what}"));
        }
        self.report.skipped.push(what);
        Ok(())
    }

    /// An object: a map of fields (named or `section.index`), or raw sections (a list of maps).
    fn object(&mut self, v: &Value, class: Option<&str>, path: &str) -> R<V> {
        let n = schema::get();
        let want = [
            class.and_then(|c| n.class_sections(c)),
            n.path_sections(path),
            path.strip_prefix('C')
                .and_then(|c| c.parse::<i128>().ok())
                .and_then(|c| crate::wire::sections::table().get(&c).map(|s| *s as usize)),
        ];
        let mut secs: Vec<Vec<(i128, V)>> = vec![Vec::new(); want.into_iter().flatten().max().unwrap_or(1).max(1)];
        // Every input field with its position, in input order.
        let mut fields: Vec<(usize, i128, &Value)> = Vec::new();
        match v {
            Value::Array(raw) => {
                secs = vec![Vec::new(); raw.len()];
                for (s, sec) in raw.iter().enumerate() {
                    for (k, x) in sec.as_object().ok_or_else(|| format!("{path}: raw section {s} is not a map"))? {
                        let idx: i128 = k.parse().map_err(|_| format!("{path}: raw field `{k}` is not a number"))?;
                        fields.push((s, idx, x));
                    }
                }
            }
            Value::Object(m) => {
                for (k, x) in m {
                    let pos = match is_pos(k) {
                        Some(p) => Some(p),
                        None => n.position(class, path, k).and_then(|p| is_pos(&p)),
                    };
                    match pos {
                        Some((s, idx)) => fields.push((s, idx, x)),
                        None => self.skip(format!("field `{k}` in {path}"))?,
                    }
                }
            }
            Value::Null => {}
            other => return Err(format!("{path}: expected an object, got {other}")),
        }
        // A polymorphic holder: a type name at 0.0 and an object at 0.1 (the reader's rule).
        let at = |s: usize, i: i128| fields.iter().find(|(fs, fi, _)| (*fs, *fi) == (s, i)).map(|(_, _, x)| *x);
        let tag = match (at(0, 0), at(0, 1)) {
            (Some(Value::String(t)), Some(o))
                if !t.is_empty() && (if self.raw { is_sections(o) } else { o.is_object() }) =>
            {
                Some(t.clone())
            }
            _ => None,
        };
        for (s, idx, x) in fields {
            if secs.len() <= s {
                secs.resize(s + 1, Vec::new());
            }
            let f = n.field(class, path, &format!("{s}.{idx}"));
            let child = match &tag {
                Some(t) if (s, idx) == (0, 1) => format!("{path}/0.1@{t}"),
                _ => format!("{path}/{s}.{idx}"),
            };
            self.field(&mut secs[s], idx, x, &f, &child)?;
        }
        let sections = secs.into_iter().map(|fields| ((), Rc::new(Val::Sec(chain(fields))) as V)).collect();
        Ok(Rc::new(Val::Obj(chain(sections))))
    }

    /// One field. A list given to an object field is either raw sections (a list of
    /// maps: one object) or repeats of the field (a list of objects).
    fn field(&mut self, out: &mut Vec<(i128, V)>, idx: i128, v: &Value, f: &Field<'_>, path: &str) -> R<()> {
        let text_like = matches!(f.ty, Some("string" | "formatstring" | ""));
        if (v.is_null() || is_null_text(v)) && !text_like {
            return Ok(());
        }
        if self.raw && is_sections(v) && matches!(f.ty, None | Some("object")) {
            out.push((idx, self.object(v, f.class, path)?));
            return Ok(());
        }
        if let (Some("object"), Value::Array(xs)) = (f.ty, v) {
            for x in xs {
                out.push((idx, self.object(x, f.class, path)?));
            }
            return Ok(());
        }
        // A list given to a single-value field: the field written once per element.
        if let (Some(ty), Value::Array(xs)) = (f.ty, v)
            && !is_list_type(ty)
            && !xs.is_empty()
        {
            for x in xs {
                out.push((idx, self.value(x, f, path)?));
            }
            return Ok(());
        }
        match self.value(v, f, path) {
            Ok(val) => out.push((idx, val)),
            // Non-strict: a value that cannot be written (an enum name no table knows, …) is reported and left out.
            Err(e) if !self.strict => self.report.skipped.push(e),
            Err(e) => return Err(e),
        }
        Ok(())
    }

    fn value(&mut self, v: &Value, f: &Field<'_>, path: &str) -> R<V> {
        if !fits(f.ty, v) {
            return self.infer(v, &Field { ty: None, ..f.clone() }, path);
        }
        let bad = |what: &str| format!("{path}: expected {what}, got {v}");
        let val = match f.ty {
            Some("bool") => Val::Int(num_i(v).ok_or_else(|| bad("true/false"))?),
            Some("enum") => Val::Int(self.enum_value(v, f.enum_name, path)?),
            Some("int") => Val::Int(num_i(v).ok_or_else(|| bad("an integer"))?),
            Some("uint") => Val::UInt(num_i(v).ok_or_else(|| bad("an integer"))?),
            Some("int64" | "uint64") => Val::Long(num_i(v).ok_or_else(|| bad("an integer"))?),
            Some("double") if nonfinite(v).is_some() => Val::Double(nonfinite(v).unwrap_or(0.0)),
            Some("double") if bits(v, "f64bits").is_some() => {
                Val::Double(f64::from_bits(bits(v, "f64bits").unwrap_or(0)))
            }
            Some("double") => match num_i(v) {
                Some(i) if !v.is_f64() && i != 0 => Val::Long(i),
                _ => Val::Double(v.as_f64().ok_or_else(|| bad("a number"))?),
            },
            Some("float") if nonfinite(v).is_some() => Val::Float(nonfinite(v).unwrap_or(0.0) as f32),
            Some("float") => match bits(v, "f32bits") {
                Some(b) => Val::Float(f32::from_bits(b as u32)),
                None => Val::Float(v.as_f64().ok_or_else(|| bad("a number"))? as f32),
            },
            Some("color") => match v {
                Value::Array(xs) => {
                    let b: Vec<u8> = xs.iter().map(|x| x.as_u64().unwrap_or(0).min(255) as u8).collect();
                    let b = [
                        b.first().copied().unwrap_or(0),
                        b.get(1).copied().unwrap_or(0),
                        b.get(2).copied().unwrap_or(0),
                        b.get(3).copied().unwrap_or(0),
                    ];
                    Val::Float(f32::from_bits(u32::from_be_bytes(b)))
                }
                _ => Val::Float(v.as_f64().ok_or_else(|| bad("[r, g, b, a]"))? as f32),
            },
            Some("string" | "") if is_null_text(v) => Val::Str(Rc::from("null")),
            Some("string" | "") => Val::Str(Rc::from(v.as_str().unwrap_or(""))),
            Some("formatstring") => {
                let items: Vec<Value> = match v {
                    Value::Array(xs) => xs.clone(),
                    Value::Null => Vec::new(),
                    other => vec![other.clone()],
                };
                return self.list(&items, &Field { ty: Some("string"), ..Field::default() }, 4, path);
            }
            Some("vector2" | "vector3" | "vector4" | "quaternion") => Val::Packed(
                v.as_array()
                    .ok_or_else(|| bad("a list of numbers"))?
                    .iter()
                    .map(|x| x.as_f64().map(|f| Val::Float(f as f32)))
                    .collect::<Option<_>>()
                    .ok_or_else(|| bad("numbers"))?,
            ),
            Some("coordinate" | "intpair") => Val::Packed(
                v.as_array()
                    .ok_or_else(|| bad("a list of integers"))?
                    .iter()
                    .map(|x| num_i(x).map(Val::Int))
                    .collect::<Option<_>>()
                    .ok_or_else(|| bad("integers"))?,
            ),
            Some("object") => return self.object(v, f.class, path),
            Some("objectarray") => {
                let xs = v.as_array().cloned().unwrap_or_default();
                let elem = Field { ty: Some("object"), class: f.class, ..Field::default() };
                return self.list(&xs, &elem, OBJ, path);
            }
            Some("array") => {
                let xs = v.as_array().cloned().unwrap_or_default();
                return self.typed_list(&xs, f, path);
            }
            Some("map") => return self.map(v, MAP, f, path),
            Some("bigmap") => return self.map(v, BIGMAP, f, path),
            Some("stringmap") => return self.map(v, STRMAP, f, path),
            Some("packed") => Val::Packed(
                v.as_array()
                    .ok_or_else(|| bad("a list"))?
                    .iter()
                    .map(|x| {
                        if x.is_f64() {
                            Val::Float(x.as_f64().unwrap_or(0.0) as f32)
                        } else {
                            Val::Int(num_i(x).unwrap_or(0))
                        }
                    })
                    .collect(),
            ),
            Some("custom") => Val::Bytes(Rc::from(hex(v).ok_or_else(|| bad("{\"bytes\": \"<hex>\"}"))?)),
            _ => return self.infer(v, f, path),
        };
        Ok(Rc::new(val))
    }

    fn enum_value(&self, v: &Value, enum_name: Option<&str>, path: &str) -> R<i128> {
        if let Some(i) = num_i(v) {
            return Ok(i);
        }
        let s = v.as_str().ok_or_else(|| format!("{path}: expected an enum name, got {v}"))?;
        let e = enum_name.ok_or_else(|| format!("{path}: no enum known for `{s}`"))?;
        let n = schema::get();
        let mut out = 0;
        for part in s.split(['|', ',']).map(str::trim).filter(|p| !p.is_empty()) {
            out |= n.enum_by_name(e, part).ok_or_else(|| format!("{path}: `{part}` is not a {e} value"))?;
        }
        Ok(out)
    }

    /// No type known: go by the value's shape.
    fn infer(&mut self, v: &Value, f: &Field<'_>, path: &str) -> R<V> {
        let val = match v {
            Value::Bool(b) => Val::Int(i128::from(*b)),
            Value::Number(x) if x.is_f64() => Val::Float(x.as_f64().unwrap_or(0.0) as f32),
            Value::Number(_) => Val::Int(num_i(v).unwrap_or(0)),
            Value::String(_) if f.enum_name.is_some() => Val::Int(self.enum_value(v, f.enum_name, path)?),
            Value::String(s) => Val::Str(Rc::from(s.as_str())),
            Value::Array(xs) if !xs.is_empty() && xs.len() <= 4 && xs.iter().all(Value::is_number) => {
                let float = xs.iter().any(Value::is_f64);
                Val::Packed(
                    xs.iter()
                        .map(|x| {
                            if float {
                                Val::Float(x.as_f64().unwrap_or(0.0) as f32)
                            } else {
                                Val::Int(num_i(x).unwrap_or(0))
                            }
                        })
                        .collect(),
                )
            }
            Value::Array(xs) => return self.typed_list(xs, f, path),
            Value::Object(m) if m.len() == 1 && m.contains_key("bytes") => {
                Val::Bytes(Rc::from(hex(v).unwrap_or_default()))
            }
            Value::Object(_) if nonfinite(v).is_some() => Val::Float(nonfinite(v).unwrap_or(0.0) as f32),
            Value::Object(_) if bits(v, "f32bits").is_some() => {
                Val::Float(f32::from_bits(bits(v, "f32bits").unwrap_or(0) as u32))
            }
            Value::Object(_) if bits(v, "f64bits").is_some() => {
                Val::Double(f64::from_bits(bits(v, "f64bits").unwrap_or(0)))
            }
            Value::Object(_) => return self.object(v, f.class, path),
            Value::Null => Val::Str(Rc::from("")),
        };
        Ok(Rc::new(val))
    }

    /// An array whose element type comes from the hints, else from its values.
    fn typed_list(&mut self, xs: &[Value], f: &Field<'_>, path: &str) -> R<V> {
        let (wt, ty) = match (f.elem, f.elem_wt) {
            (Some(t), _) => (elem_wt(t), Some(t)),
            (None, Some(w)) if xs.iter().all(Value::is_null) => (w, None),
            _ => infer_elem(xs),
        };
        let elem = Field { ty, enum_name: f.enum_name, class: f.class, ..Field::default() };
        self.list(xs, &elem, wt, path)
    }

    /// An array: the reset op, then one set per element (`null` = an empty slot).
    fn list(&mut self, xs: &[Value], elem: &Field<'_>, wt: i128, path: &str) -> R<V> {
        let p = format!("{path}[]");
        let mut ops: Vec<(i128, Option<V>)> = vec![(0, None)];
        let mut count = 0;
        for (i, x) in xs.iter().enumerate() {
            if x.is_null() {
                ops.push((i as i128, None));
            } else {
                let v = if wt == OBJ { self.object(x, elem.class, &p)? } else { self.value(x, elem, &p)? };
                ops.push((i as i128, Some(v)));
                count += 1;
            }
        }
        Ok(Rc::new(Val::List(chain(ops), ListHead { wt, count })))
    }

    /// A map of objects: the reset op, then one op-1 entry per key.
    fn map(&mut self, v: &Value, kind: i128, f: &Field<'_>, path: &str) -> R<V> {
        let m = match v {
            Value::Object(m) => m.clone(),
            Value::Array(xs) if xs.is_empty() => Map::new(),
            Value::Null => Map::new(),
            other => return Err(format!("{path}: expected a map, got {other}")),
        };
        if kind != STRMAP && m.keys().any(|k| k.parse::<i128>().is_err()) {
            self.skip(format!("map with text keys at {path} (the game hashes them; not supported)"))?;
            return Ok(Rc::new(Val::Map(chain(vec![((MapKey::Int(0), 0u8), None)]), MapHead { kind, count: 0 })));
        }
        let p = format!("{path}{{}}");
        let mut ops = vec![((MapKey::Int(0), 0u8), None)];
        for (k, x) in &m {
            let key = if kind == STRMAP {
                MapKey::Str(Rc::from(k.as_str()))
            } else {
                MapKey::Int(k.parse().map_err(|_| format!("{path}: map key `{k}` is not a number"))?)
            };
            let val = if x.is_null() { None } else { Some(self.object(x, f.class, &p)?) };
            ops.push(((key, 1u8), val));
        }
        let count = ops.iter().filter(|(_, x)| x.is_some()).count() as i128;
        Ok(Rc::new(Val::Map(chain(ops), MapHead { kind, count })))
    }
}

/// Whether a JSON value can be written as the given type at all (polymorphic slots
/// sometimes hold a different class than the exe declares).
fn fits(ty: Option<&str>, v: &Value) -> bool {
    match ty {
        Some("string" | "") => v.is_string() || v.is_null(),
        Some("int" | "uint" | "int64" | "uint64" | "bool") => v.is_number() || v.is_boolean(),
        Some("enum") => v.is_number() || v.is_string(),
        Some("float" | "double") => {
            v.is_number() || v.get("f32bits").is_some() || v.get("f64bits").is_some() || v.get("nonfinite").is_some()
        }
        Some(
            "vector2" | "vector3" | "vector4" | "quaternion" | "coordinate" | "intpair" | "objectarray" | "array"
            | "formatstring",
        ) => v.is_array() || v.is_null() || (ty == Some("formatstring") && v.is_string()),
        Some("object" | "map" | "bigmap" | "stringmap") => v.is_object() || v.is_array() || v.is_null(),
        _ => true,
    }
}

/// Types whose value is itself a list.
fn is_list_type(ty: &str) -> bool {
    matches!(
        ty,
        "array"
            | "objectarray"
            | "formatstring"
            | "vector2"
            | "vector3"
            | "vector4"
            | "quaternion"
            | "coordinate"
            | "intpair"
            | "packed"
            | "color"
    )
}

/// Raw JSON writes an object as a list of section maps.
fn is_sections(v: &Value) -> bool {
    v.as_array().is_some_and(|xs| !xs.is_empty() && xs.iter().all(Value::is_object))
}

/// `to_json` in raw mode: component/root `fields` are section lists.
fn is_raw(v: &Value) -> bool {
    let first = v.get("components").and_then(|c| c.get(0)).and_then(|c| c.get("fields")).or_else(|| v.get("fields"));
    first.is_some_and(Value::is_array)
}

/// The wire type an element of the given type is written with.
fn elem_wt(ty: &str) -> i128 {
    match ty {
        "int" | "bool" | "enum" => 0,
        "uint" => 1,
        "float" | "color" => 2,
        "int64" | "uint64" | "double" => 3,
        "string" => 4,
        "vector2" | "vector3" | "vector4" | "quaternion" | "intpair" | "coordinate" | "packed" => 6,
        "map" => MAP,
        "bigmap" => BIGMAP,
        "stringmap" => STRMAP,
        "custom" => 0x2F,
        "array" | "formatstring" | "objectarray" => 0x1F,
        _ => OBJ,
    }
}

/// Element wire type and type name for an array of plain values.
fn infer_elem(xs: &[Value]) -> (i128, Option<&'static str>) {
    match xs.iter().find(|x| !x.is_null()) {
        Some(Value::String(_)) => (4, Some("string")),
        Some(Value::Number(n)) if n.is_f64() => (2, Some("float")),
        Some(Value::Number(_) | Value::Bool(_)) => (0, Some("int")),
        Some(Value::Array(_)) => (6, None),
        Some(Value::Object(_)) => (OBJ, Some("object")),
        _ => (4, Some("string")),
    }
}

/// `{"f32bits": "7fc00000"}`: a float written by its bit pattern (NaN payloads, infinities).
fn bits(v: &Value, key: &str) -> Option<u64> {
    u64::from_str_radix(v.as_object()?.get(key)?.as_str()?, 16).ok()
}

fn hex(v: &Value) -> Option<Vec<u8>> {
    let s = v.get("bytes")?.as_str()?;
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}
