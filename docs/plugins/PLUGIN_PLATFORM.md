# Plugin platform architecture

This document is the plugin-platform architecture and acceptance-criteria
authority. It refines the runtime-extension architecture in
[`ARCHITECTURE.md`](../ARCHITECTURE.md) where this document is more specific.
It does not change the canonical project data model in
[`STORAGE.md`](../storage/STORAGE.md).

Plugin authors should use the [definitive plugin authoring guide](./PLUGIN_SDK.md)
for the current manifest, SDK, testing, packaging, installation, and lifecycle
workflow. Registry distribution is [`PLUGIN_REGISTRY.md`](./PLUGIN_REGISTRY.md).
Standing decisions are [ADR 0001](../adr/0001-plugin-platform-boundary.md),
[ADR 0002](../adr/0002-rust-owned-public-contracts.md), and
[ADR 0007](../adr/0007-plugin-theme-packs.md). See [bundled webview checks](../plans/extensions.md#bundled-webviews)
for remaining desktop coverage.

The Rust broker verifies plugin
identity, capabilities, sessions, revisions, request IDs, and project data.
Isolated plugin webviews communicate through the versioned RPC contract over
same-origin `/__rpc`; they have no Tauri IPC. Frontend checks remain advisory;
the same authorization rules apply to bundled and installed packages.

For the AI broker surface, see [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md).
AI grants do not imply project-data grants, provider access, or network access.

The target platform has one non-negotiable rule:

> Every third-party operation is attributed to a host-assigned plugin identity
> and authorized by Rust at the point where it reaches core data or an operating
> system resource.

## Decisions

### 1. Extension classes and trust levels

Daena Archive will support three extension classes:

1. **Declarative plugins** contribute schemas, templates, commands, menus,
   projections, and theme packs expressed as data. They contain no executable
   plugin code and are the preferred extension type.
2. **Sandboxed plugins** contain a UI bundle and, optionally, a background WASM
   component. Their only access to Daena Archive is a versioned, brokered API.
3. **Trusted native extensions** may be considered later for functionality that
   WASM cannot provide. They are out of scope for the first public platform and
   must be presented as equivalent to installing a native application, not as
   sandboxed plugins.

Arbitrary third-party JavaScript will never execute in the main application
webview. Native dynamic libraries will not be supported by the initial plugin
platform.

First-party plugins will use the same manifest, broker, lifecycle, and public
SDK as third-party plugins. They may be bundled and signed by the application,
but they will not receive private data APIs. The trusted application shell is
not a plugin and keeps a separate privileged Tauri command surface.

### 2. Runtime isolation

Plugin UI runs in a sandboxed webview on a distinct application-controlled
origin. It receives no Tauri API, no access to the host DOM, and no ambient
filesystem, process, clipboard, dialog, shell, or network authority. A strict
Content Security Policy is mandatory for the host and plugin webviews.

The host and UI exchange structured messages over one brokered channel. The
host validates the sender webview, session, method, payload schema, payload
size, and capability before forwarding a request.

Background plugin logic runs as WebAssembly with **no WASI imports and no
host functions** in v1. The module may export only the documented service ABI
`daena.service.sync.v1` (`alloc`, `handle_json`, `memory`). Ambient filesystem,
environment, network, clocks, randomness, and process APIs are unavailable
because they are not linked, not because a grant is later applied. Each
instance has memory, execution-time, and fuel limits. A plugin that repeatedly
exceeds limits is stopped and quarantined. Grantable WASI is deferred. The
legacy name `wb.service.sync.v1` is rejected.

UI plugins may ship framework-generated static assets, but the SDK contract is
framework-neutral. Svelte is recommended, not required.

#### Bundled editor boundaries

Chronology, the Lore World graph, Language and Writing manuscripts and
reference pages use plugin webviews. The shell owns navigation, the
outline, creation and the inspector. Language owns its guide preferences
in webview storage. Earlier shell dismissals do not transfer. The shared
editor uses its host for asset access, search and links. The SDK caps
uploads at 64 MiB. Before unmounting, flush pending editor changes
explicitly. Destruction can drop debounced input.

Writing hands text to the shell under the [manifest protocol](#5-canonical-manifest).
A draft or conflict action must match both the selected entity and the
latest load token. A save updates the revision without changing the token.
Before leaving or reloading, the shell requests a flush and waits up to
1.5 seconds for the matching reply. Apply drafts in order, including any
text in the reply. An unconfirmed flush blocks departure under the
[editor save rules](../storage/STORAGE.md#editor-saves).

Writing has no `document.write` grant. The shell saves a nonempty opening
note after creation. A failed note save leaves the entry and reports the
failure. Drafts above 128 KiB UTF-8 or 192 KiB encoded use a single-use
`text.transfer` of up to 32 MiB. Writing and Language accept broker
responses up to 96 MiB. The shell keeps Writing's provider state and up to
64 editor templates within a 60 KiB message budget. See the
[AI request lifecycle](../ai/AI_INTEGRATION.md#94-streaming-transport).

With tauri-runtime-wry 2.11.4, calling a dispatcher method such as
`set_position`, `set_size`, `show` or `run_on_main_thread` inside
`Webview::with_webview` can deadlock on the window ID mutex. Dispatch
outside the callback.

### 3. Authority and backend boundary

Rust is the only authority boundary. TypeScript capability helpers exist for
developer feedback but are not enforcement.

The trusted shell continues to use privileged commands that are available only
to the main webview. Plugin webviews receive no Tauri permissions
(`src-tauri/capabilities/plugin.json` is an empty allow-list for `plugin:*`
windows). They talk to the host over same-origin HTTP `POST /__rpc` on the
application-controlled origin for their plugin. On Windows, WebView2 presents
`plugin://<id>` as `https://plugin.<id>`. Both addresses refer to local plugin
content. Navigation and broker requests must stay on the plugin's origin for
the current platform. The SDK client in `packages/plugin-sdk` is the only
supported caller.

For embedded children, the host installs a focus listener before plugin code
runs. Its same-origin `POST /__focus` carries a per-child token and a focus
bit. The host checks the webview label, origin, token and visibility and
derives the tab and plugin from the label. This endpoint accepts no commands
and grants no Tauri permissions. Plugin event forwarding and native navigation
services take the caller's identity from the authorized session.

The broker authorizes each operation before calling project services
with the caller’s plugin authority. The wire envelope is

```text
{ rpcVersion, sessionId, requestId, method, payload }
```

The host creates `sessionId`; plugin code cannot choose its identity. A
session is bound to:

- installed plugin ID and package digest;
- plugin version and API version;
- current project ID;
- originating runtime/webview instance;
- granted capabilities and scopes;
- activation generation; and
- expiry and revocation state.

Every broker method verifies the session before calling a core service.
Disabling, upgrading, uninstalling, closing the project, or restarting the
plugin revokes its sessions immediately. A session also expires (the host
default is 15 minutes). The SDK renews an expired, revoked, or stale
session once per failed call and retries that call.

Raw Tauri project, migration, Git, backup, restore, file-dialog, opener, and
filesystem commands are never available to plugin webviews. Plugin requests do
not accept a caller-supplied plugin ID when the identity can be derived from the
session.

### 4. Capabilities and resource scopes

Capabilities are host-defined identifiers with documented payload and resource
scopes. A manifest requests capabilities. Enabling an extension records
the user's grants for that project, and the Rust broker enforces them.

Bundled Daena modules receive their declared permissions by default.
Clearing a permission in **Project → Extensions** keeps it off when a view
opens again or the project reopens. For example, disabling Lore’s map
navigation hides **Show on map** even if a character has a saved location.
Newly declared bundled permissions still receive the default. Earlier local
grant files contain no record of explicit exclusions, so the host continues
to treat missing entries in those files as older defaults. Exclusions stay
in the machine-local grants file and do not travel with portable project
files. Older hosts that reject unknown fields cannot read this local file
while it contains exclusions.

The initial capability vocabulary is:

| Capability                           | Scope and meaning                                                                                                       |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------- |
| `entity.read`                        | Read live core entities in the current project.                                                                         |
| `entity.write`                       | Create and update entities; delete requires `entity.delete`.                                                            |
| `entity.delete`                      | Soft-delete entities after explicit host UI confirmation when initiated interactively.                                  |
| `document.read`                      | Read documents attached to visible entities.                                                                            |
| `document.write`                     | Create or update documents.                                                                                             |
| `field.read:self`                    | Read fields in namespaces owned by the caller.                                                                          |
| `field.read:shared`                  | Read fields explicitly exported by another plugin.                                                                      |
| `field.write:self`                   | Write schema-valid fields in namespaces owned by the caller.                                                            |
| `relationship.read`                  | Read relationships involving visible entities.                                                                          |
| `relationship.write`                 | Create relationships using registered relationship types.                                                               |
| `asset.read:self`                    | Read metadata for caller-owned assets; bytes require an explicit broker request.                                        |
| `asset.read:shared`                  | Read project-visible assets (`referenceScope = project`) from another entity/namespace when the owning asset allows it. |
| `asset.write:self`                   | Update metadata or replace bytes for caller-owned assets.                                                               |
| `asset.register`                     | Register a plugin-supplied asset into a caller-owned namespace.                                                         |
| `text.transfer`                      | Hand UTF-8 text too large for one event to the app in chunks. The app decides whether to save it.                       |
| `search.query`                       | Query the core search service.                                                                                          |
| `schema.overlay`                     | Contribute a project-owned schema overlay for the caller's namespaces.                                                  |
| `record.read:self`                   | List the caller’s records and manage its local [recovery copies](#local-recovery-copies).                               |
| `record.write:self`                  | Create, update and delete records in those collections.                                                                 |
| `ai.text.generate`                   | Request brokered unstructured text inference. Does not imply data or network grants.                                    |
| `ai.text.generate-structured`        | Request brokered structured text inference. Does not imply data or network grants.                                      |
| `event.publish:<type>`               | Publish a declared event type.                                                                                          |
| `event.subscribe:<type>`             | Subscribe to a declared event type.                                                                                     |
| `host.surface:<name>@<major>`        | Use a versioned host-rendered surface declared by the plugin view.                                                      |
| `service.provide:<name>`             | Register a declared service implementation.                                                                             |
| `service.call:<name>`                | Call a declared service.                                                                                                |
| `network:<origin>`                   | Reserved for approved HTTPS origins. Currently unavailable.                                                           |
| `clipboard.read` / `clipboard.write` | Brokered clipboard operations with host policy. Not granted by default.                                                 |

There is no generic `filesystem`, `shell`, `process`, `dialog`, `tauri`, or
unrestricted `network` capability. File import/export uses host-owned dialogs
and handles; plugins never receive arbitrary local paths.

Capabilities are denied by default. Read access to core entities is project
wide because shared entities are the product's integration model. Structured
plugin data remains private to its namespace unless its schema explicitly
exports fields as shared.

### 5. Canonical manifest

There will be one JSON manifest per package. The Rust `daena-plugin-api` crate
owns the contract types; the versioned JSON Schemas and the TypeScript SDK
declarations are generated from those Rust types by `npm run gen:plugin-contract`
and are build artifacts, not hand-edited sources. Handwritten duplicate contract
types are removed. Cross-reference rules (namespace ownership, migration
contiguity, template-field typing) stay handwritten in Rust's
`validate_manifest` and are mirrored in the TypeScript `validatePluginManifest`,
with parity enforced by a dual-validator conformance test over a shared fixture
battery. See [ADR 0002](../adr/0002-rust-owned-public-contracts.md).

The initial manifest contains:

```json
{
  "manifestVersion": 1,
  "id": "com.example.genealogy",
  "name": "Genealogy",
  "version": "1.2.0",
  "publisher": "com.example",
  "enabledByDefault": false,
  "stability": "stable",
  "hostApi": ">=1.0.0 <2.0.0",
  "kind": "sandboxed",
  "entrypoints": {
    "ui": "dist/ui/index.html",
    "wasm": "dist/service.wasm"
  },
  "capabilities": ["entity.read", "field.write:self"],
  "dependencies": {},
  "namespaces": [],
  "schemas": [],
  "templates": [],
  "records": [],
  "themes": [],
  "views": [],
  "commands": [],
  "services": { "provides": [], "consumes": [] },
  "events": { "publishes": [], "subscribes": [] },
  "migrations": []
}
```

Rules:

- IDs are lowercase reverse-domain identifiers and are immutable.
- Semantic Versioning is used for plugin and host API versions.
- Entrypoints are package-relative paths and cannot escape the package root.
- Namespace, service, event, view, command, migration, and theme-pack
  identifiers are unique within the package; globally addressable identifiers
  are prefixed by the plugin ID.
- Unknown manifest keys are rejected for manifest version 1. Optional
  defaulted fields already in v1 include `records`, `themes`,
  `enabledByDefault`, [`enabledForNewProjects`](#bundled-module-defaults),
  and `stability`. Entity types may declare catalog
  `icon` and `iconColor`. Minor host API releases may add further optional
  defaulted fields; they do not require a new manifest version or a versioned
  extension block. Removing or renaming a field is major.
- A view may declare `renderer` as `declarative`, `sandboxed`, or a versioned
  `host-surface` such as `{ "type": "host-surface", "id": "daena.maps/editor", "major": 1 }`.
  Host surfaces require the matching `host.surface:<id>@<major>` capability;
  the host owns the implementation and plugins receive only its brokered
  protocol. For `daena.maps/editor@1`, the plugin SDK exports
  `registerMapsHostSurfaceProvider`; the host invokes that browser-side bridge
  for save, pick, overlay, date, and focus actions and routes them to the
  active plugin's webview, not to a bundled-plugin ID. Language declares
  `host.surface:daena.language/workspace@1`; its workspace runs in the
  `daena.language` plugin webview inside the workbench content pane. The host
  owns the surface placement, mount parameters (`entityId`, `state`), and the
  `daena.language/state@1` protocol (pane, leave guard, entity changes, link
  opening via `open-link`, entity opening via `open-entity`); Language owns
  its guides, rich text, and dialogs. The shell talks to Language through
  host messages: `language.pane` (show a pane), `language.can-leave` (ask
  whether the webview may be hidden or closed; the active pane saves or asks)
  and `language.resume` (`entityId`, `pane`). The shell posts `language.resume`
  when it shows a Language webview that stayed alive while its tab was in the
  background: the webview shows the pane the shell names (after its leave
  guards) and reads the language and the active pane's data again, because
  another tab may have edited them meanwhile. A webview that was just created
  or is still loading gets no resume; it reads its data at load and reports
  `ready`. Writing declares
  `host.surface:daena.writing/workspace@1` the same way; its `writing-workspace`
  view runs in the `daena.writing` plugin webview inside the content pane for
  manuscripts and reference pages, and the shell talks to it through host
  messages (`writing.load`, `writing.flush`, `writing.saved`, `writing.conflict`,
  `writing.editable`, `writing.ai-state`) and the `daena.writing/state@1`
  protocol (`ready`, `draft`, `flush-reply`, `open-link`, `open-entity`,
  `fullscreen`, `request-rename`, `request-archive`, `shortcut`); see
  [bundled editor boundaries](#bundled-editor-boundaries). A `writing.load`
  that names the entity and revision the editor already shows (the revision of
  the last applied load, updated by `writing.saved` when nothing is unsent)
  keeps the editor, its undo history and its selection; it only adopts the new
  load token and the shell's editable flag and placeholder. Any other load
  replaces the editor. A load never discards text the shell has not received:
  with unsent text the editor stays, and a load for another entity or revision
  reports the failure through the save-error path instead of resetting. The
  Writing webview
  is the only editor for those entries and the shell is the only writer: the
  webview hands its text to the shell, which saves it with the entry's field
  edits in one trusted `saveEntry` call, and the webview never writes a
  document itself. A plugin still cannot register arbitrary native commands or
  create an unregistered host surface.
- A package digest covers the manifest and every packaged file. The manifest's
  migration checksums are part of that digest.
- Enabled state and granted capabilities are not stored in the package
  manifest; they belong to host/project state.

### 6. Package format, installation, and trust

Plugin packages use the `.daenaplugin` extension and are deterministic ZIP
archives containing the manifest, static UI assets, optional WASM, schemas,
migrations, licenses, and signature metadata. The `.wbplugin` extension is
not accepted.

The installer performs these steps before any code executes:

1. Read a local file or fetch a listed artifact within the compressed size limit.
2. Enforce compressed/uncompressed size, file-count, and path-length limits.
3. Reject absolute paths, `..`, duplicate normalized paths, symlinks, hard
   links, device files, and case-colliding paths.
4. Validate the manifest and all referenced files and schemas.
5. Calculate and record the package digest.
6. Verify the signature and display publisher trust status. Catalog
   downloads require a registered key and a matching package digest, ID,
   publisher and version. Only local files can be unsigned.
7. Check compatibility with the host API.
8. Show the verified identity, trust status, package contents and requested
   access in the [installation review](#12-user-experience-and-administration).
9. Recheck the package against the approved review. Stage and install
   atomically into an app-owned, versioned directory.
10. Resolve dependencies and activate only after project-specific enablement
    or update approval.

Local packages may be signed or unsigned. Unsigned packages require explicit
confirmation. The host checks signatures against available publisher keys
and revocations from the [registry snapshot](PLUGIN_REGISTRY.md).
Local installation works without a registry connection.

Installed packages are global to the application profile. A project with
no prior selection requires explicit enablement of installed code. Only
bundled modules may default to enabled. Enablement, selected package version,
capability grants, data versions and failure state are per project. Multiple
versions may be retained for rollback. At most one version of a plugin is
active in a project. Installing a newer archive does not migrate projects
or switch an enabled project's selection on restart.

Uninstall removes installed code only after no project actively uses that
version. Plugin-owned project data is preserved by default and can be deleted
only through a separate, explicit data-removal flow with backup.

### 7. Plugin-to-plugin interaction

Plugins never import one another's runtime code and never receive direct
references to another plugin's objects. Interaction is mediated by the host in
three ways:

1. **Shared core data** uses stable entity IDs, relationships, and explicitly
   shared fields.
2. **Events** provide asynchronous, one-way notification.
3. **Services** provide versioned request/response operations.

#### Dependencies

A dependency declares a plugin ID, Semantic Version range, and whether it is
required or optional. Required dependencies must resolve before activation.
Optional dependencies expose feature availability through the SDK. Dependency
cycles are rejected, including cycles containing only service dependencies.
Activation follows a topological order and deactivation follows the reverse
order. Disabling a bundled workspace revokes only its own session. Shared
providers remain active for other enabled workspaces, including after
the project reopens.

#### Events

Event names are globally qualified, for example
`com.example.timeline/event-created@1`. Each event version has a JSON Schema.
Publish and subscribe rights are declared separately and require grants.

Delivery is asynchronous and at-most-once within the active application
session. Events are not a durable job queue. Subscribers must re-query core
state when they need authoritative data. The broker enforces schema validation,
payload limits, per-plugin queue limits, and rate limits. A slow subscriber
cannot block the publisher or core transaction.

Core events use the `daena.core` namespace and are emitted only after the
corresponding database transaction commits. Event payloads contain stable IDs
and minimal change metadata, not complete private records.

#### Services

A service has a globally qualified name and major version, plus a schema for
each method's request, success result, and declared errors. Only one provider
for a service major version is active in a project. A consumer calls through
the broker, which verifies both parties, capabilities, schemas, payload limits,
and dependency declarations.

Calls have deadlines and cancellation. They do not run inside a core database
transaction. The broker detects re-entrant service-call cycles per request and
returns an error instead of deadlocking. Provider failure is returned as a
typed `provider-unavailable` error. Optional consumers must degrade gracefully.

Services are appropriate for domain calculations or projections. Core storage
operations remain under core authority. Plugins cannot replace them.

### 8. Lifecycle and failure behavior

The lifecycle state machine is:

```text
discovered -> validated -> installed -> resolved -> activating -> active
                                      \-> incompatible
active -> deactivating -> resolved
activating/active/deactivating -> failed -> resolved or quarantined
installed/resolved -> uninstalling -> removed
```

Activation is project-scoped and consists of:

1. Resolve API, dependencies, grants, and namespace ownership.
2. Back up the project if migrations are required.
3. Apply declared migrations transactionally.
4. Start the isolated runtime and create a session.
5. Register views, commands, event subscriptions, and services.
6. Mark the plugin active only after every required step succeeds.

Failed activation removes registrations, revokes the session, stops the
runtime, and leaves the plugin disabled. Successfully committed migrations are
not automatically reversed; package upgrade rollback must use a declared
forward recovery migration or restore the pre-upgrade project backup.

Deactivation revokes new requests first, cancels in-flight work, unregisters
services/subscriptions/commands/views, waits for a short bounded grace period,
then terminates the runtime. Project close and application shutdown use the same
path. Plugin code cannot veto shutdown.

Three crashes or resource-limit terminations during one application session
quarantine the plugin for that project until the user explicitly retries. The
host records bounded diagnostic information without including document bodies
or plugin-private data by default.

#### Bundled module defaults

Bundled modules use `enabledByDefault`, which defaults to `true` when
omitted. Set `enabledForNewProjects` only when new projects should start
with a different setting. The desktop app saves this override in the first
checkpoint. Reopening a project or rebuilding its local database preserves
its saved settings.

Existing projects with no saved setting still use `enabledByDefault`.
For example, the [Maps manifest](../../packages/modules/maps/manifest.json)
sets `enabledForNewProjects` to `true` and keeps `enabledByDefault` at
`false` so an older project without Maps stays that way.

#### Local recovery copies

Host API 1.2.0 adds the optional webview feature `drafts@1`. A sandboxed
extension with `record.read:self` may keep unfinished edits on this device.
This works after losing `record.write:self` so a denied save can be retried.
Project mutations still require their usual write grants. The host checks
the current session and grants on every call. A copy is accessible only
with the grants held when it was written, except for `record.write:self`.

The profile separates copies by project path and database epoch, extension
ID and exact package digest. A different build, moved project or rebuilt
database cannot resume the previous copy. Copies persist across webview
teardown and restart. They are excluded from project checkpoints, backups
and exports. Confirmed extension data deletion removes local copies for
that project path and extension across builds.

`draft.list` returns the accessible copies, newest first. `draft.change`
creates, replaces or discards one copy with a revision check. Each scope
holds up to eight copies with IDs of 1–128 UTF-8 bytes and JSON values up
to 16 KiB each. Errors leave the previous copy intact. Acknowledgement
means the local copy was replaced, without committing any project data.
Views must surface failed writes. Shutdown never waits for extension code.
See [author guidance](PLUGIN_SDK.md#recovering-unfinished-edits).

### 9. Data ownership, schemas, and migrations

The core continues to own the database, entity graph, documents, relationships,
assets, and search index. Plugins own meaning, schemas, and presentation—not
database connections or private database files.

Every namespace has exactly one owning plugin ID. A plugin may define multiple
namespaces. Field reads and writes are checked against registered schemas and
ownership in Rust. A schema can mark individual fields as shared read-only data
for other plugins; other plugins never write them.

Relationship types are registered and qualified by owner. Relationships may
refer to any visible entity, which is the supported cross-plugin linking
mechanism.

#### Relationship metadata

A relationship field may declare an optional `metadataFields` array. Each entry
has a stable `key`, author-facing `label`, one of the supported scalar types
(`text`, `number`, `boolean`, `date`, or `enum`), and the applicable required or
enum options. These declarations belong to the plugin manifest and are derived
runtime state; they are not copied into canonical project files.

When enabled plugins declare metadata for the same relationship type, the host
merges declarations in ascending plugin ID order. Metadata keys are the merge
unit, so a later plugin's declaration replaces an earlier declaration with the
same key. A conflicting type for a merged key is rejected. The same merged
schema drives Rust mutation validation, the relationship editor, and
human-facing AI citation labels.

Migrations are declarative and packaged. Runtime code cannot submit arbitrary
migration JSON. The plugin manager selects the exact migration chain from the
installed, digest-verified manifest and verifies:

- plugin identity and namespace ownership;
- contiguous stored-data versions;
- migration ID uniqueness and recorded checksum;
- operation/schema validity;
- destructive-operation recovery policy; and
- compatibility with the target package version.

Migrations execute in one SQLite transaction after a host-owned backup is
successfully created. The migration history records plugin ID, package digest,
migration ID, from/to data versions, operation checksum, and timestamp.

Disabling or uninstalling code does not delete plugin data. Portable
checkpoints preserve plugin IDs, namespaces, version selections, records,
module state and migration history. [Checkpoint recovery](../storage/STORAGE.md)
can preserve records even when the selected package is missing. Local
permission grants do not travel with the checkpoint. Opening it never
downloads missing code or substitutes a different installed release.

### 10. API and compatibility policy

The public host API follows Semantic Versioning:

- patch releases fix behavior without changing schemas;
- minor releases add optional methods, fields, capabilities, or event/service
  versions; and
- major releases may remove or change contracts.

The manifest declares a supported host API range. Installation rejects an empty
intersection with the current host. A plugin may probe optional features using
SDK feature discovery (`appearance@1` for resolved appearance); it must not
infer support from application version.

RPC methods and data structures are explicitly versioned. Unknown methods and
fields fail closed unless that schema marks them extensible. Deprecated APIs
remain available for at least one host major release, with diagnostics during
development and packaging. Revision conflicts are typed broker failures rather
than best-effort overwrites; request IDs are retained for retryable mutations.

Stored data version is independent of package and host API versions. Desktop
rollback requires a matching pre-upgrade backup, an unchanged stored data
version and a retained package that supports that version without migration.
It switches code and keeps only grants declared by the target. It never
restores a whole-project snapshot over subsequent edits. If the data version
changed, use [Extension backups](../storage/STORAGE.md#extension-backups)
to recover the pre-upgrade project separately.

### 11. Concurrency and resource limits

The Rust core exposes asynchronous application services. SQLite access remains
serialized per project initially, but blocking database and filesystem work is
run outside Tauri's async event-loop threads. Transactions are short and never
wait on plugin code or plugin-to-plugin calls.

The broker applies configurable hard limits with conservative defaults:

- maximum RPC and event payload size;
- maximum concurrent calls per plugin and per project;
- bounded event queues;
- service deadlines;
- WASM memory and fuel limits;
- UI and service startup timeouts; and
- rate limits for expensive search, asset, and future network operations.

Cancellation propagates from project close, plugin disable, caller cancellation,
and deadlines. Core mutations use request IDs for safe retry where an operation
could otherwise be duplicated.

### 12. User experience and administration

In **Project → Extensions**, **Install from file** is always available
offline. **Installed** searches by name, publisher or ID and filters by
project state and origin. Included extensions are managed by Daena. A
profile installation can be enabled independently in each project.

If a project selects an extension that is absent from this profile,
**Missing extensions** shows its ID and required version. Install from
a file offline or review a matching compatible release from the saved
catalog. If another version is installed, the extension row explains
which version is needed. Neither case changes the project's saved data.

Each extension’s switch controls the current project. **Enable in this
project** in the [installation notice or Discover](../ui/UI_UX.md#extensions)
opens the same permission review as turning on the switch in **Installed**.
Installation alone grants no permissions.
Shared edits, reading project content and access to
the extension’s own data appear in separate groups. Each permission can
be selected individually and the counts update before you save.

The shortcut applies only to the version the project can enable. If the
project already uses an older release, **Review update** opens the upgrade
review for the installed update. If the project has selected an older
version and disabled it, use **Installed** to enable that version.
Resolve missing dependencies or quarantine before using the shortcut.
Theme-only packages point to **Appearance**.

**Discover** matches the installed package to a listing by extension ID,
version, publisher and package digest. A local build can share a version
number with a published release. If the digests differ or the catalog has
no digest, the card directs you to **Installed**. Daena also omits the
catalog’s release notes from the local build’s update review.

**Manage** shows requested and granted permissions, retained versions,
signatures, package digests, dependencies, host API range, namespaces,
services, events and migrations. Failures appear on the extension row.
**Retry** is available after quarantine. Uninstalling a version preserves
project data. The separate data deletion action requires a disabled
extension and its exact ID, creates a backup and leaves code installed
and disabled, including bundled extensions that normally start enabled.
Find that backup under **Project → Data & recovery → Extension backups**,
even if the extension has since been uninstalled.

When removing a version, Daena identifies any other project still using
it. Open that project and disable the extension first. If a recorded folder
is missing after a move or deletion, **Forget locations and uninstall**
removes the listed usage records for that version. Reconnect offline drives
before deciding. Daena rechecks the locations when you confirm and stops
if a project has returned or another project now uses the version.

**Discover** uses the [registry catalog](PLUGIN_REGISTRY.md). The desktop
and file flows share a Daena-owned review that defaults to **Cancel**.
Cancel keeps the local file or discards the temporary download. The
review uses the verified manifest even when a listing supplies a display
name. A registered signing key identifies the publisher but cannot
establish that the code is safe. For an unrecognized key the review
explains that the signer cannot be confirmed. For local files this applies
only to unregistered publishers. A registered publisher must sign with a
matching key. See [verification rules](PLUGIN_REGISTRY.md#5-keys-and-revocation-use-the-host-snapshot-model).
Unsigned files require
**Install unsigned extension**. Invalid or revoked packages cannot proceed.
A changed digest or trust status requires another review.

The review explains isolation, access to unpublished information, and
which writes can change shared project data or the extension’s own data.
Data-only packages list their contributions. Theme packs become available
at installation and apply only after selection in Appearance.

**Updates** compares the enabled version with the newest locally installed
candidate. Review added and removed permissions, available release notes,
migrations and rollback limits before changing versions. Expanded grants
require renewed consent. A plugin cannot draw or phrase these dialogs.
See [upgrade and removal](PLUGIN_SDK.md#12-upgrade-rollback-and-removal)
for version retention and recovery after migrations.

### 13. Theme packs

Theme packs are host-painted JSON overlays. See
[ADR 0007](../adr/0007-plugin-theme-packs.md). Authoring examples live in
[`PLUGIN_SDK.md`](./PLUGIN_SDK.md).

- A pack is presentation, not project data. It needs no namespace, capability
  grant, or project enablement. Availability follows **installation**.
  Installation catalogs the pack; it does not auto-apply. Selecting a pack in
  Settings is the consent to apply it. A plugin cannot draw or phrase that
  choice.
- Mode stays `appearance.theme`. The active pack is `appearance.themePack`.
  Builtin Warm paper / Forest night is host chrome, not a plugin.
- A project may store `themePack` in `project.json`: omit the field to follow
  the application pack, `builtin`, or one pack ref. That overlay applies only
  while the project is open. The application pack still paints the welcome
  screen. This is not stacking and does not require project enablement.
- Exactly one pack is active. Token maps may be sparse; the host fills from
  the builtin map for the resolved mode and contrast-checks the merge.
  Contrast floors: `ink`/`surface` 4.5, `ink`/`canvas` 4.5, `rail-text`/`rail-bg`
  3.0. Eight-digit hex with alpha other than `ff` fails contrast.
- Rust owns `THEME_TOKEN_IDS` and the builtin maps. Values are parsed colors
  (`#rgb`, `#rrggbb`, `#rrggbbaa`) only. Adding a token is minor; removing or
  renaming one is major. `themes` is an optional defaulted manifest v1 field.
  Host API 1.1.0 added `accent-text`; sparse packs fill it from the builtin map.
  A pack-only plugin may be `kind: "declarative"` with empty entrypoints.
- Pack `id` is unique within the package; the globally addressable id is
  `pluginId/themeId`. `name` is 1–128 characters. When `themes` is non-empty,
  `tokens.light` and `tokens.dark` are both required; each map may omit keys.
- Sandboxed sessions read appearance without a grant: bootstrap `appearance`,
  RPC `appearance.get` (`Static([])`), and a host-owned push into `plugin:`
  webviews. Wasm sessions poll `appearance.get`. This is not `event.subscribe`.
- Failures fail closed: the package does not install, or builtin tokens stay
  applied. If the selected pack's plugin is uninstalled or fails validation,
  the host falls back to builtin. Plugin CSS, fonts, images, and JavaScript
  never enter the host document.

## Ownership boundaries

The core provides typed project services independently of Tauri and plugin
runtimes. The desktop shell and broker call them with different authority
contexts. The host owns the catalog, dependencies, retained versions,
grants, activation generations, sessions, revocation, events, services and
bounded diagnostics. A module list displayed in the UI cannot grant access.
Bundled modules use the same broker boundary as installed extensions.

## Test and release requirements

The plugin platform is not release-ready until automated tests cover:

- manifest parsing, canonicalization, unknown fields, and version ranges;
- archive traversal, links, collisions, bombs, limits, signatures, and digests;
- identity forgery, stale/replayed sessions, revocation, and origin binding;
- every capability's allow and deny path in Rust;
- namespace ownership and shared-field read-only behavior;
- migration identity, checksum, ordering, backup, rollback, and tampering;
- dependency resolution, missing optional dependencies, conflicts, and cycles;
- event schemas, post-commit ordering, queue overflow, and slow consumers;
- service schemas, deadlines, cancellation, provider failure, and call cycles;
- lifecycle cleanup after activate failure, disable, crash, project close, and
  application shutdown;
- WASM fuel/memory limits and unavailable ambient OS functionality;
- webview CSP, host DOM isolation, absent Tauri APIs, and message validation;
- upgrade consent, capability escalation, data-version incompatibility, and
  rollback;
- export/import with installed, missing, disabled, and newer plugins; and
- conformance of all bundled plugins with the public SDK.

Security-sensitive parsers and broker request validation receive fuzz tests.
Lifecycle and broker concurrency receive stress tests. Passing unit tests alone
is insufficient; packaged application tests must exercise real Tauri webview
isolation on every supported desktop platform.

## Platform limits

Version 1 targets desktop. Plugins run locally within a project, use
namespaced core records and receive no ambient network, clipboard or WASI
access. Native extension packages are unsupported. One provider serves
each service major version. Events have session-local, at-most-once
delivery. Registry distribution conveys no authorization. A verified
local package works without GitHub. Theme packs follow the [color and
selection rules](#13-theme-packs).

See [deferred decisions](../plans/extensions.md#deferred-decisions) for
conditions on expanding these boundaries. Changes to identity, isolation,
authority, package integrity, data ownership or interaction semantics
require an ADR and a compatibility plan.

## Public contract

[Rust owns the contract](../adr/0002-rust-owned-public-contracts.md).
The [manifest schema](../../schemas/plugin-manifest-v1.json) and
[RPC schema](../../schemas/plugin-rpc-v1.json) define wire shapes.
Cross-reference rules such as namespace ownership, contiguous migrations
and template-field typing require semantic validation in addition to the
schema. Use the [SDK guide](PLUGIN_SDK.md#14-canonical-references) for
the capability registry and generated client references.

### Canonical RPC method catalog

The generated RPC schema is authoritative for the complete executable method
catalog. Its core entity and content methods include:

```
entity.list  entity.query  entity.get  entity.create  entity.update  entity.delete
document.list  document.save  entry.save
field.read  field.list  field.set
draft.list  draft.change
relationship.list  relationship.create  relationship.delete
asset.list  asset.register  asset.read.begin  asset.shared.read.begin  asset.shared.list
asset.replace.begin  asset.replace.commit  asset.transfer.cancel
asset.upload.begin  asset.upload.commit
text.transfer.begin  text.transfer.commit
search.query
maps.asset.create.begin  maps.asset.create.commit
maps.recovery.export.begin  maps.recovery.export.commit
maps.recovery.list  maps.recovery.restore
maps.locations.list  maps.reconcile.links
event.publish  event.subscribe  event.poll
service.call
appearance.get  schema.list
```

The `entry.save` method updates one existing entry atomically. It requires
`entity.write`, `field.write:self` and `document.write`. The name and
aggregate entity revision are required. All submitted fields must be declared
in namespaces owned by the caller. Each field and the optional document must
name the same entity and supply its own expected revision. An empty member
revision requires an absent row. Omitted members are unchanged. A failure in
any member rejects the whole save. The reply includes the committed entity
revision, field revisions in request order and the document revision
(an empty string when omitted). See [editor saves](../storage/STORAGE.md#editor-saves)
for the Language behavior.

### Method and capability boundaries

- **`asset.register`** covers a file supplied by a plugin. The old
  `asset.import` name is unsupported. Plugins cannot open a host file picker.
- **`maps.locations.list` and `maps.reconcile.links`** require
  `asset.read:self`. Reconciliation rebuilds the disposable projection
  and leaves canonical files untouched.
- **Capability names** such as `entity.read`, `document.write` and
  `service.provide` are not callable methods. Unknown methods return
  `method.unknown`. Providers register at activation through
  `services.provides` in the manifest.
- **`schema.list` returns enabled effective manifests.** It requires
  `entity.read` and returns each enabled package manifest with the project's
  schema overlay merged, so isolated UIs such as Chronology can discover shared
  timeline fields and providers without the trusted `module_list_manifests`
  command. Disabled packages are omitted, and no `enabled` flag is added.
- **`asset.shared.read.begin` reads project-shared assets by path.** It
  requires `asset.read:shared` and opens the same one-use binary transfer as
  `asset.read.begin`, but only for assets whose `reference_scope` is
  `project`. Missing and entity-scoped paths return the same error, so the
  method cannot probe for private assets. It shares the asset rate-limit
  bucket.
- **Brokered uploads register a plugin-supplied file from bytes, never from a
  host path.** `asset.upload.begin` requires `asset.register` on the owned
  namespace, checks that the entity is live and that `expectedRevision` matches
  it, and opens a one-use transfer bound to the plugin session and project. The
  chunk size is `maxChunkBytes` (256 KiB), the declared size must be positive
  and at most 128 MiB, and the transfer expires 60 seconds after begin.
  `asset.upload.commit` requires `asset.register` and the same session and
  project, every declared byte, and a `sha256:` digest that matches. A failed
  commit keeps the handle live so the plugin can retry; a successful commit
  consumes it. The asset is stored like a copied file (category folder from the
  MIME type, entity-scoped by default) and the commit flushes the checkpoint.
  `asset.transfer.cancel` drops a handle. Begin and commit share the asset
  rate-limit bucket.
- **Large text reaches the shell through `text.transfer.*`, never through the
  document API.** Events are capped at 256 KiB, so a sandboxed editor that hands
  its text to the shell (Writing) sends big drafts in chunks. `text.transfer.begin
  {size}` requires `text.transfer`, takes a positive size of at most 32 MiB and
  returns `{transferId, url, maxChunkBytes, expiresInMs}`; the chunks are PUT
  like `asset.upload` chunks. `text.transfer.commit {transferId}` checks the
  plugin session and project, that every declared byte arrived and that the
  bytes are UTF-8, then freezes the text. Nothing in the broker can read it
  back. The shell claims it once with the Tauri command
  `plugin_take_text_transfer(plugin_id, transfer_id)`, which works only for a
  committed transfer of that plugin in the open project and drops it. A session
  holds at most four open text transfers; `asset.transfer.cancel` drops one.
  Every accepted chunk and the commit move the 60 s deadline forward. The
  capability is separate from `asset.register` and `document.write` so a
  plugin can offer text to the shell without being able to write documents or
  files.
- **`asset.shared.list` lists project-scoped assets from every namespace.** It
  requires `asset.read:shared` and returns the same records as `asset.list`.
  Entity-scoped assets never appear, so a plugin shares a file by promoting it
  with `asset.update` and `referenceScope: "project"`.
- **Shell-forwarded plugin events are bound to their publisher.** The host
  forwards `daena.maps/state@1`, `daena.maps/selection@1`,
  `daena.language/state@1`, `daena.writing/state@1`, `daena.lore/shortcut@1`,
  `daena.lore/open-entity@1`, and `daena.timeline/shortcut@1` to the shell only when the event name's namespace
  equals the publishing plugin's ID. Declaring another plugin's event name in
  a manifest is not enough to reach the shell.
- **Wire names** preserve the spelling in the generated contract, including
  `source_id`, `expectedRevision` and `mapEntityId`.
- **`themes` is an optional defaulted manifest v1 field.** Same pattern as
  `records`. Pack-only plugins may be `kind: "declarative"` with empty
  entrypoints. Token catalog and builtin maps are generated into
  `schemas/theme-tokens-v1.json` and `THEME_TOKEN_IDS` /
  `BUILTIN_THEME_TOKENS` in `generated.ts`.

### Validation parity

Generated schemas, TypeScript declarations and packaged SDK types must
agree with the Rust contract. The CLI checks schema shape and semantic
rules. Both validators must agree on the [shared fixtures](../../schemas/fixtures),
including version ranges, path segments, preset typing, relationship types
and empty view or command declarations.

The shared fixture set does not guarantee identical diagnostics for every
invalid manifest. TypeScript also checks duplicate capabilities and unknown
migration keys. Rust checks duplicate command exposure. The host always
makes the final decision. See [extension acceptance](../plans/extensions.md#e8--qualify-the-desktop-release)
for desktop tests beyond contract validation.
