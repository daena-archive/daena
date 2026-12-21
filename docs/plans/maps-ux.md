# Maps and Studio usability

The current priority is to verify editing, navigation and the
[Studio layout](#ux3-give-the-map-and-current-task-more-room) together in
the packaged desktop app. Use real projects to check keyboard focus across
panes and saved content after reopening. The checklists below track this
remaining work for UX1, UX2 and UX3.
Keep the [Maps authoring rules](../maps/MAPS.md#commands-history-and-saving)
and [Atlas compatibility checks](atlas-redesign.md#6-compatibility-and-retirement)
in force.

## UX1. Make the next click and save predictable

After [creating a world](mapper.md#m3--judge-the-world-on-the-map), an
author should be able to tell what a click will do and which edits a save
will keep. The [Studio editing rules](../maps/MAPS.md#editing-in-studio)
separate unfinished tasks, completed edits and temporary view choices.
Focused checks cover tool changes, hidden and locked layers, undo, failed
saves, recovery export and cancelling a reload.

**Desktop verification** needs an empty map and one with several layers.

- [ ] Check the map name, save status, Undo, Redo and Save map from every
  tab. Find the target layer and drawing tools without opening appearance
  settings. Show a hidden overlay, try a locked one and verify view changes
  leave saved defaults alone.
- [ ] Draw two regions, switch to Inspect, sample a point and undo once.
  Only the last edit should disappear. Repeat with keyboard shortcuts,
  focus in a name field and a second pane open. Check both Continue editing
  and Discard for a partial polygon, landmass selection, route start and
  location pick. Look for stray vertices and delayed results.
- [ ] Open export and link a region to a Place while edits are pending.
  Cancel, then force a save failure. Check neither action proceeds. Retry
  successfully and verify the saved content.
- [ ] Cancel leaving, force a revision conflict, export the draft and
  decline reloading. Check Save and Discard independently. Reopen the
  project and confirm exactly the saved changes.

## UX2. Open the intended place and recover from errors

Following a [location link](../maps/MAPS.md#entities-links-and-search)
or [changing views](../maps/MAPS.md#moving-between-studio-and-physical-map)
should keep the author's draft and geographic focus. Focused checks cover
point and feature navigation, cancelled and repeated picks, view restoration,
failed lookups and late responses.

**Desktop verification** should run alongside the
[Atlas desktop checks](atlas-redesign.md#desktop-verification).

- [ ] Try a new world, a reopened map and the map already open in another
  pane. Follow a point link and a feature search result while a draft is
  open. Check that the intended editor receives focus, retains the draft
  and leaves the other map alone.
- [ ] Remove a linked feature. Verify the repair action, the explanation
  for switching to Physical map and the pending pick. Cancel, then rebind
  and reopen. Confirm the original link remains until the replacement is
  picked, and no duplicate pin appears.
- [ ] While rebinding, change the label in another pane and verify the
  new label survives. Repeat after unlinking and check the pick cannot
  recreate a removed link. Try a failed link lookup and retry it without
  changing the saved location.
- [ ] Switch views at the date line and near both poles. Check geographic
  focus, scale, original coordinates, projection and epoch notices. Verify
  each pane restores style, season and visible layers, including ice and
  hillshade. Confirm a preview selection remains temporary.
- [ ] Start drawing in Physical map over visible generated land. Cancel the
  view change, finish the drawing, then save in Studio. Reopen the map and
  check that only authored geometry was added.
- [ ] Simulate a failed open, refresh and point lookup. Verify loading
  ends, Retry, Physical map and Back remain usable, and a late response
  cannot change the active map or discard edits.

## UX3. Give the map and current task more room

The [Studio layout](../maps/MAPS.md#atlas-studio) keeps the current task
available while the author compares a location across seasons.
Focused checks cover search and route results, the
[legend and selected reading](../maps/MAPS.md#layers-and-inspection),
signed year entry, cancelled drags, calendar changes and failed epoch
loads. Rendered checks at pane widths from 320 to 1440 pixels verified
that Fit world includes both polar limits and that opening the controls
keeps a selection near the bottom edge visible.

**Desktop verification** should cover a single pane and two panes side by
side. Use a world with coasts and rivers, a dry world and an ice-covered
world. On worlds without a suitable site, check the explanation and
empty results.

- [ ] Resize the pane during an unfinished task. Hide and reopen controls.
  Check zoom, Fit world, active tool, save status and the compact style,
  date and season summary. Select a spot near the bottom edge and reopen
  the controls. Check that the spot stays visible and that resizing after
  panning away does not jump back to it.
- [ ] Find a coastal settlement in [Places](../maps/MAPS.md#find-place).
  Use the [terrain style groups](../maps/atlas/styles/README.md) to compare
  seasonal rainfall there. Check the selected reading, units and legend
  together. Check the first zoom for rivers on a world with only small
  channels. Distinguish missing water from currents hidden by ice.
- [ ] Plan a [route](../maps/MAPS.md#suggested-routes) without losing the
  area. Confirm the query or endpoints, results and Pin or Accept as road
  are available before advanced options. Pick endpoints by click and by
  pressing Enter at the map centre. Try disconnected land. Check that
  suggestions leave the map clean and only an accepted road enters the draft.
- [ ] Try [epoch controls](../maps/MAPS.md#epochs-and-history) in Studio,
  Physical map and export. Drag across zero, cancel and repeat, releasing
  outside the slider. Enter `-8003` and verify the exact offset in export.
  Reset to zero. On a map with a calendar binding, switch between authored
  year and physical offset in Studio and export.
- [ ] Force a Physical map epoch load to fail. Check the previous year and
  geography agree, then retry. Change epoch while a search is in flight
  and verify the old response cannot replace the new results. Check that
  view changes leave the map clean.

## Later and open questions

- [ ] **Atlas export.** Keep the [save-before-export choice](../maps/MAPS.md#editing-in-studio).
  Show the captured region or whole world, visible layers, size and format
  before rendering. Distinguish Save file from Save preset. Check
  stale previews, cancellation and retry against [Atlas 5b](atlas-redesign.md#desktop-verification).
- [ ] **Canvas export.** Run the [two-map print task](map-canvas.md#starting-with-an-existing-map-or-image)
  with an unsaved edit in a linked frame. Check that the edit appears on the
  [sheet](../maps/MAPS.md#canvas-export) and remains pending after export.
  Repeat with keyboard selection and verify the board selection survives
  cancelling the picker. See [C7](map-canvas.md#c7-presentation-and-export)
  for print and memory checks.
- [ ] **Other Maps workflows.** Follow the [Mapper audit](mapper.md#later)
  through first edit and reopening. In both **Create map** menus verify
  **New canvas** covers drawing, image import, editable GeoJSON and placing
  a saved map. Follow a Lore link into a frame, remove the frame and open
  the same map directly. Check **Generate physical world** separately.
  Use the [desktop checks](map-canvas.md#c3-switch-creation-and-verify-recovery)
  to compare [in-place and full-pane editing](map-canvas.md#c4-workspace-and-in-place-editing).
  Decide whether an explicit **Set opening view** should
  replace automatic view edits on authored maps. Check an existing saved
  view, ordinary navigation, undo, image calibration and cancelled imports.
- [ ] **Previous worlds.** Keep [roll recovery and comparison](mapper.md#later)
  separate until regeneration and memory costs are known.

## Checks for every phase

Check the affected desktop tasks at 1100 × 720 and
1440 × 900 with keyboard, pointer, larger text and both themes. Verify
the packaged app with real project data. Retain the
[Mapper acceptance checks](mapper.md#checks-for-each-change) and
[Atlas resource targets](atlas-redesign.md#performance-and-memory).
