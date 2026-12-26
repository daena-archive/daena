# Map Canvas desktop acceptance

Compare in-place and full-pane editing before choosing the default.
Use the same two tasks for C0–C7 in a disposable project. Test both
Create map menus, standalone maps and [canvas frames](../maps/MAPS.md#map-canvases)
with the [desktop matrix](maps-ux.md#checks-for-every-phase).

## The first map an author should be able to make

Open **New canvas**, choose **Draw a map** and sketch an island. Name it,
adjust one section of coast and add a town on a second layer. An author
should be able to do this without choosing a file, setting up coordinates
or learning about map providers.

## Starting with an existing map or image

Open **New canvas** and drop a scan of a coastal region onto the empty
board. A frame named *North Coast* shows the scan with an editable drawing
layer above it. Dim and lock the scan. Add a GeoJSON file of districts to
that frame, align it against the scan, adjust a boundary and draw a road.
Link a port to a Place in Lore.

Draw a second frame beside it named *Harbour*. Sketch a street plan at a
different scale. Zoom out to see both maps, move the harbour closer to the
port and reopen the project. Following the Place link still lands on the
same port. Moving the harbour has no effect on either map's coordinates.

Select *North Coast* and *Harbour* together and open the
[print preview](../maps/MAPS.md#canvas-export). Stack the maps on a portrait
sheet. Give the harbour detail a shorter title and check its scale bar
against the street plan. Export both formats, then close the preview.
The original frame names, positions and map edits should remain intact.

## Drawing and editing inside a map

Check the [shared drawing controls](../maps/MAPS.md#drawing-on-an-authored-map)
on both tasks. Compare these proposals with the current editor before
changing the workflow.

- Can an author identify the active tool and drawing layer, choose a
  valid target when blocked and find labels, measurement and advanced
  operations? Compare a single Add menu for drawing layers, images and
  GeoJSON with separate actions. Check keyboard discovery and narrow
  panes with Layers and Properties open.
- Try closing a shape at its first point, correcting a crossing, drawing
  another and undoing once. Check what happens to the sketch during
  Space-pan, zoom, shortcuts inside fields and focus changes. Compare
  finish-or-cancel with a continue-or-discard prompt.
- Compare a locked image with a vector reference. Distinguish drawing
  over pixels from tracing edges. Try adjusting image placement without
  moving existing shapes and copying legacy geography without moving
  its links.

### Selecting, reshaping and organizing

Test Shift-click and evaluate box selection, virtualized rows for large
imports, compact style swatches and explicit Apply or Cancel previews
for compatible merge, subtract, intersect and split operations. Check
ring collapse, disabled actions, mixed overrides and inherited styles.
Verify that inspecting or reordering a layer leaves the drawing target
unchanged. Check affected links and reassignment before removing a
populated layer.

## Ownership and saving checks

Use [ADR 0009](../adr/0009-map-canvas-ownership.md) and the
[save rules](../maps/MAPS.md#map-canvases). Check first save, independent
map and layout revisions, duplicate retries and a partial failure when
leaving. Verify that only new maps publish with the layout and that
failed drafts survive. Confirm a shared placement edits the original
and removing or archiving the canvas leaves maps accessible.

For changes to persistence, compare layouts, IDs, links, archived targets,
geometry and image bytes after a [clean rebuild](../storage/STORAGE.md#6-open-rebuild-and-explicit-import).
Try external edits, missing targets and malformed asset paths. Protect
dirty runtime data. Verify retry after reconciliation and absence of
orphan assets. Run focused core, native-vector, host and module checks.

## Delivery and acceptance

### C0. Check the current editor and prototype the first edit

- [ ] Compare the previous packaged editor with the
  [current drawing workflow](../maps/MAPS.md#drawing-on-an-authored-map).
  Watch authors draw on an image,
  edit a boundary, find an overlapping shape and move it to another layer
  in the packaged app. Record where the current workflow blocks them,
  requires help or changes an unintended shape. Include an imported
  read-only base and a map with several editable layers.
- [ ] Test the [drawing and editing interactions](#drawing-and-editing-inside-a-map)
  in one focused map. Use an empty drawing layer for the island task
  alongside the image task and the GeoJSON base copy without hints
  from a facilitator. Track time to first completed shape, wrong-layer
  edits, accidental moves and successful corrections. Use the same tasks
  again in C1 and C2. Target zero unintended edits and completion without
  help from a facilitator, starting from either menu.
- [ ] Check sketch correction with snapping, invalid outlines and small
  panes. Compare finishing or cancelling before switching layers with a
  prompt to continue or discard. Check overlap selection, shape naming,
  style inheritance and keyboard access with large layers. Keep advanced
  placement and editable file import in C2.

### C1. Prove two independent maps on one board

Compare the original full-pane [blank-frame workflow](../maps/MAPS.md#map-canvases)
with the [C4 prototype](#c4-workspace-and-in-place-editing) before choosing
the final workspace.

- [ ] Check the shared drawing controls on a blank frame. Pan mid-polygon, remove
  a point, finish, reshape, change layer and undo. Check exactly which
  geometry changed, the highlighted row and the visible drawing target.
  Repeat on a standalone map and check shared physical overlay tools.
- [ ] Repeat the two-frame workflow in the packaged desktop app.
  Draw in two frames at different scales. Move one, undo a layout edit,
  undo a feature edit and reopen. Verify geometry, frame positions, units,
  IDs and links separately. Cancel an unsaved frame, replay a first save
  and force a stale layout revision. Verify no partial creation.

### C2. Make imports part of authoring

- [ ] Draw over a dimmed scan, hide it, then find and reshape the drawing.
  Import overlapping districts, select the lower one, move it to a new
  layer and verify its links survive. Try a legacy base copy. Test a
  locked target, layer deletion with linked shapes, simultaneous selections
  across layers and keyboard-only recovery from a mistaken edit.
- [ ] Verify the native picker and OS file drops in the packaged app. Test
  both a new frame and a selected frame, including high-DPI displays and
  split panes. Check that a cancelled or late file stays out of other maps
  and that discarded images leave no project assets.
- [ ] Complete the North Coast example in both import orders. Follow the
  [placement rules](../maps/MAPS.md#canvas-imports). Try a polygon
  with a hole, mixed point and line features, repeated IDs, nested properties,
  oversize data, an unsafe SVG and cancelled alignment. Verify lock, edit,
  reorder, removal, undo, redo and saved alignment after reopening. Check
  old image and vector maps alongside newly imported ones.

### C3. Switch creation and verify recovery

- [ ] In the packaged app confirm direct links still work, physical generation
  opens separately and archived frames can be restored or removed. Follow
  the [Maps UX checks](maps-ux.md#checks-for-every-phase)
  across panes and themes. Test a file picker cancellation, a conflicting
  edit in another pane and a late import after changing frames.
- [ ] Pan across 50 frames in the desktop app. Check that live editors
  remain bounded by focused panes and preview memory stabilizes.

### C4. Workspace and in-place editing

Can an author edit *North Coast* while keeping *Harbour* in sight and
still tell which map and layer will receive the next stroke?

- [ ] Verify board movement stays separate from map navigation and drawing.
  Test drags across frame edges, overlapping frames, zoom, file drops,
  undo, Escape and shortcuts in a split pane. Switching maps must respect unfinished
  work. Confirm that navigating alone changes neither layout nor map data.
- [ ] Compare the island and [North Coast tasks](#starting-with-an-existing-map-or-image)
  in both views using the [desktop matrix](maps-ux.md#checks-for-every-phase).
  Record time to the first shape, wrong-target edits and lost context.
  Require zero unintended edits and intact drafts after switching views.
  Repeat the C3 memory check before choosing the default interaction.

### C5. Drawing and shape editing polish

Use the [shared drawing tools](../maps/MAPS.md#drawing-on-an-authored-map)
in both workspace views. Compare the [editing interactions](#selecting-reshaping-and-organizing)
on a blank map and an imported coastline.

- [ ] Repeat the C4 desktop tasks in split panes. Correct a bad outline,
  pause snapping, pan and resume the sketch. Cancel a vertex drag and
  undo two more separately. Require zero lost completed shapes.
- [ ] On a 2,000-feature GeoJSON import, select through overlaps, reshape a hole,
  change one mixed style property and move the selection by both methods.
  Verify locked and hidden layers remain unchanged. Save and reopen to
  check shape IDs, holes, unaffected styles, properties and Lore links.
  Check undo and redo at the same zoom.

### C6. Composition and reuse

- [ ] Repeat the [North Coast task](#starting-with-an-existing-map-or-image)
  in the packaged app. Copy the port to *Harbour*, move the copy and
  reopen both maps. Confirm the Place link still opens the original.
  Check separate saves for linked and new maps, and verify the board
  layout after reopening. Try guides at several zoom levels in split panes.
- [ ] Evaluate loose reference images and improved registration against
  the [ownership and accuracy questions](#later-and-open-questions). Test a
  scan against known landmarks and verify alignment after reopening.

### C7. Presentation and export

- [ ] In the packaged desktop app, export *North Coast* and *Harbour* in
  both orientations as [300 dpi A4 PNG and PDF](../maps/MAPS.md#canvas-export).
  Compare titles, clipping, legends, north arrows and pixels. Cancel the
  native picker, retry and replace an existing file. Check that no partial
  output remains. Refresh a linked map during rendering and check the
  final labels against the updated map.
  Print at actual size and compare scale bars with known distances.
- [ ] Measure peak memory and cancellation on a four-frame sheet using
  maximum-size scans and dense layers. Repeat after closing and reopening
  the preview. Keep the A4 and frame limits until the desktop memory cost
  and responsiveness are understood.
- [ ] Explore read-only physical-world previews only after measuring render
  costs and defining epoch and scale. Confirm the accepted world is unchanged.

## Later and open questions

- **Board-only objects.** Test whether authors need loose reference images,
  notes and connectors outside frames before adding another ownership model.
  First observe how often a reference-only frame gets in the way.
- **Whole-map duplication.** Vector copies leave links on the source.
  Before extending this to entire maps, decide how to duplicate raster
  assets, handle base geography and preview optional link reassignment.
  Verify source edits and copied map edits remain independent after reopening.
- **Advanced registration.** Reprojection, rotation and control-point image
  alignment need accuracy and round-trip checks against known landmarks.
  Start with explicit placement and reject unsupported conversions.
- **Physical references and export.** Before including a physical preview
  in a [canvas sheet](#c7-presentation-and-export), measure preview costs
  and define epoch, scale, clipping and output limits. Retain existing
  Atlas export guarantees.
