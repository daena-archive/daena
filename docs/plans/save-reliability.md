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

Phase 3 implementation and local macOS acceptance checks are complete.
The [Phase 5 matrix](#phase-5--failure-and-recovery-matrix) retains the
physical interruption and cross-platform checks. See the [runtime durability](../storage/STORAGE.md#4-runtime-mutation-and-generation-rules)
and [backup contracts](../storage/STORAGE.md#portable-and-recovery-backups).

### Findings and checks

- **SAVE-05**. Database-only backups could leave attachments unreadable
  when the original bytes disappeared. The new recovery format includes verified assets.
  Restore archives the old state and reconciles the portable tree under a
  new database epoch. Disposable projects recovered missing runtime bytes, survived
  deletion and rebuild of `.daena/` and restored the previous state from an
  archive moved outside that directory. Corrupt databases, missing or changed
  bytes, another project and unverified legacy folders were refused. A busy
  destination during final SQLite installation rolled back the portable files
  byte for byte. The old writer still accepted an edit and checkpoint.
  [Retention](../storage/STORAGE.md#recovery-retention) limits verified
  automatic rollback points after success. Count and byte-limit tests
  preserved the selected source, the newest two, manual and legacy
  backups, extra files and a damaged archive.
- **SAVE-06**. A failed native close now offers retry, a recovery copy or
  cancellation. A silent shell needs explicit consent to discard drafts.
  Native state tests cover stale decisions, late acknowledgement, retry,
  cancellation and recovery failure. Shell tests cover failed project close,
  switch and restore followed by retry. Rendered Project Center checks
  distinguish restoration from cancelled or failed operations.
  In an isolated macOS Tauri app bundle, a damaged checkpoint triggered
  the native Quit sheet. Keep open allowed a second edit. Save recovery
  copy preserved both edits in application data. After repair, Retry
  closed cleanly. Fresh SQLite reads verified both edits and matching
  generations in the project. The recovery database passed its integrity
  check. A silent webview required explicit consent. A webview that
  acknowledged and then stalled waited for another Quit request before
  offering the override. Keep waiting and explicit discard both worked.
- **SAVE-07**. Use FULL for runtime writers. On local macOS storage, 100
  isolated 4 KiB document writes per mode with export paused measured
  median and p95 of 0.142 and 0.193 ms under NORMAL, compared with 0.147
  and 0.213 ms under FULL. This small local cost supports the stronger
  default. The sample excludes editor debounce and IPC. SQLite page limits
  forced `SQLITE_FULL` without advancing the generation or losing the previous
  document. Retry and reopen preserved the replacement.
  A child process exited with committed WAL frames followed by a spilled
  transaction. Removing the last 512 bytes of that uncommitted tail left
  the acknowledged document and attachment intact on reopen and after
  a clean rebuild. Forced exits before and after restore commit recovered
  the corresponding old or new generation and epoch. Both kept the archive.
  This covers a torn uncommitted tail and process death. No hardware
  power interruption was performed.
- **SAVE-11**. A transient reopen failure in the parallel core suite led to
  a duplicate descriptor test. Explicit release frees the OS lock even
  while a duplicate remains open. Tests also cover a live owner, an abandoned
  guarded lock and conservative cleanup of marked pre-install stages.
  Stages with originals or unknown ownership remain untouched.
- **SAVE-12**. A portable backup now includes `checkpoint.json` and verifies
  the selected destination directly. Tests cover a competing exporter,
  a dirty generation after the barrier, invalid paths and reopening a
  files-only copy. The desktop command holds the writer while copying.
  Measure the delay on large projects before relaxing that serialization.
  On a 48 MiB HFS+ disk image, both backup paths refused insufficient
  space and a read-only mount without publishing a partial folder.
  Retrying on writable storage recovered the 8 MiB asset. The opt-in
  `destination_volume_backup_failures` test uses a disposable mount and
  expects the OS error configured for that mount. Tests also changed
  the source inventory, copied project data, database and recovery marker
  during staging. All were refused. Process exits on either side of
  publication exposed either no final folder or a usable copy.
  Folder restore recovered an attachment after removing the source project
  and survived rebuilding the target from portable files.

### Limits carried forward

Automatic cleanup skips unknown ownership, damaged data and external
staging. Review old copies using the [retention guidance](../storage/STORAGE.md#recovery-retention).
Verification re-reads stored bytes and holds the project writer. The
[review and backup measurements](#review-backup-and-receipt-costs) support
keeping those checks. Writes after final verification remain possible.

## Cross-phase review before Phase 4

The review reproduced five failures across Phases 1–3. Keep these checks
when changing save scheduling, receipt retention or checkpoint validation.

| Risk | Regression and acceptance result |
| --- | --- |
| SAVE-01, SAVE-02 | Disabling a rendered editor during debounce delivered the final text once. With watcher diagnostics active, the store retained that text, refused departure and saved it exactly once when review permitted the runtime write. |
| SAVE-04 | A title changed twice while the document stayed the same. Overwrite refreshed the saved value, then detected a deletion. Only a new decision wrote the draft. An unrelated field kept its earlier revision. |
| SAVE-02, SAVE-08 | An unavailable archive blocked both Git reset and upstream restore before HEAD moved. Blocking database preparation after reset left the checkout intact through flush and reopen. The earlier false clean state could silently reverse the reset. |
| SAVE-05, SAVE-10 | Restoring a portable folder over a clean project preserved a usable rollback archive. Reopen rejected an old first-write request for a now absent document. A busy SQLite destination left the epoch unchanged and permitted the same restore request on retry. |
| SAVE-05, SAVE-12 | Corrupt runtime bytes or missing bytes in both original locations prevented a safe in-place restore. A verified backup produced a separate project with the original text and attachment. Its files rebuilt after removing `.daena/` in the disposable copy. Damaging the backup itself prevented recovery. |

The [editor](../storage/STORAGE.md#editor-saves), [Git](../storage/STORAGE.md#8-git-backups-plugins-and-derived-data)
and [backup](../storage/STORAGE.md#portable-and-recovery-backups) contracts
describe the resulting behavior. Rendered Project Center checks cover the
separate recovery action and its success and error messages. Repeat the
complete folder selection and reopen workflow in packaged desktop builds
under Phase 5. A project that cannot open or lacks readable project
metadata still needs independent recovery. Preserve its original directory.

## Phase 4 — Reduce save and checkpoint cost

### Measured behavior

The [checkpoint contract](../storage/STORAGE.md#5-checkpoint-export)
covers incremental entry saves, verification and full export fallback.
The proposed local p95 targets are under 100 ms for a normal runtime
save and under 50 ms for a clean barrier. Both fixtures meet those
targets. Export is separate from acknowledgement and the two-second
background idle delay.

These are p95 milliseconds over 20 warm samples per operation on an Apple
M4 Pro with 24 GiB of memory, local APFS, macOS 27.2.1 and the Cargo test
profile. Each project has a 165 KiB Markdown document. One adds 99 short
documents, the other a single unchanged 32 MiB attachment.

| Operation | 100 entries, baseline → current | With attachment, baseline → current |
| --- | ---: | ---: |
| Revision-checked SQLite acknowledgement | 3.3 → 3.1 | 3.4 → 2.6 |
| Checkpoint after one document edit | 147.3 → 45.4 | 240.7 → 42.6 |
| Clean checkpoint barrier | 107.5 → 7.6 | 197.8 → 6.0 |
| Reopen and complete the startup barrier | 119.0 → 19.3 | 203.2 → 18.0 |
| Independent full portable verification | 17.8 → 18.8 | 62.0 → 17.3 |

The separate runtime attachment verification fell from 67.4 to 15.2 ms
with Apple Silicon SHA-256 acceleration. Full verification still scales
with attachment size. On warm APFS, counters showed zero unchanged
attachment bytes read during text and inspector exports, no recursive
layout scans on clean reopen or initial watcher verification, and one
inventory file checked for one known event. Startup still reads project
metadata and the inventory and checks file and directory identities.
This work scales with path count. Missing or damaged hints require fresh
verification.

For eight short documents and eight inspector namespaces changed together
in a 100-entry project, incremental publication took 256 ms at p95 against
359 ms for alternating forced full exports. Installing 16 changed files
still takes substantially longer than publishing one. The initial watcher
check took 4.3 ms and a known path took 0.8 ms at p95, including opening
a read-only connection. These timings exclude OS event delivery, watcher
registration, editor debounce, IPC and rendering. Repeat
`save_checkpoint_latency_benchmark` and `checkpoint_delta_batch_benchmark`
serially on an idle machine. These small samples establish local comparisons
only.

### Correctness checks

- A full render after mixed edits produced no replacements. Rebuilding
  after deleting `.daena/` retained first and subsequent notes, attachments,
  untouched fields, namespace ownership and last-key removal.
- An overlapping writer kept its newer edit pending. Incomplete tracking,
  structural changes and export failures forced full rendering. A failed
  acknowledgement rolled back the mixed publication, including the marker.
- Same-size damage with restored modification times to either attachment
  copy blocked clean and dirty barriers. Changed paths, a symlink swap on
  reopen, unsafe field names, marker changes and extra files were detected.
  The watcher retained pending events and required full verification after
  overflow. The post-subscription check still covers the registration gap.

### Review, backup and receipt costs

One local `checkpoint_review_space_benchmark` with a 32 MiB attachment and
1,000 entry saves measured core call duration and peak additional logical
file lengths during each call. Review took 82 ms with no observed growth.
Preserving both copies and applying the external version took 441 ms and
98 MiB. Allow room for the two versions and recovery data. A recovery
backup took 56 ms and 33 MiB, a portable backup 145 ms and 32 MiB, and
snapshot replacement with its rollback archive 100 ms and 34 MiB.
These are individual measurements. Sampling every two milliseconds can
miss short-lived files and counts hard-linked names separately. Neither
allocated disk blocks nor queueing time under contention was measured.
Keep independent byte checks on these operations.

The 1,000 completed receipt rows held 244,000 bytes of text. After snapshot
replacement the invalidated rows held 81,000, excluding SQLite page and
index overhead. Keep the IDs until a replacement can reject delayed
first writes after restore. Age alone cannot establish that a retry is safe.

### Verification carried into Phase 5

- Repeat the core and editor measurements on packaged builds, representative
  large projects and other supported platforms before setting release
  thresholds. Include cold caches, coarse timestamps and unsupported volumes,
  and separate the background idle delay from writer queueing and export.
- Measure actual peak allocation and writer contention during concurrent
  backup, review and restore with multi-gigabyte attachments. Check delayed
  first writes and invalidated IDs before adopting any receipt budget.
- Compare incremental and full inventories under interruption, directory
  swaps and rollback on each supported filesystem. Include missing hints,
  watcher overflow, timestamp collisions and independent byte verification
  for damage that leaves metadata unchanged.

## Phase 5 — Failure and recovery matrix

Automate the earlier checks across supported platforms. Interrupt mutations,
file installation, Git operations, backups and restore at each durable
boundary. Include malformed paths, damaged databases, concurrent editors,
native close with plugin drafts and projects with thousands of entities and
multiple gigabytes of assets. Compare acknowledged edits, revisions and
asset bytes after reopen and clean rebuild. Record any permitted loss window
separately for application, OS and power failure.

- Use disposable hardware or a VM with controlled power interruption during
  WAL sync, asset installation, publication and restore. Compare acknowledged
  generations, archive availability, integrity and exact bytes on each
  supported filesystem. Repeat denied writes during final rename and sync.
- Repeat native close tests on signed release bundles, including a stalled
  shell with hidden plugin drafts. Simulate a window destruction failure
  after project release and verify the shell can resume. The local native
  prompt checks used a debug app bundle and a disposable profile. Failed
  destruction was exercised at handshake level only.
- Check legacy PID-only lock recovery on non-Unix systems. Never reclaim a
  live owner or delete unrecognized staging or displaced originals.

## Open decisions

- Decide whether an additional local draft journal is warranted for crashes
  before a save starts. Define retention and privacy before keeping drafts.
- Decide whether scheduled snapshots are needed beyond automatic rollback
  points. Set a separate request-receipt budget without compromising retries.
- Revisit the FULL default only if representative measurements on other
  supported filesystems show unacceptable save latency. Document the
  durability tradeoff before offering a different mode.
