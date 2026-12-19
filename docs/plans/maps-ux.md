# Maps and Studio usability

[UX3](#ux3-give-the-map-and-current-task-more-room) is the **next design priority**.
Make room for the map in narrow panes while keeping the active tool,
save status and selected location visible.

UX1 and UX2 have focused automated coverage. Their remaining checks below
need the packaged desktop app with real project data, especially for
keyboard focus across panes and saved content after reopening a project.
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

Style, season and epoch take space above every task. In split view even
the narrowest sidebar can leave little room to select a feature.

- [ ] Make controls collapse or move out of the way based on pane width.
  Keep zoom, fit, active tool, save status and a way to reopen controls
  visible. Use a compact summary of style, date and season outside Layers.
- [ ] Group the [terrain styles](../maps/atlas/styles/README.md) by the
  question they answer. Keep the legend, units and selected value together.
  Explain when a layer needs more zoom or a world lacks a feature.
- [ ] Make finding places and planning routes directly discoverable.
  Show the current query or endpoints, the result and the action to keep
  it before advanced options. Keep the selected spot visible.

**Check** in a single pane and side by side. Find a coastal settlement,
compare seasonal rainfall and plan a route without losing the selected
area. Repeat on a dry world and an ice-covered world. Check empty results
and that changing views leaves the map unmodified.

## Later and open questions

- [ ] **Export.** Keep the [save-before-export choice](../maps/MAPS.md#editing-in-studio).
  Show the captured region or whole world, visible layers, size and format
  before rendering. Distinguish Save file from Save preset. Check
  stale previews, cancellation and retry against [Atlas 5b](atlas-redesign.md#desktop-verification).
- [ ] **Other Maps workflows.** Follow the [Mapper audit](mapper.md#later)
  from choosing a blank, image or vector map through import, first edit
  and reopening. Decide whether an explicit **Set opening view** should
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
