//! Writing binfabs: a parsed [`Binfab`] back to bytes. The parsed tree keeps every
//! wire type, header and op code, so `encode(&parse(bytes)?) == bytes`.

use crate::{
    Binfab,
    wire::{self, MapKey, Val},
};

pub(crate) const END: i128 = 0x0F;
pub(crate) const OBJ: i128 = 0x17;
pub(crate) const ARR: i128 = 0x1F;
pub(crate) const MAP: i128 = 0x27;
pub(crate) const CUSTOM: i128 = 0x2F;
pub(crate) const BIGMAP: i128 = 0x37;
pub(crate) const STRMAP: i128 = 0x3F;
pub(crate) const PACKED: i128 = 6;

/// Serialize a parsed (or built) binfab.
pub fn encode(b: &Binfab) -> Vec<u8> {
    let mut out = Vec::new();
    match b {
        Binfab::Entity { type_id, components } => {
            let mut body = Vec::new();
            for (cid, obj) in components {
                let mut o = Vec::new();
                value(&mut o, obj);
                zz(&mut body, *cid);
                uvar(&mut body, o.len() as u128);
                body.extend(o);
            }
            zz(&mut out, *type_id);
            zz(&mut out, 0);
            uvar(&mut out, body.len() as u128);
            out.extend(body);
        }
        Binfab::Object(v) => value(&mut out, v),
    }
    out
}

pub(crate) fn uvar(out: &mut Vec<u8>, mut v: u128) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

pub(crate) fn zz(out: &mut Vec<u8>, v: i128) {
    uvar(out, ((v << 1) ^ (v >> 127)) as u128);
}

pub(crate) fn key(out: &mut Vec<u8>, idx: i128, wt: i128) {
    zz(out, if wt >= 7 { (idx << 6) | wt } else { (idx << 3) | wt });
}

/// The wire type a value is written with.
pub fn wire_type(v: &Val) -> i128 {
    match v {
        Val::Int(_) => 0,
        Val::UInt(_) => 1,
        Val::Float(_) => 2,
        Val::Long(_) | Val::Double(_) => 3,
        Val::Str(_) => 4,
        Val::Packed(_) => PACKED,
        Val::Bytes(_) => CUSTOM,
        Val::Obj(_) | Val::Sec(_) => OBJ,
        Val::List(..) => ARR,
        Val::Map(_, h) => h.kind,
    }
}

fn value(out: &mut Vec<u8>, v: &Val) {
    match v {
        Val::Int(i) => zz(out, *i),
        Val::UInt(i) => uvar(out, *i as u128),
        Val::Float(f) => out.extend(f.to_le_bytes()),
        Val::Double(f) => out.extend(f.to_le_bytes()),
        Val::Long(i) => out.extend((*i as i64).to_le_bytes()),
        Val::Str(s) => {
            uvar(out, s.len() as u128);
            out.extend(s.as_bytes());
        }
        Val::Bytes(b) => {
            uvar(out, b.len() as u128);
            out.extend(b.iter());
        }
        Val::Packed(xs) => {
            key(out, xs.len() as i128, xs.first().map_or(2, wire_type));
            for x in xs {
                value(out, x);
            }
        }
        Val::Obj(chain) => {
            for sec in wire::obj_sections(chain) {
                section(out, &sec);
            }
        }
        Val::Sec(_) => section(out, v),
        Val::List(chain, head) => {
            key(out, head.count, head.wt);
            for (slot, x) in wire::list_ops(chain) {
                match x {
                    Some(x) => {
                        zz(out, (slot << 3) | 2);
                        value(out, &x);
                    }
                    None => zz(out, slot << 3),
                }
            }
            zz(out, 4);
        }
        Val::Map(chain, head) => {
            key(out, head.count, OBJ);
            for (k, op, x) in wire::map_ops(chain) {
                map_key(out, head.kind, &k, i128::from(op));
                if let Some(x) = x {
                    value(out, &x);
                }
            }
            map_key(out, head.kind, &MapKey::Int(0), 4);
        }
    }
}

fn section(out: &mut Vec<u8>, sec: &Val) {
    if let Val::Sec(c) = sec {
        for (idx, v) in wire::section_ops(c) {
            key(out, idx, wire_type(&v));
            value(out, &v);
        }
    }
    key(out, 0, END);
}

fn map_key(out: &mut Vec<u8>, kind: i128, k: &MapKey, op: i128) {
    match (kind, k) {
        (MAP, MapKey::Int(i)) => zz(out, (i << 3) | op),
        (MAP, MapKey::Str(_)) => zz(out, op),
        (BIGMAP, k) => {
            out.push(op as u8);
            zz(out, if let MapKey::Int(i) = k { *i } else { 0 });
        }
        (_, k) => {
            out.push(op as u8);
            let s = if let MapKey::Str(s) = k { s.to_string() } else { String::new() };
            uvar(out, s.len() as u128);
            out.extend(s.as_bytes());
        }
    }
}
