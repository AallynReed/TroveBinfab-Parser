//! The bundled name table (`data/names.json`): component, class, field and enum names.

use std::sync::OnceLock;

use serde_json::{Map, Value};

static RAW: &str = include_str!("../data/names.json");

pub struct Names {
    root: Value,
}

pub fn get() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| Names { root: serde_json::from_str(RAW).expect("data/names.json is valid JSON") })
}

/// What the table knows about one field.
#[derive(Default, Clone)]
pub struct Field<'a> {
    pub name: Option<&'a str>,
    pub ty: Option<&'a str>,
    pub enum_name: Option<&'a str>,
    /// Class id of a nested object (or of array elements).
    pub class: Option<&'a str>,
    pub inferred: bool,
}

impl Names {
    fn obj(&self, k: &str) -> Option<&Map<String, Value>> {
        self.root.get(k)?.as_object()
    }

    pub fn entity_type(&self, id: i128) -> Option<&str> {
        self.obj("entity_types")?.get(&id.to_string())?.as_str()
    }

    pub fn component_name(&self, id: i128) -> Option<&str> {
        self.obj("components")?.get(&id.to_string())?.get("name")?.as_str()
    }

    /// Every component id with its name, ascending.
    pub fn components(&self) -> Vec<(i128, Option<&str>)> {
        let mut out: Vec<(i128, Option<&str>)> = self
            .obj("components")
            .map(|c| {
                c.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.get("name").and_then(Value::as_str)))).collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|(id, _)| *id);
        out
    }

    pub fn component_id(&self, name: &str) -> Option<i128> {
        let comps = self.obj("components")?;
        comps
            .iter()
            .find(|(_, v)| v.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(name)))?
            .0
            .parse()
            .ok()
    }

    pub fn component_class(&self, id: i128) -> Option<&str> {
        self.obj("components")?.get(&id.to_string())?.get("class")?.as_str()
    }

    pub fn class_name(&self, class: &str) -> Option<&str> {
        self.obj("classes")?.get(class)?.get("name")?.as_str()
    }

    pub fn class_by_name(&self, name: &str) -> Option<&str> {
        self.obj("classes")?
            .iter()
            .find(|(_, v)| v.get("name").and_then(Value::as_str) == Some(name))
            .map(|(k, _)| k.as_str())
    }

    /// Every field the class declares, in wire order, as (`section.index`, field).
    pub fn class_fields(&self, class: &str) -> Vec<(&str, Field<'_>)> {
        let Some(fields) =
            self.obj("classes").and_then(|c| c.get(class)).and_then(|c| c.get("fields")).and_then(Value::as_object)
        else {
            return Vec::new();
        };
        let mut out: Vec<(&str, Field<'_>)> = fields.iter().map(|(k, v)| (k.as_str(), field(v))).collect();
        out.sort_by_key(|(k, _)| pos_key(k));
        out
    }

    /// A field by class id, falling back to the path table (polymorphic holders and
    /// table roots the exe does not name).
    pub fn field(&self, class: Option<&str>, path: &str, pos: &str) -> Field<'_> {
        let mut f =
            class.and_then(|c| self.obj("classes")?.get(c)?.get("fields")?.get(pos)).map(field).unwrap_or_default();
        if f.name.is_none()
            && let Some(p) = self.obj("paths").and_then(|p| p.get(path)).and_then(|p| p.get(pos))
        {
            let g = field(p);
            f.name = g.name;
            f.inferred = g.inferred;
        }
        f
    }

    pub fn enum_value(&self, enum_name: &str, v: i128) -> Option<&str> {
        self.obj("enums")?.get(enum_name)?.get(v.to_string())?.as_str()
    }

    /// The data-table class for a client path such as `prefabs/recipes/foo.binfab`.
    pub fn table_for(&self, path: &str) -> Option<(&str, Option<&str>)> {
        let p = path.replace('\\', "/").to_ascii_lowercase();
        let p = match p.find("prefabs/") {
            Some(i) => &p[i..],
            None => &p,
        };
        let tables = self.obj("tables")?;
        let schema = tables.get(p).or_else(|| {
            let mut dir = p;
            while let Some(i) = dir.rfind('/') {
                dir = &dir[..i];
                if let Some(v) = tables.get(&format!("{dir}/")) {
                    return Some(v);
                }
            }
            None
        })?;
        let schema = schema.as_str()?;
        let class = self.obj("table_classes").and_then(|t| t.get(schema)).and_then(Value::as_str);
        Some((schema, class))
    }
}

fn field(v: &Value) -> Field<'_> {
    Field {
        name: v.get("name").and_then(Value::as_str),
        ty: v.get("type").and_then(Value::as_str),
        enum_name: v.get("enum").and_then(Value::as_str),
        class: v.get("class").and_then(Value::as_str),
        inferred: v.get("confidence").is_some(),
    }
}

pub fn pos_key(p: &str) -> (u32, u32) {
    let mut it = p.split('.').map(|x| x.parse().unwrap_or(u32::MAX));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}
