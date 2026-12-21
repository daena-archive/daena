# Snapshots and remote backup

**B0–B2 are complete.** Authors can browse local history, connect an
existing Git repository and back up committed snapshots manually or
automatically. [B3](#b3--recover-on-a-new-device) is next. It must show
that one author can recover a usable project on a new device from the
remote alone. B2 confirms which snapshot reached the remote branch.

| Phase | Status | Author outcome | Depends on |
| --- | --- | --- | --- |
| [B0](#b0--local-snapshot-experience) | Complete | Review selected changes, search history and open a snapshot read-only | Existing Snapshots |
| [B1](#b1--connect-a-backup-destination) | Complete | Connect a repository and check its push address and branch | B0 |
| [B2](#b2--back-up-snapshots) | Complete | Verify a manual backup or opt into uploads with offline retry | B1 |
| [B3](#b3--recover-on-a-new-device) | Next | Recover a usable project from the remote alone | B1, B2 and the B0 reader |
| [B4](#b4--bring-updates-to-another-device) | Planned | Pull manually or opt into safe updates | B3 and verified rollback |
| [B5](#b5--reconcile-offline-work) | Planned | Reconcile unsnapshotted edits and divergent histories inside Daena | B4 |
| [B6](#b6--resolve-structured-changes) | Planned | Resolve complex project data with domain-specific controls | B5 and stable format rules |
| [B7](#b7--collaboration) | Deferred | Collaboration requires a separate product decision | No backup phase depends on B7 |

The [Git contract](../git/GIT_INTEGRATION.md#what-snapshots-supports-today)
describes current controls. [ADR 0010](../adr/0010-snapshot-backup.md)
sets the consent and isolation boundaries. Retain B0–B2 scenarios as
regression checks. B3–B7 describe future work and proposed interfaces.

## Delivery boundaries

Keep Git commands in the trusted desktop host and Rust core. Use the existing
system Git wrapper, project-session checks and portable validation. Provide
typed results to the shell. Plugins receive no Git or remote credentials.
Keep network and history operations off the UI thread. Report cancellation,
progress and failures without losing local work.

Use one repeatable test setup across phases. Start with a disposable project
containing linked entries, Markdown, a plugin record and an attachment.
Add a bare Git remote and two independent project directories with separate
device settings for B1 onward. Compare actual refs, record identities and
bytes as well as what the author sees. Use a test transport that can record,
delay, reject or interrupt transfers.

## B0 — Local snapshot experience

Local history works offline without a remote. From **Project Status**,
choose **Open Snapshots** to reach **Project Center → Snapshots**.
Keep the existing recovery and
[conflict flows](../git/GIT_INTEGRATION.md#45-resolving-conflicts) reachable.

The [Git contract](../git/GIT_INTEGRATION.md#43-selective-commit) describes
selection checks, [paged history](../git/GIT_INTEGRATION.md#61-history)
and [read-only exploration](../git/GIT_INTEGRATION.md#65-open-read-only).
Keep the following scenarios as regression checks for backup and recovery.
Remote eligibility belongs to B1 and B2.

### B0.1 — Review the current UI

Walk through enabling Snapshots, making the first snapshot, choosing a
subset, finding an older version, inspecting a deletion and returning to an
unfinished draft. Record where authors lose context or cannot tell which
action changes their work. Check narrow windows, long titles, keyboard
navigation, focus return, loading, empty history and blocked checkpoints.
Keep first-time setup, new-file diffs, historical names and paging beyond
50 rows in the rendered and disposable Git checks.

### B0.2 — Create a snapshot

- Lead with what has changed since the last snapshot. Group by author-facing
  entry and file role. Show additions, edits, deletions and attachments.
  Allow inspection of selected changes before committing, including new files.
- Show selected and omitted counts, the exact paths on demand, a short
  title and optional notes. Keep deterministic suggestions and optional AI
  separate. Preserve the message and valid selections on failure.
- Finish pending saves across both editor groups and native views. Recheck
  the checkpoint and selected contents. If an edit arrived after review,
  show what changed and ask for review again. Keep the local result visible
  independently of the upload result.
- Explain when a selection omits a dependency such as an attachment. A
  selective commit can leave a tree that cannot reconstruct a project.
  Warn before creating it and distinguish that state in history. Carry the
  warning into manual push review and block backup until the latest
  snapshot is complete.

### B0.3 — History and individual snapshot detail

Show the latest local snapshot and any later unsnapshotted work separately.
Provide a way to reach versions beyond the first 50 and find one by title
or date. Preserve list position and selection when returning from detail.
Pin the selection to a full commit ID even if history changes during a read.

Give each snapshot its full message, date, author, change summary and
three distinct actions. Keep hashes, parents and stored paths available
under technical details.

| Action | What the author sees |
| --- | --- |
| **Review changes** | Before and after against the first parent. Show a first commit as additions, preserve the old side of deletions and explain a merge with no file differences. |
| **Open read-only** | The complete project as recorded, including unchanged items. No restore confirmation or branch switch. |
| **Restore…** | A separate, explicitly confirmed change to the live project. Preserve the [current hard-reset warnings](../git/GIT_INTEGRATION.md#64-hard-reset) until the B4 replacement ships. |

### B0.4 — Explore a historical project

Open a clearly marked **Read-only snapshot** view with its title, date and
a persistent **Return to live project** action. Support browsing, search,
following links, reading documents, inspecting fields and relationships,
and viewing supported attachments and maps. Resolve names, links, search
results and asset bytes from that version, including entries since renamed
or deleted. Never silently fill gaps with today's records.

Use a host-owned reader bound to the project session and commit. Read only
validated portable paths and blobs. If indexes are required, build disposable
ones outside the live project. Reuse the clean-checkout validation rules.
Keep the authoring session alive, including selection, scroll position and
pending drafts. Closing the view releases temporary data and invalidates
late responses. Recover abandoned temporary storage safely after interruption.

Enforce read-only access in Rust as well as the UI. Prevent edits, autosave,
migration of source data, plugin execution, external actions and remote
operations from the historical view. Offer a safe record or file preview
for unsupported modules, unavailable assets and older formats. If the tree
cannot open as a project, explain why and retain safe change review.

**B0 acceptance**

- Exercise B0.1 again in the rendered UI and exercise native editor and
  asset boundaries on desktop. Confirm selection, cancellation, retry and
  focus behavior. Review a root commit, a merge, a partial snapshot and
  the oldest entry in a history of at least 51 snapshots.
- In a disposable project, change a name, document, relationship and asset,
  then delete an entry. Open the older version with a draft in the other
  pane. Verify old search results, links and attachment hashes. Return with
  the draft and navigation intact. Repeat offline and with export blocked.
- Compare HEAD, branch, refs, staged contents, working files, live database
  epoch and generation before and after browsing with writers quiescent.
  Expect no changes. Reject direct write requests against the reader.
  Exercise malformed paths, symlinks, missing blobs, low disk space,
  cancellation, project switching and restart. Verify a locked reader,
  a live project and an unmarked folder survive cleanup of an abandoned
  extraction.
- Exercise the [map reader](../git/GIT_INTEGRATION.md#65-open-read-only)
  with vector drawings, image backgrounds, raster layers, a multi-frame
  canvas and a physical world with saved drawings. Check zoom, layer
  visibility, frame navigation and keyboard focus. Change the working
  assets and verify that delayed reads still use the selected commit.
  Switch entries during a terrain read and check cancellation. Preserve
  access to stored data for missing assets and unsupported formats.
  Run the dedicated large-tree check with
  `rtk cargo test -p daena-core --locked --offline git_snapshot_large_tree -- --ignored`.
  It reads 1,000 entries and their documents and checks recovery from the
  portable files after removing the disposable runtime.

## B1 — Connect a backup destination

[Manual setup and review](../git/GIT_INTEGRATION.md#71-remote-management)
cover existing private or public repositories, visibility warnings, separate
fetch and push addresses, an explicit destination check and confirmation
before each manual transfer. A check reads advertised references. It cannot tell
whether the user can publish or whether an incomplete snapshot can rebuild.

### B1 regression checks

- With automation off, opening the project and editing a destination must make zero
  remote requests, including after refresh and restart. Change the address or branch
  during confirmation and verify that neither destination is contacted.
- Exercise system Git sign-in and cancellation over HTTPS and SSH in the
  desktop app. Interrupt a check, cancel a slow check and let one time out.
  Retry manually. Confirm actionable errors and no credentials in project
  files or logs.
- Test missing Git, unreachable remotes, empty repositories, unrelated
  histories, detached HEAD and multiple remotes. Verify that checks use
  the push address when it differs from the fetch address. Confirm that a
  push review warns about incomplete snapshots and unavailable previews.

### Automation consent for B2 and B4

**Enable snapshots** and **Back up after each snapshot** are separate
controls today. Only the first two rows are available. B4 proposes a
separate **Pull updates automatically** setting. Manual commands stay
available with automation off.

| Automatic push | Automatic pull | Permitted background work once implemented |
| --- | --- | --- |
| Off | Off | None. Remote checks and transfers require a manual action. |
| On | Off | Upload eligible snapshots and verify delivery. Leave incoming changes for manual review. |
| Off | On | Check and apply safe incoming updates. Keep local snapshots on this device. |
| On | On | Both operations within their respective limits. Pause on divergence. |

Bind each grant to this device, project, repository, destination and branch.
Recheck it before dispatch and before applying a result. Disabling a grant
cancels queued work in that direction. Explain any transfer already sent
and verify its outcome before retrying. A changed destination or branch,
new clone or restored device requires fresh consent. Do not infer permission
from upstream configuration or an earlier manual action.

**Verify** the two push settings in B2 and all four combinations in B4
with a recording remote. Include upgrades from existing repositories,
restart, opt-out while offline and URL changes. Opening a local-only
project must produce zero remote requests.

## B2 — Back up snapshots

[Manual backup](../git/GIT_INTEGRATION.md#manual-backup) and
[automatic backup](../git/GIT_INTEGRATION.md#automatic-backup) share the
same snapshot validation, history checks and confirmation at the push
address. Existing history requires a confirmed manual backup before opt-in.
Authors can opt in before the first snapshot in a new repository. Keep the following
constraints as regression criteria for recovery and incoming updates.

- Autosave must never create a snapshot. Keep editing and snapshot creation
  available offline. Preserve pending work and the last confirmed backup
  across restart. Serialize remote work, reconcile uncertain outcomes before
  retrying with bounded backoff and never force a backup.
- Pause on authentication failures, quota limits, remote rewrites, unrelated
  history and non-fast-forward rejection. Never automatically publish
  unreviewed external commits or files outside the portable layout.
- Validate the proposed recovery point independently of the live runtime,
  including required asset bytes. If a partial snapshot cannot rebuild, keep
  it local, explain how to create a complete follow-up and recheck all history
  the follow-up would send.
- Keep the following signals distinct in Snapshots and
  [Project Status](../git/GIT_INTEGRATION.md#92-project-status). A later
  local save must leave the last confirmed snapshot and time unchanged.

| Signal | Evidence required |
| --- | --- |
| Saved locally | Acknowledged runtime save. Pending editor input remains visible. |
| Snapshotted | A local commit exists. Identify changes excluded from it. |
| Backup pending or failed | Show pending snapshots, last confirmed backup, cause and retry action. |
| Snapshot backed up | A validated recovery point is confirmed reachable on the selected remote branch. Show its identity and confirmation time. |
| In sync | At the last successful check both tips matched. Show local edits separately and mark stale information offline. |

**Verify** with a disposable bare remote. Disconnect before upload and after
remote acceptance, restart, make several offline snapshots and reconnect.
Confirm one reachable history with no duplicate commits. Test rejected
pushes, stale credentials, a changed remote tip, missing assets, large files,
partial selections and history containing private local files. A failed
upload must leave the local snapshot intact. Require the B3 restore drill
before presenting remote backup as a complete recovery option.

## B3 — Recover on a new device

Offer **Restore from remote backup** from the welcome screen. Select a
repository, branch, recovery point and new destination. Show the latest
usable version and explain any newer unusable one. Validate in isolation
before publishing a new project folder. Never overwrite an existing project.
Retain history and configure the selected upstream for manual use. Leave
both automations off. Identify missing packages separately from their saved
project data.

**Verify** on a fresh profile with only the remote available. Compare project
identity, records, Markdown, relationships, plugin-owned records and asset
hashes with the selected snapshot. In a disposable recovered copy remove
`.daena/`, reopen and compare again. Test a damaged latest version, wrong
project, unsafe paths, incomplete attachments, insufficient space and a
cancelled download. Keep the source and existing destinations untouched.

## B4 — Bring updates to another device

Add manual **Check for updates**, **Review incoming changes** and **Pull**.
Fetching may update remote tracking information. It must leave the live
project untouched. Show incoming snapshots and affected entries using B0.
Offer an independent automatic pull preference for checks on project open
and reconnection. Apply only a validated fast-forward with no local work
at risk. No background merging, resets, history condensation or force pushes.

| Observed state | Action |
| --- | --- |
| Same tips or local ahead | Nothing to pull. Upload only with its own permission. |
| Remote ahead, clean local project | Preview or apply the verified update within the author's chosen mode. |
| Uncommitted changes, pending drafts, external edits or interrupted operation | Preserve work, pause and offer review. |
| Both sides advanced | Preserve both histories and offer B5 reconciliation when available. |
| Unknown, rewritten or unrelated history | Stop and explain the mismatch. Never replace either side automatically. |

Prepare and validate incoming data outside the active project. Check both
editor groups, native drafts, runtime generation and epoch, checkpoint
inventory, staged and unstaged changes, untracked files at risk, project
identity and both tips again before applying. Abort on a stale result.
Require a verified rollback archive and a recoverable transition spanning
Git, portable files and runtime replacement. Refresh all open views and
reject delayed saves from the previous epoch. Surface recovery if interrupted.

**Proposed restore change.** Make ordinary restore create a new snapshot
with the selected historical contents and retain the intervening history. Keep hard reset,
condensation and lease-protected rewriting behind separate advanced warnings.
Pause automation after a history rewrite until the author reviews the new
relationship between versions. An incoming update must never silently undo
an intentional reset or a restore to an older recovery point.

**Verify** with two disposable devices. Advance one, inspect on the other,
then pull and reopen. Inject a late edit, remote movement, failed archive,
failed import and interruption at each installation boundary. Recover a
consistent state without losing acknowledged work. For A → B → C, restoring
B as D must retain C and allow a normal fast-forward on the other device.

## B5 — Reconcile offline work

Handle both common cases inside Daena. Start with an explicit author action.
Keep the original live version available until the reviewed result validates.

1. **Unsnapshotted edits.** If the laptop has local edits and another device
   advanced the remote, offer **Create snapshot and review updates** or
   **Later**. Explain what would be recorded and whether it could be uploaded.
   A local snapshot used as a merge parent travels with a later push, even
   if its text is removed during resolution. Keep private rollback copies
   outside that history. Never discard drafts or silently commit them.
   Block if any editor cannot confirm a save.
2. **Offline snapshots on both devices.** Pin the common ancestor and both
   tips. Prepare a three-way merge in isolated storage. Show cleanly combined
   changes alongside conflicts. Reuse B0 inspection and existing file choices.
   Show the original, local and incoming text and an editable result. Support
   choosing a complete side or resolving a deletion. Preserve both versions
   of attachments for review. Explain unsupported cases and allow cancellation
   without changing the live project.

Keep unfinished choices locally and support resume after restart. Invalidate
a stale review when the project or either tip changes. Validate the entire
result, including references, ownership and asset bytes, even when Git
reports a clean merge. After explicit confirmation, install through B4's
rollback boundary and record a two-parent snapshot. Any upload follows the
separate push preference and outgoing-history review. Preserve the existing
workflow for merges already started outside Daena.

**Verify** both scenarios with two offline copies. Cover independent edits,
overlapping paragraphs, edit versus deletion, binary replacements, invalid
references, stale resolutions and cancellation halfway through. Restart
during review and installation. Verify both parents, recovery copies and a
clean rebuild of the final project. Pull-only mode must never publish a merge.

## Deferred work and open decisions

### B6 — Resolve structured changes

After B5, define identity and compatibility rules for fields, relationships,
maps and plugin records before combining them automatically. Preserve
unknown data and offer whole-version choices where semantics are uncertain.
Verify independent changes, same-field collisions and incompatible schemas
against round-trip fixtures for each supported format.

### B7 — Collaboration

Deferred. Multiple authors, invitations, permissions, attribution workflows,
presence and live editing require separate product and trust decisions.
Revisit only after single-author recovery and offline reconciliation pass.
A future proposal must specify ownership, access revocation and tests for
concurrent independent authors. No collaboration service is required here.

### Decisions to settle before implementation

- **B1 follow-up** — Existing repository URLs are supported. Decide whether
  creating repositories and checking visibility through a provider justify
  account integration. Keep visibility labeled unknown without evidence.
- **B2 follow-up** — Keep the [backup limits](../git/GIT_INTEGRATION.md#backup-limits)
  until larger files and any external object store pass fresh-device restore
  tests. Scheduled snapshot creation remains a separate
  [save reliability question](save-reliability.md#open-decisions).
- **B4** — Decide the default restore behavior and treatment of advanced
  history maintenance before enabling automatic pull. Test intentional
  resets with both automation preferences enabled.
- **B5** — Decide retention, location and publication rules for any additional
  safety snapshots. Until then use explicit local snapshots and verified
  rollback archives.

For each phase run focused Rust tests, rendered UI checks and native checks
where desktop boundaries change. Carry interruption and cross-platform
coverage into the [save reliability matrix](save-reliability.md#phase-5--failure-and-recovery-matrix).
