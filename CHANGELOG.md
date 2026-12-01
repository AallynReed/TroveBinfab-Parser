# Changelog

## 0.2.0

- Writing binfabs: `encode`, `from_yaml` (prefab sources) and `from_json` (`dump` output, named or raw); `binfab encode`.
- Parsing keeps every wire type, array/map header and op code, so any parsed file re-encodes byte for byte (all 43,155 live prefabs).
- `data/wire.json`: observed wire types for fields the game leaves untyped, array element types and section counts (regenerate with `examples/gen_wire_hints.rs`).
- JSON: float32 keeps its exact value; NaN/infinity print as `{"f32bits": ...}`; colours print as `[r, g, b, a]`; empty arrays print as `[]`; field-local enum names are used; data tables whose layout depends on their `type` are named per type.
- `binfab scan --roundtrip`.

## 0.1.1

- Name table: values that repeat inside an object no longer place a name; polymorphic holders are named per held type (`path/0.1@Type`). Fixes `worldportal` (type / zoneRank) and leaderboard kinds.
- flate2 uses the pure-Rust zlib-rs backend without default features.

## 0.1.0

- First release: `trove-binfab` library and `binfab` command-line tool.
- Reads entity prefabs and data tables; named JSON output; `.tfi`/`.tfa` archive reading.
- Name table: 216 components, ~1,990 fields, 220 enums, 81 data-table classes.
