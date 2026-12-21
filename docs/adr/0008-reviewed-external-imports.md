# ADR 0008 — Reviewed external imports

**Accepted · 2026-12-19**

## Context

An external source can contain ambiguous identities, incomplete links and
syntax that the editor cannot represent. Authors may have edited the
destination since the previous import. A successful migration must preserve
those edits and remain usable after the project is rebuilt from a checkpoint.

## Decision

Keep one [reviewed migration pipeline](../import/EXTERNAL_IMPORT_SYSTEM.md#required-pipeline)
for built-in and plugin sources. Importers describe what they found. The
trusted host controls source access and the author chooses mappings. Core
validates those choices against the active project and commits the accepted
plan in one receipt-backed mutation. Changes to the project, target revisions
or enabled schemas can invalidate a plan. Recheck attachment bytes at commit,
including files expected to be reused.

Treat a possible match as a prompt for the author. Mapping to an existing
entry preserves local writing. Keep source identity and unmapped metadata in
project provenance so duplicate review still works after recovery. Reuse an
attachment only within the same entry and an eligible namespace when both
name and content agree. Byte sharing in storage is independent of which
entries own attachments.

Bind resolvable local references in new Markdown and converted HTML to
project identities and portable assets. Keep semantic relationship creation
explicit. Preserve unsupported source constructs as editable text when a
rich-text conversion would lose information. A module receives access through
its existing schema and grants. The trusted inspector can account for legacy
core attachments without broadening the module's permissions.

## Alternatives and consequences

- Direct importer writes or a second portable-file writer would bypass the
  [storage and recovery contract](../storage/STORAGE.md). Staging is temporary
  and carries no authority after the operation ends.
- Automatic replacement on a path or hash match could overwrite a local
  draft. Authors must resolve matches, even when repeating a familiar import.
- Global attachment deduplication by hash would conflate separate owners and
  filenames. A changed file can coexist with its previous version.
- Flattening all source syntax into rich text would make unrelated edits
  destructive. Some blocks retain source notation, and older documents with
  already discarded references require an intact source or backup.
