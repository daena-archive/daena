# Everyday authoring in Daena

Phase 1 covers [opening entries and searching collections](../ui/UI_UX.md#opening-entries-and-searching-collections)
and [returning from Lore to Tree](../ui/UI_UX.md#lore). Phase 2 covers
[workspace layout and editor controls](../ui/UI_UX.md#workspace-layout) and
[Quick Open to the side](../ui/UI_UX.md#side-by-side-tabs). Phase 3 covers
[empty collections and creation](../ui/UI_UX.md#contextual-new),
[relationship discovery](../ui/UI_UX.md#inspector) and
[archive recovery](../ui/UI_UX.md#collection-rows) (W7–W10).
Keep the existing two tab groups, independent
histories, resizable columns, visual theme and keyboard shortcuts.

The [UI contract](../ui/UI_UX.md), [tabs guide](../ui/TABS.md) and
[desktop editor behavior](../ui/TABS_DESKTOP.md) describe the current rules.
The following priorities reflect interruption to a writing session and how
often a task is likely to recur. They are judgments from a walkthrough,
without usage analytics or user interviews.

## What happened in the desktop app

In a new project on macOS, I created two people and a manuscript, wrote in
Lore and Writing Studio, edited a summary, opened a character beside the
draft, searched, archived and restored a person, added a parent and followed
the link through Houses → Tree. I also checked Home and the empty Timeline
and Houses views. The manuscript, Lore text, summary and relationship count
survived closing and reopening the project.

### Original high-priority findings

W1–W4 describe the original failures and their regression checks.

| ID | Reproduction and impact | Proposed change and acceptance check |
| --- | --- | --- |
| W1 · Blocker | In Lore, hide content and click the selected row. The editor stays hidden. Hide the other two panes too, then create a person. The new name appears on the tab above an empty workspace. This looks like a failed save. | Keep content available by default. Reject or repair an all-hidden layout, including stored preferences. Explicit Open and successful Create reveal the target, even for the current ID. Verify row, Quick Open and New with every supported pane combination, then reopen the project. |
| W2 · High | Open a manuscript and use Quick Open → Option+Enter on a person. Both groups stack a list, editor and inspector. The only manuscript row was nearly invisible. Reading a note beside a draft required managing both layouts. | Apply the [compact layout](#workspace-layout-checks) independently to each group. Both texts should be visible immediately, with no manual pane changes. Closing the split should restore the wider layout. |
| W3 · High | With Person collapsed, search Lore for one existing person. The list showed **PERSON 1** and **1–1 of 1**. The name stayed hidden and Return did nothing. A newly created person's row was also hidden until the group was expanded. | Show matching rows during search, with type labels. Return opens the highlighted match after results settle. Clearing search restores grouping, expansion and scroll. Reveal a new selection on the current page. If filters exclude it, explain why and offer **Clear filters**. Never silently change the open editor as the author types. |
| W4 · High | In Houses → Tree choose a root, then **Open in Lore**. Twice, Back led to an unselected Lore library. On the first pass a second Back showed the root picker. The author lost the family context. | Restore the [documented return path](../ui/UI_UX.md#lore). One Back restores the same root and person dock. Forward reopens the same character. Verify both groups, cancelled navigation and an entry already being edited on the other side. |

### Reduce repeated friction

| ID | Observation | Proposed change and acceptance check |
| --- | --- | --- |
| W5 | Quick Open showed shortcuts for Open and a new tab. Option+Enter worked from Writing, but the footer omitted it. | For results that support it, show **Open to the side** and the platform shortcut. Offer a pointer action on the highlighted result. Verify keyboard and pointer take the same route and leave the source tab intact. |
| W6 | At half width, the editor toolbar wrapped to three rows. In the short Writing pane only the first row was fully visible. Lore put a pencil beside the title and Archive below the document. Writing put Rename and Archive next to the title. | Keep common formatting, linking and Find reachable in one compact row. Put remaining commands under **More** with keyboard access. Use the same **Edit identity** and **Archive** menu in both headers. Preserve the current editing mode, save signal and confirmation. Check long titles and focus return. |
| W7 | With no links, Relationships showed only collapsed module names and zeroes. A character's Parents field was under Houses. The accessible name for editing the resulting link included `family_parent_of`. | Add short previews from available field labels, such as **Houses · Parents, Children, Partners**. Keep [module ownership and field order](../ui/UI_UX.md#inspector). Use human labels for link actions. Verify an author can identify Parents before expanding a group, add a link and return to the invoking control. |
| W8 | Empty Lore, Timeline and Houses each offered New twice inside the workspace, **Choose an entry** in the middle and **Nothing selected** on the right. The first-use guide could add another prompt. Lore's **New** led straight to Person, with **All templates** inside that form. | Give the empty workspace one primary task. Show the contextual type on the action, such as **New person**, with a direct route to other templates. Keep global New and its shortcut. Defer the empty inspector. Distinguish an empty project from zero search matches and offer **Clear search** first for the latter. |
| W9 | Home put summary counts and the workspace directory above **Recently updated**, duplicating destinations in the rail. One-item collections still showed disabled Previous and Next. Writing displayed **1 manuscripts**. | Put recent work first when available, or a first-entry action when empty. Keep project tools accessible. Hide pagination when there is only one page and fix singular counts. Verify zero, one, exactly one page and one extra item, including manuscript outlines. |
| W10 | After archiving the only search result, focus went to the web content. The **View Archive** notification has a 3.5-second timer. Project → Archive still worked after it disappeared. Closing the fields dialog returned focus to the enclosing panel. | Return focus to the next row, search when empty, or the field-dialog trigger as appropriate. Pause dismissal during hover or focus and add Archive to Quick Open. Check the whole archive and restore path by keyboard. Keep permanent deletion exclusively in Project Center. |

## Workspace layout checks

At a 1440 px window width with the rail expanded, the divider reported
610 px per side. In the same split, hiding both collections and both
inspectors took four toggles. The visible manuscript body grew from roughly
180 to 400 logical pixels in height, estimated from the two desktop views.
The larger view still had three rows of formatting controls.

**Keep one document in each group.** Lists and details help the author
work on that document. A split should immediately show what the author
chose to compare.

```text
Wide group, with Details pinned
Rail │ Entries       │ The Observatory                     │ Details
     │ Search        │ Draft text…                         │ Status
     │ Chapter list  │                                     │ Links

Two compact groups
Rail │ [Manuscripts]  The Observatory  [Details] │ [Entries]  Mara Venn  [Details]
     │ Draft text…                               │ Character notes…
     │                                           │
```

Use the [workspace layout contract](../ui/UI_UX.md#workspace-layout) for the
current defaults and breakpoints. Repeat the split from Writing and Lore with
custom column widths. Check that closing a group restores the wider layout,
that Escape returns focus and that one group's panels leave the other usable.
Check the [existing folding rule](../ui/TABS.md#narrow-windows) separately.

## Delivery order and checks

1. **Restore trust in opening and returning** (W1, W3, W4). Native macOS
   checks confirmed same-row recovery, creation with content hidden, Quick
   Open, filtered results, clearing a search, and Back and Forward in both
   groups. Recheck with a large collection and on Windows and Linux. Include
   stored layouts with every pane hidden and a blocked save before leaving
   Tree. Keep these checks independent of the layout redesign.
2. **Test the split with real editors** (W2, W5, W6). On macOS, opening a
   person beside a long-titled manuscript by pointer and Option+Enter showed
   both texts immediately. The draft retained undo through temporary panels.
   Both entries reopened together after restarting. The walkthrough covered
   intermediate Details, closing the split, keyboard access to More and
   cancelling both header actions with focus return. At 1100 × 720, changing
   the rail folded and unfolded the split without losing a fresh edit or
   its undo history. Repeat with caret movement across sides, a refused save
   and long manuscripts. Keep the [workspace view](../../src/lib/location/LocationView.svelte)
   and [local layout preferences](../../src/lib/shell/workbench-persistence.ts)
   independent of the native editor lifetime.
3. **Simplify the surrounding tasks** (W7–W10). The macOS walkthrough covered
   empty Lore, Timeline, Houses and Writing, the template gallery, recent work,
   a parent link from the collapsed preview, and focus return from both
   dialogs. Archiving the only match returned to search. Quick Open and
   Restore worked by keyboard after the notification expired. Archiving
   another row by pointer kept the manuscript visible and moved focus to
   the next name. Both the text and link survived reopening. Repeat the full
   sequence separately by keyboard and pointer without a guide. Include
   hovering and focusing the notification, cancelling confirmation, and
   checking pagination at and just above a page of outline roots.

### Release gates

- Repeat at 1100 × 720, 1280 × 800 and 1440 × 900 with the rail open and
  collapsed. Test both sides of the 760 and 1180 px **group** breakpoints,
  plus the separate compact tab strip and split-folding thresholds. At the
  reviewed 1440 px split target at least 350 px of visible manuscript body,
  no clipped commands and zero manual toggles to compare two entries.
- Use existing Svelte components, CSS container queries, icons and paged
  results. Add no runtime dependencies, editor instances, whole-project
  queries or per-keystroke layout measurements. Compare compressed initial
  JS and CSS with the baseline build. Investigate any growth before release.
  Verify the [editor retention limit](../ui/TABS_DESKTOP.md#editor-behavior)
  and compare typing and resizing on the same long manuscript.
- Run focused navigation, location, Quick Open and lifecycle checks as
  applicable, then `rtk deno task check:writing-tabs`, `rtk deno task check`
  and `rtk deno task build` for the integrated change. Repeat save, close and
  reopen in Tauri, including a refused save. Keep the
  [save recovery checks](save-reliability.md) in place.

### Split restoration

On macOS, hiding the window as the project opened could leave Writing on
“Loading plugin view…” beside an editable Lore entry. The saved draft could
be revealed by closing the other group. The [desktop restoration check](../ui/TABS_DESKTOP.md#desktop-checks)
now covers reopening with either group active, including background opens.
The development app and a standalone debug bundle restored both texts without
a pane change. Repeat on Windows and Linux as part of desktop validation.

### Still to validate

#### macOS paste and undo

**Open.** Investigate the [intermittent Cmd+Z failure in Writing](../ui/TABS_DESKTOP.md#macos-writing-issue-after-pasting).

1. Open a manuscript beside a Lore entry in the macOS app. Place the caret
   in the manuscript, paste several paragraphs in one operation and press
   ⌘Z once without making another edit.
2. Repeat with the same starting text and selection, this time dragging
   the split divider between the paste and ⌘Z. Record which pane has focus
   when you undo and whether the pasted text remains.
3. Repeat each case with **Edit → Undo** in the macOS menu bar and with
   **More → Undo** in Writing. Use a fresh paste for each attempt. Record
   how often each route fails and whether you used a physical keyboard
   or simulated keystrokes.

One Undo should restore the manuscript to its exact pre-paste text. One
Redo should restore the entire paste. Neither action should change the
neighboring entry.

#### Broader validation

The walkthrough covered a small project on one Mac. Validate large collections,
long manuscripts, zoom, screen readers, Windows and Linux before generalizing.
Ask authors to find a person, keep them beside a draft, add a parent and
return from Tree without prompting. Record wrong turns, required pane toggles
and whether they can tell what was saved. Use that evidence to settle default
Details visibility. Language editing, imports, AI and snapshot recovery need
separate task checks. Maps was absent from the new project's enabled workspaces.
Keep its [desktop checklist](maps-ux.md) and the
[deferred tab work](tabs.md) separate from this proposal.
