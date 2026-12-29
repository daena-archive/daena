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

### Opening and creating project folders

The [launcher](../ui/UI_UX.md#launcher) opens an existing folder only when
Daena can validate its project manifest. A missing folder or an unrelated
directory never becomes a project through Open. A pending checkpoint install
can temporarily displace `project.json`. In that case the runtime identifies
the project during recovery, and the restored manifest must match. A valid
portable project can still rebuild a missing runtime, including a Git checkout
without the generated inventory.

New accepts an empty folder or a single named child of an existing directory.
Daena checks the resolved parent folders for project files and refuses nested
creation. Only creation seeds the initial module settings.

Recent shortcuts store the path, display name and project UUID. The UUID
survives a move and a runtime rebuild. A different UUID at the saved path
requires the author to locate the original or explicitly open the other
project. Copies with the same UUID can have separate shortcuts. Locating a
moved project replaces only the selected shortcut and any duplicate for the
chosen path.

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
same checkpoint, and deleting that entity deletes those records. Lore
`profile` and `profile-change` rows use that path. Project-scoped records
omit `ownerEntityId` and survive entity deletion. For bundled modules and
installed selections, only collections declared with `ownerScope: project`
in the applicable manifest can omit the owner. Sentinel owners, nil UUIDs
and empty owner strings are invalid.

If the selected package version is missing, or a disabled extension has
no selection after uninstall, recovery preserves the records without
interpreting them using a different release. All rows in each such
collection must agree on whether they have an owner. Every supplied
owner must still identify an entity in the checkpoint. This preserves
project-scoped data such as Continuity Tracker issues on a new computer.
It grants no access and does not supply a runtime schema. See the
[extension data contract](../plugins/PLUGIN_PLATFORM.md#9-data-ownership-schemas-and-migrations).

Lore stores templates in `profile-preset` and [per-type preferences](../lore/LORE_PROFILES.md#project-defaults)
in one optional `profile-defaults` record. Both collections are
project-scoped. The preferences record has the stable UUID
`1124a20b-ef17-4c2d-b862-d899d4e6c94b`. Its version 1 value contains
`schemaVersion: 1` and a `defaults` object mapping qualified type IDs
to preset UUIDs. The value must fit within 64 KiB. A temporarily
unavailable type or preset retains its mapping through recovery.

The first explicit default creates the record. An absent record and an
empty map both mean automatic suggestions. Clearing the last preference
leaves an empty map. Once the record exists, recovery from
`plugins/daena.lore.json` requires a Lore manifest that declares
`profile-defaults`. Older clients cannot validate this ownerless row.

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
Committed edits survive application crashes. Runtime writers use SQLite WAL
with [FULL synchronization](https://www.sqlite.org/pragma.html#pragma_synchronous)
so SQLite requests a WAL sync before acknowledging a commit. Survival of
a power loss also depends on the filesystem and device honoring flushes.
Text still waiting in an editor has no such guarantee.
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

The toolbar shows **Saved locally** when the runtime acknowledges the latest
edits in all open panes. A newer draft stays unsaved. Open Project Status
to see pending [checkpoint exports](#5-checkpoint-export), changes outside
snapshots and backup progress. These can continue after a local save.
Conflicts and failed saves, exports or backups still flag the toolbar.

Direct entry navigation stays on the current entry when input arrives during
a save or Writing cannot confirm its pending text. This includes clearing a
date during its first save. Writing retains the revision the editor was
showing if its text arrives after a same-entry refresh. A portable change
can disable editing while the rich text editor still has a pending callback.
That text stays in the draft. Navigation waits until it can be saved during
[portable review](#reviewing-portable-changes).

An entry conflict shows the saved document and the saved values of edited
inspector fields, including absent fields. Overwrite checks their revisions
and values again. If another writer changed the text or changed or removed
one of those fields, Daena refreshes the comparison and requires another
decision. Untouched fields keep their original revisions.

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

If the shell has not acknowledged a close request after eight seconds,
Daena asks before abandoning unconfirmed input. A late acknowledgement
disarms that decision. Once acknowledged, the shell has time to run its
save and leave prompts. If the shell then stalls, request Quit again after
the eight-second grace period to choose whether to keep waiting or abandon
unconfirmed edits. The timer alone never forces a close.
Project close and switch retain the current session
if the checkpoint fails. On quit, a failed checkpoint offers retry, a
recovery copy in application data, or keeping the window open. Saving a
recovery copy keeps the window open and includes only committed edits.
The copy can fail too, for example when the destination is full.

If the project folder is missing, restore it to the displayed path and
choose **Retry**, or **Keep open** while locating it. In this case
**Quit without saving** replaces the unavailable recovery copy action.
This can permanently lose changes. Daena checks that the same project
folder is still missing before skipping the final checkpoint. An access
error, a missing database inside an existing folder or a failed export
does not enable this option. If saving a draft failed, restoring the
folder requires a new close request so the editor can save again.

The [save reliability plan](../plans/save-reliability.md) tracks remaining
module, recovery, durability and shutdown checks.

## 5. Checkpoint export

Export is one-way and generation-based. One project-scoped worker coalesces
wakeups; a lost wake is recoverable because the generation comparison is
durable.

Each export captures generation `G` in a consistent SQLite read transaction.
Before replacing files, Daena compares the project ID, generation and
canonical digest of `checkpoint.json` with the last export recorded in SQLite.
The portable paths, sizes and hashes must match that inventory. A missing
inventory on a live project, an extra file under a portable root or a changed
document blocks export. This check also applies to automatic retries on open.

A clean barrier can verify the inventory and runtime attachments without
rendering the project again. Consecutive document saves, first notes on
existing entries and inspector edits can share one incremental export.
Daena writes each affected document and field namespace from the same
snapshot, preserving untouched keys and removing an empty field file.
The database epoch, exported generation, inventory digest and tracked
edits must account for the entire change. Other changes, incomplete
tracking and retries after failure use a full render. A newer save that
overlaps publication stays pending.

On local APFS and eligible Linux ext, XFS and Btrfs volumes, Daena can
reuse a verified hash when the device, file identity, size, modification
time and change time still match. This includes both copies of an unchanged
attachment. Directory metadata allows Daena to skip recursive enumeration
or check just the affected entries. Cold, uncertain or unsupported identities
require reading the files. The disposable index is bound to the runtime
epoch and acknowledged inventory. It can be rebuilt from verified bytes.

A same-size edit with a restored modification time still changes the file
identity or change time on supported storage. Silent corruption that leaves
all metadata unchanged can evade these quick checks. Recovery, explicit
portable review and rebuild continue to check bytes independently.
Every replacement and removal still checks the previous bytes or expected
absence at installation.
A stale attachment must also match a path and hash in the previous entity
asset records. Purge removes only empty entity and field directories.
An unexpected file can block purge.

### Installation and interruption

Daena records a pending installation in SQLite before moving portable
files. It moves each old target into private staging and checks the bytes
it actually acquired. A replacement uses a hard link that fails if another
file has appeared at the destination. The project and staging area must be
on the same local filesystem with hard-link support. The exporter checks
link support before moving any original. On Unix, operations on portable
targets use directory handles opened without following symlinks.

Daena installs `checkpoint.json` last, checks the installed inventory and
rechecks the displaced originals for writes through existing file handles.
Recording `exported_generation = G` and the digest clears the pending
installation in the same SQLite transaction. Readers outside Daena can
observe a missing file or a mixture of generations during installation.
Use a successful checkpoint barrier before copying the project.

An error before acknowledgement triggers rollback. After an application
interruption, reopening checks for a pending installation before reading
portable metadata. It rolls back unacknowledged changes and retries from
SQLite. Files changed by another writer are preserved for review. If a
target cannot be restored safely, keep the recovery files under
`.daena/checkpoints/`. In each retained folder, the entries in
`changes.json` identify the paths for `backup/0`, `backup/1` and so on,
starting at zero. Staging left after acknowledgement cannot authorize
a rollback. Keep `.daena/` intact throughout recovery.

The protocol assumes a private runtime directory and cooperative project
ownership. Another process can still change a file after its last check or
write to a detached file handle after publication. Filesystem notifications
and the next export detect changes visible in the portable tree. Application
restart recovery does not establish a power-loss guarantee.

If newer mutations commit while export is running, the completed checkpoint
still describes `G`. A later coalesced export handles the newer
generation. If export fails, the runtime remains authoritative, the error is
persisted, and the next barrier or reopen retries the latest generation.

The checkpoint barrier returns the completed generation.

```text
flush_checkpoint(reason) -> Result<Generation>
```

Git commit, portable backup, explicit save/export, recovery operations, and
clean lifecycle transitions use this barrier where a complete portable
checkpoint is required.

## 6. Open, rebuild, and explicit import

Opening a valid runtime checks the project layout. Desktop startup also
runs the [checkpoint checks](#5-checkpoint-export) and verifies the
inventory after subscribing to filesystem notifications.
An incompatible runtime requires explicit recovery. Under the project and
export locks, startup removes abandoned checkpoint stages marked by Daena
that have neither a change list nor a backup directory. Unknown directories
and displaced originals are preserved for inspection.

When the runtime is missing, Daena checks any existing inventory before
rebuilding. Missing, added or altered portable files stop the rebuild and
leave that inventory intact. A fresh Git checkout can omit the generated
inventory. In that case the portable files must still pass project, record
and asset validation. There is no earlier inventory to detect an omitted
entity. Daena rechecks the tree and inventory before publishing the new
generation-zero checkpoint and database. Keep the original project until
the rebuilt copy has been verified.

If the runtime is absent and its generated inventory is damaged, opening
the folder offers **Recover a copy**. Daena validates the remaining portable
files in a temporary sibling folder. Only a validated copy with a new
inventory gets a `Recovered-…` name. A failed attempt leaves the source
intact and removes its temporary copy where possible. A leftover
`.incomplete-recovery-…` folder is unfinished.

When a readable inventory identifies missing files, the prompt and the
notice after opening the copy include the count and up to eight paths.
An entry ID in a path can identify an omission even when the entry's
name and contents are gone. A current checkpoint covers the surviving
files. Check the copy against a known good backup before relying on it.
Invalid references, missing required assets and unsafe paths still require
repair.

### Reviewing portable changes

An external change cannot update live records automatically. A recorded
startup export failure leaves the project open for review. Choose **Review
portable files** from the warning or Project diagnostics. The shell first
asks both editor groups and native views to finish pending edits. It allows
revision-checked saves to SQLite while portable export is blocked. An
unconfirmed save or a new draft stops the operation.

If Git reports unresolved project paths, [resolve the conflicts in
Snapshots](../git/GIT_INTEGRATION.md#45-resolving-conflicts) or Git first.
This prevents importing conflict markers as prose or overwriting a file
being merged. Staging a resolution leaves the live project unchanged.

The review compares the local snapshot with disk, including added and
missing paths. Small text files show side-by-side content. Attachments and
larger files show sizes and hashes. Cancel leaves the saved local drafts
and external files in place. Either choice applies to the entire project.
A changed runtime generation, database epoch, portable inventory or file
requires another review.

- **Keep local** exports the reviewed local version. Move untracked files
  out of the way first if keeping local would remove them.
- **Use portable files** requires a valid project with the same identity,
  valid record ownership, references and matching asset bytes. Daena builds
  and verifies a separate database, archives the current runtime and
  installs the candidate with a new epoch. The ordinary import command
  still rejects unexported runtime changes.

Confirming **Save both and apply** preserves `local/` and `external/`
under `.daena/conflicts/<id>/`, together with the original inventory when
present. Allow disk space for both versions and their attachments. The
external copy can contain damaged files and may need repair. Copy these
archives out of `.daena/` before deleting the runtime or moving to another
computer. Project-level metadata that lives only in `project.json` is shared
by both views. If damaged runtime attachments prevent archiving the local
version, both choices are unavailable. Use a verified
[recovery backup](#portable-and-recovery-backups) to create a separate project.

Plugin backups and pre-migration snapshots read the runtime directly. They
remain available when an unrelated external edit blocks portable export.
Creating one does not certify a clean portable checkpoint.

## 7. Concurrency and filesystem notifications

The lifecycle handle protects project-session replacement. Read commands use
independent read-only SQLite connections. Runtime mutation transactions are
serialized by the project writer boundary.

Portable rendering, hashing, copying, Git, AI indexing, and event emission
must not become hidden mutation or reconciliation work. A filesystem watcher,
if enabled, watches only portable roots, excludes `.daena`, `.git`, temporary
and editor paths, and reports possible portable changes to the UI. The
callback queues paths for a separate worker. After subscribing, the worker
checks the inventory again to cover edits between startup and registration.
It retains events during pending exports. If a save advances the generation
during comparison, the worker checks again against a stable checkpoint
before raising a warning. A suspected difference triggers a full comparison
after a short delay so a file briefly missing during replacement does
not interrupt writing. Known file events check the named
files against the acknowledged inventory. Changes to the inventory,
directories or unknown paths trigger a broader check. A missed-event
warning, a full queue or more than 256 pending paths requires a full byte
verification once export settles. A consistent external replacement still
requires review when its inventory differs from the digest recorded in SQLite.

## 8. Git, backups, plugins, and derived data

Git operates on portable files only. Git commits, resets, branch changes,
portable backups, and recovery actions are explicit user operations and use
typed checkpoint or recovery errors. Runtime databases, runtime indexes,
plugin grants, installed packages, and sessions remain machine-local.

Hard reset and restore from upstream require a clean checkpoint and a
verified rollback archive before Git changes the checkout. A failed archive
leaves HEAD and project files in place. If the checkout changes but import
fails, Daena keeps the previous runtime and reports a failed checkpoint.
Review the files before exporting. The checkout may already be at the
requested commit.

### What a Git snapshot protects

[Snapshots](../git/GIT_INTEGRATION.md) record the selected portable changes
on top of the previous commit. A successful local save can be newer than
the latest snapshot. A push transfers committed history, including earlier
versions. It cannot protect pending drafts, omitted changes, runtime-only
records or local recovery archives. [Automatic backup](../git/GIT_INTEGRATION.md#automatic-backup)
requires separate consent on this device. The queue and backup confirmations
stay outside the project.

For example, selecting a document that links to a new image while omitting
the image can leave the live project healthy and the snapshot incomplete.
The clean checkpoint guarantee applies to the verified portable tree.
Assess a historical commit independently using only its own records and
asset bytes. Keep the original until a restored copy has been verified.

The [remote backup plan](../plans/snapshots.md) requires a fresh-device
recovery check. The existing backup options below remain available
independently of Git.

### Portable and recovery backups

Use a **portable backup** to move a project. Daena pins a clean generation,
copies its inventory and listed files, then verifies the destination and
rechecks the source before publishing the folder. A concurrent export or
change can require a retry. The folder excludes the runtime, local recovery
archives and Git history. Choose a destination outside the project.
A folder restore verifies its inventory when present and reads attachments
from that folder even when the original project is no longer available.

Replacing a directory project's contents from a portable folder, JSON
snapshot or plugin rollback creates a verified archive even when the
target is clean. Allow space for that archive and a working database.
Replacement advances the generation, changes the database epoch and
invalidates prior save results. Daena retains old request IDs to reject
delayed retries, including a first save for a document absent from the
restored copy. An identical retry of the restore itself can still be
acknowledged. The runtime then follows the normal checkpoint schedule.

Use a **recovery backup** to return the same project to a committed runtime
state, including edits still awaiting export. The folder contains a standalone
`index.sqlite`, a versioned `recovery.json` with the database size and digest,
and one copy of each referenced asset under `assets/`. Keep the entire folder
together. Either backup uses the application data directory if no folder
is selected. A failed publication may leave a staging folder or an unconfirmed
copy. Check the result before removing any source.

In **Project Center → Data & recovery**, choose the recovery folder.
**Restore as separate project** writes a verified portable folder beside the open project
and shows its path. Open that folder to rebuild a new runtime. This works
even when the original attachments are damaged or missing from both stores.
It requires a compatible open project, readable matching `project.json` and
space and write access in the parent folder. The open project stays in
place. Later edits and pending drafts are outside the backup.

**Restore recovery backup** replaces the open project in place and requires
an intact portable baseline. Resolve external edits first. Daena checks
project identity, database integrity and asset bytes before replacement. A missing runtime asset can
be recovered from matching bytes in the backup. Database-only folders
without `recovery.json` are rejected. Keep their original runtime assets
and database together for manual recovery. Checksums detect corruption
but cannot establish who created a backup. Use trusted copies only.

The current runtime is archived under `.daena/backups/` before replacement.
Allow space for the archive, a working database and staged portable files.
Restore updates portable files, advances the generation and invalidates
old revisions and request receipts. Metadata held only in `project.json`
stays with the open project. Keep archives outside the project too if
they must survive deleting `.daena/`.

### Extension backups

In **Project → Data & recovery → Extension backups**, choose the extension,
event and time, then **Restore as new project**. Daena writes a verified
portable folder beside the original. **Open recovered project** switches
to that copy. The copy contains the entire project's saved content at
that point, including extension records, migrations and package selections.
It uses the current project settings. Installed code, local grants, drafts
and the original backup history do not travel with it.

These are local restore points. The open database indexes JSON snapshots
in `.daena/backups/plugins/`. Daena checks the selected snapshot against its
recorded digest and verifies the copied attachments from `.daena/assets/`
before publishing. Damaged or missing files prevent recovery. Keep a
separate portable or recovery backup before moving or rebuilding a project.
Deleting `.daena/` removes this local history. Older temporary deletion
exports without an index entry cannot be verified by this flow.

### Recovery retention

After a successful replacement, Daena rotates only its own verified
automatic rollback archives in `.daena/backups/` for this project. It
keeps the newest five within a 2 GiB target for database, marker and
asset bytes. It always keeps the newest two when available, even if they
exceed the target. The copy selected for the current restore is also
protected during that operation. Copy a rollback point elsewhere if
you need it indefinitely. Leave space for a new archive before starting.
Cleanup only runs after success, so it cannot free space for a failed save.

Manual backups, copies made from Quit, plugin backups, conflict copies,
legacy folders and archives with extra files or invalid checksums stay
outside this policy. These can exceed the space target. Review them
manually. For an older database-only backup, preserve the matching original
runtime assets and use a compatible version on a separate copy to export
a complete project. Never replace a live database file in isolation.

An interrupted publication may leave a hidden `.daena-stage-*` directory.
It is not a completed backup. Close all writers, retain the folder if
it might contain the only copy, and verify a replacement before removing
it. Keep displaced originals under `.daena/checkpoints/` for
[checkpoint recovery](#5-checkpoint-export). Daena cannot infer ownership
of arbitrary folders on a shared backup volume.

### Plugins and derived data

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
