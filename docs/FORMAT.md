# The binfab wire format

A `.binfab` is the compiled form of a prefab. It is close to Protocol Buffers in spirit (tagged fields, varints, no names on the wire) but is its own format: `protoc` cannot read it.

## Keys

Every field starts with a key, a **zigzag-encoded** varint `k`:

- `wt = k & 7`, `index = k >> 3`
- when `wt == 7` the key is extended: `wt = k & 0x3f`, `index = k >> 6`

| wt | Value |
|---|---|
| `0x00` | zigzag varint |
| `0x01` | unsigned varint |
| `0x02` | float32 (a colour is one float32 whose bits are `r<<24 \| g<<16 \| b<<8 \| a`) |
| `0x03` | 8 bytes: a double or an int64 (the wire does not say which) |
| `0x04` | varint length + UTF-8 bytes |
| `0x06` | packed: a key whose index is the count and whose wt is the element type (a vector3 is three float32) |
| `0x0f` | END of the current section (the byte `1e`) |
| `0x17` | object |
| `0x1f` | array |
| `0x27` | map |
| `0x2f` | custom: varint length + opaque bytes |
| `0x37` | bigmap (op byte + zigzag varint64 key) |
| `0x3f` | stringmap (op byte + string key) |

## Objects and sections

An object is **one END-terminated section per class in its inheritance chain**, root class first. A component whose class derives from two bases is three sections.

The number of sections is not stored. The game knows it from the type; a reader without the type has to search. This reader considers, at every END, both "the object is done" and "another section follows", and keeps the reading that fills the enclosing length exactly with the fewest sections. For components, the section count recovered from the game client (`wire/sections.rs`) settles the cases where a nested object would otherwise swallow its parent's END.

## Arrays and maps

An array is a header key (element count, element wt) followed by zigzag varint64 operations:

- `slot << 3 | 2` + a value: set that slot
- `slot << 3 | 0`: create the slot with no value (a default element; read back as `null`)
- `4`: end of the array

Every array opens with a reset op (`slot 0, op 0`) before its values, and the header count is the number of values; an empty array is the header, the reset op and the end op. Maps use the same scheme with the key in place of the slot: a reset op (op 0), then each entry with op 1 and its object; bigmaps and stringmaps write the op as a byte followed by the key. This create/set/end shape is the one the game also uses to send state changes.

## Which wire type a field uses

The wire type follows the property type the game declares:

| Property type | Written as |
|---|---|
| bool, enum, int | `0x00` zigzag varint |
| uint | `0x01` unsigned varint |
| float, color | `0x02` float32 |
| double, int64, uint64 | `0x03` 8 bytes |
| string | `0x04` |
| formatstring | `0x1f` array of strings |
| vector2, vector3, quaternion | `0x06` packed float32 |
| coordinate, intpair | `0x06` packed zigzag ints |
| object / objectarray | `0x17` / `0x1f` of `0x17` |
| map, bigmap, stringmap | `0x27`, `0x37`, `0x3f` |
| custom | `0x2f` |

## Entity prefabs

```text
zigzag  type id          (27 gameobject, 39 entity, 44 npc)
zigzag  varint64         (unused here)
varint  size             (the rest of the file)
repeat:
  zigzag  component id
  varint  length
  object  (length bytes)
```

Everything else (recipes, skins, meta and other data tables) is one bare object.

## Field identity

Fields have numbers only. A field is identified by `section.index`: section 0 is the root class level. Indices are stable within a build, and new fields are usually appended. A few classes have been renumbered between game builds (for example, damage parameters moved their flat block and entity damage from the front of the class to indices 31 and 32).
