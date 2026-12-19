# Save reliability and performance

The [storage contract](../storage/STORAGE.md) defines authority, generation
tracking, export and recovery. The [architecture](../ARCHITECTURE.md) and
[Writing isolation plan](writing-isolation.md) describe the trust boundary.
Keep SQLite and runtime assets authoritative. An editor draft, an acknowledged
runtime save and a portable checkpoint are three different states. An author
must be able to tell which copy is safe to close, share or rebuild.

## Review findings

These describe the risks that motivated the plan. Reproductions used the
location store with controlled timers, rendered editors with simulated
bridges, the native macOS desktop app and disposable directory projects.
Other storage and desktop risks come from source review and need the
integration checks below.
Scope covers the shared save system across the application, including
desktop commands, project transitions, Git barriers, assets and backups.
Module-specific workflows need separate checks where they own a draft queue.

| ID | Priority | Failure and effect |
| --- | --- | --- |
| SAVE-01 | Critical | Reproduced loss on direct navigation. A save of A finishes after another edit to A. Selecting B clears the newer draft. |
| SAVE-02 | Critical | Startup can export before watching. Replacement accepts the current disk hash as its baseline and watcher events can be dropped during export. An external edit can be overwritten before review. Diagnostics can also block a pending draft and the import that would resolve them. |
| SAVE-03 | High | Reproduced 120 seconds of input every 500 ms with no save until idle. A crash can lose the whole interval. |
| SAVE-04 | High | Reproduced a write between commit and revision refresh. The editor can adopt an unseen version's revision and silently overwrite that version. Missing documents and fields need explicit first-write checks. |
| SAVE-05 | High | Recovery artifacts depend on local asset bytes. Restore can reuse previous generation and epoch metadata while different portable files still appear current. |
| SAVE-06 | High | Native teardown can close after a failed checkpoint or after eight seconds without shell acknowledgement. Unsaved input or an outdated portable copy may go unnoticed. |
| SAVE-07 | High | SQLite WAL with [NORMAL synchronization](https://www.sqlite.org/pragma.html#pragma_synchronous) can lose acknowledged commits on power or system failure. An application crash has different guarantees. |
| SAVE-08 | High | Rebuilding from a partial but readable tree can replace an existing inventory before its missing files are detected. |
| SAVE-09 | High | Normalized manifest paths alone do not prove exporter ownership. Stale removal can affect unrelated project files. |
| SAVE-10 | Medium | A reused document request ID can acknowledge different input. New IDs on ambiguous retries can turn a successful commit into a conflict. |
| SAVE-11 | Medium | Failed staging can accumulate data. Stale locks can prevent reopening, especially on non-Unix systems. |
| SAVE-12 | Medium | Portable backup copies live files after a barrier. Concurrent export can mix generations and the destination lacks independent verification. |

## Phase 1 — Protect editor drafts

Phase 1 met the editor acceptance checks on macOS. Phase 2 now covers the
portable files produced after a runtime save.

The [shared editor contract](../storage/STORAGE.md#editor-saves) covers
SAVE-01, SAVE-03, SAVE-04 and SAVE-10 for shell entry saves. A delayed save
keeps newer input in its original editor, including text buffered in Writing
and unfocused edits waiting for delivery. Rehydrating references while that
text is pending could previously replace it with the parent's older copy.

Regression coverage includes direct selection, both groups, debounced text,
a missing Writing reply, retry after a lost response, a competing writer,
first creation, revision conflicts, reopen and clean rebuild. The rendered
editor checks exercise continuous input and duplicated Writing tabs. The
storage round trip verifies the portable Markdown convention of a final
newline and preserves the inspector field.

Additional reproductions covered clearing a date while its first insert was
pending and typing after a committed save lost its reply. Retries distinguish
an absent receipt, an unavailable receipt and a committed request. A writer
that intervenes after the commit still triggers a conflict. Overwrite requires
a new decision if the text changed again. Writing drafts that arrive during
refresh retain the original revision. The [Maps UX plan](maps-ux.md)
owns the broader Studio acceptance checks. Focused leave tests cover changed
previews, unfinished shapes, failed saves, cancellation and explicit discard.

### Language Overview

The original sequence could commit a rename before a property or notes
write failed. The [atomic entry operation](../plugins/PLUGIN_PLATFORM.md#canonical-rpc-method-catalog)
now covers the name, edited properties and optional notes together. Two
concurrent first writes through the plugin bridge produced one complete
version and one conflict. Stale revisions, an undeclared field, a foreign
namespace and a mismatched entity ID left the original entry unchanged.
A clean checkpoint rebuilt the complete entry after removal of `.daena/`
in a disposable project.

In the native Language webview, an invalid name left properties and notes
unwritten. Correcting the name and switching to Lexicon saved all three
parts. Returning to Overview and leaving for Sounds saved a second property.
Rendered tests also cover input during an outstanding request, conflict
and retry after a lost reply. Language leave checks require an explicit reply.

### Native acceptance and timing

The macOS Tauri development build used disposable projects, real rich text
editors, plugin webviews and SQLite. Test instrumentation delayed or refused
calls at the IPC boundary. Repeat these checks when changing the close
handshake, editor timers or plugin lifecycle.

- Type while closing a tab or switching projects with a save in progress.
  The newer draft stayed open. A failed save blocked departure and retry
  preserved both edits. A refused large-text transfer also blocked switching.
  Retry and a fresh process recovered the manuscript.
- Keep Writing webviews attached while another editor has unsaved input.
  This reproduced a lost edit on exit. The single-webview lookup missed the
  shared window and bypassed the guard. After the fix, native Exit, menu Quit
  and Close Window each refused a failed save with two Writing views attached.
  Retrying Quit with a 700 ms delay saved the latest input before teardown.
  A fresh process read it back. This covers the editor side of SAVE-06.
- Measure from first input to the first acknowledged SQLite save, then
  separately from the final acknowledgement to a clean checkpoint. Three
  bursts of 80 edits spaced 65 ms apart in a 160 KB manuscript took
  **4.53–4.55 s** to first acknowledgement, including 4–5 ms for the
  save request. All 240 edits persisted. SQLite and the portable Markdown
  matched byte for byte. The final checkpoint followed the last
  acknowledgement by **2.05–2.08 s** with 35 ms polling. Three isolated
  shell edits took **1.04–1.10 s** each.
  These observations meet the five-second scheduling target on this fixture.
  They do not bound storage latency, checkpoint time or power-loss exposure.

Phase 3 retains checkpoint failure and the eight-second unacknowledged
shutdown fallback. Phase 5 retains packaged builds, other platforms, larger
fixtures and interruption tests. The current checks do not certify those
conditions.

## Phase 2 — Protect portable files

Phase 2 met its application-interruption and conflict checks on macOS.
The [storage contract](../storage/STORAGE.md#5-checkpoint-export) defines
the filesystem requirements. [Reviewing portable changes](../storage/STORAGE.md#reviewing-portable-changes)
covers both author choices and recovery copies. Phase 3 is the next priority.

### Findings and regression coverage

- **SAVE-02** — A dirty reopen replaced an externally edited Markdown file.
  Export also absorbed an unexpected attachment into the next inventory.
  Both now block export. Tests preserve the SQLite save, external file and
  earlier inventory, then restore the baseline and retry. A forced SQLite
  recording failure restores the previous files and inventory. A competing
  edit during rollback survives and leaves recovery copies available.
- **SAVE-08** — Removing an entity folder and the runtime allowed a smaller
  checkpoint to replace the original. Rebuild now rejects that tree before
  publishing a database. Tests also cover a fresh checkout without a
  generated manifest, malformed plugin records and clean reconstruction of
  authored text and asset bytes after deleting `.daena/` in a disposable copy.
- **SAVE-09** — A forged inventory could authorize removal of a project-root
  notes file. Tests cover that case, symlinked paths, loose files included
  in older inventories, missing documents and edited files awaiting purge.
  A plugin backup previously triggered an unrelated export. Recovery and
  migration tests now keep the runtime snapshot available while the
  unexpected external file remains untouched.

### Resolution and interruption findings

A startup checkpoint failure previously prevented access to review. The
desktop startup test now opens that conflict and resolves it. Watcher tests
hold external events through a pending export and distinguish a completed
app export from a later edit. Shell checks cover a refused draft save,
cancellation and new input during review. The rendered dialog requires a
second confirmation and disables an invalid portable version.

Testing both choices with divergent text and an attachment recovered each
version independently from its archive. Removing the active runtime in a
disposable copy rebuilt the chosen text and attachment. A later edit on
either side invalidated the earlier choice. Altered attachment bytes were
preserved separately while the verified runtime bytes were restored.
Recovery from a broken inventory produced a sibling copy without rewriting
the source inventory.

Process-exit tests interrupted document and inventory replacement after
moving the original and after publishing the replacement. Reopening
recovered the SQLite save. An edit made after interruption survived and
blocked retry. Exiting just after SQLite acknowledgement left the completed
generation current. A staging folder alone cannot authorize recovery.

Concurrent creation, a swapped parent directory and a write through an
already open handle each reproduced a distinct race. Publication now fails
on an occupied destination, Unix directory handles prevent redirection and
a final check detects changes to displaced originals before acknowledgement.
These checks cover the tested installation windows. External processes can
still write after verification.

### Limits carried forward

- Phase 3 owns backup retention, disk exhaustion, abandoned staging,
  shutdown after checkpoint failure and OS or power interruption. Keep
  conflict copies until the author has verified both versions.
- Phase 4 owns the cost of repeated hashing, complete snapshots and the
  additional storage needed during review.
- Phase 5 repeats the interruption matrix on Windows, Linux and packaged
  builds. Include unsupported volumes, directory swaps and failures during
  rollback itself. The native Rust checks and rendered shell checks do
  not establish a full packaged desktop workflow.

## Phase 3 — Durability, backups and shutdown

SAVE-05 through SAVE-07, SAVE-11 and SAVE-12. Depends on trustworthy
checkpoint validation. Evaluate FULL synchronization on authoritative writes.
Validate self-contained recovery artifacts and referenced bytes before
installing a candidate. Archive the current state, rotate the epoch and
reconcile the portable copy before declaring success. Pin a generation for
portable backup and verify the destination before publishing it.

Keep failed close recoverable with retry, recovery copy and cancellation.
Require an explicit decision before abandoning unconfirmed input. Reclaim
abandoned staging and locks without disturbing live owners. Test disk full,
denied writes, unresponsive webviews, missing original assets, restore failure,
concurrent backup, stale locks and power interruption. Verify that a failed
restore leaves the previous runtime usable.

## Phase 4 — Reduce save and checkpoint cost

After correctness checks are in place, measure document acknowledgement,
startup, clean barriers and asset-heavy export. A small edit currently causes
whole-project rendering and repeated asset hashing. Watcher startup verifies
the inventory with streamed reads. Cleanup now targets stale entity
directories. The Phase 2 checks read the portable tree before and after
installation. On the local macOS test build, three text edits with one
unchanged 32 MiB attachment took 223–349 ms each to checkpoint. Separate
inventory scans took 62–95 ms. Editor acknowledgement and p95 need separate
measurements. Measure each verification pass before optimizing it.

Evaluate transactional dirty-path tracking, reuse of verified immutable asset
hashes, clean barrier shortcuts, indexed membership checks, bounded watcher
reads and receipt retention. Preserve a full deterministic export as a
reference. Compare incremental and full inventories under concurrent edits.
Proposed targets on representative hardware are p95 below 100 ms for normal
document saves and below 50 ms for clean barriers, zero unchanged asset bytes
reread on a normal text export, no full scan on normal clean open and a
two-second background idle delay. Define fixture sizes and hardware before
making these release thresholds.

## Phase 5 — Failure and recovery matrix

Automate the earlier checks across supported platforms. Interrupt mutations,
file installation, Git operations, backups and restore at each durable
boundary. Include malformed paths, damaged databases, concurrent editors,
native close with plugin drafts and projects with thousands of entities and
multiple gigabytes of assets. Compare acknowledged edits, revisions and
asset bytes after reopen and clean rebuild. Record any permitted loss window
separately for application, OS and power failure.

## Open decisions

- Decide whether an additional local draft journal is warranted for crashes
  before a save starts. Define retention and privacy before keeping drafts.
- Set retention and storage budgets for proposed rotating recovery snapshots
  and request receipts without compromising supported retries.
- Choose the default durability setting after measuring FULL on supported
  filesystems and documenting the user-visible guarantee.
