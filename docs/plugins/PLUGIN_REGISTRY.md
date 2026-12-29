# Serverless plugin registry

## Status and purpose

Host refresh, catalog install, and `daena-plugin keygen` / `sign`
live in this repository. The identity index is
[daena-archive/plugin-registry](https://github.com/daena-archive/plugin-registry).
Local `.daenaplugin` installation does not depend on GitHub. The registry’s
base URL is `https://daena-archive.github.io/plugin-registry/`.

The [registry compiler](https://github.com/daena-archive/plugin-registry/blob/main/scripts/compile.mjs)
generates trust, discovery and optional release metadata. A publisher record
alone never creates a listing. A registry without eligible releases produces an
empty catalog. See the [operations checklist](../plans/extensions.md#e7-operations)
for live rollout checks.

Under [ADR 0001](../adr/0001-plugin-platform-boundary.md), a registry or
publisher signature may inform installation trust and cannot become an
authorization dependency.
[`PLUGIN_PLATFORM.md`](./PLUGIN_PLATFORM.md) already ships host-owned
`TrustSnapshot` (`plugins/trust.json`), signature rotation, revocation, and
source-independent verification. This document is the GitHub-hosted index
that feeds that snapshot without a Daena server.

Authoring remains [`PLUGIN_SDK.md`](./PLUGIN_SDK.md). This file does not change
the canonical project data model in [`STORAGE.md`](../storage/STORAGE.md).

## Goal

Publishers register identity with a pull request. Users discover plugins from
a static GitHub Pages catalog. The host uses the local package verifier
and also requires a registered signature and a matching listing for downloads. Offline
and local install keep working when GitHub is unreachable.

## Decisions

### 1. The registry indexes identities and release feeds

The GitHub repository holds publisher records, keys, revocations, and pointers
to publisher-owned source repositories. It does not store `.daenaplugin`
archives. Each `sourceRepo` is an `https://github.com/<owner>/<repo>` URL.
Packages ship as GitHub Release assets on that repo.

A listing is discovery. Listing never grants capabilities, never skips digest
or signature checks, and never replaces user consent.

### 2. Published data and trust

| Artifact                | Where                                | Role                                                                  |
| ----------------------- | ------------------------------------ | --------------------------------------------------------------------- |
| Identity index          | Registry git repo, PR-gated          | Publisher ids, keys, revocations, allowed plugin ids, source repo URL |
| Compiled trust snapshot | Generated `trust.json` on Pages | Exact `TrustSnapshot` schema the host already loads                   |
| Discovery catalog       | Generated `catalog.json` on Pages    | Names, versions, artifact URLs, digests as advertised metadata        |
| Release metadata | Generated `catalog-metadata.json` on Pages | Host API requirement, release notes, observation time and optional GitHub download counts |

The host fetches the three Pages files on **Discover → Refresh catalog**. Trust is
independent of the discovery files. Both the ID and the digest in a listing
constrain the downloaded bytes. Only the verified manifest supplies the
permissions shown during review.

### 3. Releases stay on the publisher repo

Register the publisher, keys and allowed extension IDs by pull request.
For each version, attach the signed `.daenaplugin` to a public GitHub
Release in its registered repository. One repository can host multiple
extensions. The release tag must end in the exact stable manifest version,
optionally preceded by `v`. Use `1.2.0`, `v1.2.0`, `genealogy-1.2.0` or
`genealogy/v1.2.0`. No version PR is required.

The Pages workflow runs after pushes to `main`, every six hours and on
manual dispatch from `main`. The collector paginates releases and assets
once per repository, skipping drafts and prereleases. It checks the
registered source, ID, publisher, version, signing key, signature, Daena
package digest and current revocations. It logs rejected assets with the
repository and release and asset IDs. The highest eligible stable version
per extension is listed. The desktop checks compatibility against its own
host API and verifies downloaded packages again before showing review.

### 4. Publisher ids are immutable reverse-domain names

Same rule as the manifest `publisher` field. First accepted PR owns the id.
Later PRs may rotate keys, add plugin ids, or revoke; they may not rename or
reassign the publisher id.

A registered plugin id must be the publisher id or a suffix of it
(`publisher` or `publisher.*`). CI checks this prefix and rejects duplicate extension IDs across the index. Maintainers must also
check overlapping claims across publishers during review. The host does not yet
require that prefix in `validate_manifest`; package identity remains the
signed manifest. Do not treat the allow-list as a capability grant.

### 5. Keys and revocation use the host snapshot model

Each publisher lists one or more Ed25519 keys (`keyId`, `publicKey`). Rotation
adds a key; old keys remain valid until revoked. Key revocation matches the
signing **public key**, not `keyId` alone. The index may also list revoked
package digests and plugin identities. Publisher-wide key revocation is an
entry with publisher and no public key.

A valid local signature from an unregistered publisher is shown as signed
with unconfirmed identity. The user can review and install the file.
Refreshing unrelated publisher keys leaves this review and installed code
usable on restart. A signature claiming a registered publisher must match
one of that publisher’s pinned keys. Invalid signatures and revoked keys,
package IDs, versions or digests are rejected in either workflow.

Unsigned local files require explicit consent. Discover downloads always
require a registered signature and an exact match to the selected listing.
If the trust status changes between review and install, review again.

### 6. GitHub Pages distributes the snapshots

The app fetches HTTPS resources from the Pages origin as it would from any
other host. Compromise or downtime of Pages must not grant extra authority and
must not block local packages. The current host uses the Pages URLs above.
Tagged or commit-pinned snapshots remain an option for a future release.

The [registry ruleset](https://github.com/daena-archive/plugin-registry/rules/30136623)
requires a pull request, one independent approval and the GitHub Actions
`validate` check against up-to-date `main`. New commits dismiss stale
reviews. No bypasses, force pushes or branch deletion are allowed.
Only `main` can deploy to the Pages environment. Git history records
identity changes and revocations. See [operations](../plans/extensions.md#e7-operations)
for verification and recovery.

### 7. Review is human and host-owned

Registry maintainers review PRs for identity, keys, and source repo
ownership. They do not review plugin capabilities as an authorization step;
the host still computes `review_manifest` (publisher, digest, signature, trust
status, capabilities) from verified bytes. The host presents
that disclosure before installation. Enablement still requires
project-scoped grants.

A plugin cannot draw or phrase that disclosure.

### 8. The CLI produces keys and `signature.json`

Authoring uses `@daena-archive/plugin-cli`, not a Daena server:

- `daena-plugin keygen` writes an Ed25519 key pair and prints the Base64
  verifying key plus a `keyId` for `publisher.json`.
- `daena-plugin sign <archive> --key <path> [--key-id <id>]` adds
  `signature.json` (`algorithm: ed25519`, `publisher` from the manifest,
  `publicKey`, `keyId` if given, `digest`, `signature`) using the same
  digest rules as the host. The private key never leaves the author's
  machine.

The catalog omits unsigned releases. Local installation still allows them with explicit consent.

## Registry repository layout

Before opening a registration PR, run these commands from the
[registry checkout](https://github.com/daena-archive/plugin-registry) using Node 22 or newer.

```sh
npm ci --ignore-scripts
npm test
node scripts/compile.mjs --check
node scripts/compile.mjs
```

The tests use `zip` to generate signed fixtures with simulated GitHub
responses. Tests and `--check` work offline after dependency installation.
The last command contacts GitHub for registered repositories. An optional
`GITHUB_TOKEN` authenticates API requests. The `--trust-only` option works
without npm dependencies or network access. Keep signing keys, `.cache/`
and generated `dist/` files out of the PR.

The identity index uses these paths.

```text
publishers/<publisher-id>/publisher.json
revocations.json
.github/workflows/validate.yml
.github/workflows/publish.yml
```

CI on `main` generates:

```text
dist/trust.json
dist/catalog.json
dist/catalog-metadata.json
```

GitHub Pages publishes `dist/`. Unknown files under `publishers/` are ignored.
`publisher.json` is a registry-only schema (identity, source repo, plugin
allow-list). Unknown keys in it fail closed in CI. It is not a host type.

### `publishers/<id>/publisher.json`

Version 1 registrations continue to map every string in `plugins` to the
publisher’s `sourceRepo`. To migrate in one PR, change `schemaVersion` to 2,
remove the top-level `sourceRepo` and replace each string with an object
containing `id` and `sourceRepo`. Preserve the publisher ID, keys and plugin
IDs. Repository changes require a new control check. Both formats generate
the same version 1 trust and catalog files. Each repository’s GitHub Releases
feed is the only feed for its registered IDs.

Version 2 example

```json
{
  "schemaVersion": 2,
  "id": "com.example",
  "keys": [{ "keyId": "2026-02", "publicKey": "<base64-ed25519-32>" }],
  "plugins": [
    { "id": "com.example.genealogy", "sourceRepo": "https://github.com/example/family" },
    { "id": "com.example.routes", "sourceRepo": "https://github.com/example/routes" }
  ]
}
```

Legacy version 1 example

```json
{
  "schemaVersion": 1,
  "id": "com.example",
  "keys": [{ "keyId": "2026-02", "publicKey": "<base64-ed25519-32>" }],
  "sourceRepo": "https://github.com/example/daena-plugins",
  "plugins": ["com.example.genealogy"]
}
```

Rules:

- `id` must match the directory name and the manifest `publisher` those
  packages will use.
- `keys` must be non-empty at registration. Each `publicKey` is a 32-byte
  Ed25519 verifying key, standard Base64.
- `sourceRepo` is an https GitHub repository URL the publisher controls.
- `plugins` is the allow-list of package ids this publisher may list. It is
  not a capability list.

Display names, homepages, and blurbs belong in `catalog.json` if at all. They
are not trust inputs.

### `revocations.json`

```json
{
  "schemaVersion": 1,
  "keys": [
    {
      "publisher": "com.example",
      "keyId": "2026-01",
      "publicKey": "<base64-ed25519-32>"
    }
  ],
  "digests": [],
  "packages": []
}
```

Same fields as host `RevocationList`. A key revocation without `publicKey` is
rejected unless it is publisher-wide (no `keyId` either).

### Compiled `trust.json`

CI maps the index into the host `TrustSnapshot` shape (`deny_unknown_fields`):

```json
{
  "schemaVersion": 1,
  "publishers": {
    "com.example": {
      "keys": [{ "keyId": "2026-02", "publicKey": "<base64-ed25519-32>" }]
    }
  },
  "revocations": { "keys": [], "digests": [], "packages": [] }
}
```

Only `id` → `publishers[id].keys` is copied from each `publisher.json`.
`sourceRepo` and `plugins` stay in the index; they must not appear
in `trust.json`. Copy `revocations.json` into `revocations`. The compiled file
must stay under the host size limit (256 KiB). Registry refresh downloads this
file over HTTPS, replaces `plugins/trust.json` atomically, then uses the same
verify path.

## Publisher workflow

1. `daena-plugin keygen`. Keep the signing key offline. Publish only the
   verifying key.
2. Open a PR adding `publishers/<id>/publisher.json`.
3. Provide [identity proof](#identity-proof) and show control of each new or changed repository.
4. After merge, `daena-plugin package` then `daena-plugin sign`, and attach
   the `.daenaplugin` to a GitHub Release on `sourceRepo`.
5. To rotate, PR an additional key; keep the previous key until clients have
   moved, then PR a revocation of the old **public key**.
6. To stop a package, PR its digest and/or plugin id into `revocations.json`.

CI rejects unknown fields, empty or invalid IDs, invalid keys, duplicate
key IDs, extension ID collisions, IDs outside the publisher’s namespace,
invalid repository URLs and unsupported schemas. Publisher records support
versions 1 and 2. Revocations and the three generated documents use version 1.

## Identity proof

Accept one of:

- GitHub: `sourceRepo` is under the PR author's user or org, and the PR is
  opened from that account; or
- Domain: for a reverse-domain id `com.example`, a file at
  `https://example.com/.well-known/daena-plugin-publisher` whose body is the
  publisher id and verifying key fingerprint. GitHub-only ids (`com.github.*`)
  use the GitHub proof, not DNS.

Do not treat email, social bios, or unsigned README claims as proof. Squatted
ids are not reassigned; contact is a revocation and a new id.

## Host behavior

**Discover** reads the saved catalog without contacting GitHub by default.
On the first visit, **Browse extensions** fetches the catalog. **Refresh
catalog** checks for changes later. After a failed request, **Try again**
works immediately, even when automatic refresh is enabled.

**Automatically refresh the catalog** is off by default. The preference
applies across projects in this desktop profile. Enabling it or opening
Discover while it is enabled checks GitHub if the catalog is missing or
at least 24 hours old. An automatic attempt, including a failed one, starts
a 24-hour wait before another automatic attempt. Opening Installed or
Updates does not trigger a request. Turning the switch off preserves the
saved catalog. Refreshing never installs or upgrades an extension.

For either kind of refresh, the desktop host performs these steps.

1. Fetch `trust.json` over HTTPS.
2. Parse with `TrustSnapshot::from_bytes` (size limit, schema 1, fail closed).
3. Replace `plugins/trust.json` atomically.
4. Validate `catalog.json` before replacing the saved catalog. A failed
   refresh keeps the prior listings and the time they were saved. The new
   trust policy still applies. Missing or invalid companion metadata leaves
   the base catalog usable.
5. Before review, fetch only a listed `.daenaplugin` URL over HTTPS from
   GitHub, including GitHub release asset redirects. Require a signature
   from a currently registered key and a matching digest, ID, publisher and
   version. Show the [installation review](PLUGIN_PLATFORM.md#12-user-experience-and-administration)
   used for local files. Discard the temporary download on cancellation or
   after installation.

Discover distinguishes a saved catalog from a successful empty refresh.
It links to the source repository and exact tag. When the API requirement
is known to be incompatible, the listing explains which API the release
requires. Missing compatibility metadata defers this check to download.
The host always checks the actual manifest.

When a trust refresh fails, the last good snapshot remains in use. With no
pinned keys the host can still verify local signatures and accept unsigned
files with consent. Catalog downloads require a matching publisher key
before review.

The desktop host owns registry refresh. It runs without a plugin webview,
plugin code or `network:<origin>` grant. Refresh grants no capabilities.

## Discovery catalog

The strict version 1 catalog is limited to 1 MiB. This example shows one listing.

```json
{
  "schemaVersion": 1,
  "plugins": [
    {
      "id": "com.example.genealogy",
      "publisher": "com.example",
      "name": "Genealogy",
      "version": "1.2.0",
      "digest": "<hex>",
      "artifactUrl": "https://github.com/example/daena-plugins/releases/download/genealogy-1.2.0/genealogy.daenaplugin"
    }
  ]
}
```

The digest is the 64-character hex Daena package digest computed over
canonical archive contents. GitHub’s SHA-256 of the compressed asset, when
available, provides an additional transport check. Both the collector and
new desktop downloads require a package digest. Older readers can parse
the original version 1 fields unchanged. Removing a listing never revokes
an installed package. Use `trust.json` for revocation.

### Release metadata and ranking

The companion file is limited to 4 MiB. Timestamps are Unix seconds.
Every row must match the catalog by ID, version and digest before the
desktop uses it. This example uses an illustrative digest and counts.

```json
{
  "schemaVersion": 1,
  "generatedAt": 1797860000,
  "plugins": [{
    "id": "com.example.genealogy",
    "version": "1.2.0",
    "digest": "<hex>",
    "hostApi": ">=1.0.0 <2.0.0",
    "releaseNotes": "Adds a family tree.",
    "observedAt": 1797860000,
    "downloads": 23,
    "downloadsAsOf": 1797860000
  }]
}
```

The collector caches verified package details for unchanged GitHub assets
and rechecks eligibility against each new index. It sums cumulative
[GitHub asset counters](https://docs.github.com/en/rest/releases/assets#get-a-release-asset)
across eligible stable versions once per repository and asset ID. It
recomputes totals every run. Removed and revoked assets can reduce totals.
A missing counter or incomplete scan gives an unknown count. A previously
verified release can retain its original observation time during an outage.
If discovery fails entirely, the workflow can deploy trust alone and report
the error. Clients keep their last valid catalog.

**Most downloaded** sorts known totals in descending order, breaking ties
by name and ID, with unknown counts last. **Name A–Z** ignores the count.
Downloads include updates, retries and automation. They cannot measure
installs or active users. Daena sends no installation reports.

## Transparency

- Every identity and revocation change is a reviewed git commit.
- Pages publishes the compiled snapshot from `main`.
- **Extensions** shows publisher, digest, signed/unsigned and trust
  status from `review_manifest`.
- The registry does not attest code quality, security of plugin logic, or
  fitness for a project.

## Rejected alternatives

- **Daena-operated API or account service.** A server would become an
  availability and authorization dependency. Deferred and unnecessary.
- **Central PRs for every version (Homebrew formula bumps).** Too much review
  load; identity and artifacts would stay coupled.
- **Git LFS / repo-stored zips in the index.** Hits size limits and mixes
  identity history with large binaries.
- **Trusting Pages or GitHub Release “latest” as authorization.** Mutable
  pointers. Verify bytes.
- **Single key per publisher.** Host already supports rotation.
- **Revocation by `keyId` only.** A package can omit `keyId`; public key is
  the key identity.
- **Plugin-supplied marketplace UI.** Host chrome only.

Work still outside this repository is in [E7 operations](../plans/extensions.md#e7-operations).
