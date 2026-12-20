# Observed issues

Use the next unused ID, **OBS-102**, for a new report. Record the steps,
observed and expected behavior, and a first check. Keep suspected causes
separate from observations. Reopen a recurrence under its original ID.

## Desktop QA priorities

- [OBS-003](#obs-003--writing-paused-for-a-checkpoint-review-with-matching-contents) needs a development reload check and a trace if the checkpoint warning recurs.
- [OBS-004](#obs-004--undo-leaves-pasted-paragraphs-in-place) still needs a physical Mac keyboard check after pasting.
- [OBS-100](#obs-100--chronology-clips-the-digits-that-distinguish-adjacent-ticks) still makes adjacent dates and hours look identical in narrow groups.

Desktop retests on 20 December 2026 used packaged Daena 0.1.0 debug
builds on Apple silicon running macOS 27.2.1. Native UI automation
exercised three disposable projects at `e5405ad6` and a fresh project at
`0d952c54` with rebuilt Writing and Timeline bundles for the Profile and
split-view checks. See the [QA handoff](./ADDRESSED_ISSUES.md) for the
regression checklist.

## OBS-003 — Writing paused for a checkpoint review with matching contents

**Open · High · macOS development and packaged debug builds**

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

**Expected and first check** — A normal local edit should not require a
project-wide choice. Record checkpoint generations, watcher events and
review snapshots during rapid saves and compare with a slow run. Retain
the development reload case as a separate check. The trigger is unknown.

## OBS-004 — Undo leaves pasted paragraphs in place

**Awaiting physical keyboard verification · High · Writing Studio and Lore**

An author trying to reverse an accidental paste can leave unwanted text
in a saved document. This extends the [previous Writing observation](./ui/TABS_DESKTOP.md#macos-writing-issue-after-pasting).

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

**Expected and first check** — One Undo should remove exactly one paste
from the focused editor. Compare physical keystrokes and the native menu
with toolbar commands in a foreground window. Record which editor receives
each command, including Redo. Use the toolbar and verify the text meanwhile.

## OBS-100 — Chronology clips the digits that distinguish adjacent ticks

**Partially fixed · Medium · Timeline · macOS desktop**

1. Create a Timeline event **Landfall** starting on Gregorian 1850-12-31.
   Leave time and end unset. Open the chronological Timeline view beside
   Writing. If other events exist, search for Landfall so only one item shows.
2. Set the Timeline group to [480 px](./ui/TABS.md#narrow-windows). With
   Timeline on the right, drag the divider to the right limit. Click **Fit**,
   select Landfall in the outline, then zoom out three times and click Fit.
   Read the lower row of ticks in the middle of the chart.
3. Repeat at 522 px per group (1100 px window, collapsed rail, equal split).
   In Events, open Landfall’s Details and add a start time of 12:30.
   Return to Timeline and repeat at both widths.

**Desktop retest · 20 December 2026** — Selecting a date no longer zoomed
to seconds. Fit restored a week for the date and six hours for the timed
event. With no filter, Fit showed both Landfall and a second event in 1250.

At 480 px, 27, 28 and 29 December each appeared as `1850-12-2`. Their
final digits were cut off at the next grid line. The middle dates were
readable at 522 px. With the time set, adjacent hours were indistinguishable
at both widths. At 522 px the labels for 10 through 14 all appeared as
`1850-12-31T1`. The native accessibility text contained distinct full
values even when the visible labels looked identical.

**Expected and first check** — Keep the current [Fit ranges](./ui/UI_UX.md#timeline)
and show enough of each label to distinguish neighboring ticks. Compare
the rendered dates and hours before selection, after Fit and after switching
tabs and returning. Check the middle ticks independently of partially
visible ticks at the chart edges.

## Reserved issue numbers

Keep these IDs assigned. OBS-001 and OBS-002 were resolved earlier.
The dates below indicate when the remaining reports passed desktop retesting.

**19 December 2026**

- OBS-005, OBS-006, OBS-007, OBS-008, OBS-009, OBS-010, OBS-011
- OBS-012, OBS-013, OBS-014, OBS-015, OBS-016, OBS-018, OBS-019
- OBS-020, OBS-021, OBS-022, OBS-023, OBS-024, OBS-025

**20 December 2026**

- OBS-017, OBS-026, OBS-027, OBS-028, OBS-029, OBS-030, OBS-031, OBS-032
- OBS-033, OBS-034, OBS-035, OBS-036, OBS-037, OBS-038, OBS-039
- OBS-040, OBS-041, OBS-042, OBS-043
- OBS-044, OBS-045, OBS-046, OBS-047, OBS-048, OBS-049
- OBS-050, OBS-051, OBS-052, OBS-053, OBS-054, OBS-055, OBS-056
- OBS-057, OBS-058, OBS-059, OBS-060, OBS-061, OBS-062, OBS-063
- OBS-064, OBS-065, OBS-066, OBS-067, OBS-068, OBS-069, OBS-070, OBS-071
- OBS-072, OBS-073, OBS-074, OBS-075, OBS-076, OBS-077, OBS-078
- OBS-079, OBS-080, OBS-081, OBS-082, OBS-083, OBS-084, OBS-085
- OBS-086, OBS-087, OBS-088, OBS-089, OBS-090, OBS-091
- OBS-092, OBS-093, OBS-094, OBS-095, OBS-096, OBS-097, OBS-098, OBS-099
- OBS-101

## OBS-001 — Saving a small edit changes untouched Markdown

**Resolved for the reported import cases · Lore and Writing Studio**

On macOS at `f7b6393`, appending one paragraph to an imported reference page
and letting it autosave replaced `![Map](map.png)` with plain `Map`. The image
file remained in the project, but the document lost its reference. In a Lore
entry, the same edit turned YAML frontmatter into a heading and escaped the
brackets in wiki links. Both changes occurred in the original test project and
in a copy rebuilt from its portable files.

**Expected behavior** — Editing one paragraph should preserve links, images
and metadata elsewhere in the document.

**Resolution** — The [editing rules](./import/EXTERNAL_IMPORT_SYSTEM.md#editing-imported-documents)
preserve imported image and link destinations and keep YAML and wiki syntax
editable. The [desktop checks](./import/EXTERNAL_IMPORT_SYSTEM.md#progress-and-desktop-verification)
confirmed the same result after autosave and checkpoint recovery. This does
not establish round-trip fidelity for arbitrary pasted Markdown.

## OBS-002 — The inspector and editor disagree about attached files

**Resolved for the reported import cases · Lore and Writing Studio**

On macOS at `f7b6393`, an imported Lore entry and a Writing Studio reference
page each showed **Assets 0** and an empty **Attached files** panel. On the
same entries, **Insert image or file → This entry** listed the correct PNG.
The discrepancy persisted after rebuilding the project from portable files.
The affected files were registered as entity attachments under `daena.core`.

**Expected behavior** — Users should be able to find an entry's attached
files in the inspector. Any intentional difference in scope should be clear.

**Resolution** — New imports follow the [attachment ownership rules](./import/EXTERNAL_IMPORT_SYSTEM.md#attachments-on-mapped-entries).
The inspector also includes eligible legacy attachments. Both desktop lists
showed each imported PNG once, including after recovery and a repeat import.
