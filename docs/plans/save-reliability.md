# Save reliability and recovery

Run Phase 5 on packaged builds for macOS, Windows and Linux. Use the
[storage contract](../storage/STORAGE.md) to distinguish pending input,
acknowledged runtime saves and portable checkpoints. Include the
[development reload case](../OBSERVED_ISSUES.md#obs-003--writing-paused-for-a-checkpoint-review-with-matching-contents)
and [Writing webview checks](writing-isolation.md).

## Phase 5 — Failure and recovery matrix

Automate the [regression cases](#regression-cases-by-failure) across
supported platforms. Interrupt mutations,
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

### Regression cases by failure

Use disposable projects. Repeat the complete native workflow, including
folder selection, close and reopen. Verify each module with its own draft
queue separately, including [Studio](maps-ux.md).

| Phase and risk | Exercise | Pass condition |
| --- | --- | --- |
| 1 · SAVE-01, SAVE-03 | Type every 500 ms for two minutes. Switch entries, groups and projects during a delayed save, debounce or refused transfer. Disable editing during portable review. | Check the [five-second scheduling budget](../storage/STORAGE.md#editor-saves). Preserve newer drafts, including hidden tabs, and block departure until the final input saves once. |
| 1 · SAVE-04, SAVE-10 | Race first writes, clear a pending date and change or delete a field twice during overwrite. Drop a reply, retry with and without changed input and interrupt receipt lookup. | Recheck revisions and obtain a new decision for changed values. Preserve unrelated fields. Reject mismatched retries and pre-restore writes. Check Language names, properties and notes commit together or all fail. |
| 2 · SAVE-02 | Edit Markdown and attachments before startup, during export and during rollback. Test both review choices, late changes and failed inventory recording. | Protect both versions until verified. Invalidate stale reviews. Preserve the last good inventory on failure. Block Git reset and upstream restore before HEAD moves if archival fails. After reset, failed database preparation must leave the checkout intact through reopen. |
| 2 · SAVE-08, SAVE-09 | Remove an entity, forge inventory ownership, add unrelated files or malformed plugin records, swap a symlink or parent, race creation and write through an open handle. | Reject partial rebuilds and unsafe replacement or purge. Preserve displaced originals and unexpected edits. Check a clean checkout without a generated manifest and recovery to a sibling from a broken inventory. |
| 3 · SAVE-05 | Restore with a busy database, missing or corrupt assets, a wrong project or a damaged archive. Test count and byte retention limits. | Recover one consistent epoch with verified bytes or roll back to the previous writable state. Preserve the source, newest two automatic copies and protected [backups](../storage/STORAGE.md#recovery-retention). |
| 3 · SAVE-06 | Refuse saves on close, switch, restore and Quit. Test a late acknowledgement, an eight-second stall before and after acknowledgement and a failed recovery copy. | Check retry, cancellation, explicit discard and recovery in a fresh process. A timeout alone must never close the app. |
| 3 · SAVE-07 | Force SQLite exhaustion, a torn uncommitted WAL tail and process death on both sides of restore commit. | Preserve acknowledged documents and attachments. Retry without a false generation advance. Check the rollback archive after restart. |
| 3 · SAVE-11 | Reopen with live, abandoned and duplicated lock handles and interrupted staging. | Respect live owners, release closed writers and clean only recognized disposable stages. |
| 3 · SAVE-12 | Race backup against export. Alter inventory, files, database or marker during staging. Run `destination_volume_backup_failures` with the expected OS error on full and read-only disposable mounts. | Publish a verified folder or none. Retry on writable media. Recover independently after removing the disposable source and rebuild the target from portable files. |

Check independent recovery for projects that cannot open or lack readable
metadata. Preserve the original directory. With corrupt runtime bytes or
missing originals, recover a separate project from a verified backup and
reject an altered backup.

### Phase 4 measurements to repeat

Run `save_checkpoint_latency_benchmark`, `checkpoint_delta_batch_benchmark`
and `checkpoint_review_space_benchmark` serially on an idle machine.
Compare a 165 KiB manuscript with 99 short documents and with an unchanged
32 MiB attachment. Repeat with eight documents and eight inspector
namespaces changed together. Proposed local p95 targets are under 100 ms
for a runtime save and 50 ms for a clean barrier. Measure editor input to
acknowledgement separately from the two-second idle delay and checkpoint.

Check that a full render after mixed edits needs no replacements. Include
first and subsequent notes, namespace ownership and last-key removal.
Overlapping writes must stay pending. Check full rendering after incomplete
tracking or structural change and rollback of the marker on failure.
Verify the subscription gap, changed paths and same-size damage to either
attachment copy even when modification times are restored.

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

## Open decisions

- Decide whether an additional local draft journal is warranted for crashes
  before a save starts. Define retention and privacy before keeping drafts.
- Decide whether scheduled snapshots are needed beyond automatic rollback
  points. Set a separate request-receipt budget without compromising retries.
- Revisit the FULL default only if representative measurements on other
  supported filesystems show unacceptable save latency. Document the
  durability tradeoff before offering a different mode.
