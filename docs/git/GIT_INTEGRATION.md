# Daena Git integration

## Status, authority, and purpose

This document is the contract for built-in Git in Daena Archive. It governs
system-git probing, Project Center → Snapshots UX,
canonical preflight and selective staging, commit messages, history and snapshot
browsing, hard-reset restore, remotes, and post-reset remote recovery.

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

**Available today.** In **Project Center → Snapshots**, authors can enable
local history, review changes and manually push commits to a remote.
Connecting a remote schedules no transfers. Restoring from upstream is a
destructive recovery operation. There is no ordinary pull or automatic
backup. Review [what a Git snapshot protects](../storage/STORAGE.md#what-a-git-snapshot-protects)
before relying on a remote copy.

**Planned direction.** [Snapshots and remote backup](../plans/snapshots.md)
starts with a review of creation, history and detail, plus a read-only
project view of a selected snapshot. Later phases prioritize recovery and
keeping one author's devices up to date. Collaboration is deferred.
[ADR 0010](../adr/0010-snapshot-backup.md) requires separate opt-ins for
automatic push and automatic pull. Both start off, including for existing
repositories. The sections below describe the current contract.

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
- Allow adding and managing remotes.
- After a hard reset that diverges from an upstream remote, offer a clear
  recovery choice: force-push-with-lease to rewrite the remote, or restore from
  remote (regret path).

### 1.2 Non-goals

- Embedding libgit2/gitoxide or replacing the system `git` binary.
- Auto-commit on autosave, transfers without consent, always-on sync or
  a collaboration protocol. Background push and pull remain out of scope
  for the current manual workflow.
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
| Status center | `src/routes/+page.svelte` | Show conflict counts and open Snapshots. |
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

```text
Status center → Project Center → Snapshots
                 ├─ Repository overview + remote recovery when needed
                 ├─ Resolve conflicts and finish merge when needed
                 ├─ Create snapshot (changes → message → commit)
                 ├─ Snapshot history (expand → review → restore)
                 └─ Sync & repository (remotes / push / maintenance)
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

Empty selection and empty message are errors. Re-run preflight inside
`git_commit` so the UI cannot commit a stale preview.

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

**Snapshot history** shows up to 50 recent commits with subject and date.
Expand a row to read the message. **Review changes** shows the files that
changed in that snapshot, using the first parent for merges. The commit
hash is available in technical details. Exploring the complete project at
that point in time is [planned for B0](../plans/snapshots.md#b0--local-snapshot-experience).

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

---

## 7. Remotes and post-reset recovery

### 7.1 Remote management

Project Center → Snapshots must support:

| Action | Behavior |
| --- | --- |
| List | `git remote -v` → structured name + fetch/push URLs |
| Add | `git remote add <name> <url>` after basic URL validation |
| Edit URL | `git remote set-url <name> <url>` |
| Remove | `git remote remove <name>` after confirm |

Remotes are repository state under `.git/`, not app-profile `settings.json`, and
not canonical project files.

### 7.2 Push and pull helpers

Push is manual. Fetch is currently part of explicit upstream recovery.
**Restore from remote** discards local state and must never serve as a
routine update action.

- Default push: `git push <remote> <branch>` when the user asks.
- Force path after reset: `git push --force-with-lease <remote> <branch>` only,
  with UI copy that the remote history will be rewritten if the lease allows.
- Restore-from-remote (regret): dedicated helper that fetches and hard-resets to
  the upstream tip (or equivalent), then rebuilds the Daena index. Label the
  button clearly as restoring discarded local history from the remote.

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
| `git_commit(message, paths?)` | Preflight + subset check + add + commit | `paths` default = all staging paths only if UI sends full set; prefer explicit paths from UI |
| `git_review_conflict(path)` / `git_resolve_conflict(path, token, choice)` | Compare, preserve and stage one reviewed file | Independent of checkpoint export |
| `git_finish_merge(token, message)` | Recheck checkpoint, merge and staging state before committing | No selective restaging |
| `git_show_tree(hash)` | Canonical-filtered tree | Read-only |
| `git_show_file(hash, path)` | Canonical + size/binary guard | Read-only |
| `git_reset_hard(hash)` | Verified rollback archive, reset, import and divergence hints | Refresh shell state afterward |
| `git_remote_list` / `add` / `set_url` / `remove` | Remote CRUD | Validate URL; confirm remove in UI |
| `git_push(remote, branch, forceWithLease)` | Push / lease force-push | No bare `--force` |
| `git_restore_from_upstream` | Fetch, archive, reset and import upstream | Explicit recovery only |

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
   loads its message body and reveals **Review changes** plus the destructive
   **Restore this snapshot…** action. Snapshot review automatically selects the
   first changed file, uses author-facing file labels, and keeps commit hashes
   and stored paths behind technical-details disclosures.
5. **Sync & repository** — collapsed by default at the bottom. It owns remote
   add/edit/remove, Push, the detected Git version, and **Condense history…**.

Without an open project: show tool status only (version / install). Remotes,
changes, and history require a directory-backed open project.

### 9.2 Rail Git

Keep a compact flyout:

- initialized or not;
- branch / dirty summary;
- Init when needed;
- primary CTA: **Open Snapshots**.

Keep detailed snapshot creation and review in the Snapshots surface so
one place owns staging, messaging, history, and repository sync.

### 9.3 Autosave

Flush drafts in both editor groups before committing, finishing a merge,
condensing history or restoring a snapshot locally or from upstream. Core
rechecks the checkpoint and Git state before changing history.
