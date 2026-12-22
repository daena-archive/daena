# Observed issues

Use the next unused ID, **OBS-117**, for a new report. Record the steps,
observed and expected behavior, and a first check. Keep suspected causes
separate from observations. Reopen a recurrence under its original ID.

## Desktop QA priorities

Two checks remain open. Use a disposable project for both.

- [OBS-003](#obs-003--writing-paused-for-a-checkpoint-review-with-matching-contents) needs a development reload and a trace if the checkpoint warning recurs.
- [OBS-004](#obs-004--undo-leaves-pasted-paragraphs-in-place) needs physical Mac keyboard verification after pasting.

## Fixed and awaiting desktop retest

OBS-100 and OBS-102 through OBS-116 passed automated regression checks.
The [QA handoff](./ADDRESSED_ISSUES.md#ready-for-desktop-retest) contains
the expected results and [reproduction steps](./ADDRESSED_ISSUES.md#desktop-retest-scenarios).
Reopen a failing case here with its original ID and the build tested.

## OBS-003 — Writing paused for a checkpoint review with matching contents

**Awaiting development reload verification · High · macOS**

The packaged retest passed on 20 December. Repeat the chapter creation
steps below during a frontend rebuild.

In a disposable project, the app returned to the welcome screen several
times while the frontend was rebuilding. After reopening the project and
creating a manuscript with the content pane hidden, Writing appeared and
then became read-only. **Review portable files** reported that the file
contents matched and recommended refreshing the checkpoint inventory.
**Keep local** restored editing. The new text survived closing and reopening
the project.

**Packaged reproduction** — Review interrupted the original desktop pass
twice without a development server or external edits.
The timing is intermittent. Use a disposable project.

1. Create a manuscript and link a Lore person. Archive the person in the
   other pane. Reopen the project and restore the person from Archive.
   Return to the manuscript and choose **New in this manuscript**.
2. Create a chapter, immediately enter `Signal fires dotted the coast.`,
   then try to archive its parent from the list while the chapter is open.
3. If **Needs attention** appears, open **Review**. Expand the chapter's
   `document.md` and `entity.json`. Before applying anything, compare
   the actual files and the hashes in `checkpoint.json`. Cancel, refresh
   project status and open Review again.

**Observed** — The book remained in the collection and the editor
paused. Project status initially said the chapter was queued for local save.
Review showed the sentence under Local and **File absent** under Portable.
While the dialog still said absent, the file contained the sentence and
all 18 tracked files matched their checkpoint hashes. After refresh the
chapter showed as saved, the conflict remained and a new review said
**The file contents match**. Applying **Keep local → Save both and apply**
in that matching state restored editing. The chapter survived reopening.

Archiving and restoring the book then succeeded. On returning to the book
and trying to create another chapter, the matching-content warning recurred
behind the creation dialog.

**Packaged retest · 19 December 2026** — The warning still interrupts local
edits. The creation dialog now explains the pause, offers review and retains
the entered title. The checkpoint interruption is separate.

1. In a split workspace, keep a manuscript with a generated mention open
   beside the linked person. Use Find in the manuscript for `Mira`, press
   Escape, then rename the person with **Edit identity** and Return.
2. Change **Mira Vale** to **Mira Shore**, then **Mira Lake** with Article
   visible. Repeat Find and Escape in Edit before renaming to **Mira Del Rio**
   and again to **Mira Bay**. Leave the project open and check its status.
3. After the fourth rename, both editors became read-only. Review reported
   matching contents. All 15 tracked files matched the hashes in checkpoint
   generation 94 and SQLite's integrity quick check returned `ok`.

The same warning appeared after restoring a manuscript and after adding
the restored person to an empty House via **Add existing**. Review again
reported matching contents. In a second empty House, **Create person**
showed the new member in Tree while Review listed its `entity.json` and
`relationships.json` as absent from Portable. After **Keep local → Save
both and apply**, the next creation was still paused with a matching review.
These trials used the packaged app without external edits.

**Packaged retest · 20 December 2026** — The warning did not recur
during four consecutive renames with a live manuscript mention, archiving
and restoring the linked person and manuscript, or adding an existing
and a new member to separate Houses. The chapter text and new member
survived reopening. All 40 tracked files matched checkpoint generation
136 at the end. This run did not exercise development reloads or capture
a failing watcher event.

**Pass condition** — Local saves complete without a project-wide review.
Compare rapid saves with a slow run. If the warning recurs, capture watcher
events, review snapshots and checkpoint generations before recovery.

## OBS-004 — Undo leaves pasted paragraphs in place

**Awaiting physical keyboard verification · High · Writing Studio and Lore**

The [earlier paste issue](./ui/TABS_DESKTOP.md#macos-writing-issue-after-pasting)
passed with simulated shortcuts and menu commands. Repeat the steps with a
physical Mac keyboard in standalone and split views. Press ⇧⌘Z after each
successful Undo and verify that only the focused editor changes.

1. Open a manuscript in Edit mode. Put the caret at the end of existing
   text and note the word count.
2. Paste ` Amber start.`, a blank line and `Amber end.` in one operation.
   With the insertion point still in the document, press ⌘Z once.
3. Repeat with fresh text using macOS **Edit → Undo**. Compare with the
   editor's **More → Undo** and **Redo**. Repeat beside a Lore person
   using **Quick Open → Option+Return** and test each editor separately.

**Original observation** — ⌘Z left the paste in place in three Writing
trials (two single-pane and one split) and one split Lore trial. A fresh paste in
Writing also survived **Edit → Undo**. The split documents stayed at 16
and 9 words. **More → Undo** in Lore reduced only Lore to 5 words, then
the same command in Writing reduced only Writing to 12. Toolbar Redo
also restored a standalone paste. No divider drag was needed.

**Packaged retest · 19 December 2026** — Simulated ⌘Z and ⇧⌘Z, macOS
**Edit** commands and the editor toolbar worked in standalone and split
Writing and Lore. In split view, Writing went from 7 words to 11 on paste,
back to 7 on Undo and to 11 on Redo. Lore went from 6 to 10 to 6 to 10.
The other pane stayed unchanged. The shortcuts also removed and restored
a pasted name in a standard text field. Physical keys remain untested.

**Pass condition** — One Undo removes exactly one paste from the focused
editor. Redo restores it. Record which editor receives each command and
compare physical shortcuts with the native menu and toolbar.

## Reserved issue numbers

Keep all IDs through OBS-116 assigned, including those awaiting verification.
These reports passed desktop checks.

| Verified | Resolved reports |
| --- | --- |
| Earlier import checks | OBS-001 and OBS-002. [Imported Markdown](./import/EXTERNAL_IMPORT_SYSTEM.md#editing-imported-documents) and [attachment visibility](./import/EXTERNAL_IMPORT_SYSTEM.md#attachments-on-mapped-entries) passed for the [tested import and recovery cases](./import/EXTERNAL_IMPORT_SYSTEM.md#progress-and-desktop-verification). |
| 19 December 2026 | OBS-005 through OBS-016 and OBS-018 through OBS-025 |
| 20 December 2026 | OBS-017, OBS-026 through OBS-099 and OBS-101 |
