# Side-by-side tabs

Shows two tab groups at once, each with its own tabs, so a writer can keep a
manuscript open beside a character, or the wiki beside the chronology. Builds
on workspace tabs (`docs/plans/tabs.md`) and on keep-alive webviews
(`docs/plans/keep-alive-webviews.md`). The state inventory behind this plan is
in `docs/plans/side-by-side-inventory.md`.

The split layout, native instances and group shortcuts are implemented.
Each group has a `LocationStore`,
a `LocationView`, a tab strip and at most one active plugin webview.
The shell owns focus, the divider, project state, shared dialogs and
the webview pool.

Layout A splits the two strips inside the topbar. Section 2 of the
walkthrough records the layout decisions.

## Layout

- **At most two groups, side by side.** Grids are out of scope.
  Each group is a pane with its own live location: workspace header,
  collection, content and inspector, or a plugin surface.
- **One topbar, split at the divider.** Back / Forward stay at the far left.
  The left group's strip spans from there to the divider; the right group's
  strip starts at the divider. Quick Open and the project status stay at the
  far right, after the right strip. With one group the topbar is unchanged.
- **Divider.** A vertical resize handle between the panes, like the
  workbench pane handles. Double-click resets it to half. Each pane has a
  minimum width of 480px. Below twice that plus the rail the split
  folds (see Narrow windows).
- **Focused group.** One group is focused at a time: the last one clicked or
  typed in. Its active tab gets the accent outline. Back / Forward, the rail,
  Quick Open, `⌘T`, `⌘W` and the tab shortcuts act on the focused group.
- **Workbench inside a pane.** Each pane lays out its workbench as today but
  in half the width, so the inspector and collection collapse sooner. The
  existing workbench breakpoints decide that per pane, not per window.

## Intentionally deferred

**Top-bottom tab groups.** A future layout could stack the same two groups
and place the lower group's tab strip above its content. This would require
a horizontal divider, minimum pane heights, folding for short windows and
direction-aware drag targets and focus shortcuts. Switching layouts should
preserve both live editors and remember each layout's divider position.

## Behaviour

- **Splitting.**
  - Tab context menu: "Move to other side" (creates the right group when
    there is one group and the tab is not its only tab).
  - Drag a tab onto the other strip, or onto the right half of the content
    area to create the right group.
  - "Open to the side" in the rail and row menus, and `⌥`-click (Alt-click)
    on rail items, rows, Quick Open results (`⌥↵`), wiki links and hover
    cards. It opens a new tab in the other group, creating it if needed.
  - The move shortcut runs the same action as "Move to other side".
- **Unsplitting.** Closing the last tab of a group removes the group; the
  other group fills the window. A "Close other side" item in the tab menu
  closes every unpinned tab of the other group.
- **The same entry on both sides.** Only one active tab can own a given
  entry. Opening, moving or activating a tab that would cause a collision
  focuses the existing editor. Inactive tabs may retain the same entry.
  Close and prune keep the surviving editor and select a safe neighbour.
  Startup keeps the focused editor. If the other selection has no safe
  neighbour, Home keeps that group's tabs available without opening a
  second editor for the entry.
- **History** stays per tab, as today.
- **Persistence.** Groups, their order, the divider position and the focused
  group are saved with the tabs (`daena:tabs:<root>`), version 2 of the
  stored state. Version 1 state loads as one group.
- **Project switch, close and window close** flush every live location, not
  only the focused one.

### Narrow windows

Below the split threshold (two minimum panes plus the rail) only the focused
group is shown, full width. The topbar shows that group's strip and a small
toggle with a two-pane icon and the other group's tab count that
switches to the other group. Widening the window brings the split back. The
groups themselves never merge on their own.

The compact tab button uses the window width (1180px or less). Folding
uses the space left after the rail (less than 960px). At 1180px with a
220px rail, both compact buttons fit. At 1179px the split folds. Crossing
that boundary in either direction dismisses an open tab menu and returns
focus to the active group's visible control.

### Shortcuts

| Action                        | macOS        | Windows / Linux |
| ----------------------------- | ------------ | --------------- |
| Move tab to the other side    | `⌘\`         | `Ctrl+\`        |
| Focus left / right            | `⌘⌥←` / `⌘⌥→` | `Ctrl+Alt+←` / `Ctrl+Alt+→` |
| Open to the side (click)      | `⌥`-click    | `Alt`-click     |
| Open to the side (Quick Open) | `⌥↵`         | `Alt+Enter`     |

`⌘1`–`⌘9` and `⌃Tab` act on the focused group. Focus follows the displayed
order even when the layout folds to one pane. The macOS Window menu owns
the move and focus chords. On Windows and Linux the shell and all four
plugin views handle them on keydown.

## Approach

The inventory describes the page before extraction. The first two slices
separate the live location from the shell so a second group can have its
own store and view.

### Location store

A `LocationStore` (`src/lib/location/`) holds everything the inventory
marks per-location: section and view, selection and load tokens, document
body, fields, revisions, dirty tracking, autosave timer and save queue,
conflicts, the selection's AI dialogs, collection query, expanded groups and
scroll, pane visibility and widths, map editor session, and the Language and
Writing bridge state for its own webview instance. Its methods are today's
page functions: `currentShellLocation`, `restoreShellLocation`,
`selectEntity`, `flushAutoSave`, `saveDocument`, the leave guards, the view
switches. Shell-global state stays on the page: project, entity cache,
modules, settings, theme, rail, dialogs, Quick Open, create dialog, toasts.

Each store reads the shared collection query and layout defaults on first
entry to a section. Returning restores that store's query, expanded groups,
scroll position, visibility and widths. An explicit history entry takes
precedence. Project reset clears the inactive sections and scroll maps.

### Location view

`src/lib/location/LocationView.svelte` renders settings, project center,
home, host view, wiki, tree, sandbox views and the workbench. Its root is
a `role="tabpanel"` labelled by the group's active tab. The strip points to
the same panel ID, which also prefixes the sort and page-size radio groups
and the AI rewrite title. The collection list, specialized surface and
pane elements bind to the store.

The panel reports its width through a `ResizeObserver`. History compares
that width with the saved `viewportWidth` and keeps the last visible
measurements while folded. History records the preferred collection and
inspector widths even when the grid stacks those panes into full-width rows.
Only the flexible content column uses its rendered width. A full-width
location keeps the shell's
breakpoints, including the rail. A constrained location becomes the
nearest `workbench` container so the same rules respond to its own width.

### Groups in the shell

`ShellTabsState` already has groups. The page keeps one store per
group (at most two) and points each at its group's active tab. A tab switch
inside a group runs that group's leave guards only. `shellNavigationHistory`
tracks the focused group's active tab history. `setShellEntityOpener`,
`handleHistoryKey`, `handleTabKey` and Quick Open target the focused group.
`openInNewTab` gains a target group (`"same" | "other"`), and `OpenIntent`
gains `"side"`.

The reducer uses `tabIdentity` for deduplication. Separately,
`conflictingEntryGroup` checks a proposed navigation or history target
against the other active tab by non-null entity ID, even across different
views or plugin keys. A move checks the final pair after choosing the
source neighbour. Live navigation checks the other editor before leaving
the initiating store, including changes since the last saved snapshot.

### Saving and the single writer

Each store saves its own entry with its own `loadedDocumentRevision` and
save queue. The entry guard keeps one live editor per document. The
shell remains the sole writer of each open Writing document. `refreshAfterEntityMutation` fans out to
every store whose selection the mutation touches, so a rename or relationship
change made on one side shows on the other. An external edit reaches each
store through the existing reload-from-disk path.

### Plugin webviews

Each active tab can host its own native child, including two Writing
documents under the entry guard. Folding hides one child and keeps both
active instances protected from eviction. The shell temporarily reveals
a folded Language pane when it needs a leave decision. Modals hide both
children. Anchored popovers hide the children their rectangles overlap.

The host identifies a child by plugin and tab. Focus follows native clicks.
State and shortcuts return to the originating group even when the other
group has focus. External windows have no tab and use the focused group.
The shared pool keeps up to three additional hidden Writing or Language
documents. Graph and Chronology still close when their tabs leave.

### Close and unload

Project changes and window close guard every store in sequence. A tab
change guards only editors whose active tab changes or whose group goes
away. A refusal stops teardown. Focus changes keep both stores alive.
Routine persistence snapshots both editors together. Backups and Markdown
exports flush both editors, including a folded one. A new edit during a
save blocks a side open that would clear it. Before unload, the
shell flushes pending editor input and checks both stores for dirty drafts
and maps without prompting each editor.

## Slices

1. **Location store, one caller.** Move the per-location state and functions
   into `LocationStore`; the page builds one. No visible change. All shell
   tests pass; add store unit tests for select, dirty, save, conflict and
   restore.
2. **Location view.** Move the template chain into `LocationView`; the page
   renders one. The view is the tab panel. Per-view ids. No visible change,
   except the tab panel no longer contains the topbar.
3. **Store-local slots.** Collection query, expanded groups, scroll and pane
   layout become store fields; section-keyed storage becomes a default only.
   Still one store.
4. **Two groups.** Render two views when the state has two groups; split
   topbar; divider; focus; move to other side; drag to split; open to the
   side; close-group rules; persistence v2; narrow-window fold. Shell-editor
   locations and at most one webview pane until slice 5.
5. **Webviews on both sides.** After keep-alive's instance labels: one
   webview per store, overlap hiding per instance, Writing beside Writing on
   different documents.
6. **Shortcuts and polish.** `⌘\`, focus-other-side, `⌥`-click everywhere,
   menu items, plugin key forwarding, `UI_UX.md` and `tabs.md` updates.

## Verification

See the [5.7d verification report](tabs-remaining-walkthrough.md#57d-verification)
for the fullscreen, overlay and keyboard results. The following checks
also apply to native Windows and Linux builds.

- Unit: the store (select, dirty, autosave, conflict, restore), the tabs
  reducers for two groups (move, close last tab of a group, focus, storage
  v1 to v2), the open-intent `"side"` mapping.
- Real macOS app, windowed and fullscreen:
  - edit an entry on the left, switch focus right, edit another entry; both
    save; quitting saves both;
  - rename an entry on one side; the other side's tab title and links update;
  - a leave dialog on one side does not touch the other;
  - opening an entry to the side when the other side shows it focuses it;
  - narrow the window below the threshold and back; nothing is lost;
  - Writing on one side and the wiki on the other; then Writing on both
    (slice 5); overlays hide only the webview they cover;
  - restart restores both groups, the divider and the focused side.

## Layout decisions

1. **The same entry on both sides.** Focus the existing editor.
2. **Narrow windows.** Fold to the focused group with a toggle.
3. **Minimum pane width.** Each pane needs 480px.
4. **Right group creation by drag.** Drop on the right half of the content
   area, indicated by a highlight.
