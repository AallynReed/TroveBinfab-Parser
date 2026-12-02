# Writing binfabs

`binfab encode` (and `trove_binfab::{from_yaml, from_json, encode}`) builds a `.binfab` from:

- **a prefab source**: the YAML a prefab is compiled from. Entities are `type:` plus one map per component, by name. Data tables carry `schema: <Class>`, or get their class from the file's path.
- **`binfab dump` JSON**, named or `--raw`, so you can dump a file, edit the JSON and write it back.

```sh
binfab dump prefabs/collections/pet/boot_basic.binfab > pet.json
# edit pet.json
binfab encode pet.json -o boot_basic.binfab
```

```sh
binfab encode boot_basic.prefab -o boot_basic.binfab --path prefabs/collections/pet/boot_basic.binfab
```

`--path` is the file's client path. Data tables need it to find their class when the source has no `schema:` line; by default the output path is used. Names the table doesn't know (editor-only or server-only fields, typos) are skipped and listed on stderr. `--strict` turns them into errors.

## Reading a binfab as a prefab source

`binfab dump --prefab` (`trove_binfab::to_prefab`) prints a binfab the way the game's sources are written: entities as `type:` plus one map per component, data tables as `schema:` plus their fields. Fields the name table doesn't know keep their `section.index` key. Over the 42,828 prefabs of the live PC client, reading that YAML back rebuilds the same named content for 41,986 (98.0%), and the same bytes for 41,403 (96.7%).

## How exact it is

Measured over the 43,155 prefabs of the live PC client:

| Route | Byte-identical |
|---|---|
| parse → encode | 43,155 (100%) |
| parse → named JSON → encode | 41,749 (96.7%) |
| parse → raw JSON → encode | 41,218 (95.5%) |

And over the prefab sources (YAML) of two console builds, compared field by field with the binfabs compiled from them:

| Sources | Build | Fields written that match the compiled file |
|---|---|---|
| 7,795 data tables (recipes, skins, meta, …) | 7,793 | 332,853 of 334,467 (99.5%) |
| 8,715 entity prefabs (pets, mounts, abilities, …) | 8,714 | 246,293 of 248,406 (99.1%) |

The game's compiler also writes default values for every field a source leaves out. The encoder writes only what you give it, and the game fills in the defaults when it reads the file. Because of that, source-built files are rarely byte-identical to the shipped ones, even when every field matches.

## What it gets right

- **Wire types.** They come from the type the game declares for each field. Where the game declares none, they come from `data/wire.json`, which records what the client actually stores at that path. Arrays' element types come from the same place.
- **Enums.** Written by name (`rarity: Rare`, `slot: Pet`); flags can be combined with `|`. Fields whose enum the game doesn't name use the value names learned from the sources.
- **Colours.** Written as `[r, g, b, a]`.
- **Polymorphic objects.** `type` + `object` holders are named per type.
- **Section counts.** Taken from the class, or from the client where the class is unknown.
- **The compiler's quirks:**
  - Arrays and maps open with a reset op.
  - A source `key: null` in a text field means the text "null", while `key:` means an empty string.
  - Integers too long for 64 bits are read as floats.
  - A key written twice keeps the later value.

## Limits

- **Block entity data** (`placeable.block`): the class is chosen from the block type on the parent object. Those fields keep their observed wire types, which are right for most blocks but not all.
- **Arrays that write the same slot twice** can't be written from JSON, which has one value per slot.
- **Maps keyed by text** in sources (`claims`, `upgrades`, …) are stored by the game under hashed integer keys. That hash isn't known, so these maps are skipped and reported.
- **Fields the table doesn't name** can always be written by position: use the `section.index` key `binfab dump` prints (for example `"0.18": true`).
