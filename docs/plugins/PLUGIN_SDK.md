# Daena Archive plugins: the definitive authoring guide

This is the canonical guide for creating, testing, packaging, installing, and
maintaining Daena Archive plugins. Manage installed packages in **Project → Extensions**. Public package names,
CLI commands and file formats retain the word `plugin`.

The public platform is provided by:

- `@daena-archive/plugin-sdk` — generated contract types, broker client, and
  migration helpers;
- `@daena-archive/plugin-cli` — the `daena-plugin` authoring CLI; and
- `@daena-archive/plugin-test-host` — an in-memory broker and lifecycle test
  host.

The normative contract is in [`schemas/plugin-manifest-v1.json`](../../schemas/plugin-manifest-v1.json), [`schemas/plugin-rpc-v1.json`](../../schemas/plugin-rpc-v1.json), and [`schemas/capability-registry-v1.json`](../../schemas/capability-registry-v1.json). The architecture and security decisions are in [`PLUGIN_PLATFORM.md`](./PLUGIN_PLATFORM.md).

## 1. Platform model

A plugin is an app-owned `.daenaplugin` ZIP package. The package contains one
canonical `manifest.json` and the files referenced by its entrypoints. Plugin
identity, project binding, capability grants, storage ownership, and runtime
authority belong to the host—not to plugin JavaScript or WASM.

There are two author-facing plugin kinds:

- `declarative` contributes schemas, templates, views, commands, events, and
  services as manifest data. It has no arbitrary plugin runtime logic.
- `sandboxed` may include an isolated UI bundle and/or a background Wasm
  component. It communicates only through the brokered SDK API.

Third-party code never runs in the main application webview. Plugin UI has no
Tauri API, host DOM, filesystem, shell, process, dialog, clipboard, or ambient
network access. Background Wasm has no WASI imports or preopened directories;
host capabilities are the only authority.

## 2. Install the authoring tools

Use Node.js 22 or newer and npm. Start in a new directory outside your
extension package. Install the SDK for your code and the CLI and fake host
as development tools. The three packages use the same SDK version.
Set the author project to ES modules so Node can import the generated
browser SDK during tests.

```sh
mkdir daena-author
cd daena-author
npm init -y
npm pkg set type=module
npm install --save-exact @daena-archive/plugin-sdk@0.3.0
npm install --save-dev --save-exact @daena-archive/plugin-cli@0.3.0 @daena-archive/plugin-test-host@0.3.0
npx daena-plugin --help
```

Keep `package-lock.json` with your source and run `npm ci` to reproduce
the install. The [Continuity Tracker source](https://github.com/daena-archive/continuity-tracker)
shows how to bundle the SDK into a sandboxed view.

To test unreleased changes, follow the [development setup](../../README.DEV.md#setup)
and pack all three tools from the same Daena checkout instead.

```sh
deno task build:plugin-sdk
workspace=$(mktemp -d)
mkdir "$workspace/tools" "$workspace/author"
npm pack -w @daena-archive/plugin-sdk -w @daena-archive/plugin-test-host -w @daena-archive/plugin-cli --pack-destination "$workspace/tools"
cd "$workspace/author"
npm init -y
npm pkg set type=module
npm install ../tools/*.tgz
npx daena-plugin --help
```

Keep those tarballs available to the temporary lockfile. Inside the Daena
checkout, `node scripts/plugin-cli.mjs` runs the same CLI.

## 3. Create a plugin

From the new author directory, build a read-only first release.

```sh
npx daena-plugin init extension --id com.example.crossing --name "Crossing Notes"
npx daena-plugin validate extension
npx daena-plugin migration validate extension
```

`extension/manifest.json` declares a sandboxed view and `entity.read`.
`extension/dist/ui/` contains the HTML, JavaScript and local SDK modules.
The starter reads up to ten entries, displays types and short IDs so two
entries called Mara are distinguishable, and offers **Refresh entries**.
The host supplies the project and session when you open it in Daena.
An ordinary browser tab has no project connection.

Keep tests, source dependencies, keys and archives outside `extension/`.
The CLI includes every file under that directory. If you use a bundler,
emit a self-contained static UI there. A webview cannot resolve bare npm
imports. Keep the HTML body's `data-plugin` equal to the manifest ID.

[Package and install](#11-package-and-install) version `0.1.0` before
adding the [continuity issue collection](#project-records-for-continuity-issues).
Use your own publisher and plugin ID before distributing a build.

## 4. Use an existing plugin

Point `validate` and `migration validate` at the directory containing
`manifest.json` and the built files named by its entrypoints. If a build
script stages those files temporarily, validate the resulting archive too.
The [examples](../../examples/plugins/README.md) include both declarative
and sandboxed packages. The [Continuity Tracker](../plans/extensions.md#reference-extension--continuity-tracker)
scenario uses the standalone project to test updates and draft recovery.

The CLI checks manifest shape, ownership, migrations, entrypoints and
package paths. Daena performs its own checks on the bytes before installation.

## 5. The manifest

Every manifest v1 contains all of these top-level keys. Unknown keys are
rejected.

```json
{
  "manifestVersion": 1,
  "id": "com.example.my-plugin",
  "name": "My Plugin",
  "version": "1.0.0",
  "publisher": "com.example",
  "hostApi": ">=1.0.0 <2.0.0",
  "kind": "sandboxed",
  "entrypoints": { "ui": "dist/ui/index.html" },
  "capabilities": ["entity.read"],
  "dependencies": {},
  "namespaces": [],
  "schemas": [],
  "templates": [],
  "views": [],
  "commands": [],
  "services": { "provides": [], "consumes": [] },
  "events": { "publishes": [], "subscribes": [] },
  "migrations": [],
  "themes": []
}
```

Important rules:

- `id` and `publisher` are lowercase reverse-domain identifiers and are
  immutable after publication.
- `version` uses Semantic Versioning. `hostApi` is a host API version range.
- `entrypoints` must use package-relative paths. They may not be absolute,
  contain `..`, or contain Windows separators.
- `kind` is `declarative` or `sandboxed`.
- Every namespace has exactly one owning plugin. Schema and migration
  namespaces must be listed in `namespaces`.
- IDs for templates, views, commands, services, events, migrations, and
  theme packs must be unique within the package.
- `themes` is optional and defaults to empty. It is a minor host API field on
  manifest v1, not a new kind or manifest version.
- A package digest covers the manifest and every packaged file. Enabled state
  and grants are host/project state, not manifest state.

### Schemas, fields, and templates

Schemas declare entity types and fields in an owned namespace:

```json
{
  "namespaces": ["weather"],
  "schemas": [
    {
      "namespace": "weather",
      "entityTypes": [
        {
          "id": "forecast",
          "name": "Forecast",
          "icon": { "kind": "catalog", "id": "storm" }
        }
      ],
      "fields": [
        { "key": "summary", "label": "Summary", "type": "text" },
        { "key": "temperature", "label": "Temperature", "type": "number" },
        { "key": "season", "label": "Season", "type": "enum", "options": ["spring", "summer", "autumn", "winter"] }
      ]
    }
  ]
}
```

Supported field types are `text`, `number`, `boolean`, `date`, `enum`,
`entity-ref`, and `relationship`. Relationship fields must declare a
`relationshipType` and non-empty `targetEntityTypes`.

Each `entityTypes` entry identifies an entity type owned or presented by the
plugin and provides its display name and icon. Icons are either a stable Daena
catalog reference (`{"kind":"catalog","id":"storm"}`) or a package-relative
SVG (`{"kind":"plugin-svg","path":"icons/forecast.svg"}`). Catalog IDs are a
closed contract generated in the SDK as `CATALOG_ICON_IDS`. Packaged SVGs must
be UTF-8, no larger than 32 KiB, include a bounded `viewBox`, and use only
passive geometry and paint attributes; scripts, styles, text, links, external
resources, animation, and embedded media are rejected during installation.
The host serves accepted SVGs through its project-scoped icon protocol and the
UI renders them as theme-colored masks.

Relationship `targetEntityTypes` may reference entity types owned by another
plugin; they describe valid cross-plugin targets and do not transfer ownership.

Templates provide initial values for declared fields and may include an
opening document. They cannot introduce fields or entity types that the schema
does not declare. A template may provide its own `icon` using the same icon
reference; otherwise it inherits the entity type icon.

### Host-rendered views

Both bundled and third-party plugins may declare a host-rendered view. The
view is a JSON component tree; it is not executable HTML or JavaScript. The
same host component allowlist and Rust authorization rules apply to every
plugin.

```json
{
  "views": [
    {
      "id": "notes",
      "title": "Field Notes",
      "components": [
        { "type": "heading", "id": "intro", "text": "Field Notes" },
        { "type": "text", "id": "help", "text": "Review notes captured in this project." },
        { "type": "entity-list", "id": "recent", "title": "Recent notes", "entityType": "note", "limit": 10 },
        { "type": "entity-detail", "id": "selected", "title": "Selected note", "source": "recent" },
        {
          "type": "field-form",
          "id": "note-fields",
          "title": "Note color",
          "source": "recent",
          "namespace": "field-notes",
          "fields": ["color"],
          "editable": true
        },
        { "type": "button", "id": "refresh", "label": "Refresh", "command": "refresh" }
      ]
    }
  ],
  "commands": [
    {
      "id": "refresh",
      "title": "Refresh",
      "action": { "type": "refresh-view" },
      "input": { "type": "object", "properties": {}, "required": [], "additionalProperties": false },
      "output": {
        "type": "object",
        "properties": { "type": { "type": "string" } },
        "required": ["type"],
        "additionalProperties": false
      },
      "exposure": ["view"]
    }
  ]
}
```

The component set is deliberately small: `heading`, `text`, `entity-list`,
`entity-detail`, `field-form`, and `button`. An entity list is the selection
source for detail/forms and may reference only an entity type declared by the
plugin; it requires `entity.read`. A detail component shows the selected
entity. A field form may reference only fields declared in an owned namespace,
requires `field.read:self`, and requires `field.write:self` when editable. A
button can invoke only a declared host action; the current action is
`refresh-view`.

The host fetches data and applies field writes only after checking the active
runtime, current project grant, source entity type, namespace, and manifest
field declaration. Plugins do not receive a DOM handle, callback, or arbitrary
component escape hatch. Commands default to `view` exposure when `exposure` is
omitted for compatibility. The manifest supports `view` exposure for host-rendered
buttons and `broker` exposure for host-routed invocations. Menu and keyboard
shortcut bindings are outside the current contract. See the
[shortcut proposal](../plans/keyboard-shortcuts.md#k2-extension-commands)
for planned command eligibility and consent. Commands
may declare a small object-shaped input/output schema and required
capabilities. Rust validates the declared schema,
exposure, capability grants, and payload before invoking the host-owned action;
unknown input properties are rejected when `additionalProperties` is false.

User-facing manifest views appear in the host sidebar after the plugin is
enabled. Host-rendered views use the shared host renderer; sandboxed views use
an isolated child webview embedded in the workspace. The child webview keeps
its own plugin origin, CSP, initialization policy, and broker session; plugin
JavaScript still never runs in the host DOM. Use **Project → Extensions**
for installation, consent, upgrades, rollback and disablement. Built-in Lore, Timeline, and Writing navigation is also host-owned,
so it is not duplicated by empty module manifests. The Writing Studio content
pane for manuscripts and reference pages is a sandboxed view of this kind (the
`daena.writing` webview): it edits text in its own origin and hands it to the
shell, which is the only writer, so the plugin needs no document-save call for
editing.

### Theme packs

A theme pack is JSON in the manifest. The host validates, merges, and paints
it. Plugins do not ship CSS, fonts, or images for host chrome, and they do not
execute code to compute a theme. A pack-only plugin may be `kind: "declarative"`
with empty entrypoints and empty capabilities.

```json
{
  "themes": [
    {
      "id": "parchment",
      "name": "Parchment",
      "tokens": {
        "light": { "accent": "#b4773f", "canvas": "#f7f6f2" },
        "dark": { "accent": "#c58a4a", "canvas": "#0e1714" }
      }
    }
  ]
}
```

Rules:

- `id` is unique within the package; the globally addressable id is
  `pluginId/themeId`.
- `name` is 1–128 characters and is host-rendered.
- `tokens.light` and `tokens.dark` are both required when `themes` is
  non-empty. Each map may omit keys. The host fills missing keys from the
  builtin map for that mode, then contrast-checks the merge.
- Token names are the closed catalog `THEME_TOKEN_IDS` (CSS variable names
  without the `--` prefix). Unknown keys are rejected.
- Values are parsed colors only: `#rgb`, `#rrggbb`, `#rrggbbaa`. No raw CSS,
  `url()`, fonts, or shadows-as-css.
- Merged contrast floors: `ink` / `surface` and `ink` / `canvas` at 4.5;
  `rail-text` / `rail-bg` at 3.0. Non-opaque eight-digit hex fails contrast.
- Host API 1.1.0 added `accent-text` (overlines, text links and the focus ring
  on paper surfaces). Packs written before it still validate; the host fills
  `accent-text` from the builtin map like any omitted key.

Installation catalogs packs; it does not auto-apply. The user picks a pack in
Settings. Packs follow **installation**, not project enablement, so they work
with no project open. If the selected pack is missing or fails validation, the
host keeps builtin tokens applied until the user picks Default or a live pack.

See [ADR 0007](../adr/0007-plugin-theme-packs.md). The example pack-only plugin is
[`examples/plugins/theme`](../../examples/plugins/theme).

## 6. Capabilities and broker access

Capabilities are deny-by-default. A manifest requests them; the user/project
grant is the authority. A plugin must declare and receive a capability before
the broker permits the operation.

| Capability                                        | Purpose                                                                                                     |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `entity.read`                                     | Read visible project entities.                                                                              |
| `entity.write`                                    | Create and update entities.                                                                                 |
| `entity.delete`                                   | Delete entities; interactive confirmation applies.                                                          |
| `document.read` / `document.write`                | Read or create/update entity documents.                                                                     |
| `field.read:self` / `field.write:self`            | Read or write fields in owned namespaces.                                                                   |
| `field.read:shared`                               | Read fields explicitly shared by another plugin.                                                            |
| `record.read:self` / `record.write:self`          | List or change records in declared collections. Read access also permits local [draft recovery](#recovering-unfinished-edits).                                              |
| `relationship.read` / `relationship.write`        | Read or create relationships.                                                                               |
| `asset.read:self`                                 | Read metadata for plugin-owned assets.                                                                      |
| `asset.read:shared`                               | Read project-visible assets (`referenceScope = project`) owned by another entity/namespace when authorized. |
| `asset.write:self`                                | Update metadata or replace bytes for plugin-owned assets.                                                   |
| `asset.register`                                  | Register a plugin-supplied asset into a caller-owned namespace.                                             |
| `text.transfer`                                   | Hand text too large for one event to the app (`transferText`); the app decides whether to save it.          |
| `search.query`                                    | Query the project search service.                                                                           |
| `event.publish:<type>` / `event.subscribe:<type>` | Publish or subscribe to declared events.                                                                    |
| `service.provide:<name>` / `service.call:<name>`  | Provide or call declared services.                                                                          |

There is no generic `filesystem`, `shell`, `process`, `dialog`, `tauri`, or
unrestricted `network` capability. Plugins never receive arbitrary local
paths. Appearance is ambient chrome, not a capability; do not request a grant
to read the resolved theme.

Set `shared: true` on an owned schema field to export it read-only to other
plugins. A reader still needs `field.read:shared`; the owning plugin retains
the only write authority.

## 7. Build a sandboxed plugin

Set `kind` to `sandboxed`, point `entrypoints.ui` at the HTML file and
declare the renderer on each view that should load it. A view defaults to
declarative rendering even in a sandboxed package.

```json
{
  "id": "main",
  "title": "Crossing Notes",
  "renderer": { "type": "sandboxed" }
}
```

UI assets are static files served in a separate host-created webview. The
starter already imports `./plugin-sdk.js` and creates a client. If you use
a bundler, the equivalent setup uses the npm import.

```ts
import { createBrowserPluginRpcTransport, createPluginRpcClient } from "@daena-archive/plugin-sdk";

const transport = createBrowserPluginRpcTransport();
const client = createPluginRpcClient(transport);
const bootstrap = await client.bootstrap();
const page = await client.queryEntities({ limit: 10 });
```

### Project records for continuity issues

For the second release, change `version` to `0.2.0`. Replace `capabilities`
and add `records` at the root of `extension/manifest.json`. Keep the other
fields. The issue belongs to the project and can link several entries.

```json
{
  "capabilities": ["entity.read", "record.read:self", "record.write:self", "relationship.read"],
  "records": [
    {
      "id": "issues",
      "ownerScope": "project",
      "schema": {
        "type": "object",
        "properties": { "name": { "type": "string" }, "links": { "type": "array" } },
        "required": ["name", "links"],
        "additionalProperties": false
      }
    }
  ]
}
```

Only include `relationship.read` if you display connections. `entity.read`
covers entries throughout this project, even if the user selects only two.
The two `:self` grants cover the extension's own collections.

Use full entry IDs in `links` and omit `ownerEntityId`. Rename and deletion
leave the issue intact. Refresh names by ID, show missing links and ask
before relinking. Keep the manifest available when rebuilding from a
[portable checkpoint](../storage/STORAGE.md) so the host can validate the
collection's project scope.

Add these helpers to `extension/dist/ui/index.js`. Retain the input and request
ID while a save is pending. A retry of that same save must reuse **both**
IDs and the same payload. A new edit needs a new request ID.

```js
function prepareIssue(name, selectedEntries) {
  const value = { name, links: selectedEntries.map((entry) => entry.id) };
  const input = { collection: "issues", id: crypto.randomUUID(), value };
  const options = { requestId: crypto.randomUUID() };
  return () => client.createRecord(input, options);
}

function reviseIssue(issue, name, requestId) {
  return client.updateRecord(
    {
      collection: issue.collection,
      id: issue.id,
      expectedRevision: issue.revision,
      value: { ...issue.value, name },
    },
    { requestId },
  );
}
```

For example, when the writer selects Mara and the bridge, call
`const save = prepareIssue("Check the crossing", [mara, bridge])` with the
two selected entry objects. Call `await save()` on submit. If the outcome
is uncertain, call the same function again. Keep the returned record for
the next edit. Use `reviseIssue(issue, newName, crypto.randomUUID())` when
the writer changes the issue name.

Read pages with `client.listRecords({ collection: "issues", limit: 20, offset: 0 })`.
Advance by the number returned until a short page. The host defaults to 50
and caps pages at 100 records. Each project value must fit in 64 KiB.
Use smaller pages if the entire response exceeds the 256 KiB bridge limit.
Pass `collection`, `id` and `expectedRevision` to `client.deleteRecord`.

`client.listRelationships(entryId)` returns `sourceId`, `targetId` and
`relationshipType` on each row. Keep edges whose endpoints are both linked
and deduplicate by relationship ID. The raw `client.call` interface remains
available for existing callers.

### Revisions and transport

Use the revision returned by a read and pass it back on the mutation.
The transport supplies a request ID if you omit one. A revision identifies
the version you edited. A request ID identifies one attempted change.

Extensions that also request `entity.write` can change source entries.
The tracker only edits its own records. This separate example assumes an
extension that owns a `forecast` entry type.

```ts
const [entry] = await client.listEntities("forecast");
if (entry) {
  await client.updateEntity(entry.id, "Evening forecast", "forecast", {
    expectedRevision: entry.revision,
  });
}
```

Entity updates change the entry name or type. Use `document.save` and
`field.set` for documents and fields, each with its own revision. On a
stale revision, keep the draft visible and load the saved version alongside
it. Decide how to merge the changes before retrying with a new revision.

`createBrowserPluginRpcTransport()` reads the plugin ID from the HTML
body's `data-plugin` attribute. Set it to the manifest ID or pass that ID
as `pluginId` when creating the transport. The transport reads the current
project ID from the webview URL and bootstraps the session at the
same-origin `/__rpc` endpoint. It adds a unique
request ID, serializes the versioned envelope, correlates the response, bounds
payloads, and turns broker failures into `PluginRpcException`. Tests may inject
`pluginId`, `projectId`, `endpoint`, and `fetch`. The host verifies the
identity of the calling webview.

The bootstrap response contains the host-assigned plugin ID, session, project,
version, API range, grants, optional features, and appearance (preference,
resolved mode, pack ref, complete merged tokens). Do not invent identity or
call Tauri commands directly.

When `optionalFeatures` includes `appearance@1`, a sandboxed UI may read
`bootstrap.appearance` or call `client.getAppearance()`. The SDK applies
bootstrap tokens to the plugin document and listens for host appearance
pushes. Probe with `hostHasFeature(features, APPEARANCE_FEATURE)`; do not
infer support from application version. This is not `event.subscribe` and does
not require a grant. Wasm and service sessions have no document: poll
`appearance.get`. Plugin webviews may use the same token names in their own
CSS; they still cannot reach the host DOM.

The client exposes typed convenience methods for entity list/create/update/
delete, record operations, relationships, appearance, events and services. Use
`client.call` only for a method explicitly documented by the RPC contract.

Use compiled binary Wasm with no ambient imports. The minimal
[Wasm fixture](../../examples/plugins/wasm-service/) exports `run() -> i32`
and returns zero. For JSON requests use the service ABI in section 8.
Regenerate the example from the Daena checkout.

```sh
deno task build:plugin-examples
```

## 8. Events and services

Declare event and service contracts in the manifest before requesting their
capabilities. Events are asynchronous and at-most-once; subscribers should
re-query core state when they need authoritative data.

```ts
await client.subscribeEvent("com.example.weather/forecast-updated", 1);
await client.publishEvent("com.example.weather/forecast-updated", 1, { entityId });
const events = await client.pollEvents("com.example.weather/forecast-updated", 1);
```

Services are versioned request/response contracts. Only one provider for a
service major is active in a project. Calls have deadlines and return a typed
provider-unavailable error when the provider is missing. Date Lens
([`examples/plugins/timeline-consumer`](../../examples/plugins/timeline-consumer))
is an optional consumer of Timeline's `daena.timeline.resolve-date@1` service.

JSON service providers use the synchronous `daena.service.sync.v1` ABI. A provider exports
`memory`, `alloc(i32) -> i32`, and `handle_json(i32, i32) -> i64`; the host writes
UTF-8 JSON into allocated memory and decodes the returned `(len << 32) | ptr`
value as UTF-8 JSON. Requests and responses are bounded by the broker payload
limit. Background event loops are not supported; cancellation stops waiting at
the broker boundary and the provider is drained or quarantined during lifecycle
shutdown.

## 9. Migrations

Migrations are declarative, contiguous, and package-owned. Runtime plugin code
cannot submit arbitrary migration JSON.

```ts
import { createMigrationOperation, migration, validateMigrationChain } from "@daena-archive/plugin-sdk";

const migrationV1 = migration({
  id: "weather-v1",
  from: 0,
  to: 1,
  operations: [createMigrationOperation("create-namespace", "weather")],
});

const migrationV2 = migration({
  id: "weather-v2",
  from: 1,
  to: 2,
  recovery: "backup",
  operations: [
    createMigrationOperation("add-field", "weather", {
      field: { key: "confidence", label: "Confidence", type: "number" },
    }),
  ],
});

const errors = validateMigrationChain([migrationV1, migrationV2], ["weather"]);
```

The first migration normally goes from `0` to `1`. Each next migration must
start at the previously stored version. Migrations run transactionally after
the host creates a backup. Disabling or uninstalling code does not delete
plugin data.

Validate the chain from the CLI:

```sh
npx daena-plugin migration validate extension
```

## 10. Test with the fake host

Save this as `issues.test.mjs` beside `extension/` after adding the collection
in section 7. Run `node --test issues.test.mjs` from the author directory.

```js
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { FakePluginHost } from "@daena-archive/plugin-test-host";

const manifest = JSON.parse(readFileSync(new URL("./extension/manifest.json", import.meta.url), "utf8"));

test("a second editor cannot overwrite a newer issue", async () => {
  const host = new FakePluginHost({ manifest, grants: manifest.capabilities });
  const a = host.client();
  const b = host.client();
  const collection = "issues";
  const value = { name: "Bridge still standing?", links: [] };
  const saved = await a.createRecord({ collection, value });
  const edit = { collection, id: saved.id, expectedRevision: saved.revision, value };
  await b.updateRecord({ ...edit, value: { ...value, name: "Check chapter six" } });
  await assert.rejects(a.updateRecord(edit), { code: "revision-conflict" });
  const reader = new FakePluginHost({ manifest, grants: ["record.read:self"] });
  await assert.rejects(reader.client().createRecord({ collection, value }), { code: "capability.denied" });
});
```

Use clients from the same fake host to share state. Separate hosts start
empty. The fake supports project records, basic name ordering, paging,
status and tag filters, revision checks and mutation retries. Exercise
entity-owned collections, full-text search and custom ordering in Daena.
The fake can also seed entities, register services, test events and revoke
sessions. `FakePluginLifecycleHost` models selection and data-version checks.
Verify backup restoration, actual grants, persistence and webview teardown
in a disposable desktop project.

## 11. Package and install

Run these commands from the author directory for the read-only starter.
Generate a disposable test key once. Keep it outside the package and
source repository. Each `sign` updates the archive in place.

```sh
npx daena-plugin package extension --output crossing-0.1.0.daenaplugin
npx daena-plugin keygen --output ../local.ed25519.json
npx daena-plugin sign crossing-0.1.0.daenaplugin --key ../local.ed25519.json
npx daena-plugin validate crossing-0.1.0.daenaplugin
```

The package CLI performs author-time checks. The Rust host independently
checks archive paths, file limits, collisions, symlinks, manifest references,
digests, signatures, compatibility, and unsigned-package consent before any
plugin code executes.

For publication, use a separate publisher signing key kept offline. Put
only the printed verifying key and `keyId`
in a `publishers/<id>/publisher.json` PR against the identity index (see
[`PLUGIN_REGISTRY.md`](./PLUGIN_REGISTRY.md)). Then attach the signed
`.daenaplugin` to a stable GitHub Release on the registered `sourceRepo`.
For version `0.1.0` use a matching tag such as `v0.1.0`. See the
[release rules](PLUGIN_REGISTRY.md#3-releases-stay-on-the-publisher-repo).

To install it in Daena Archive:

1. Open **Project → Extensions**.
2. Select **Install from file** and choose the `.daenaplugin` file.
   This works offline. For a published listing, choose **Discover →
   Refresh catalog** and **Review** beside the version. A publisher
   registration alone does not list an extension.
3. Check the publisher, signing key status and requested access. Expand
   **Package identity and digest** to compare the package with the release.
   Cancel once and reopen the file. Only continue if you trust its source.
4. Choose **Install extension** for signed code or **Install unsigned
   extension** for an unsigned test build. In **Installed**, find
   **Crossing Notes**, turn on its switch and select permissions for this
   project. Open **Crossing Notes** from the sidebar.
5. If the view is blank, check `views[].renderer.type`, the UI entrypoint
   and its relative imports. If access fails, review the grants in this
   project and refresh. A valid signature from an unregistered test key
   does not establish a publisher identity.

Installation adds code to the application profile. A newly installed
extension starts disabled in projects that have never enabled it. Each
project keeps its own selected version, enablement, grants, stored data
version, health and failure state.

A registry, if present, is only a way to obtain the same `.daenaplugin` bytes.
The host digest hashes archive names and file bytes, with `signature.json`
keys sorted and `digest`/`signature` emptied so the CLI and host agree.
Verification then uses that digest, optional `signature.json` (Ed25519,
optional `keyId` for rotation), and the host trust snapshot
(`plugins/trust.json`): pinned publisher keys plus revocations. Unsigned
packages still install only with explicit consent. Publisher signatures never
grant capabilities. See [registry policy](./PLUGIN_REGISTRY.md) for
registration, key rotation and revocation.

### Recovering unfinished edits

Check `(await client.bootstrap()).optionalFeatures.includes("drafts@1")`
before offering recovery. SDK 0.3.0 provides `listDrafts` and `changeDraft`.
The 0.3.0 test host keeps drafts in memory. With SDK 0.2.0, use the
public `client.call` transport shown below.
The [host limits and scope](PLUGIN_PLATFORM.md#local-recovery-copies)
apply even when several views are open.

```js
const drafts = await client.call("draft.list", {});
const copy = await client.call("draft.change", {
  id: crypto.randomUUID(),
  expectedRevision: "",
  value: { issueId, baseRevision, note, requestId },
});
// For later edits, pass copy.id and copy.revision. Keep the returned revision.
// After a successful save or explicit discard, remove that exact revision.
await client.call("draft.change", {
  id: copy.id, expectedRevision: copy.revision, value: null,
});
```

Serialize writes per draft. Only announce recovery after acknowledgement.
Keep the edit visible if the host rejects a write. On conflict, reload
the copies and preserve both edits. Before submitting a project change,
keep its exact payload and request ID in the recovery copy. On reopen,
check for an already committed change. Retry an unchanged attempt with
its original ID and base revision. A new edit needs a fresh request ID.

## 12. Upgrade, rollback, and removal

After testing the first version, add the issue collection and UI, run the
test in section 10 and repeat validation, packaging and signing with
`crossing-0.2.0.daenaplugin`. Keep the plugin ID, publisher and key.
Install that file while 0.1.0 is enabled. Decline the update once and
check that the original view still works. Then accept it and test the
new permissions.

When a save fails, compare conflicting edits or restore write access and
retry. Without an acknowledged recovery copy, keep the view open or copy
the text first. Save before changing versions because recovery copies are
bound to the current package.

In **Project → Extensions**, enable the extension in the current project
before updating or rolling back.

- **Updates → Review update** compares the project version with the newest
  installed candidate. Review new and removed permissions, data migrations
  and rollback limits. Approving **Grant permissions and update** grants the
  added access for this project. Cancel to keep the current version.
- **Installed → Manage → Roll back** switches to retained compatible code and drops grants it
  no longer requests. Current edits are preserved. If the update migrated
  project data, use [Extension backups](../storage/STORAGE.md#extension-backups)
  to recover the pre-upgrade backup in a separate project.
  That backup covers the whole project and predates later edits.
- **Manage → Uninstall** removes one version from the profile. Disable the
  extension first to remove this project’s selected version. Another
  project’s selection can block removal. Disabling and uninstalling keep data.
- **Manage → Delete project data…** requires disabling the extension and
  typing its ID. Daena backs up the project first, removes the extension’s
  fields, records, assets and settings in this project and keeps the code.
  If you want to remove both data and code, delete the data first.
- **Retry** is available for a quarantined plugin after repeated failures.

Upgrades may add optional APIs in a host minor release. A plugin's declared
`hostApi` range must intersect the host's supported API range. Stored data
version, plugin version, and host API version are independent.

## 13. Compatibility and security checklist

Before publishing a plugin, verify:

- all manifest keys and nested objects match v1 exactly;
- the plugin ID, publisher, version, and host API range are valid;
- every capability is necessary, declared, and tested with both allow and deny
  cases;
- every namespace, schema, template, relationship, service, event, and
  migration is owned and declared;
- every theme pack uses catalog token ids, parsed colors, unique ids, and
  merged contrast that `daena-plugin validate` accepts;
- UI code uses only the broker transport and never imports Tauri APIs;
- Wasm is binary, exports `run`, and has no ambient imports;
- migrations are contiguous and tested against backup/rollback behavior;
- `validate`, migration validation, package creation, and archive validation
  all pass; and
- the packaged `.daenaplugin` is tested through **Project → Extensions**.

## 14. Canonical references

This guide is the author-facing source of truth. The following files define the
machine-readable or architectural contract it summarizes:

- [`crates/daena-plugin-api/src/lib.rs`](../../crates/daena-plugin-api/src/lib.rs)
  — the Rust manifest types and `validate_manifest`: the enforcement boundary
  and the source of truth for the contract.
- [`crates/daena-plugin-api/src/rpc.rs`](../../crates/daena-plugin-api/src/rpc.rs)
  — the Rust RPC payload and envelope types.
- [`crates/daena-plugin-api/src/catalog.rs`](../../crates/daena-plugin-api/src/catalog.rs)
  — the RPC method catalog: methods, payload shapes, revision and capability
  requirements.
- [`crates/daena-plugin-api/src/theme.rs`](../../crates/daena-plugin-api/src/theme.rs)
  — token catalog, builtin maps, merge, contrast, and pack validation.
- [`schemas/plugin-manifest-v1.json`](../../schemas/plugin-manifest-v1.json)
- [`schemas/plugin-rpc-v1.json`](../../schemas/plugin-rpc-v1.json)
- [`schemas/plugin-error-v1.json`](../../schemas/plugin-error-v1.json)
- [`schemas/capability-registry-v1.json`](../../schemas/capability-registry-v1.json)
- [`schemas/theme-tokens-v1.json`](../../schemas/theme-tokens-v1.json)
  — the JSON Schemas are generated from the Rust types by
  `deno task gen:plugin-contract`; do not hand-edit them.
- [`adr/0007-plugin-theme-packs.md`](../adr/0007-plugin-theme-packs.md)
- [`packages/plugin-sdk/src/generated.ts`](../../packages/plugin-sdk/src/generated.ts)
  — the TypeScript contract types, generated from the schemas.
- [`packages/plugin-sdk/src/index.ts`](../../packages/plugin-sdk/src/index.ts) —
  `validatePluginManifest`, the TypeScript rule validator kept in parity with
  the Rust validator by the dual-validator conformance test
  (`deno task test:plugin-conformance`).
- [`schemas/fixtures/manifest/`](../../schemas/fixtures/manifest/) — the shared
  fixture battery the conformance and structural checks run against.
- [`PLUGIN_PLATFORM.md`](./PLUGIN_PLATFORM.md)
- [`adr/0002-rust-owned-public-contracts.md`](../adr/0002-rust-owned-public-contracts.md)
  — the decision that Rust owns the contract and schemas/TS are generated
  artifacts.

### Localizing a plugin

Ship a UTF-8 file at `locales/<language>.json` in the package root for each display language you support. No manifest change or capability grant is required. The host reads these files from the installed package version selected for the project. Each file is a flat JSON object mapping source strings to translations. For example, `locales/ja.json` for Date Lens contains:

```json
{
  "Date Lens": "日付レンズ",
  "Date": "日付",
  "Resolve through Timeline": "年表で日付を確認"
}
```

In a manifest, keep names, view titles, declarative component labels, entity types, field labels, options and template names in their source language. Daena translates their display text using the package's dictionary. IDs, enum values, project overrides and saved content retain their original values. Packages may reuse the same source string with different translations. A regional locale tries its parent locale and then the original string. Missing or whitespace-only translations follow the same fallback. Catalogs together may contain up to 1 MiB of JSON per package.

For a sandboxed UI, use the SDK to render your own text. A subscription runs immediately and again when the user changes the app language, including in detached windows. It can update labels without recreating inputs or losing edits:

```js
import { createPluginI18n } from "@daena-archive/plugin-sdk";

const i18n = createPluginI18n();
const unsubscribe = i18n.subscribe(() => {
  document.title = i18n.t("Date Lens");
  submitButton.textContent = i18n.t("Resolve through Timeline");
});
// Call unsubscribe() when unmounting the view.
```

The current tag is available as `i18n.language`. For a message such as `"Open {name}"`, pass `{ name: entry.name }` as the second argument to `t`. Insert translated strings as text. Leave project data out of the dictionary. See the timeline-consumer and declarative example packages for both rendering styles.
