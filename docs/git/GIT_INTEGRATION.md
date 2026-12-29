# Daena Git integration

## Status, authority, and purpose

This document is the contract for built-in Git in Daena Archive. It governs
system Git detection, Project Center → Snapshots, portable file checks,
selective staging, commit messages, read-only history, manual and automatic
backup, hard reset and post-reset recovery.

It supplements, and does not override, these authorities:

- [`ARCHITECTURE.md`](../ARCHITECTURE.md) defines the product and shared
  entity/document model.
- [`STORAGE.md`](../storage/STORAGE.md) defines canonical project files, runtime
  indexes, and the Git checkpoint boundary.
- [`ARCHITECTURE.md`](../ARCHITECTURE.md) defines shell-owned helpers vs plugin
  isolation.
- [`PLUGIN_PLATFORM.md`](../plugins/PLUGIN_PLATFORM.md) forbids raw Git/Tauri
  commands in plugin webviews.

If this document conflicts with those boundaries, the stricter authority and
storage rule wins. The live project and its portable checkpoint follow the
[storage contract](../storage/STORAGE.md). Runtime data and local conflict
copies stay outside Git.

### What Snapshots supports today

| Goal | Action in Project Center → Snapshots | Result |
| --- | --- | --- |
| Keep local history | [Create a snapshot](#43-selective-commit) | Git records the selected changes. Later edits and omitted files stay local. |
| Inspect an earlier version | Expand [Snapshot history](#61-history) and choose [Open read-only](#65-open-read-only) | Explore the saved project without moving the branch or replacing drafts. |
| Check a repository | [Connect repository](#71-remote-management), then choose **Check destination…** | Saving the address stays local. The check reads advertised references at the push address. |
| Back up once | [Back up now…](#manual-backup) | Validate the snapshot and history, upload if necessary and confirm the remote branch tip. |
| Back up future snapshots | [Back up after each snapshot](#automatic-backup) | This device retries eligible pending uploads while the project is open. |

See [what a Git snapshot protects](../storage/STORAGE.md#what-a-git-snapshot-protects)
and [how to read Project Status](#92-project-status). Restoring from upstream
is a destructive recovery action for an existing project. The
[delivery plan](../plans/snapshots.md#b3--recover-on-a-new-device) covers
fresh-device recovery and later incoming updates. Collaboration is deferred.
[ADR 0010](../adr/0010-snapshot-backup.md) requires separate consent for
any future automatic pull.

---

## 1. Product intent

### 1.1 Goals

- Make Git availability and version visible in Snapshots, with a path to install
  when missing.
- Let authors review exactly which **canonical** paths will enter a commit and
  choose a subset to stage.
- Support custom commit messages and deterministic generated messages (no AI
  required for this surface).
- Expose commit history in Snapshots, including read-only browsing of files in a
  chosen snapshot.
- Allow restoring an earlier snapshot via **hard reset**, with explicit danger
  warnings about losing later commits and uncommitted work.
- Allow adding and managing remotes. Keep local snapshots usable offline.
- Verify backup delivery and keep automatic uploads off until the author
  opts in for the reviewed destination on this device.
- After a hard reset that diverges from an upstream remote, offer a clear
  recovery choice: force-push-with-lease to rewrite the remote, or restore from
  remote (regret path).

### 1.2 Non-goals

- Embedding libgit2/gitoxide or replacing the system `git` binary.
- Auto-commit on autosave, transfers without consent, always-on sync or
  a collaboration protocol. Incoming changes require separate future work.
- Automatically resolving semantic Git merge conflicts.
- Staging noncanonical paths (anything outside the canonical allowlist).
- Bare `git push --force` (lease-protected force only).
- Exposing Git commands to plugins or sandboxed webviews.
- AI-authored commit messages as a requirement of this contract (may appear later
  under [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md) without changing this
  contract).

### 1.3 Relationship to prior Phase 5 Git boundary

[`STORAGE.md`](../storage/STORAGE.md) § Git, backups, plugins, and derived data
already requires:

1. flush pending autosaves;
2. finish or recover journaled transactions;
3. validate changed canonical files;
4. ensure the index represents their current hashes;
5. reject unresolved Git conflicts and invalid records; and
6. show exactly which canonical files and assets will be staged.

This document **extends** that boundary with selective staging among the
preflight set, Snapshots UX, history/snapshot browsing, hard reset, remotes, and
remote recovery. It does not weaken preflight rejection rules.

---

## 2. Current implementation baseline

Agents must extend the implementation that exists. Line numbers drift; symbol
and filename are authoritative.

| Boundary | Current source | Consequence |
| --- | --- | --- |
| System git CLI wrapper | `crates/daena-core/src/project.rs` (`git_command`, `run_git`, `git_status`, `git_status_reprobe`, `git_init`, `git_log`, `git_preflight`, `git_commit`) | Keep CLI-based integration; do not introduce a second VCS stack. Every Git spawn must go through `git_command` (§5.3). |
| Canonical path allowlist | `ProjectStore::is_canonical_git_path` | Only `project.json`, `.gitignore`, `entities/`, `plugins/`, `assets/`. |
| Preflight / staging preview | `git_preflight` / `git_staging_preview` | Commit must re-run preflight; block unmerged / noncanonical-staged / stale index. |
| Tauri commands | `src-tauri/src/lib.rs` (`project_git_*`) | Shell-owned; never on the plugin broker catalog. |
| Frontend client | `src/lib/project/client.ts` | Typed invoke wrappers for Git status/preflight/init/log/commit. |
| Status center | `src/routes/+page.svelte` | Distinguish local saves, snapshot changes and confirmed or pending backups. Open Snapshots for review. |
| Project Center | `src/lib/GitSettingsPanel.svelte` | Review changes, resolve conflicts and manage history and remotes. |
| Open external URLs | `tauri-plugin-opener` already initialized in `src-tauri` | Use for `https://git-scm.com/downloads`. |
| App settings file | `src-tauri/src/settings.rs` (`settings.json`) | Git tool prefs are not required in v1; remotes live in the repo’s `.git/`. |

---

## 3. Locked decisions

These decisions are binding for agents unless this document is explicitly
revised.

1. **Snapshots home.** Git’s primary surface is **Project Center → Snapshots**.
   Compact status controls can link here for staging, conflict review,
   history, remotes and reset.
2. **Revert means hard reset.** Restoring an earlier snapshot runs
   `git reset --hard <hash>` after a danger confirmation. It is not
   `git revert` (compensating commit) and not a silent working-tree checkout of
   individual files.
3. **Danger copy must be explicit.** The confirm dialog must state that later
   commits are discarded, uncommitted changes are discarded, and remotes may
   diverge. Prefer the existing host `alertdialog` / danger-button pattern used
   for destructive plugin actions.
4. **Selective staging stays canonical-only.** For ordinary snapshots the UI
   may only offer paths from the current preflight `staging_paths`. The core
   must reject any path outside that set. [Merge resolution](#45-resolving-conflicts)
   can only stage a reviewed, unmerged canonical path.
5. **Generated messages are deterministic.** Build from the selected path set
   (counts and/or top-level buckets such as entities / plugins / assets). Do not
   block commit on AI availability.
6. **Force push is lease-only.** Use `git push --force-with-lease`. Never bare
   `--force` from Daena.
7. **Regret path uses the remote.** If the user hard-resets and then regrets,
   and an upstream still has the discarded tip, offer restore-from-remote
   (fetch + hard reset to upstream, or equivalent dedicated helper). Ordinary
   `git pull --ff-only` alone is insufficient after a non-ff divergence.
8. **Index rebuild after history moves.** After hard reset or restore-from-
   upstream, rebuild/reconcile so `.daena/index.sqlite` matches canonical files.
9. **Snapshot browsing is read-only.** Listing or previewing files leaves
   the branch, staging area, checkout and live project unchanged. Restoring
   an older snapshot requires a separate action under decisions 2 and 3.
10. **Plugins never get Git.** No broker methods, no webview invoke of
    `project_git_*`.
11. **Cache the absent-repository probe.** `git_status` may answer from a
    cached negative repository probe (keyed by project root, for the life of
    the process) so background status refreshes — checkpoint export
    notifications, the status center, project open — never spawn Git. The
    Project Center → Snapshots surface must bypass the cache (`git_status_reprobe`, the
    `reprobe` option of `project_git_status`) whenever it opens or refreshes,
    and `git_init` must invalidate it. Detected repositories are never cached
    positively: every status call re-probes, so an externally removed `.git/`
    self-heals. Only the "not a repository" answer may be stale, and only
    until the Git surface re-probes.
12. **Backup requires consent and confirmation.** A local save, a commit
    and a configured remote do not authorize an upload. Manual confirmation
    covers one attempt. Automatic uploads require [consent on this device](#automatic-backup).
    Report backup success only after the reviewed branch at the push
    address advertises the validated commit.

```text
Project Status → Project Center → Snapshots
                 ├─ Repository overview + remote recovery when needed
                 ├─ Resolve conflicts and finish merge when needed
                 ├─ Create snapshot (changes → message → commit)
                 ├─ Snapshot history (expand → review → restore)
                 └─ Backup & repository (destinations / backup / push / maintenance)
```

---

## 4. Canonical staging model

### 4.1 Allowlist

A path is canonical for Git helpers only when it is one of:

- `project.json`
- `.gitignore`
- anything under `entities/`
- anything under `plugins/`
- anything under `assets/`

Everything under `.daena/` remains gitignored and must never appear in built-in
staging previews.

### 4.2 Preflight (unchanged requirements)

Before any built-in commit:

1. Flush pending autosaves in the shell.
2. Recover journaled transactions in core.
3. Reject unresolved/unmerged Git paths.
4. Surface reconcile / index-staleness diagnostics.
5. Reject already-staged noncanonical paths.
6. Compute `staging_paths` as the canonical change set eligible for commit.

If `ready` is false, commit is blocked. Selective staging may only shrink
`staging_paths`, never expand them.

### 4.3 Selective commit

```text
user_selected_paths ⊆ preflight.staging_paths
git add --all -- <user_selected_paths>
git commit -m <message>
```

Snapshots respect Git commit signing. If Git cannot sign, the message and
selection remain available for retry. Check the signing key and executable.
A desktop launch may have a different search path from a terminal. For GPG,
configure the full executable path in the project’s Git `gpg.program` setting.

Enabling Snapshots selects all initial groups. Expand a group to inspect
its paths and preview text changes, including new files. A partial selection
shows the omitted count. Daena checks the tree that would result from
applying just those changes to the last snapshot, or to an empty tree
for the first one. The check uses the portable project rules and follows
internal entry references in Markdown. It leaves the staging area alone.

For example, if a new map is selected without its image, the warning
identifies the missing attachment. Select the image too, or acknowledge
the warning to save the incomplete version. The same choice is required
for unresolved document links or when the check cannot finish. Passing
this check cannot guarantee that every third-party module can display
its data.

Empty selection and empty message are errors. Before committing, the shell
flushes drafts and the core repeats preflight. If the database epoch, HEAD,
eligible paths or their contents differ from the preview, review the
refreshed list. The message and still-available groups remain selected
for retry. A successful local commit leaves omitted edits on this device.

### 4.4 Generated commit message

Deterministic template examples (exact wording may improve, structure must stay
local and path-derived):

```text
Update 3 canonical files

- entities/…/document.md
- entities/…/fields/….json
- project.json
```

or bucketed:

```text
Update lore entities and project manifest (4 files)
```

Do not call network services to generate messages.

### 4.5 Resolving conflicts

Start a merge in Git. In an open project, **Snapshots → Refresh** lists
unmerged paths even when the checkout blocks checkpoint export. The status
center and Project Center show the conflict count at the next status refresh.
History remains readable. Daena never starts a merge or chooses a winner.

1. **Compare** shows the current branch, incoming branch and working file on
   disk. The current branch is the Git version and can differ from a saved
   local draft. Choose a whole version or combine the text in an external
   editor, refresh and choose **Use working file**.
2. **Save copies and stage** saves the three versions and path under
   `.daena/conflicts/git-<id>/` and stages only the chosen file. A changed
   merge, index or working file requires fresh review. If staging fails,
   inspect the working file before retrying. The chosen text can already
   be on disk. These copies are local. Preserve them before removing the runtime.
3. When files differ from the live project, follow
   [Review portable files](../storage/STORAGE.md#reviewing-portable-changes).
   **Use portable files** validates and imports the merged project. **Keep
   local** replaces portable files with the saved local version and can leave
   unstaged changes. Review and stage those changes in Git before continuing.
4. Return to Snapshots. **Finish merge and create snapshot** commits the
   complete reviewed index, including changes Git merged automatically.
   An unchanged tree can still record both parents. The checkpoint must be
   clean, with no unresolved paths, staged nonproject paths or unstaged
   project files. Refresh if either tip or the index changes. Selective
   commits, restore and history condensation stay blocked during a merge.
   History compares the result with the first parent.

In-app choices require an active Git merge and a regular, non-executable
UTF-8 project file with both sides and the working file present, each at
most 512 KiB. Daena rejects conflict markers and malformed JSON when staging
a choice. Resolve deletions, assets, binary or oversized files, nonproject
paths and conflicts outside a merge (for example during rebase) in Git.
If the conflict prevents opening the project, resolve it in Git first.

---

## 5. Tool availability

### 5.1 Probe

`git_tool_info` (or equivalent) must run `git --version` via the same spawn path
as other Git helpers:

- **Available:** parse a human-readable version string for Snapshots.
- **Unavailable:** spawn failure maps to a clear “Git is not installed or not
  on PATH” state (existing `git is unavailable: …` errors remain valid for
  other calls).

The probe must never block the app’s main thread: the Tauri command is async
and executes the spawn on the blocking worker pool (a synchronous command
would run inline on the main thread and freeze the UI for the duration of the
subprocess, which is slow on Windows). A successful probe is cached for the
life of the process (the version cannot change while Daena runs); an
unavailable probe is never cached, so installing Git and retrying re-probes.

### 5.2 Install affordance

When unavailable, Project Center → Snapshots shows a button that opens

`https://git-scm.com/downloads`

through `tauri-plugin-opener`. Daena does not bundle or silently download Git.

### 5.3 Headless spawning on Windows

Every Git helper must spawn through `git_command`
(`crates/daena-core/src/project.rs`), which sets `CREATE_NO_WINDOW` on
Windows. Release builds are GUI-subsystem processes: spawning a console
program such as `git.exe` without that flag makes Windows allocate a console
window that flashes open and closed and steals user focus. Never add a
`std::process::Command` call for Git outside the `git_command` helper, and
keep `git_tool_info` on the same path so behavior stays uniform.

---

## 6. History, snapshot browse, and hard reset

### 6.1 History

**Snapshot history** loads 50 commits at a time. Filter loaded rows by
title, author or date. **Load older snapshots** continues from the same
history even when another commit arrives. Refresh to start from today's
tip. The latest row and the work since that snapshot are shown separately.

Expand a row for its full message and a check of the saved files. Missing
document links are flagged and the available entries remain readable.
When the project fails validation, **Open read-only** is unavailable.
Collapse and reopen the row to retry. **Review changes** stays available
even when a local checkpoint is blocked. Technical details include
the commit and its parents. **Review changes** compares with the first
parent, including the old side of deleted files. Names come from that
snapshot or its parent for removed entries. A merge can record both
histories with no file changes. **Open read-only** includes unchanged
entries as well. **Restore this snapshot…** remains a separate hard reset.

### 6.2 Snapshot file list

For a selected commit hash:

- `git ls-tree -r --name-only <hash>`
- Filter to the canonical allowlist before returning to the UI.

### 6.3 Snapshot file preview

For a selected `(hash, path)`:

- Reject noncanonical paths.
- `git show <hash>:<path>`
- Return text for preview; reject or clearly refuse binary / oversized blobs.
- Preview is read-only.

### 6.4 Hard reset

Flow:

1. Flush autosave.
2. Danger `alertdialog` with irreversible consequences (later commits,
   uncommitted work, possible remote divergence).
3. Require a clean checkpoint and a verified rollback archive under the
   [storage contract](../storage/STORAGE.md#8-git-backups-plugins-and-derived-data).
4. Run `git reset --hard <hash>` and import the validated checkout into
   the runtime. If import fails after HEAD moves, preserve the previous
   runtime and require review before export.
5. Refresh status, preflight, log, and remotes/upstream divergence.
6. If an upstream is configured and local/remote history diverged, show the
   **remote recovery** banner.

Daena can retain previous HEAD, upstream and branch information for recovery.
The runtime rollback archive protects project data. Use Git's own references,
reflog and remotes for history recovery. Keep a single rollback archive system
under the storage contract. [B4](../plans/snapshots.md#b4--bring-updates-to-another-device)
proposes a history-preserving alternative to hard reset.

### 6.5 Open read-only

Select **Open read-only** to explore the project at a particular commit.
Search entry names and document text, follow internal entry references,
inspect fields and relationships, and view attachment information and
module records. Archived entries remain labeled. **Return to live project**
closes the reader and keeps the history filter and expanded row.

Checks and reads use private temporary folders in the application cache.
Allow space for the portable tree, including attachments. Closing the
reader or changing the selection cancels pending extraction. Each operation
releases its temporary files when it finishes. At startup and before a new
read, Daena checks for interrupted extractions and skips active readers.

Opening a version does not check out a branch, stage files, start a writer
or run historical plugins. The live editors retain their navigation and
drafts. Missing records and attachments cannot be supplied by the live
project. For a partial or incompatible snapshot, use **Review changes**
to inspect the available differences.

Documents display Markdown as text with internal entry links. Module
records display as data. Choose a [map](../maps/MAPS.md#product-model) to
zoom, scroll and toggle its saved layers. Changes to the view last only
while reading that entry. **View stored data** reveals the map fields.
**Review changes** continues to show file differences.

- Authored maps show saved drawings, labels, visible image backgrounds
  and raster layers. Map images can include validated passive SVG.
- A [canvas](../maps/MAPS.md#map-canvases) shows the saved frame positions
  and sizes. Select a frame or its name to inspect the full map and use
  the back button to return to the board. Each frame previews up to 500
  features. A partial preview can still open as an individual map.
- A [physical world](../maps/MAPS.md#physical-worlds) shows a north-up
  relief image of the accepted terrain with its saved drawings. The reader
  omits simulation controls and derived overlays such as winds and rivers.

The reader accepts regular non-executable files with up to 64 MiB of
non-asset content. Initial PNG, JPEG, WebP and geometry previews share a
16 MiB source budget. When needed, the reader loads individual map assets
from the same commit, checking ownership, size and content hash. A board
loads up to 64 MiB of additional sources across its thumbnails. Missing
or unsupported previews leave the stored fields and attachment details
available. The reader never substitutes live assets.

---

## 7. Remotes and post-reset recovery

### 7.1 Remote management

In **Project Center → Snapshots → Backup & repository**, choose **Connect
repository** to save the address of an existing Git repository. Prefer a
private repository. Public history may expose author details, deleted text
and earlier versions of attachments. Git alone cannot establish repository
visibility, so Daena displays **Visibility unknown**.

Without automatic backup, opening the project, refreshing Snapshots and
saving an address make no remote requests. Destinations belong to the
local Git repository. Removing a destination after confirmation leaves
the server's copy intact.

Use a credential-free HTTPS or SSH address, or an absolute local path.
For private repositories, configure a system Git credential manager or an
SSH agent. Complete any sign-in requested by Git. Daena does not collect
passwords or wait for input in a terminal.
Daena rejects embedded HTTP credentials, passwords, query parameters
and fragments in repository URLs. If an existing address fails validation,
Daena hides it and blocks transfers. Fix it using **Edit URL** or Git.
A remote with multiple addresses for one direction must be separated into
individual destinations in Git before use.

The list shows the effective push address and any different fetch address.
For example, a repository might fetch over HTTPS and push over SSH. An
explicit Git push URL survives edits to the fetch URL. Check both after
an edit.

**Check destination…** asks before reading advertised references at the
push address. It reports whether the destination appears empty, the branch
is absent, the tips match, the remote tip is a known ancestor, or the
relationship cannot be confirmed locally. The check does not fetch missing
commits, change the checkout, test write access or verify recoverability.
A detached checkout needs a local branch before a check or push.

Choose **Cancel check** or press Escape to stop a running check. Daena
stops waiting for advertised references after one minute. After a timeout,
interrupted connection or cancelled sign-in, resolve any access issue and
run the check again. A manual check never schedules retries. Errors describe
the next step without displaying raw messages from Git or the server.

#### Manual backup

Choose **Back up now…** to send committed history through the latest local
snapshot to the same branch name at the push address. Check the destination
and snapshot before confirming. Later edits stay on this device. This action
leaves the configured upstream alone and never forces an update.

Daena checks the latest snapshot independently of the working files,
including linked entries and required attachment bytes. If a selection
omitted an attachment, create a follow-up snapshot that includes it. Daena
also checks file paths and modes across the entire reachable history,
including merges. A shallow clone, a symbolic link or a private file outside
the portable layout can block backup even after a later deletion. This
check cannot detect sensitive text inside an otherwise valid project file
or commit message. Review external commits before sending them.

Daena reads the destination first. An empty repository can receive the
first snapshot. An existing branch must match or be a known ancestor of
the local snapshot. If other branches exist but this branch is missing,
review the repository in Git or choose an empty one.

**Last confirmed backup** shows the snapshot ID and the time the push
address advertised it as the branch tip. A matching tip needs no upload.
After an upload Daena checks the tip again. The confirmation persists
on this device. It cannot guarantee that a later restore will succeed
or that the remote branch will stay unchanged.

**Stop backup** or Escape stops the operation. A timeout or interruption
can occur after the server accepts an upload. Run **Back up now…** again
to check before resending. The local snapshot survives a failed transfer.

#### Automatic backup

**Back up after each snapshot** starts off, including for existing Git
repositories. Choose one destination in **Backup & repository** and confirm
the branch and address. If the project already has snapshots, first use
**Back up now…** to confirm that history at this destination. An empty
local history can opt in before its first snapshot. Enabling this setting
does not grant permission to pull, create commits or overwrite a branch.

A successful reviewed snapshot queues its exact commit. Autosave never
queues an upload. Editing and creating more snapshots work offline. While
the project is open, Daena retries connection failures after 15 seconds,
doubling the delay to a maximum of 15 minutes. Closing the panel leaves
the queue active. Closing the project preserves it for the next open.
A later eligible snapshot can bring earlier pending snapshots with it.
Every attempt checks the remote first, including after a lost response.

The status center and Snapshots show pending work, failures, retry timing
and the last confirmed snapshot separately from local edits. A previous
confirmation is historical evidence when the destination is unavailable.
Use **Back up now…** to retry after resolving a sign-in, permission, quota
or remote history problem. Automatic uploads pause on these failures.
An incomplete snapshot waits for a complete follow-up. Earlier versions
of files remain part of the history that the follow-up sends.

**Turn off automatic backup** clears pending work. A transfer already
sent may have reached the server. Local snapshots and earlier confirmations
remain. Changing the repository, branch or effective destination invalidates
consent. External commits, merges and history rewrites require manual
review before re-enabling. A new clone, a rebuilt project runtime or a new
device starts without consent. Daena stores the queue, confirmations and
permission in local application data outside the project.

#### Backup limits

Both backup actions require ordinary Git blobs. Daena checks the entire
reachable history for files larger than 100 MiB, even if later removed.
The latest snapshot also has the [reader's](#65-open-read-only) 64 MiB
combined text limit. Large attachments must fit in Git and in the temporary
space used for validation. Git LFS pointers and external object stores
cannot supply missing asset bytes. A provider may enforce stricter limits.
Keep a [separate backup](../storage/STORAGE.md#portable-and-recovery-backups)
until a fresh-device restore has been verified.

### 7.2 Push and pull helpers

**Push…** asks for confirmation each time. Review the destination, branch
and latest local snapshot. The confirmation checks that snapshot locally
and warns about missing links or an unavailable preview. A manual push
can still send an incomplete snapshot and earlier committed history.
Uncommitted changes stay local. Daena rechecks the project folder, branch,
commit and effective addresses before dispatch. If they changed, refresh
and review again. A successful push reports Git's result and leaves the
last confirmed backup unchanged.

An ordinary push targets the same branch name and establishes an upstream
when none is configured. The separate recovery actions below also require
confirmation. Rewriting after a reset uses a lease against the reviewed
upstream commit. **Restore from remote** fetches and hard-resets to the
upstream tip, then rebuilds the live index. It can discard local changes.
Automatic backup never invokes either recovery action.

### 7.3 Recovery banner rules

Show the banner only when:

- a hard reset just completed (or divergence remains unresolved), and
- an upstream remote/branch is configured, and
- local and upstream tips differ in a way that needs an explicit choice.

Dismiss or clear the banner after a successful force-with-lease or
restore-from-remote, then refresh Git state.

If there is no upstream, still complete the hard reset and index rebuild; tell
the user that discarded commits may only be recoverable through Git reflog
outside Daena (optional future enhancement: expose `ORIG_HEAD` undo—out of
scope unless this document is updated).

---

## 8. API contract (core → Tauri → client)

All APIs are shell-owned. Names may be adjusted for Rust style, but semantics
must match.

| Capability | Core responsibility | Notes |
| --- | --- | --- |
| `git_tool_info` | `git --version` | `{ available, version, error? }` |
| `git_status(reprobe?)` / `git_init` / `git_preflight` / `git_log` | Existing; `git_status` may serve a cached absent-repository probe unless `reprobe` is set (§3, decision 11) | The Snapshots surface always passes `reprobe`; background refreshes must not; log length may increase |
| `git_commit(message, paths, reviewToken)` | Repeat preflight and compare reviewed content before staging | The shell sends the selected paths |
| `git_log_page(anchor, offset)` | Read up to 50 entries from a pinned history | Full IDs, parents, title, date and author |
| `git_inspect_snapshot` | Check a selected subset, an expanded history row or the proposed push tip | Selected paths against HEAD or a full commit ID |
| `git_open_snapshot` | Validate a separate portable tree and return read-only data | Full commit ID and active project identity |
| `git_snapshot_map_asset` | Read one saved drawing or image, or render terrain as PNG | Same commit and project, owning map ID and asset ID |
| `git_cancel_snapshot(requestId)` | Stop one extraction, destination check or backup | Leaves other requests running |
| `git_review_conflict(path)` / `git_resolve_conflict(path, token, choice)` | Compare, preserve and stage one reviewed file | Independent of checkpoint export |
| `git_finish_merge(token, message)` | Recheck checkpoint, merge and staging state before committing | No selective restaging |
| `git_show_tree(hash)` | Canonical-filtered tree | Read-only |
| `git_show_file(hash, path)` | Canonical + size/binary guard | Read-only |
| `git_reset_hard(hash)` | Verified rollback archive, reset, import and divergence hints | Refresh shell state afterward |
| `git_remote_list` / `add` / `set_url` / `remove` | Remote CRUD | Validate URL; confirm remove in UI |
| `git_check_destination(destination, requestId)` | Read advertised references for the reviewed push address | Manual, no fetch or push |
| `git_backup_now(destination, requestId)` | Validate history and snapshot, check, upload if needed and verify | Return the full commit ID only after confirming the branch at the push address |
| `git_backup_status(projectId)` | Read this device’s queue and confirmations | Revalidate the binding locally |
| `git_set_automatic_backup(projectId, destination)` | Grant consent for one reviewed destination or revoke it with null | No transfer on enable |
| `git_run_pending_backup(projectId, requestId)` | Reconcile and send due work | Requires a current grant and reviewed snapshot chain |
| `git_push(destination, forceWithLease)` | Push / lease force-push | No bare `--force` |
| `git_restore_from_upstream(destination)` | Fetch, archive, reset and import upstream | Explicit recovery only |

Wire each through `src-tauri/src/lib.rs` `generate_handler!` and
`src/lib/project/client.ts`.

---

## 9. User experience

### 9.1 Project Center → Snapshots layout

Single scrollable panel with the author workflow first and repository mechanics
progressively disclosed:

1. **Repository overview** — branch and snapshot-ready change count, with tool
   installation guidance only when Git is unavailable.
2. **Remote recovery** — prominent conditional banner after a divergent reset;
   this remains above normal snapshot work until resolved.
3. **Create snapshot** — preflight diagnostics; collapsible entity-grouped
   checkboxes (project / entity name / plugin / asset) derived from
   `staging_paths`; select all/none; and a collapsible message editor whose
   closed state keeps the title visible. **Suggest message** uses group titles;
   the optional AI action is explicitly labeled. The primary action states why
   it is blocked and still sends the underlying canonical paths.
4. **Snapshot history** — compact, newest-first rows. Expanding one row lazily
   loads its message body and reveals **Open read-only**, **Review changes**
   and the destructive **Restore this snapshot…** action. Snapshot review automatically selects the
   first changed file, uses author-facing file labels, and keeps commit hashes
   and stored paths behind technical-details disclosures.
5. **Backup & repository** — collapsed by default at the bottom. It owns remote
   setup, destination checks, manual and automatic backup, Git pushes,
   the detected Git version and **Condense history…**.

Without an open project: show tool status only (version / install). Remotes,
changes, and history require a directory-backed open project.

<a id="92-rail-git"></a>

### 9.2 Project Status

The toolbar can show [Saved locally](../storage/STORAGE.md#editor-saves)
while a checkpoint or upload is pending. Open **Project Status** to see
the latest local snapshot ID, the number of project changes outside
snapshots, pending uploads and the last confirmed backup. Conflicts and
failed saves, exports or backups also flag the toolbar.

For example, suppose a backup was confirmed at 14:10 and you edited a
chapter at 14:15. Once the edit is saved locally, the confirmation still
refers to the 14:10 snapshot. Create a new snapshot to include the edit,
then use **Back up now…** or let automatic backup handle it.

Choose **Open Snapshots** to enable local history, review changes or
resolve a conflict. **Review backups** opens Snapshots for destination
checks, manual retry and automatic backup settings. The branch and
destination appear under **Backup & repository**.

### 9.3 Autosave

Flush drafts in both editor groups before committing, finishing a merge,
condensing history or restoring a snapshot locally or from upstream. Core
rechecks the checkpoint and Git state before changing history.

## Snapshot regression checks

Use a disposable project and a recording remote for the [recovery and
incoming update scenarios](../plans/snapshots.md#delivery-boundaries).

### B0. Local history

- **B0.1** Walk through first setup, saving a subset, finding an older
  version, inspecting a deletion and returning to a draft. Check narrow
  windows, long titles, keyboard focus, loading, empty history and blocked
  checkpoints. Record any ambiguity about which action changes live work.
- **B0.2** Review new files, edits, deletions and attachments. Check paths,
  selected and omitted counts, title, notes and optional suggestions.
  Change a selection from another editor during review. Require a fresh
  review after flushing both groups and retain the message on failure.
  Warn about missing dependencies and prevent backup of an incomplete tip.
- **B0.3** Search by title and date across at least 51 snapshots. Open the
  oldest, a merge with no differences and a partial snapshot. Check the
  first-parent diff, old names and deleted files. Keep the selected commit
  pinned through history changes. Verify focus and position on return and
  separate confirmation for [restore](#64-hard-reset).
- **B0.4** In a disposable project, change a name, document, relationship and asset,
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
- Exercise the [map reader](#65-open-read-only)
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

### B2. Backup delivery

Check [manual](#manual-backup) and [automatic](#automatic-backup) uploads.
Keep editing and taking snapshots offline. Verify that autosave never
creates a snapshot, only reviewed portable history is sent and a partial
tip needs a complete follow-up. Check bounded retries, serialization and
pauses on quota, authentication, unrelated history or remote rewrites.
A later local save must leave the confirmed snapshot and time unchanged.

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
