# Extensions roadmap

The goal is for an independent developer to publish a useful extension and
for a writer to discover it, understand its access, use it across editing
sessions and remove it without losing work. E1 has macOS results and open
checks. E2 has local tooling and desktop evidence. E3–E5 have macOS
results from the live GitHub registry. E6 covers reliability, E7 covers
registry operations and E8 covers release qualification.

The [platform contract](../plugins/PLUGIN_PLATFORM.md), [SDK guide](../plugins/PLUGIN_SDK.md),
[registry design](../plugins/PLUGIN_REGISTRY.md) and
[authorization boundary](../adr/0001-plugin-platform-boundary.md) govern current
behavior. Keep the [bundled webview](plugin-isolation.md) and
[Writing](writing-isolation.md) checks open independently. Record accepted
behavior in the relevant domain document as each phase ships.

## E1 — Verify the lifecycle and fix blockers

Start with local packages and disposable projects. This phase can proceed
without a populated registry. Keep the [existing examples](../../examples/plugins/README.md)
as focused demonstrations. Ink Tools already saves scratch notes. The
reference extension should test what happens when a writer relies on other
parts of Daena and returns to unfinished work.

### Reference extension — Continuity Tracker

The [standalone reference workspace](https://github.com/daena-archive/continuity-tracker)
is `../continuity-tracker` relative to Daena. It uses version `0.3.0` of the
SDK, CLI and test host from npm and has its own build and tests. E1 used an example
publisher and a local key. The [published versions](#e5--prove-the-complete-publishing-and-installation-flow)
use a separate registered identity and cannot access the example ID’s records.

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

Build a small sandboxed view outside the monorepo using the public SDK and
CLI. Store issue text, status and stable entity IDs in extension-owned
project records. Start with `entity.read`, `record.read:self` and
`record.write:self`. Explain that entity access covers the project even
when the user links only two entries. Keep edits to source entries out of
scope. If the public SDK cannot support a step, record the missing operation,
the impact on the writer and a reproducible test. Avoid private shell APIs.

Use a second release to add a relationship view that explains how linked
entries are connected. Request `relationship.read` only then. Test declining
the update and continuing with the old version. Use a separate migration
fixture to exercise incompatible data and backup recovery.

### Verification and fixes

| Exercise                                      | Required outcome                                                                                                                                         |
| --------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Build, package, sign and review               | A clean external workspace produces an installable archive. Cancel leaves no installed version. An unsigned local file requires explicit consent.        |
| Enable in project A, switch to B and restart  | Code is installed for the profile. Grants, issues and enablement stay with A. B shows none of A's data.                                                  |
| Deny permissions, disable or interrupt a save | Explain the consequence and recovery action. Preserve drafts where possible and never report a failed save as successful.                                |
| Update, roll back and recover                 | Show new access and migration requirements before consent. Restore a compatible version or explain why rollback is blocked. Verify recovery from backup. |
| Remove and reinstall                          | Respect use by other projects. Uninstall preserves issues. Deleting project data requires separate confirmation and backup.                              |
| Work offline                                  | Local installation and previously enabled extensions work without GitHub.                                                                                |

Prioritize lost or misdirected edits, permission or project isolation errors,
crashes and blocked workflows. For each confirmed defect, capture the steps,
expected outcome and a regression test. Run focused Rust host/API and SDK
checks first, then `rtk deno task test:plugins` for cross-package coverage.
Exercise the actual Tauri app and plugin webview. Record platform, result
and outstanding checks against the [release requirements](../plugins/PLUGIN_PLATFORM.md#test-and-release-requirements).
E1 exits when no known substantial lifecycle defect remains and the scenarios
above have evidence. Keep untested platforms explicit.

### Desktop evidence and remaining checks

The following checks used disposable projects in a separate macOS Tauri
profile. The normal Extensions screen, native file picker and sidebar covered
installation, enablement, updates and rollback. Additional checks used
desktop commands and live plugin webviews to control grants, concurrent
edits and recovery.

- **Package and open a view.** The CLI now accepts project record
  declarations and generates a sandboxed renderer for UI views. The pack
  and CLI tests cover both omissions. Cancelling review left no installation.
  The host refused an unsigned archive without consent. Installing the signed
  1.0.0 archive left the tracker disabled until enabled in project A.
- **Switch projects and restart.** Project B stayed disabled without A's
  grants. A retained its selection and issues after restart. The desktop
  regression test checks default enablement before and after project sync.
  With the manifest installed, rebuilding from a clean checkpoint without
  `.daena/` recovered the issues without transferring local grants.
- **Edit and recover.** Two entries named Mara remained distinguishable.
  Refresh showed renames and missing links without changing the note.
  Relinking, filtering, resolving and reopening worked. A competing save
  showed the saved version alongside the draft. Removing write access left
  the failed draft editable and retry succeeded after access was restored.
- **Change versions.** Declining the 1.1.0 update kept 1.0.0 active.
  Accepting it showed relationships between linked entries. After editing
  both an issue and unrelated project content, rolling back preserved both
  edits and removed the extra grant. The host regression test checks grant
  removal and rejects incompatible data. A separate migration fixture
  advanced data from 0 to 1, blocked rollback and allowed recovery of the
  original issue and version from backup in a separate project.
- **Remove code or data.** Another project's use blocked uninstall.
  Disabling, uninstalling and reinstalling preserved issues. Incorrect
  deletion confirmation was refused. Confirmed deletion created a backup
  and removed the tracker records.

**Remaining checks.** [E6](#e6--protect-drafts-and-local-installation)
covers losing in-memory edits on navigation, write denial, forced shutdown
and interrupted saves. Local packages worked without registry access while
the machine was online. [E8](#e8--qualify-the-desktop-release) covers
network-disabled installation and restart and the native picker, webview
teardown and backup recovery on Windows and Linux.

## E2 — Bring author tooling and documentation into agreement

The [author guide](../plugins/PLUGIN_SDK.md#2-install-the-authoring-tools)
covers a clean external setup, the read-only starter, project records,
conflicting saves, signing, installation, publication, updates and removal.
The [developer guide](../../README.DEV.md#extension-development) and
[examples](../../examples/plugins/README.md) cover regeneration and checks
inside the checkout. Retain public plugin identifiers and use **Extensions**
for the management screen.

**Local acceptance.** The packed SDK, CLI and test host worked in an
external project. The generated starter refreshed entries with identical
names in a macOS Tauri webview. The second release wrote and revised a
project issue and displayed the linked relationship. Declining new grants
kept the previous version active. Compatible rollback removed the added
grants, and disabling allowed code removal. The example archives, contract
fixtures, plugin suite, type checks and frontend build passed.

**Registry handoff.** The [registry repository](../plugins/PLUGIN_REGISTRY.md#registry-repository-layout)
owns the compiler and its output tests. The [operations checklist](plugin-registry.md)
tracks remaining publication and policy checks. Cross-platform lifecycle
checks remain in E1.

**npm distribution.** The [author guide](../plugins/PLUGIN_SDK.md#2-install-the-authoring-tools)
uses version `0.3.0` of the SDK, CLI and test host. The CLI and test host pin
that SDK version so record and relationship helpers, signing, scaffolding
and test behavior agree. For future releases, check the three npm tarballs
together, then reproduce the tracker’s build from a clean registry install.

## E3 — Make Extensions accessible and understandable

The [administration contract](../plugins/PLUGIN_PLATFORM.md#12-user-experience-and-administration)
defines the desktop behavior. Keep the multi-extension discovery fixtures
for ranking, missing counts and compatibility cases absent from the live feed.

| Surface   | What the user should be able to do                                                                                                                                                                             |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Installed | Search and filter by state and origin. Distinguish included code, profile installation and enablement in this project. Keep **Install from file** available offline.                                           |
| Discover  | Browse community extensions, sort by downloads or name, check compatibility, see source and release links and identify already installed versions. Distinguish empty, loading, cached and unavailable results. |
| Updates   | Compare versions, read release notes, review permission changes and migrations, then choose when to update. Explain rollback limits before proceeding.                                                         |
| Manage    | Inspect permissions, versions, dependencies and failures. Offer retry where possible. Separate uninstalling code from deleting this project's data and explain what each preserves.                            |

### Third-party installation warning

Daena owns the review dialog for both file and catalog installs. Display it
before installing third-party code, including signed packages. Use verified
package details for identity, version, signature status, digest and requested
access. Keep the warning visible without expanding technical details.
For the first release of the reference extension signed with a registered
publisher key, the dialog could read as follows.

> **Do you trust the publisher of Continuity Tracker?**
>
> Only install this extension if you trust its publisher. Daena verified
> that the package was signed with the publisher's registered key. This
> does not guarantee that the code is safe.
>
> Daena runs extension code in isolation. It has no direct access to your
> files, system commands or the internet. Daena checks requests against the
> permissions you grant for each project.
>
> If enabled, Continuity Tracker can read entries throughout this project,
> including unpublished details. It can change or delete its own issue notes.
> A bug or deliberate misuse of these permissions could expose private
> details on screen or erase your notes.
>
> Installing adds the extension to Daena. You choose separately whether to
> enable it in this project.

Show the publisher next to the title. Describe the actual access requested
by each package in plain language, including writes to shared project data
when applicable. Distinguish a known publisher key from an unrecognized
signing key. For an unknown key, explain that Daena cannot confirm who
signed the package. For an unsigned file, explicitly say Daena cannot verify the
publisher and label the action **Install unsigned extension**. Reject revoked
or invalid packages. For data-only packages, describe the content and when
it takes effect, including the separate choice to apply a theme.

Default focus to **Cancel**. Use **Install extension** for signed code.
Keep project permission approval separate. On updates, highlight changed
access and require renewed consent when grants expand. Neither popularity
nor a catalog listing may suppress review.

**Exit check.** Complete discovery, review, cancellation, installation,
enablement, update and removal by keyboard in the desktop app. Check screen
reader names for dialogs, close controls and repeated actions, visible focus,
focus containment and return, Escape, announced status changes, contrast,
non-color cues, long names, narrow windows and 200% zoom. Confirm cancellation
leaves local files intact and discards temporary downloads. Run affected
frontend tests, type checks and `rtk deno task build`.

### E3 desktop evidence and remaining checks

- In an isolated macOS profile, the Crossing Notes file workflow covered
  cancellation, installation, project grants, version comparison, approval
  of new permissions, disablement and removal of both versions. Continuity
  Tracker covered cancelling an upgrade and the unsigned-file warning.
- The native accessibility tree exposed dialog titles and named actions.
  Keyboard checks covered Cancel, Tab, Escape and focus return, including
  when the triggering version disappeared. The review left local archives
  intact and removed the temporary catalog fixture after cancellation.
- A saved catalog fixture exercised download and name sorting, unknown
  counts, incompatible and installed versions, release notes and a long
  unbroken name. A 200% panel zoom check covered narrow layout and focus.
- See [E8](#e8--qualify-the-desktop-release) for full-window zoom, spoken
  announcements and remaining platform checks. E5 covers discovery,
  registered-key review and updates against published releases.

## E4 — Publish a useful GitHub registry

The [registry repository](https://github.com/daena-archive/plugin-registry)
contains the collector and Pages workflows. The [registry contract](../plugins/PLUGIN_REGISTRY.md)
defines registration, release tags, signed downloads, snapshots and ranking.
The [operations checklist](plugin-registry.md) covers live publication.
An empty catalog remains valid when no release qualifies.

1. **Registration.** Review a PR for each new extension, publisher or change
   of ownership details. Verify repository control, publisher keys and unique
   allowed IDs. Support one source repository and release feed per extension
   so one publisher can maintain multiple repositories. Specify migration
   from the current publisher-level `sourceRepo` before changing the schema.
2. **Discovery.** Run GitHub Actions after merge, on a schedule and on demand.
   Discover stable releases from registered repositories without requiring a
   PR for each version. Resolve the exact tagged release and asset links.
   Check the signed package against the registered publisher, extension ID,
   version, key and revocations. Generate the Daena package digest using the
   host's rules. Omit ineligible releases and explain failures to maintainers.
3. **Publication.** Publish trust and discovery through Pages. Keep version 1
   readable by existing clients, which reject unknown fields. Publish richer
   metadata through a versioned companion file keyed by extension ID and
   version, or agree on a versioned catalog migration before rollout.
4. **Desktop.** Show compatible releases, verify downloaded bytes against the
   listing and current trust policy, then use E3 review. Keep the last valid
   catalog on refresh failure and indicate its age. A discovery failure must
   not delay revocations or block local installation.

### Ranking community extensions

Discover defaults to **Most downloaded**. GitHub exposes
[`download_count` for each release asset](https://docs.github.com/en/rest/releases/assets#get-a-release-asset).
It records downloads, including retries, updates and automated downloads.
A user can cancel after download or install a local copy without downloading
from GitHub. These counts cannot establish successful installations, unique
users or active usage.

- During registry refresh, paginate [published releases](https://docs.github.com/en/rest/releases/releases#list-releases)
  and their assets. Sum counts for eligible signed `.daenaplugin` assets
  across stable versions of each listed extension, once per repository and
  asset ID. Exclude unrelated files, other extensions in the same repository,
  prereleases and revoked releases. Cache verification results for unchanged
  assets so the collector avoids repeatedly downloading packages itself.
- Recompute totals from cumulative counters each run. Never add a new
  snapshot to the previous total. Removed assets can reduce totals. Publish
  the count and observation time as optional discovery metadata. On incomplete
  results, retain the last complete value with its timestamp or show unknown.
- Sort descending, then by name and ID, with unknown counts last. Offer
  alphabetical sorting. Label the number **GitHub downloads** and explain
  that it includes updates. Keep ranking independent of trust and permissions.

**Exit check.** Use fixtures covering two extensions in one repository,
multiple versions, repeated refreshes, pagination, equal counts, missing
counts, rate limits, revocation and an empty registry. Verify a known total
and order, old-client compatibility, cached browsing and a real signed
release through the desktop review flow.

### Verification and remaining rollout

Local fixtures exercise both registration formats, shared repositories,
pagination, updates to cumulative counts, ties, missing data, rate limits,
revocations and an empty index. A strict v1 reader accepted the generated
catalog. A failed catalog refresh preserved the saved timestamp and listings
while applying the new trust snapshot.

In an isolated macOS desktop build, simulated GitHub responses supplied
real CLI-signed archives. Discover ranked Continuity Tracker first with
23 fixture downloads (8 + 15), then Crossing Notes with 4. Release notes
opened, the registered-key warning appeared for Crossing Notes and
cancellation discarded the temporary download.

The deployed registry published an empty catalog before registration,
then a matching trust snapshot, catalog and metadata after the reviewed PR.
See E5 for the desktop release checks and the [operations checklist](plugin-registry.md)
for branch protection, scheduled publication and outage testing.

## E5 — Prove the complete publishing and installation flow

Publish the reference extension from a standalone repository through the
normal registration PR and a tagged GitHub Release. From a clean Daena
profile, discover it, check its ranking and links, cancel once, then install
and use it in two disposable projects. Repeat E1 with saved issues. Publish
the second version without a registry PR and verify discovery, declined and
accepted permission changes, recovery and removal. Record remaining platform
gaps and fix blocking issues before declaring the flow ready.

### Live verification on macOS

The [registration PR](https://github.com/daena-archive/plugin-registry/pull/1)
registered `com.github.daena-archive.continuity` under the GitHub organization’s
publisher key. Both public assets matched the locally signed archives.
The second release needed no registration change. The original release tags
used vendored tools. A clean build with the published `0.2.0` packages
reproduced the manifest and all UI files byte for byte for both versions.
The tracker now uses the npm lockfile and requires no local tarballs.

- **Discover and install.** A clean Tauri profile fetched
  [v1.0.0](https://github.com/daena-archive/continuity-tracker/releases/tag/v1.0.0)
  from Pages and GitHub Releases. The sole listing appeared first in
  **Most downloaded** with source and tag links, compatibility and notes.
  Review identified the registered key and focused Cancel. Cancel returned
  focus to Review. Installation left the tracker disabled until enabled.
- **Save and update.** StoryA retained a two-entry issue after restart.
  Two entries named Mara had distinct IDs and the issue could be relinked.
  After [v1.1.0](https://github.com/daena-archive/continuity-tracker/releases/tag/v1.1.0)
  appeared, installing the package left 1.0.0 active. Declining the extra
  permission still allowed edits. Accepting showed the direct relationship.
  StoryB started disabled and empty, then saved a separate issue. Rollback
  in StoryA retained a resolution made in 1.1.0 and allowed reopening.
- **Remove and reinstall.** StoryB’s use blocked removing 1.1.0 from StoryA.
  Disabling and uninstalling 1.0.0 kept the records. Reinstalling that file
  left the newer installed version selected for enablement. The issue,
  links and note survived. Linked-entry and status filters worked.
- **Editing failures.** On a rebuilt copy, two live webviews detected a
  conflicting edit and preserved the second draft for comparison. Renaming
  and deleting an entry retained its ID and note. Removing write access
  left the failed edit recoverable in the open view. Retry succeeded when
  access was restored.
- **Recovery.** A portable copy rebuilt without `.daena/`. Restoring the
  pre-update backup through the desktop command recovered 1.0.0 and its
  issue. Neither copy inherited grants. E8 covers recovery through the
  desktop interface. A separate local migration fixture advanced the data version
  and blocked unsafe rollback. Restoring its pre-migration backup recovered
  1.1.0. Incorrect deletion confirmation failed. Confirmed deletion removed
  the tracker records and the backup restored them in another copy.

**Remaining checks.** Repeat the live flow on Windows and Linux. See E6 for
recovery and E8 for network-disabled checks. A single
live extension cannot demonstrate ordering among multiple publishers.
Use the E4 fixtures for that case and verify the order against live counts
once another publisher registers.

## E6 — Protect drafts and local installation

A writer who closes an extension after a failed save must be able to
recover the edit in the same project. Give sandboxed views a bounded,
host-managed recovery store independent of project writes. Preserve the
record ID, base revision and request ID across interruption. Make recovery
visible, distinguish it from a committed save and support explicit discard.
Never require a response from extension code before forced shutdown.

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

### E6 desktop evidence and remaining checks

The [recovery contract](../plugins/PLUGIN_PLATFORM.md#local-recovery-copies)
is opt-in for extension authors. [Continuity Tracker 1.2.0](https://github.com/daena-archive/continuity-tracker/releases/tag/v1.2.0)
uses the [published SDK 0.2.0 transport](../plugins/PLUGIN_SDK.md#recovering-unfinished-edits).
The current source uses the 0.3.0 draft helpers. Earlier Tracker releases
keep drafts in memory, as does 1.2.0 on hosts without `drafts@1`.
Wait for confirmation of the local copy before leaving. Recovery requires
the same project database and package.

- **macOS desktop.** A temporary signed build in an isolated Tauri profile
  retained a denied edit across webview destruction, project close and app
  restart. The second project showed no draft. Restoring write access and
  retrying produced one issue. Discard returned to the saved note.
  Confirmed data deletion cleared a separate project’s draft.
- **Interruption.** A test build paused before dispatch and after commit.
  Closing and reopening the project recovered the pending creation for
  retry and recognized the committed update without another write.
  Automated checks cover withdrawn read access.
- **Concurrent edits.** Two native views resumed the same draft and edited
  it differently. Both copies survived project close. Saving one and opening
  the other showed the conflict and both notes. Loading the saved version
  discarded only the selected draft.
- **Local trust.** The desktop reviewed an unregistered signature as
  unconfirmed before and after a live catalog refresh. The installed
  extension loaded on restart. A second unregistered local install worked
  with the populated snapshot. A registered publisher with the wrong key
  was refused. [Registry policy](../plugins/PLUGIN_REGISTRY.md#5-keys-and-revocation-use-the-host-snapshot-model)
  governs catalog downloads and revocation.

Repeat these checks in the packaged app under E8. Exercise closing during
an outstanding local copy and an abrupt process interruption during a
project write. The controlled pauses tested the two sides of commit.

## E7 — Enforce registry operations

The live registry requires independent review and validation and blocks
force pushes. A disposable GitHub Pages deployment verified revocation
during a discovery outage and recovery with a replacement release.
Before general registration, finish the [operations checklist](plugin-registry.md#remaining-checks),
including a scheduled deployment and comparison of cumulative downloads.
Keep publisher identity, keys and repository ownership under human review.

## E8 — Qualify the desktop release

After E6 and E7, repeat E1 and E5 on packaged builds for each supported
platform. Record results separately for macOS, Windows and Linux.

- Exercise the native picker, isolation, teardown, save interruption,
  upgrades, rollback and backup recovery. Install and restart offline
  with networking disabled.
- Complete the [E3 exit check](#e3-desktop-evidence-and-remaining-checks)
  with keyboard-only navigation, spoken screen reader output and 200%
  full-window zoom.
- Audit the [platform release requirements](../plugins/PLUGIN_PLATFORM.md#test-and-release-requirements),
  including fuzz and concurrency coverage. Keep multi-publisher sorting
  fixtures and check live ranking when a second publisher registers.

### E8 packaged checks

- **macOS on Apple silicon.** With outbound networking blocked, a clean
  profile rebuilt a checkpoint without the selected package. The native
  picker installed the newer build first. Reinstalling 1.1.0 and enabling
  it restored the issue, links and relationship. After upgrading to the
  local SDK 0.3.0 build, a denied save survived closing the view and
  restarting the app. Restoring write access and retrying left one issue
  and no pending draft. Discard, rollback and re-upgrade preserved the
  saved edit. A separate project restored from a recovery folder inherited
  no grants and shared no drafts.
- **Accessibility.** At 200% full-window zoom, keyboard focus reached the
  filters, switch and Manage controls. The test bundle enabled zoom shortcuts.
  VoiceOver read the trust dialog and actions. Check remaining status and
  error announcements and repeat with the shipping configuration.
- **Windows and Linux.** Packaged checks remain open on both. Repeat the
  checks with the Windows x64 installer and the Linux x86_64 AppImage from
  the [release workflow](../../.github/workflows/release.yml).

**Extension backup recovery.** On macOS, [Extension backups](../storage/STORAGE.md#extension-backups)
rejected an altered snapshot and opened an earlier copy without changing
the later note in the source. Recovery before a data migration restored
1.1.0 and both issue links without grants. After deleting Tracker data
and restarting, the pre-deletion copy restored 1.2.0, the issue and a
byte-identical attachment. The source stayed deleted. Repeat on the
remaining desktop platforms.

**Installation feedback.** In two fresh offline macOS profiles, the project
required Tracker 1.1.0. Installing 1.2.0 first named 1.1.0 in both the
notice and the disabled switch’s description. Installing 1.1.0 then
allowed enablement. With 1.1.0 enabled first, installing 1.2.0 kept 1.1.0
active and offered an update for review. Both orders preserved the issue
and its links. Repeat on Windows and Linux.

**Project moves and missing packages.** Offline macOS checks covered the
[extension management rules](../plugins/PLUGIN_PLATFORM.md#12-user-experience-and-administration).
Repeat these checks on Windows and Linux.

- **Uninstall after a move (P1).** Renaming the project and disabling
  Tracker allowed removal of 1.1.0 after confirming the missing location.
  Cancel kept the package and its usage record. Restoring the folder
  during confirmation blocked removal, as did a closed project still
  using 1.1.0. Removing 1.1.0 kept 1.2.0 and the saved issue.
- **Bundled extension deletion (P1).** After deleting Timeline data,
  Timeline stayed disabled immediately, after restart and in a portable
  copy rebuilt without `.daena/`. Its migrations did not run again.
- **Missing extensions (P2).** With no Tracker package installed, the
  project showed its ID and required version. A saved 1.2.0 listing
  offered no substitute for 1.1.0. An exact 1.1.0 listing offered review.
  Cancelling local review returned focus to the file action. Installing
  the signed file cleared the notice. After read access was granted,
  Tracker displayed the original note and relationship.

### E8 automated coverage

The API and host suites replay the checked-in manifest, RPC and archive
corpora, including the bundled Maps canvas schema. Corpus replay catches
regressions on known inputs. Record fresh fuzz runs for all three targets
separately, including the revision and run budget.

The desktop protocol test races 32 successive Language webview reloads
against requests from two views. An already authorized call can finish.
After each reload the prior session must be revoked, the replacement must
work and the sibling must remain active. The service capacity test waits
for all provider slots to fill before checking rejection of the next call.
Also exercise sustained disablement, project close and shutdown under load.

The release audit remains open. The suites exercise manifest validation,
package trust, grants, namespaces, dependency resolution, event backpressure,
service deadlines, WASM limits, migrations and rollback. Before sign-off,
map each capability to Rust allow and deny cases, check archive limits,
links and collisions, and verify post-commit event ordering and cleanup
after process failure. Round-trip projects with installed, missing, disabled
and newer extensions. Keep these checks separate from SDK conformance and
the catalog fixtures for tied, zero and unknown download counts.

## Deferred decisions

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
