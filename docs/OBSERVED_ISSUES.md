# Observed issues

Use this backlog for unexpected behavior that still needs investigation. Give each
entry a stable ID, record where it happened and what you saw, and suggest a
first check. Keep suspected causes separate from observations. When an issue
is resolved, link the fix or record why it was closed.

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
