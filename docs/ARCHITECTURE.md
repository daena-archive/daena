# Daena Archive architecture

## Purpose and authority

Daena Archive is an offline-first authoring studio for fictional worlds and
stories. This document is the project-wide architecture authority for the
product model, host boundaries, project storage, bundled modules, and
runtime plugins.

Use the references below for current behavior and the [ADR index](adr/README.md)
for decisions. For proposed changes, pending verification and deferred
questions, start with [open work](plans/README.md).

- [`STORAGE.md`](./storage/STORAGE.md) defines the authoritative runtime database,
  portable project format, checkpoint, recovery, and rebuild contracts.
- [`PLUGIN_PLATFORM.md`](./plugins/PLUGIN_PLATFORM.md) defines plugin
  isolation, package trust, broker authorization, lifecycle, and compatibility.
- [`PLUGIN_SDK.md`](./plugins/PLUGIN_SDK.md) is the definitive plugin authoring guide.
- [Plugin registry](plugins/PLUGIN_REGISTRY.md) covers discovery and distribution.
- [`GIT_INTEGRATION.md`](./git/GIT_INTEGRATION.md) defines the optional built-in Git
  integration.
- [`MAPS.md`](./maps/MAPS.md) defines map authoring, generated physical worlds,
  Atlas interaction and export, and map/entity integration.
- [World model](maps/WORLD_MODEL.md) describes physical processes and
  [Atlas checks](maps/ATLAS_CHECKS.md) defines repeatable verification.
- [`AI_INTEGRATION.md`](./ai/AI_INTEGRATION.md) defines the provider-neutral text and image AI subsystem.
- [`AI_IMAGE_GENERATION.md`](./ai/AI_IMAGE_GENERATION.md) defines the local ComfyUI workflow.
- [`EXTERNAL_IMPORT_SYSTEM.md`](./import/EXTERNAL_IMPORT_SYSTEM.md) defines the
  reviewable external-source migration pipeline and importer boundary.
- [`DESIGN_LANGUAGE.md`](./ui/DESIGN_LANGUAGE.md) defines the visual,
  interaction, accessibility, and writing standards for the shell and
  first-party workspaces, including bundled webviews.
- [`UI_UX.md`](./ui/UI_UX.md) defines current shell and workspace behavior,
  author-facing vocabulary, entity lifecycle, Houses/Tree, and Fields & Types.
- [Workspace tabs](./ui/TABS.md) covers navigation, split groups, keyboard
  shortcuts, and saving across panes.
- [`HOUSES.md`](./houses/HOUSES.md) defines the Houses module and Tree view contracts.
- [`LANGUAGE_MODULE.md`](./language/LANGUAGE_MODULE.md) defines the Language workspace and Grammar contracts.
- [`LORE_PROFILES.md`](./lore/LORE_PROFILES.md) describes optional Lore
  Profiles. [`ADR 0006`](./adr/0006-lore-profiles.md) constrains storage, owners,
  history, and naming.

Those documents may add detail but must not contradict the boundaries here.

## Product direction

Daena is a private, local-first desktop workspace where authors build a shared
world model and write from it. The product is organized around one durable
entity graph rather than separate databases for lore, timelines, maps, or
manuscripts.

The current product direction includes:

- shared entities with stable identity, prose documents, typed fields,
  relationships, and assets;
- first-party Lore, Timeline, Writing Studio, Maps, and Houses experiences backed by
  the same core records;
- optional runtime plugins that use the same public contracts as bundled
  modules;
- deterministic, file-based project data that remains usable outside Daena;
- optional Git snapshots with read-only history and opt-in remote backup, and
- provider-neutral AI assistance that never becomes a second data model
  or mutation authority.

The [Snapshots plan](./plans/snapshots.md) prioritizes recovery from a
remote backup before bringing updates to a second device. Collaboration,
hosted synchronization services, public publishing, mobile targets and
unrestricted native extensions remain separate future decisions.

## Non-negotiable principles

1. **Core owns durable truth.** The Rust core owns identity, persistence,
   validation, revisions, migrations, indexing, recovery, and resource
   authorization.
2. **SQLite owns runtime truth; files own portability.** Runtime mutations are
   authoritative in SQLite. Markdown, strict JSON, and native asset bytes form
   clean portable checkpoints for Git, inspection, external editing, and
   reconstruction.
3. **Modules add meaning, not storage silos.** A map pin, timeline event, and
   manuscript reference can point to the same entity without duplicating it.
4. **Rust is the authority boundary.** Frontend checks are advisory; requests
   are authorized again at the host/core boundary.
5. **Plugins are isolated.** Third-party code never enters the main webview and
   never receives ambient Tauri, filesystem, shell, process, or network access.
6. **Users control destructive or external actions.** Git commits, resets,
   manual transfers, imports, plugin grants and destructive data operations
   require explicit host UI actions. [ADR 0010](./adr/0010-snapshot-backup.md)
   allows automatic uploads only with separate, revocable consent for one
   project, repository, destination and branch on this device. That consent
   never authorizes a pull, a history rewrite or a commit on autosave.
7. **Clean checkpoints must rebuild.** Derived projections are disposable, and
   a clean portable checkpoint must reconstruct the project. Dirty runtime
   database state is not disposable and must never be silently discarded.
8. **Public contracts are framework-neutral.** Svelte is the first-party UI
   choice, not a requirement for modules or plugins.

## System shape

```text
                         Trusted application shell
                    Svelte 5 / TypeScript / Tauri UI
                         │                    │
                         │ typed commands     │ plugin bootstrap + RPC
                         ▼                    ▼
                 ┌──────────────┐       ┌───────────────┐
                 │ Tauri adapter│       │ Plugin host   │
                 └──────┬───────┘       │ catalog       │
                        │               │ grants        │
                        │               │ sessions      │
                        │               │ broker        │
                        │               └──────┬────────┘
                        ▼                      │ authorized core calls
                 ┌────────────────────────────┴──────┐
                 │ Rust core: project, storage, sync  │
                 │ entities, docs, fields, links,    │
                 │ assets, search, migrations, Git    │
                 └────────────────┬───────────────────┘
                                  │
                    SQLite runtime transaction store
                      │ durable synchronization
                      ▼
                     portable project directory
              Markdown / JSON / native assets / project manifest
```

`daena-core` has no Tauri or plugin-runtime dependency. The Tauri adapter and
plugin broker call typed core services with different authority contexts.
Plugin webviews and WASM runtimes can reach project data only through the
versioned broker contract.

## Portable project model

A directory project has this shape:

```text
project.json
entities/<entity-uuid>/
  entity.json
  document.md
  fields/<plugin-id>--<namespace>.json
  relationships.json
  assets.json
plugins/<plugin-id>.json
assets/{images,videos,maps,files}/
.daena/
  index.sqlite                 # authoritative runtime database
  assets/                      # content-addressed authoritative asset bytes
  checkpoints/                 # exporter staging
  project.lock  export.lock
  backups/ local/
.gitignore
```

The stable entity UUID is the filesystem address. Names, types, timestamps,
and soft-delete state are metadata and may change without changing references.
Documents contain author content in deterministic Markdown. Structured records
use strict JSON. Assets retain their native bytes and are referenced by
project-relative paths, hashes, MIME types, and ownership metadata.

The `.daena/` directory is machine-local and ignored by Git. It contains the
authoritative runtime database, checkpoint staging, recovery material, and
derived indexes. When the checkpoint is clean, portable files reconstruct the
same durable project content. When it is pending or failed, the runtime may
contain newer committed work and is not safe to delete. Plugin grants,
installed packages, runtime sessions, and capability state are machine-local
as well. Portable plugin interpretation state, including module records,
belongs in `plugins/<plugin-id>.json`. Entity-owned record owners are entity
UUIDs. Project-scoped records omit `ownerEntityId` and are not deleted with an
entity. Lore uses project-scoped `profile-preset` records for templates
and an optional `profile-defaults` record for
[per-type preferences](./lore/LORE_PROFILES.md#project-defaults).

## Storage and consistency

The database-first path commits runtime rows, opaque revisions, and idempotency
receipts in one SQLite transaction. A checkpoint worker renders a complete
deterministic portable snapshot from a consistent runtime read and advances the
portable checkpoint only after installation. Git, backup, export, close, and
rebuild use explicit flush barriers.

An existing valid database may serve reads without a blocking full-tree scan.
The filesystem watcher only reports filtered portable-path changes; it never
reconciles or scans while holding the core session lock. External changes are
imported explicitly. If no usable database
exists, the core validates the complete portable representation and constructs
a new runtime database and derived projections.

Invalid external edits are diagnostic-only and do not replace the last valid
runtime rows. Unmerged Git files, malformed paths, invalid references,
namespace violations, and asset-hash failures block affected operations.
External-only edits may import after validation; two-sided changes and unsaved
drafts use typed conflict/recovery paths rather than silent overwrites.

All mutable broker-visible records expose opaque revisions. Updates, deletes,
document saves, field and relationship mutations, and asset registration use
the observed revision. Retryable mutations retain request IDs across Rust,
the SDK, bundled modules, and the test host.

Search, map projections, relationship indexes, and other views are derived
from durable runtime rows. They may be rebuilt, discarded, or temporarily
reported as stale without changing project content.

Interactive entity collections use the core `EntityListQuery` boundary. The
core applies FTS queries, manifest-derived type scopes, exclusions, sorting,
counts, and bounded offset pagination in SQLite and returns an `EntityPage`.
Shell and module UIs render that page; they do not re-filter, re-sort, or slice
the full project entity set. Exact entity reads use `get_entity` rather than a
list-and-scan fallback.

The database-first writer is the current hard-cut storage boundary. There is
no dual-authority writer, fallback writer, persistent source catalog, or
automatic reconciliation path. See [`STORAGE.md`](./storage/STORAGE.md) for the
recovery, checkpoint, and synchronization contract.

## Core and trusted shell

`crates/daena-core` owns:

- project open/create/close, runtime database access, and portable codecs;
- stable entities, documents, fields, relationships, and assets;
  - deterministic serialization, validation, runtime transactions, complete
  checkpoint export, and recovery;
- search and disposable projections;
- module/plugin project state, migrations, backups, and recovery;
- typed `CoreError` results and authority-aware operations; and
- Git helpers for portable preflight, snapshot history, remote backup,
  hard reset and lease-protected recovery.

`src-tauri` is the trusted application adapter. It resolves platform paths,
assembles services, serializes command inputs/outputs, owns host dialogs and
external URLs, and runs blocking core work through Tauri's task facilities.
Its privileged commands are available to the main shell only. Git, raw file
access, migration controls, backup/restore, and arbitrary Tauri commands are
not part of the plugin broker.

## Modules and plugins

Bundled modules and runtime plugins use the same manifest, SDK, lifecycle, and
broker-backed public contract. A manifest declares identity, version, kind,
capabilities, schemas, templates, views, commands, dependencies, namespaces,
migrations, and optional theme packs. Theme packs are host-painted token maps
([ADR 0007](./adr/0007-plugin-theme-packs.md)); plugin CSS never enters the
host document. The Rust plugin API is the source for generated JSON Schemas,
TypeScript declarations, and contract fixtures.

### Schema overlays and Fields & Types

Project authors customize Types, Fields, and Templates through a project-owned
`schemaOverlay` on overlay-capable modules (`schema.overlay` capability). Lore,
Timeline, Writing, and Houses offer the Fields & Types workbench. Language and
Maps stay managed by the extension until specialized surfaces are ready (Language
Overview must render merged schema before overlay is enabled; Maps provider
fields are never exposed as author schema). Houses custom Types are
collection-only; Tree only hydrates `daena.lore:person` and `daena.houses:house`.
Overlay saves use opaque content revisions, idempotent request IDs, and a
trusted-core impact preview. See
[`UI_UX.md`](./ui/UI_UX.md) and [`STORAGE.md`](./storage/STORAGE.md).

The host aggregates enabled module templates and views into the workspace, but
the module does not receive a database handle, filesystem handle, raw Tauri
invoke function, or private host API. Views mount into a host-provided surface
and return cleanup handles. Disabled modules disappear from navigation and
command catalogs while their portable data remains available for recovery and
export.

### Runtime isolation and authority

Third-party UI runs in an isolated, application-controlled webview origin with
no host DOM or ambient Tauri access. Bundled editors that have moved out of the
shell follow the same rule: Chronology, the Lore World graph, Language, and the
Writing Studio editor for manuscripts and reference pages run in plugin webviews
with the same broker. Writing's webview holds the editor and hands its text to
the shell, which stays the only writer: it saves the document and the
inspector's field edits together, handles conflicts and recovery copies, and
flushes the webview's last text before any navigation, project close, or quit.
Background logic runs in bounded WASM when supported. Plugin webviews have an empty Tauri permission set and
communicate through same-origin `POST /__rpc` using the versioned broker
envelope:

```text
{ rpcVersion, sessionId, requestId, method, payload }
```

Rust binds each session to the installed plugin identity and package digest,
version, current project, runtime/webview instance, granted capabilities,
activation generation, expiry, and revocation state. The broker validates the
session, origin, payload schema, size, capability, namespace ownership, and
revision before forwarding the request.

Capabilities are declared by a manifest and granted by the user; they are not
self-granted by plugin code. The vocabulary includes scoped entity/document
reads and writes, namespace-owned fields/assets, search, relationships, events,
and services. There is no generic filesystem, shell, process, dialog, Tauri, or
unrestricted network capability. Disabling, upgrading, uninstalling, closing a
project, or restarting a plugin revokes its sessions.

## Migrations and versioning

Package versions, host API versions, and stored data versions are separate.
Public API major versions are incompatible; compatible minor changes are
validated against the host-supported range. Stored data versions advance only
through deterministic, declared migrations.

Each migration has a unique ID, source and target versions, an operation list,
and an explicit recovery policy for destructive operations. The core validates
contiguity and namespace ownership, creates a recovery backup when required,
executes the migration transactionally, and records the migration ID and
checksum. Errors roll back the transaction and leave the prior version active.

The alpha cut is reset-oriented: pre-format-version-1 projects and pre-cut
`.daena/` runtime state receive no legacy reader, migration, feature flag, or
dual-write path. Existing version-1 portable files initialize a new runtime
database after `.daena/` is removed. Plugin data migrations remain required
when a plugin package changes its own schema or stored data version.

## Git and external integrations

Manual and [opt-in automatic checks](ui/UI_UX.md#application-updates)
use the same desktop command to read the 100 most recent GitHub releases.
Only the main shell may request a check. The request uses the public
release feed without project data or account credentials. The shell keeps
consent, attempt and success times, rate-limit deadlines and dismissed
versions in device-local storage. It records an automatic attempt before
contacting GitHub so restarting offline cannot trigger repeated requests.

Stable excludes previews identified by either the version tag or
GitHub. Beta also includes beta and release candidate tags. Alpha includes
all previews. Auto follows the installed build’s channel. When no stable
release exists, untagged debug builds using a stable package version can
preview Beta or, if unavailable, Alpha on Auto.

Published builds offer only higher semantic versions. For example,
`0.1.0-beta.2` can upgrade to `0.1.0`, and changing channels on `0.1.0`
cannot offer that earlier beta. Build metadata alone never triggers an
update. Changing channels clears the previous result and invalidates
outstanding replies, even when switching back.

Only the main shell can request or cancel a download. The desktop host
binds one opaque handle to the check, channel, installed build and target.
It derives the manifest and payload URLs from the reviewed tag, permits
one HTTPS redirect to GitHub's release delivery hosts and checks the exact
platform URL against the manifest. It requires uploaded assets with
reported sizes of at most 128 KiB for the manifest and 512 MiB for the
payload. Tauri verifies the payload against the
[embedded release key](../README.DEV.md#desktop-release-signing).
The signed filename and version must match the selected platform and tag.
The host owns the bytes in memory. No installer path, payload or updater
permissions are exposed to plugin webviews.

In-app downloads require a configured release build running from a macOS
Apple silicon app bundle, Windows NSIS installation or Linux AppImage.
Windows and Linux support x86-64 and ARM64. Other builds and releases
without a matching package retain manual downloads. Versions that predate
the updater need a [manual upgrade](../README.md#updating-daena) to a
build containing the release public key before they can verify later updates.

On macOS and Linux, replacing the package requires write access to both
the package and its parent directory. The host uses Tauri’s launch path
checks on macOS and rechecks eligibility before project teardown.

Installation requires a single-use request from the main shell bound to
the verified download. A concurrent Quit supersedes a pending request
and can only close the app. After the [editor checks](storage/STORAGE.md#editor-saves),
the host blocks new project commands, drains active commands and requires
successful checkpoint and teardown of the reviewed project. A recovery
copy or forced quit cannot authorize installation.

Windows checks for another `daena.exe` before preparing the close and
again before teardown. The NSIS installer and uninstaller also refuse to
proceed while Daena is running. This protects drafts in other processes,
including copies launched during handoff.

Before installation, Daena records the expected version in application
data. Windows can exit during installer handoff. On macOS the host stages
the verified app beside the installed bundle, checks its code signature
and exchanges the directories atomically. If the exchange fails, the
installed app stays in place. On macOS and Linux the host requests a
restart through the normal exit handler after success. The next launch
consumes the version record once to report the
[update result](ui/UI_UX.md#application-updates).

**Project Center → Snapshots** provides optional Git history for portable
files. Before committing, the Rust core flushes saved changes, validates
the checkpoint, rejects unresolved conflicts and presents the exact staging
paths. Authors can commit a selection, resolve files in an existing merge,
compare versions or [open a snapshot read-only](./git/GIT_INTEGRATION.md#65-open-read-only).
The reader validates historical files in isolation. Hard reset and
[remote recovery](./git/GIT_INTEGRATION.md#72-push-and-pull-helpers) require
separate confirmation. Built-in Git helpers never stage `.daena/` or SQLite.

[Manual backup](./git/GIT_INTEGRATION.md#manual-backup) and
[automatic backup](./git/GIT_INTEGRATION.md#automatic-backup) validate
the latest committed project and check reachable history before upload.
Daena records confirmation only when the push destination reports the
reviewed commit as the branch tip. Consent, pending uploads and confirmations
stay in device-local application data. Project Status distinguishes those
results from local saves and changes outside snapshots.

Git runs off the main thread and without a console window on Windows.
Background status refreshes can reuse a previous finding that the project
has no repository. Opening Snapshots repeats the check. See the
[Git contract](./git/GIT_INTEGRATION.md) for the full behavior.

Maps are normal shared entities, not a parallel identity table. Provider source
files remain opaque native assets; map locations, roles, dates, relationships,
and story metadata remain Daena-owned project fields and links. Provider
adapters are replaceable and must not force provider-specific data into the
shared entity model.

AI uses core retrieval and broker authorization. It may
assemble context and propose changes, but users accept every mutation through
the same revision-aware runtime transaction and portable synchronization path.
Provider credentials, network access, temporary generations, and derived
retrieval state do not become portable project data.

## Verification and evolution

Changes to this architecture must preserve these exit properties:

- a fresh project opens and a clean portable checkpoint reconstructs after
  deleting `.daena/`;
- dirty runtime state cannot be silently rebuilt or discarded;
- portable round trips are deterministic and preserve external edits or report
  typed conflicts;
- revisions, request IDs, capability checks, namespace ownership, and session
  revocation are enforced at the Rust boundary;
- plugin UI and WASM remain isolated from the main webview and native shell;
- Git never stages nonportable paths or unresolved/unflushed portable state;
- derived search, map, relationship, and view projections can be rebuilt.

Use the focused plans for phase-specific acceptance criteria and the ADRs for
the architectural constraints those phases must preserve. When implementation
and documentation diverge, verify the current source and tests, then update
this architecture and the relevant focused authority together.
