# ADR 0006: Lore Profiles

- Status: Accepted
- Decided: 2026-09-07
- Updated: 2026-09-26

## Context

[`LORE_PROFILES.md`](../lore/LORE_PROFILES.md) specifies optional structured
attributes, skills, traits, resources, and related values on any Lore entity,
with Timeline as the author-facing history. The current product in that
document is section 27. Sections 8 and 14 specify preset behavior.

Current storage cannot host it as ordinary fields: `entity_fields` is a
current-value UPSERT, Timeline only projects shared dates, and Fields & Types
cannot absorb a D&D-sized component list. Asset `role: profile` already means
portrait media. Record collections require a closed `ownerEntityTypes` list of
package types, so overlay custom types cannot own a record today. Module
records are capped at 64 KiB.

## Decision

Profiles are Lore meaning on the shared entity graph, not a second database
and not an RPG engine.

1. **Storage.** One `module_records` collection `profile` on `daena.lore`.
   Instance schema, authored component values, and preset origin live on that
   record. Do not persist a fold/display cache. Do not explode components into
   `entity_fields`. Do not add a core Profile table. At most one profile per
   owner is a Lore write-path invariant; core uniqueness remains
   `(module_id, collection, id)`.

2. **Owners.** Any live entity whose **qualified** type (`daena.lore:person`,
   overlay `daena.lore:…`) is in Lore’s **effective** schema. Disabled overlay
   types accept no new profiles; existing records are retained (owner type is
   checked on `record.create` only). Do not add
   Kingdom, Ship, Creature, or similar builtins. Record-owner validation must
   use the merged schema, not only the packaged type list.

3. **Presets.** Copy-on-create into the instance. Bundled or user preset
   updates never rewrite instances. Suggestions are hints; any preset may be
   applied to any Lore entity, and a suggestion is not required to attach a
   Profile. Entity-type suggestions use qualified runtime type ids
   (`daena.lore:person`, overlay `daena.lore:…`). A preset that omits entity
   types is universal. Do not add Kingdom, Ship, Creature, or similar builtins
   to host a preset.

   Preset definitions are project-scoped `profile-preset` records on
   `daena.lore`, not entity-owned records. Entity-owned rows still require
   `owner_entity_id`. Project-scoped rows store SQL `NULL` and omit
   `ownerEntityId`. A sentinel or hidden entity is not a preset owner: it
   would appear in the entity graph, and deleting it would delete the
   presets. A nil UUID or empty owner string is the same mistake.

   Project scope is a contract extension, not a new table. A project-scoped
   row stores no entity owner: SQL `NULL`, and no `ownerEntityId` in
   `plugins/<plugin-id>.json`. A present `ownerEntityId` must still name an
   entity in that checkpoint. An absent owner is valid only when the module
   manifest declares that collection as project-scoped. If the manifest is
   unavailable, reject the row. Do not hardcode `profile-preset` in core.
   Do not bump the portable format version. The runtime schema version must
   change with the column constraint; rebuild from the checkpoint instead of
   altering an open database. `profile` and `profile-change` stay entity-owned.

   [Project defaults](../lore/LORE_PROFILES.md#project-defaults) use one
   optional [project record](../storage/STORAGE.md#2-portable-project-format)
   mapping qualified types to preset IDs. One revision guards the whole
   mapping, preventing competing default flags on different presets.
   Edits to separate types can therefore conflict and require a retry.
   Keeping the mapping separate lets authors duplicate or reset a preset
   without copying or losing preferences. Unavailable targets retain their
   IDs so restoring eligibility can reactivate a preference.

4. **History.** Authored changelog with optional `eventId`. Fold
   `baseline + changes with date ≤ T` on read. Editing current state updates
   baseline until a changelog exists; once history ships, edits append a
   change and do not rewrite older rows. Timeline events are not a generic
   field mutation engine. Do not overload `involves`. Split `profile-change`
   **before** long history (P4); do not grow a single record past the 64 KiB
   cap.

5. **Derived values.** Persist formula and dependency ids only. Evaluate on
   read. Reject cycles. No formula engine in `daena-core`. Fold and formula
   logic is a pure TypeScript module imported by the trusted shell (Wiki and
   inspectors live there). Core validates coarse record JSON shape only.
   Invalid formulas fail closed and do not corrupt inputs.

6. **Author-facing names.** The structured capability is **Profile**. Portrait
   storage stays `role: profile`; author-facing media copy is **Portrait**.
   Do not use “Sheet” or “Stats” as the product name.

## Rejected alternatives

- Modeling each attribute or skill as a Lore field or overlay field.
- Treating Git history or editor revisions as in-world chronology.
- Pure event sourcing with no Profile record (Timeline cannot reconstruct
  state today and must not become a mutation log for arbitrary fields).
- A formula or fold engine in `daena-core`.
- New first-class entity types for kingdoms, ships, or creatures.
- A sentinel, nil, or hidden entity as the owner of preset records.
- A nil UUID or empty string standing in for “no owner.”
- An in-place table alter that leaves the runtime schema version unchanged.
- Reusing asset “profile” or RPG “character sheet” as the only UI name.

## Consequences

- Lore must declare `record.read:self` / `record.write:self` and a `profile`
  collection with `uniquePerOwner`. Semantic validation stays in Lore
  TypeScript; broker schema checks remain coarse. One-per-owner is enforced on
  `record.create` inside the core write transaction when that flag is set, not
  by a SQLite unique key.
- Record-owner contracts need an explicit extension so overlay types in Lore
  namespaces can own a Profile. That change begins in the Rust plugin API and
  must compare qualified runtime type ids.
- The [bundled catalog](../lore/LORE_PROFILES.md#81-preset-architecture)
  assigns stable IDs to project copies. Automatic upgrades require an
  exact match to a known shipped definition so that unmarked local
  changes survive. Visibility is independent of the definition. Trusted-shell
  wiki and editor surfaces, copy-on-create, an optional point pool, read-time
  formulas, and `profile-change` history folded against Timeline remain.
  Search indexes, if added, are disposable projections over stable component
  ids. Preset rows are project-scoped and seeded from bundled definitions.
  `presetOrigin` stores the preset record ID. Legacy string ids are accepted
  on read and rewritten to those record IDs. The picker copies the stored
  record and suggests by qualified type. If no preset records exist, a new
  Profile is empty and `presetOrigin` is unset.
- Product behavior remains [`LORE_PROFILES.md`](../lore/LORE_PROFILES.md)
  sections 8, 14, and 27.
