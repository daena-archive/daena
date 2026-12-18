# Observed issues

Use this backlog for unexpected behavior that still needs investigation. Give each
entry a stable ID, record where it happened and what you saw, and suggest a
first check. Keep suspected causes separate from observations. When an issue
is resolved, link the fix or record why it was closed.

## OBS-001 — Saving a small edit changes untouched Markdown

**Open · High priority · Lore and Writing Studio**

On macOS at `f7b6393`, appending one paragraph to an imported reference page
and letting it autosave replaced `![Map](map.png)` with plain `Map`. The image
file remained in the project, but the document lost its reference. In a Lore
entry, the same edit turned YAML frontmatter into a heading and escaped the
brackets in wiki links. Both changes occurred in the original test project and
in a copy rebuilt from its portable files.

**Expected behavior** — Editing one paragraph should preserve links, images
and metadata elsewhere in the document.

**First check** — Create a reference page and a Lore entry directly in Daena.
Include an image inserted through the editor and a link. Compare the saved
Markdown before opening, after opening without editing, and after appending
a sentence. Repeat with pasted frontmatter and wiki links to determine which
constructs are affected.

## OBS-002 — The inspector and editor disagree about attached files

**Open · Medium priority · Lore and Writing Studio**

On macOS at `f7b6393`, an imported Lore entry and a Writing Studio reference
page each showed **Assets 0** and an empty **Attached files** panel. On the
same entries, **Insert image or file → This entry** listed the correct PNG.
The discrepancy persisted after rebuilding the project from portable files.
The affected files were registered as entity attachments under `daena.core`.

**Expected behavior** — Users should be able to find an entry's attached
files in the inspector. Any intentional difference in scope should be clear.

**First check** — On entries created directly in each workspace, attach one
file through the inspector and another through the editor. Compare both lists
before and after reopening. Check whether the attachment namespace explains
which files each list includes, using the imported PNGs as a comparison.
