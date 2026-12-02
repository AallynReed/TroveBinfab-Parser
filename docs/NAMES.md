# Where the names come from

The binfab format carries numbers only, and the game client does not ship field names. The bundled table (`crates/trove-binfab/data/names.json`) was built by lining up prefab **source definitions** (the text files prefabs are compiled from, which name every component and field) with the compiled binfabs, then checking the result against the type information in the game client.

## How a name is placed

1. **Components.** Each source component name is matched to the component id it compiles to, by voting across thousands of prefab pairs. Ids no source ever names keep their number.
2. **Fields.** For each component, the source's fields are aligned with the compiled fields in order. The alignment is value-aware: a source value must equal the compiled value, with the same numeric type.
3. **Anchors only from distinctive values.** A field is named from a value that pins it down: non-zero, non-empty, not a default, and unique within both the source object and the compiled object (two fields holding the same number prove nothing). Runs of default values can be aligned more than one way, so they never name a field directly.
4. **Positional inference.** Between two anchored fields, when the number of source fields equals the number of compiled fields, each gets its counterpart. These names are marked `(inferred)` by `binfab schema`.
5. **Polymorphic holders.** An object that holds a class chosen by a type name (`type` + `object`) is named per type: the held object's path carries `@<type>`.
6. **Pooling.** Nested classes that appear in many places (damage parameters, stat modifiers, …) pool their evidence by class. A name needs a 90% supermajority, and a name may only own one field.
7. **Build drift.** Some sources come from an older build. Their field indices were mapped onto the current client by comparing the old and new compiled files value by value. Names for fields that no longer exist were dropped.

## Checks

- Every named field's observed values match the type the game client declares for it (0 mismatches).
- The client carries editor descriptions for a handful of fields (spawners, damage and healing parameters, gravity, scale). Every one of the 37 that the table also names agrees with its description.
- Where the client has its own enum tables, the learned value names agree with them. The client's names always win; learned names only fill values the client does not name.

## Limits

- Fields that no source ever lists (server-only data, fields newer than the sources, fields always left at their default) stay unnamed and print as `section.index`.
- Polymorphic holders are named per location and held type, not per class.
- "(inferred)" names are positional and slightly less certain than value-confirmed ones.
- Language files (`languages/<lang>/*.binfab`) have no shipped source. They are named from the client's class (`LocaleResources` of `LocString` entries) and from what every entry holds: `strings`, `key`, `text`, all marked inferred. The third entry field is always empty and stays `0.3`.
