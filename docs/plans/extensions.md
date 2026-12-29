# Extension rollout and desktop qualification

Finish [E7](#e7-operations) before general registration. For
[E8](#e8--qualify-the-desktop-release), record packaged results separately
for macOS, Windows and Linux. Keep [Writing](writing-isolation.md) and
[other bundled views](#bundled-webviews) in the desktop pass. Use the
[platform contract](../plugins/PLUGIN_PLATFORM.md), [SDK guide](../plugins/PLUGIN_SDK.md),
[registry design](../plugins/PLUGIN_REGISTRY.md) and
[authorization boundary](../adr/0001-plugin-platform-boundary.md).

## E7 operations

Use the [registry checkout](https://github.com/daena-archive/plugin-registry)
for both checks. Keep publisher identity, keys and
[repository ownership](../plugins/PLUGIN_REGISTRY.md#identity-proof)
under human review.

- Observe a production `schedule` event. Verify the deployment and cache
  restore, compare eligible cumulative GitHub counters to the published
  metadata at observation time, and confirm no registration change.
  Manual deployments and the disposable rehearsal do not close this check.
- Land the independently staged trust artifact, cache statistics, policy
  audit and review checklist through the protected registry PR process.
  Verify the effective settings and the first deployment after merge.
  Run `npm run check:operations` from that checkout with administration
  visibility. Check required reviewers, stale approvals, validation against
  current main, bypasses, force pushes, deletion and Pages restrictions.
  Confirm who can approve a maintainer's own PR under the effective rules.

When publication or desktop refresh changes, repeat the outage drill in
a disposable repository with a synthetic publisher. Verify signed 1.0.0
reaches review, revoke it, interrupt discovery with HTTP 503 and leave
partial collector output. Trust must deploy independently. Check that
the cached listing retains its timestamp and the download is refused.
Restore discovery with signed 1.1.0. Verify cache reuse, exclusion of the
revoked asset and registered-publisher review of the replacement.

## E8 — Qualify the desktop release

Test the Windows installer and Linux AppImage on both x86_64 and ARM64 using the
[release workflow](../../.github/workflows/release.yml). Repeat [E1](#reference-extension--continuity-tracker) and
[E5](#e4-and-e5--catalog-and-live-updates) with a clean profile and two disposable projects. Exercise the native
picker, webview teardown and recovery with networking disabled as well
as the live catalog online. On Apple Silicon Macs, finish the accessibility checks
with the shipping configuration and the outstanding E6 interruptions.
Block sign-off on lost or misdirected edits, access or isolation errors,
crashes and blocked workflows.

### Packaged recovery and installation

- Rebuild without `.daena/` or the selected package. Reinstall the required
  version and confirm issue text, links and relationships survive. Check
  no grants or recovery drafts transfer to a separate restored copy.
- Test [extension backups](../storage/STORAGE.md#extension-backups).
  Reject a tampered copy. Restore pre-migration 1.1.0 and pre-deletion
  1.2.0 separately, including a byte-identical attachment. Leave the
  source project and later edits untouched.
- **Installation feedback (P1)** Require Tracker 1.1.0. Install 1.2.0
  first and verify the notice and disabled switch name the required
  version. Reverse the order. Keep 1.1.0 active until an approved update.
- **Project moves (P1)** Rename the project and disable Tracker. Cancel
  removal and verify the usage record remains. Restore the folder during
  confirmation or keep a closed project using 1.1.0. Both must block
  removal. Confirming a missing location must preserve 1.2.0 and issues.
- **Bundled deletion (P1)** Delete Timeline data. Check it stays disabled
  after restart and a clean rebuild without rerunning migrations.
- **Missing extensions (P2)** Check the ID and exact version. A different
  cached version cannot substitute. Cancel review and verify focus return.
  Install the exact file and grant read access to recover the saved issue.

### Bundled webviews

Run the [Writing checks](writing-isolation.md) and verify placement on
Windows and Linux in windowed and full-screen modes. Open Chronology
with a dated event and World graph with linked entries. Check Back and
Show on map. Open Language, switch panes, follow links, insert an image
and try leaving with unsaved edits. Create a manuscript, type, switch
tabs and reopen. Check rendering, focus, saved text and overlay placement
after opening and dismissing a rail menu over each view. Include a
focused input inside an editor dialog when testing departure.

Defer further bundled UI moves until the [isolation requirements](../plugins/PLUGIN_PLATFORM.md#2-runtime-isolation)
and native checks can be met for each surface.

### E8 automated coverage

Record fresh manifest, RPC and archive fuzz runs with revision and budget
separately from corpus replay. Include the bundled Maps canvas schema.
Race 32 Language reloads against two views. An authorized call can finish,
but each old session must be revoked while its replacement and sibling
remain active. Check rejection at full service capacity and exercise
sustained disablement, project close and shutdown under load.

Audit manifest validation, package trust, grants, namespaces, dependency
resolution, event backpressure, service deadlines, WASM limits, migrations
and rollback. Before sign-off, map each capability to Rust allow and deny
cases, check archive limits,
links and collisions, and verify post-commit event ordering and cleanup
after process failure. Round-trip projects with installed, missing, disabled
and newer extensions. Keep these checks separate from SDK conformance and
the catalog fixtures for tied, zero and unknown download counts.

Run focused Rust host and API tests and SDK checks, then
`rtk deno task test:plugins` for cross-package coverage. Record the
platform, result and any open defects against the
[release requirements](../plugins/PLUGIN_PLATFORM.md#test-and-release-requirements).

## Cross-platform acceptance scenarios

### Reference extension — Continuity Tracker

For E1, use the [standalone workspace](https://github.com/daena-archive/continuity-tracker)
with the public SDK, CLI and test host. Keep locally signed example
records separate from the registered publisher's records.

A writer notices that Mara crosses a bridge in a chapter set after its
destruction. They want to keep writing now and resolve the contradiction
during revision.

1. Open the tracker from the workspace, find Mara and the bridge by name,
   distinguish similarly named entries and link both to one issue. Record
   the conflicting passages as a short note and mark it **Open**.
2. Return after restarting Daena. Filter open issues by linked entry, edit
   the note, mark it **Resolved** and reopen it if the story changes.
3. Rename the bridge in Lore. The tracker should show the new name. If the
   entry disappears, retain the note and offer to relink or remove the
   reference. Never silently attach it to another entry with the same name.
4. Try editing the same issue in two views. Keep the draft on a conflicting
   save and let the writer compare or reload before retrying. A failed save
   must remain visible when navigating away.

Verify project-wide `entity.read` and extension-only `record.read:self`
and `record.write:self`. Use 1.0.0 and 1.1.0 to check the added
`relationship.read` grant. Test a separate incompatible migration.

| Exercise                                      | Required outcome                                                                                                                                         |
| --------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Build, package, sign and review               | A clean external workspace produces an installable archive. Cancel leaves no installed version. An unsigned local file requires explicit consent.        |
| Enable in project A, switch to B and restart  | Code is installed for the profile. Grants, issues and enablement stay with A. B shows none of A's data.                                                  |
| Deny permissions, disable or interrupt a save | Explain the consequence and recovery action. Preserve drafts where possible and never report a failed save as successful.                                |
| Update, roll back and recover                 | Show new access and migration requirements before consent. Restore a compatible version or explain why rollback is blocked. Verify recovery from backup. |
| Remove and reinstall                          | Respect use by other projects. Uninstall preserves issues. Deleting project data requires separate confirmation and backup.                              |
| Work offline                                  | Local installation and previously enabled extensions work without GitHub.                                                                                |

### E2 and E3 · Tooling and accessibility

- For tooling releases, check all three npm tarballs together. Follow
  the [author guide](../plugins/PLUGIN_SDK.md#2-install-the-authoring-tools)
  in a clean external workspace. Rebuild the starter and Tracker from
  registry packages, sign, install, update and remove them.
- Check Installed filters, Discover, Updates and Manage by keyboard.
  Test registered, unknown, unsigned, revoked, invalid and data-only
  packages. Verify the visible warning explains access and risk,
  defaults to Cancel and separates installation from project grants.
  Cancel must preserve local archives and remove temporary downloads.
- Verify spoken dialog names, repeated actions, status and error
  announcements, focus containment and return, Escape, contrast and
  non-color cues. Include long names, narrow windows and 200% full-window
  zoom. Run affected frontend checks, type checks and `rtk deno task build`.

### E4 and E5 · Catalog and live updates

- Retain fixtures for both registration formats, shared repositories,
  multiple versions, pagination, ties, zero and unknown counts, rate
  limits, revocation and an empty catalog. Verify cumulative counts across
  repeated refreshes, cache fallback and strict v1 compatibility.
  Compare live ordering once another publisher registers.
- On Windows and Linux, verify the tagged releases, source links, notes,
  ranking, digest and registered-key warning. Cancel once, install, enable
  in one project and restart. Check discovery of the next release without
  a registration change. Decline then approve expanded permissions, roll
  back, remove and reinstall. Ensure the other project's selection and
  saved records remain independent.

### E6 · Interrupted edits and local packages

Use [draft recovery](../plugins/PLUGIN_PLATFORM.md#local-recovery-copies)
with Tracker 1.2.0 or later and a host supporting `drafts@1`. Use the
same database and package to recover a confirmed local copy. Test closure
while a copy is pending and abrupt termination during a project write.
Forced shutdown must never depend on an extension response.

- Revoke write access, edit, fail to save and close the view. Reopen the
  project, recover the draft, restore access and retry. Verify a second
  project and concurrent views cannot overwrite the first draft. Check
  conflict comparison, discard, permission withdrawal and data deletion.
- Interrupt a save on either side of commit. Reopen to one committed change
  or a recoverable edit. A retry must never create another issue.
- Review a signed local package from an unregistered publisher before and
  after refreshing Discover. Install, restart and reopen it. Verify the
  unconfirmed signer warning, reject mismatched registered keys and
  revocations, and require a registered key for catalog downloads.

Repeat with two views editing the same recovered draft. Preserve both
versions through close. Saving one must expose the conflict in the other.
Discard only the selected draft. Also test withdrawn read access, confirmed
data deletion and upgrades after a denied save.

## Proposed keyboard shortcuts

Follow [K2 and K3](keyboard-shortcuts.md#k2-extension-commands) after the
application shortcuts are configurable. Review command eligibility, project
grants and consent for changing a Daena binding before extending the manifest.

## Deferred decisions

Use the [platform limits](../plugins/PLUGIN_PLATFORM.md#platform-limits)
as the default. The following proposals have no scheduled phase.

- **Additional access.** Require an ADR, compatibility review and denial
  tests before granting any new authority. A network proposal must address
  brokered, origin-scoped HTTPS, rate limits and separate grants. Review
  clipboard read and write independently. Keep WASI imports denied until a
  capability model and isolation tests cover them. Native extensions and
  private plugin databases remain outside the supported model.
- **Other runtimes.** Cloud execution, sync, headless automation and mobile
  or web targets require an explicit use case. Preserve project scope, the
  same broker, non-interactive consent and target compatibility. Verify
  refusal on unsupported hosts before extending the manifest.
- **Services and events.** Before supporting multiple providers per major
  version or durable queues, define selection, ordering and replay. Verify
  revocation across restarts. Further bundled UI isolation requires the
  [packaged webview checks](#bundled-webviews).
- **Theme scope.** Keep a single explicit color pack. Revisit stacking,
  fonts, images, geometry or motion only with accessibility, fallback and
  isolation tests. Installation must never apply a pack without consent.
- **Successful install counts.** If required, first define whether to count
  first installs, reinstalls, updates or active profiles. A static GitHub
  registry receives no completion signal. A separate opt-in reporting
  service could accept post-success events, aggregate them and publish totals
  to Pages. Decide consent, minimization, retention, duplicate handling and
  abuse controls first. Test offline operation and opt-out, exclude failed
  and cancelled installs, and label partial coverage. E4 sends no install
  reports.
- **Accounts, reviews, ratings, payments and automatic installation.**
  Revisit only with concrete demand, moderation capacity and an explicit
  consent model. None is required for E5.
