# Daena Archive storage architecture

This is the single storage authority for Daena Archive. It replaces the
earlier storage proposal, file-canonical plan, and migration-status notes.

## 1. Authority and scope

Daena is an offline-first desktop authoring studio. The Rust core owns durable
project identity, validation, persistence, revisions, migrations, derived
indexes, recovery, and authorization. Tauri, Svelte, bundled modules, and
plugins are adapters or clients; they do not define storage authority.

The live project authority is the SQLite runtime database in `.daena/` and
its machine-local runtime state. Portable project files are generated,
validated checkpoints for Git, backup, inspection, interchange, and recovery.
They are not a second live database and are never continuously reconciled with
runtime rows.

This is a hard alpha cut. An incompatible runtime database is rejected with a
reset-required diagnostic. There are no legacy readers, dual writers,
three-way merges, compatibility migrations, or fallback storage authorities.

## 2. Portable project format

The portable tree contains the user-authored project representation:

```text
project.json
entities/<entity-uuid>/
  entity.json
  document.md
  fields/<owner>--<namespace>.json
  relationships.json
  assets.json
plugins/<plugin-id>.json
assets/{images,videos,maps,files}/
checkpoint.json
```

The project manifest, entity records, Markdown documents, strict JSON files,
plugin data, and native asset bytes are deterministic and path-normalized.
Entity UUIDs are stable references. Names, types, timestamps, soft-delete
state, fields, relationships, and assets may change without changing an
entity's identity.

`entities/<entity-uuid>/relationships.json` stores relationship metadata as
opaque JSON alongside the relationship identity. At relationship create and
update boundaries, Rust validates metadata against the merged schema supplied
by the enabled plugin manifests. The schema is runtime-derived and is never
persisted as part of the project. Canonical export, reopen, and recovery retain
the validated metadata JSON, including metadata keys that are not currently
rendered by the active UI, so a plugin schema change does not silently erase
authored relationship context.

Module records are portable content inside `plugins/<plugin-id>.json`
(`records`), not a separate tree and not entity field files. Each record has
`collection`, `id`, `value`, `createdAt`, and `updatedAt`. `id` is a UUID.
Entity-owned records also have `ownerEntityId`, a UUID naming an entity in the
same checkpoint, and deleting that entity deletes those records. Lore Profile
and profile-change rows use that path. A collection declared `ownerScope:
project` omits `ownerEntityId`. Lore `profile-preset` rows use that path and
are not deleted with an entity. There is no sentinel owner, nil UUID, or empty
owner string. An absent owner is accepted only when the module manifest
declares that collection as project-scoped.

`entities/<entity-uuid>/assets.json` stores attachment identity and typed
metadata separately from the native bytes. `role` is `attachment` or
`profile`; `referenceScope` is `entity` or `project`. At most one profile asset
may exist for an entity and owning namespace, and profile media is restricted
to supported raster image types. That asset role is portrait media. It is not
a Lore Profile record. Renaming changes the portable asset path but
not the asset UUID or content hash. Replacing bytes preserves the filename,
role, reference scope, and UUID. References use the asset UUID;
`referenceScope` records whether cross-entity consumers may offer the asset as
a reference target. It never grants byte-read access or bypasses namespace
authorization.

`checkpoint.json` is generated output and records the portable format, project
identity, content generation, and the sorted path, size, and SHA-256 digest of
every other portable file. It is written after the complete checkpoint has
been installed and is never included in its own inventory. The checkpoint
manifest is the only persistent file inventory; SQLite does not retain a
per-path source-hash catalog.

`.daena/`, `.git/`, editor files, temporary files, and runtime-only indexes are
not portable content and are excluded from the checkpoint manifest.

## 3. Runtime database

`.daena/index.sqlite` contains the current runtime state: entities, documents,
fields, relationships, assets, module/plugin state, migration history,
idempotency receipts, opaque revisions, and derived search/map projections.
Native asset bytes are stored content-addressed under `.daena/assets/`; this
runtime copy is installed durably before the SQLite metadata transaction
commits, so a crash cannot leave a committed asset dependent on a temporary
import source. Checkpoint export reads this runtime copy rather than treating
the previous portable checkpoint as live authority.
The runtime database may be deleted only when the portable checkpoint is clean
and validated. Derived projections are disposable and rebuildable; deleting a
projection must not delete authored content.

Runtime metadata contains the hard-cut storage identity, database epoch,
content generation, exported generation, checkpoint digest, and the last
export error. Sync state is derived as follows:

- `failed` when an export error is present;
- `pending` when content generation exceeds exported generation; and
- `clean` when generations match and the checkpoint digest is valid.

The database epoch participates in opaque revisions. Replacing the runtime
database creates a new epoch and invalidates revisions issued by the previous
runtime.

## 4. Runtime mutation and generation rules

Normal reads and mutations use SQLite. A save acknowledges a committed
runtime transaction independently of portable hashing and file export.
Committed edits survive application crashes. With SQLite WAL and
[NORMAL synchronization](https://www.sqlite.org/pragma.html#pragma_synchronous),
a power loss or OS crash can roll back recent commits.
The same transaction records the mutation receipt, updates durable
rows and revisions, and advances `content_generation` when portable content
has changed. Derived-only maintenance does not create a portable generation.

Request IDs make retries idempotent. Reusing a request ID with different input
is a conflict. Revision-protected updates, deletes, document saves, field and
relationship changes, and asset operations reject stale revisions.
Metadata-only asset updates do not read or rewrite the native bytes. Trusted
desktop file replacement streams generic attachments into content-addressed
runtime storage; map raster replacements still load the bounded image for
dimension and format validation.

### Editor saves

The shell saves the document and edited inspector fields together. A missing
or empty document revision on the desktop save commands expects no document
yet. An empty revision for a submitted entry field likewise expects no stored
value. If another writer creates or changes one of those rows, the whole save
conflicts. Existing callers updating a document must supply its loaded revision.

The entry save returns the document revision and one revision per submitted
field in request order. Untouched fields retain their original baselines. In a
directory project an unchanged retry reuses the request ID and receives the
same revisions, even after a later write. If the draft changed after a reply
was lost, the editor checks the original request receipt first. It advances
only to revisions that request committed, then submits the latest draft with
a fresh ID. If the receipt cannot be checked, the draft stays pending.

The shared entry editor schedules saves after 900 ms of shell inactivity.
Under continuous typing the timer budget is five seconds, including up to
500 ms in the rich text editor, one second for Writing to forward a draft and
3.5 seconds in the shell. A busy webview, IPC, an earlier save, conflict
resolution or storage can delay completion beyond that scheduling budget.
Failed saves retain the draft and use retry backoff. These timings apply
to the shared entry path.

Direct entry navigation stays on the current entry when input arrives during
a save or Writing cannot confirm its pending text. This includes clearing a
date during its first save. Writing retains the revision the editor was
showing if its text arrives after a same-entry refresh. When conflict text
changes again before overwrite, the author must review the updated text.

Language Overview has its own 800 ms idle timer with a 4.5 second scheduling
limit after it receives an edit. Its [atomic entry save](../plugins/PLUGIN_PLATFORM.md#canonical-rpc-method-catalog)
commits the name, edited properties and changed notes together. A stale
revision or invalid field rejects the whole edit. Newer input stays in the
form until its own save succeeds. After a lost reply the editor checks the
submitted values together before adopting the stored revisions. An unchanged
notes field leaves an absent document absent.

A ready Language webview must confirm departure before navigation proceeds.
A failed post, timeout or detached view cannot supply that confirmation.
Quit and Close Window use the same save guards when multiple plugin webviews
share the main window, including hidden tabs.

The [save reliability plan](../plans/save-reliability.md) tracks remaining
module, recovery, durability and shutdown checks.

## 5. Checkpoint export

Export is one-way and generation-based. One project-scoped worker coalesces
wakeups; a lost wake is recoverable because the generation comparison is
durable.

An export attempt:

1. opens a consistent SQLite read transaction and captures generation `G`;
2. renders a complete deterministic portable snapshot from that transaction;
3. stages content-addressed runtime asset bytes and verifies their declared
   hashes and sizes;
4. validates the staged file inventory and builds the checkpoint manifest;
5. installs portable files with safe replacement and removes stale
   manifest-owned paths;
6. writes `checkpoint.json` last; and
7. records `exported_generation = G` and the manifest digest only after the
   complete checkpoint succeeds.

If newer mutations commit while export is running, the completed checkpoint
still truthfully describes `G`; a later coalesced export handles the newer
generation. If export fails, the runtime remains authoritative, the error is
persisted, and the next barrier or reopen retries the latest generation.

The only barrier contract is:

```text
flush_checkpoint(reason) -> Result<Generation>
```

Git commit, portable backup, explicit save/export, recovery operations, and
clean lifecycle transitions use this barrier where a complete portable
checkpoint is required.

## 6. Open, rebuild, and explicit import

When a valid runtime database exists, opening it does not scan or hash the
portable tree. If the runtime is missing or incompatible, Daena validates the
complete portable tree, builds a new runtime database, rebuilds projections,
initializes generation-zero metadata, and writes a clean checkpoint manifest.

External portable changes never mutate live runtime rows automatically. A
user-requested import validates the project ID, paths, hashes, references,
plugin ownership, schemas, and assets as one complete checkpoint. It then:

1. rejects dirty runtime state unless the user first chooses a checkpoint
   barrier or a destructive replacement;
2. builds and validates `.daena/index.sqlite.next`;
3. archives the current runtime for recovery;
4. assigns a new database epoch; and
5. atomically installs and reopens the candidate database.

No valid subset is imported, and no path-level winner is selected silently.

## 7. Concurrency and filesystem notifications

The lifecycle handle protects project-session replacement. Read commands use
independent read-only SQLite connections. Runtime mutation transactions are
serialized by the project writer boundary.

Portable rendering, hashing, copying, Git, AI indexing, and event emission
must not become hidden mutation or reconciliation work. A filesystem watcher,
if enabled, watches only portable roots, excludes `.daena`, `.git`, temporary
and editor paths, and reports possible portable changes to the UI. It does not
scan, reconcile, import, export, open a write transaction, or wait for a
long-running worker from its callback.

## 8. Git, backups, plugins, and derived data

Git operates on portable files only. Git commits, resets, branch changes,
portable backups, and recovery actions are explicit user operations and use
typed checkpoint or recovery errors. Runtime databases, runtime indexes,
plugin grants, installed packages, and sessions remain machine-local.

Plugins and bundled modules may own portable data through declared namespaces
and schemas, but Rust remains the authority for validation, lifecycle,
authorization, migrations, and persistence. Plugin code receives no database,
filesystem, shell, process, or ambient Tauri handle.

Overlay-capable modules (those that declare the `schema.overlay` capability)
may also store a project-owned `schemaOverlay` on `plugins/{module_id}.json`. The
overlay disables packaged builtins and adds custom entity types, fields, and
templates for that project only. Package manifest defaults remain immutable;
see [`adr/0002-rust-owned-public-contracts.md`](../adr/0002-rust-owned-public-contracts.md).

Overlay load/save uses an opaque content revision (compare-and-swap) and an
idempotent mutation request ID. Risky changes require a trusted-core
`preview_module_schema_overlay` result: unresolved type removals with live
entities are rejected even if the UI is bypassed, and saves that report live-data
impact require explicit acknowledgement. Module compatibility policy (which
plugins may overlay, Tree-compatible vs collection-only Houses types) lives in
[`UI_UX.md`](../ui/UI_UX.md).

Search indexes, map projections, relationship indexes, Atlas render
intermediates under `.daena/cache/atlas/`, accepted physical-world physics
under `.daena/cache/physical-derived/`, and similar structures are derived
from runtime rows or the canonical `.pworld` and may be rebuilt without
changing the portable project.
