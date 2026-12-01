//! Encoder tests on hand-made data: the repository ships no game files.

use serde_json::json;
use trove_binfab::{Binfab, Options, encode, from_json, from_yaml, parse, to_json, wire};

fn uv(mut v: u64, out: &mut Vec<u8>) {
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

fn zz(v: i64, out: &mut Vec<u8>) {
    uv(((v << 1) ^ (v >> 63)) as u64, out);
}

fn key(idx: u64, wt: u64, out: &mut Vec<u8>) {
    let k = if wt >= 7 { (idx << 6) | wt } else { (idx << 3) | wt };
    uv(k << 1, out);
}

/// An entity with an `item` component: name (string), stackable (bool), rarity (enum), and a NaN float32.
fn sample() -> Vec<u8> {
    let mut obj = Vec::new();
    key(1, 4, &mut obj);
    uv(5, &mut obj);
    obj.extend(b"$name");
    key(8, 0, &mut obj);
    zz(1, &mut obj);
    key(9, 0, &mut obj);
    zz(2, &mut obj);
    key(30, 2, &mut obj);
    obj.extend(0xff94_d6fb_u32.to_le_bytes());
    key(0, 0x0F, &mut obj);
    let mut body = Vec::new();
    zz(49, &mut body);
    uv(obj.len() as u64, &mut body);
    body.extend(obj);
    let mut out = Vec::new();
    zz(27, &mut out);
    zz(0, &mut out);
    uv(body.len() as u64, &mut out);
    out.extend(body);
    out
}

#[test]
fn parsed_files_re_encode_byte_for_byte() {
    let bytes = sample();
    assert_eq!(encode(&parse(&bytes).unwrap()), bytes);
}

#[test]
fn json_round_trips_named_and_raw() {
    let bytes = sample();
    let b = parse(&bytes).unwrap();
    for named in [true, false] {
        let j = to_json(&b, &Options { named, path: None });
        let (rebuilt, report) = from_json(&j, None, true).unwrap();
        assert!(report.skipped.is_empty());
        assert_eq!(encode(&rebuilt), bytes, "named: {named}");
    }
    // The NaN keeps its exact bits through JSON.
    let j = to_json(&b, &Options::named("x"));
    assert_eq!(j["components"][0]["fields"]["0.30"], json!({ "f32bits": "ff94d6fb" }));
}

#[test]
fn yaml_source_uses_names_and_enums() {
    let src = "---\ntype: gameobject\nitem:\n  name: $name\n  stackable: true\n  rarity: Rare\n  slotIcon:\n  category: null\n...\n";
    let (b, report) = from_yaml(src, None, true).unwrap();
    assert!(report.skipped.is_empty());
    let Binfab::Entity { type_id, components } = &b else { panic!("entity") };
    assert_eq!((*type_id, components[0].0), (27, 49));
    let v = to_json(&b, &Options::named("x"));
    let f = &v["components"][0]["fields"];
    assert_eq!(f["name"], "$name");
    assert_eq!(f["stackable"], true);
    assert_eq!(f["rarity"], "Rare");
    // An empty value is an empty string; a written `null` is the text "null", as the game's compiler does.
    assert_eq!(f["slotIcon"], "");
    assert_eq!(f["category"], "null");
}

#[test]
fn unknown_names_are_reported_or_refused() {
    let src = "type: gameobject\nitem:\n  name: x\n  notAField: 1\nnotAComponent: {}\n";
    let (_, report) = from_yaml(src, None, false).unwrap();
    assert_eq!(report.skipped.len(), 2);
    assert!(from_yaml(src, None, true).is_err());
}

#[test]
fn empty_lists_keep_their_reset_op() {
    let src = "type: gameobject\nequipment:\n  mods: []\n";
    let (b, _) = from_yaml(src, None, true).unwrap();
    let Binfab::Entity { components, .. } = &b else { panic!("entity") };
    let wire::Val::Obj(chain) = &*components[0].1 else { panic!("object") };
    let secs = wire::obj_sections(chain);
    let wire::Val::Sec(sec) = &*secs[0] else { panic!("section") };
    let (_, mods) = wire::section_ops(sec).into_iter().find(|(i, _)| *i == 1).expect("mods");
    let wire::Val::List(ops, head) = &*mods else { panic!("list") };
    assert_eq!(head.count, 0);
    assert_eq!(wire::list_ops(ops).iter().map(|(s, v)| (*s, v.is_some())).collect::<Vec<_>>(), vec![(0, false)]);
    // ...and read back as an empty list.
    assert_eq!(
        to_json(&parse(&encode(&b)).unwrap(), &Options::named("x"))["components"][0]["fields"]["mods"],
        json!([])
    );
}
