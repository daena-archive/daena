# Snapshots and remote backup

Start with [B3](#b3--recover-on-a-new-device). Prove that one author can
recover a usable project on a new device with only the remote available.
Keep the [B0–B2 regression checks](../git/GIT_INTEGRATION.md#snapshot-regression-checks)
and [ADR 0010](../adr/0010-snapshot-backup.md) in force.

| Phase | Status | Author outcome | Depends on |
| --- | --- | --- | --- |
| [B3](#b3--recover-on-a-new-device) | Next | Recover a usable project from the remote alone | B1, B2 and the B0 reader |
| [B4](#b4--bring-updates-to-another-device) | Planned | Pull manually or opt into safe updates | B3 and verified rollback |
| [B5](#b5--reconcile-offline-work) | Planned | Reconcile unsnapshotted edits and divergent histories inside Daena | B4 |
| [B6](#b6--resolve-structured-changes) | Planned | Resolve complex project data with domain-specific controls | B5 and stable format rules |
| [B7](#b7--collaboration) | Deferred | Collaboration requires a separate product decision | No backup phase depends on B7 |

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
