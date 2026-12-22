# TroveBinfab-Parser

Read Trove's `.binfab` game files as plain, readable JSON with real component, field and enum names instead of bare numbers, and write them back.

```text
$ binfab dump prefabs/collections/pet/boot_basic.binfab
{
  "kind": "entity",
  "type": "gameobject",
  "components": [
    { "id": 49, "name": "item",
      "fields": { "name": "$prefabs_collections_pet_boot_basic_item_name",
                  "category": "Pets and Mounts", "rarity": "Common", "stackable": false, ... } },
    { "id": 65, "name": "equipment",
      "fields": { "slot": "Pet",
                  "mods": [ { "stat": "Jump", "type": "Add", "change": 8.0, ... } ],
                  "powerRank": "AllyUncommon" } },
    { "id": 77, "name": "petitem", "fields": { "petName": "collections/pet/boot_basic_npc", ... } }
  ]
}
```

Every prefab in the live PC client (43,155 files) parses, around 42% of all field values come out named, and every file writes back byte for byte.

## What it does

- **Reads every binfab**: entity prefabs (pets, mounts, abilities, NPCs, blocks, …) and data tables (recipes, skins, meta, PvP, fishing, …).
- **Names what it can**: 216 component names, about 2,240 field names, 250 enums with about 1,520 value names, and 81 data-table classes. Unknown fields stay as `section.index`, so nothing is lost.
- **Handles polymorphic objects**: where one field holds different classes by type (leaderboard kinds, requirements, …), each type gets its own names.
- **Reads binfabs back as prefab sources**: `binfab dump --prefab` (or `trove_binfab::to_prefab`) prints the YAML the game compiles from, which `encode` reads again.
- **Writes binfabs**: from a prefab source (YAML) or from `binfab dump` JSON you edited. See [docs/ENCODING.md](docs/ENCODING.md).
- **Opens game archives directly**: list, print or extract entries from a `.tfi`/`.tfa` archive folder without unpacking it first.
- **Works as a library or a command-line tool.**

## Install

```sh
cargo install --git https://github.com/AallynReed/TroveBinfab-Parser binfab-cli
```

## Command line

```text
binfab dump <file.binfab|-> [--raw] [--compact] [--prefab] [--path prefabs/...]
binfab ls <archive-dir> [filter]
binfab cat <archive-dir> <entry> [--raw] [--compact]
binfab extract <archive-dir> <out-dir> [filter] [--json] [--raw]
binfab schema <component name|component id|class name>
binfab schema --all
binfab scan <folder> [--roundtrip]
binfab encode <source.yaml|file.json|-> -o <out.binfab> [--path prefabs/...] [--strict]
```

| Command | Does |
|---|---|
| `dump` | Prints one file as JSON. `--raw` keeps `section.index` keys and plain numbers; `--prefab` prints it as a prefab source (YAML) instead. |
| `ls` | Lists an archive folder (the one with `index.tfi`). |
| `cat` | Prints one archive entry as JSON. |
| `extract` | Writes archive entries to a folder; `--json` writes them parsed. |
| `schema` | Shows every field the name table knows for a component or class, e.g. `binfab schema mountInteractable`. |
| `scan` | Parses every binfab under a folder and reports failures and how much got named; `--roundtrip` also checks each one writes back unchanged. |
| `encode` | Builds a `.binfab` from a prefab source or `dump` JSON. Unknown names are listed and skipped (`--strict` refuses them). |

Data tables have no type tag in the file, so their class comes from the file's path. `dump` uses the path you give it; pass `--path prefabs/recipes/x.binfab` when reading from stdin or a renamed file.

## Library

```toml
[dependencies]
trove-binfab = { git = "https://github.com/AallynReed/TroveBinfab-Parser" }
```

The archive reader is the default `archive` feature; `default-features = false` leaves it and `flate2` out.

```rust
let bytes = std::fs::read("prefabs/collections/mount/raptor.binfab")?;
let prefab = trove_binfab::parse(&bytes)?;
let json = trove_binfab::to_json(&prefab, &trove_binfab::Options::named("prefabs/collections/mount/raptor.binfab"));

// ...and back: edit the JSON, then
let (rebuilt, report) = trove_binfab::from_json(&json, Some("prefabs/collections/mount/raptor.binfab"), false)?;
std::fs::write("raptor.binfab", trove_binfab::encode(&rebuilt))?;
```

`trove_binfab::wire` exposes the raw reading (sections, fields, arrays, maps; every wire type, header and op is kept), `trove_binfab::build` the YAML/JSON front end, `trove_binfab::encode` the writer, `trove_binfab::schema` the name table, and `trove_binfab::archive` the `.tfi`/`.tfa` reader.

## Docs

- [docs/FORMAT.md](docs/FORMAT.md): the binfab wire format.
- [docs/ENCODING.md](docs/ENCODING.md): writing binfabs, and how exact it is.
- [docs/NAMES.md](docs/NAMES.md): where the names come from and how far to trust them.
- [docs/COMPONENTS.md](docs/COMPONENTS.md): every component's fields, types and names.

## License

[GPL-3.0-or-later](LICENSE). Copyright (C) 2026-Present Aallyn Reed. Trove and its game files belong to their owners; this repository contains no game files.
