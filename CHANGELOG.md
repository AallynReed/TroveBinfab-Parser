# Changelog

## 0.1.1

- Name table: values that repeat inside an object no longer place a name; polymorphic holders are named per held type (`path/0.1@Type`). Fixes `worldportal` (type / zoneRank) and leaderboard kinds.
- flate2 uses the pure-Rust zlib-rs backend without default features.

## 0.1.0

- First release: `trove-binfab` library and `binfab` command-line tool.
- Reads entity prefabs and data tables; named JSON output; `.tfi`/`.tfa` archive reading.
- Name table: 216 components, ~1,990 fields, 220 enums, 81 data-table classes.
