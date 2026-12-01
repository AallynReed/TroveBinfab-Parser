# TroveBinfab-Parser

Read Trove's `.binfab` game files as plain, readable JSON — with real component, field and enum names instead of bare numbers.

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

Every prefab in the live PC client (43,155 files) parses, and around 42% of all field values come out named.

## What it does

- **Reads every binfab**: entity prefabs (pets, mounts, abilities, NPCs, blocks, …) and data tables (recipes, skins, meta, PvP, fishing, …).
- **Names what it can**: 216 component names, about 2,240 field names, 250 enums with about 1,520 value names, and 81 data-table classes. Unknown fields stay as `section.index`, so nothing is lost.
- **Handles polymorphic objects**: where one field holds different classes by type (leaderboard kinds, requirements, …), each type gets its own names.
- **Opens game archives directly**: list, print or extract entries from a `.tfi`/`.tfa` archive folder without unpacking it first.
- **Works as a library or a command-line tool.**

## Install

```sh
cargo install --git https://github.com/AallynReed/TroveBinfab-Parser binfab-cli
```

## Command line

```text
binfab dump <file.binfab|-> [--raw] [--compact] [--path prefabs/...]
binfab ls <archive-dir> [filter]
binfab cat <archive-dir> <entry> [--raw] [--compact]
binfab extract <archive-dir> <out-dir> [filter] [--json] [--raw]
binfab schema <component name|component id|class name>
binfab schema --all
binfab scan <folder>
```

| Command | Does |
|---|---|
| `dump` | Prints one file as JSON. `--raw` keeps `section.index` keys and plain numbers. |
| `ls` | Lists an archive folder (the one with `index.tfi`). |
| `cat` | Prints one archive entry as JSON. |
| `extract` | Writes archive entries to a folder; `--json` writes them parsed. |
| `schema` | Shows every field the name table knows for a component or class, e.g. `binfab schema mountInteractable`. |
| `scan` | Parses every binfab under a folder and reports failures and how much got named. |

Data tables have no type tag in the file, so their class comes from the file's path. `dump` uses the path you give it; pass `--path prefabs/recipes/x.binfab` when reading from stdin or a renamed file.

## Library

```toml
[dependencies]
trove-binfab = { git = "https://github.com/AallynReed/TroveBinfab-Parser" }
```

```rust
let bytes = std::fs::read("prefabs/collections/mount/raptor.binfab")?;
let prefab = trove_binfab::parse(&bytes)?;
let json = trove_binfab::to_json(&prefab, &trove_binfab::Options::named("prefabs/collections/mount/raptor.binfab"));
```

`trove_binfab::wire` exposes the raw reading (sections, fields, arrays, maps), `trove_binfab::schema` the name table, and `trove_binfab::archive` the `.tfi`/`.tfa` reader.

## Docs

- [docs/FORMAT.md](docs/FORMAT.md): the binfab wire format.
- [docs/NAMES.md](docs/NAMES.md): where the names come from and how far to trust them.
- [docs/COMPONENTS.md](docs/COMPONENTS.md): every component's fields, types and names.

## License

GPL-2.0-or-later. Trove and its game files belong to their owners; this repository contains no game files.
