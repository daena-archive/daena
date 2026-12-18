# External import follow-up

The [import contract and desktop checks](../import/EXTERNAL_IMPORT_SYSTEM.md#progress-and-desktop-verification)
cover Phases 1–3. [ADR 0008](../adr/0008-reviewed-external-imports.md)
records the boundaries that future changes must preserve.

## Current priority

### Phase 3 finding 4 — Explain a changed attachment

When a file changes after validation, commit safely rejects the import. The
current hash error gives the author no filename or recovery step. Identify
the source-relative file and direct the author to restart analysis. Keep
absolute machine paths out of the message.

Suggested message for a changed ZIP entry

> Notebook/map.png changed after validation. No entries were imported.
> Start over and analyze the ZIP again to review the updated file.

Verify with two different valid PNGs. Replace the selected file between
validation and confirmation, including on a plan that expects to reuse it.
Check that the message identifies the file, no partial entry or attachment
appears, and a fresh review accepts the changed bytes. A changed image on an
existing entry should count as a new attachment and preserve the earlier file.

## Proposed Phase 4 checks

- **Interruption and recovery.** Cancel during analysis, reopen after a failed
  import and verify a new session can start. Check that the last good
  checkpoint rebuilds without partial content or abandoned staging.
- **Invalid inputs and stale plans.** Exercise a corrupt archive, a missing
  attachment and a target edited after validation through the desktop dialog.
  Verify the author can correct the source or refresh the plan without losing
  existing work. Repeat the focused import regressions when these paths change.

## Deferred

ODT and RTF remain subject to the [format acceptance criteria](../import/EXTERNAL_IMPORT_SYSTEM.md#deferred-odt-and-rtf-support).
Keep additional adapters and broader workflow changes driven by concrete
source examples. Before extending compatibility claims, exercise representative
exports on the target platform through review, editing and checkpoint recovery.
