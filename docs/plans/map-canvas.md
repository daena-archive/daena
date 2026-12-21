# Map Canvas

The [current canvas](../maps/MAPS.md#map-canvases) supports independent frames,
blank maps and [image and editable GeoJSON imports](../maps/MAPS.md#canvas-imports).
Both Create map menus now offer **New canvas** and **Generate physical
world**. Compare the [C4 workspace prototype](#c4-workspace-and-in-place-editing)
with the full-pane editor using the [C5 editing tools](#c5-drawing-and-shape-editing-polish).
Try [C6 composition and reuse](#c6-composition-and-reuse) with two related
maps, then prepare a [C7 print sheet](#c7-presentation-and-export). Keep
the outstanding C0–C7 desktop and usability checks open.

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

## One workspace, two levels of interaction

Start on a pannable board with **Draw a map** and **Import image or GeoJSON**
equally visible. **Draw a map** creates and focuses a default-sized frame.
Keep **Draw frame** for a custom size and **Add existing map** for project
maps. A frame opens ready to draw without a source-type wizard.

| Action | On the board | Editing a frame |
| --- | --- | --- |
| Select | Select a frame by its title or outline | Select features and edit vertices |
| Drag | Move or resize the selected frame | Draw, move a selection or pan with the hand tool |
| Import or drop | Create a frame per file on empty space | Add a layer to the highlighted map |
| Left panel | Named frames with thumbnails and Fit all | Ordered layers with the drawing target marked |
| Right panel | Frame name, position, size and map reference | Selection properties, styles, labels, links or image placement |
| Undo | Last layout change | Last command in this map |

Double-click or press Enter to edit a frame in place. Highlight its boundary,
show the canvas and map names in the toolbar and clip the drawing to that
frame. Keep the surrounding frames visible for context. Offer **Focus** to
fill the pane. Escape resolves the active gesture or selection first, then
returns to the board at the prior view. Always offer a visible way back.
Keep focus, shortcuts and pointer gestures local to the active pane.

Dropping on a frame from the board highlights and names the destination
before acceptance. A drop on empty space previews **New frame**. Ambiguous
targets require a choice. File pickers and keyboard actions offer the same
destinations. Cancel or a failed validation keeps the previous selection,
draft and view. Never redirect an invalid drop into another map.

## Drawing and editing inside a map

Improve the shared authored map editor for standalone maps and canvas
frames. Preserve the [Maps authoring rules](../maps/MAPS.md#interactive-authoring).
Use the original controls as a baseline for checking the
[current editor](../maps/MAPS.md#drawing-on-an-authored-map) and the proposed
canvas in the desktop app.

| Original interaction | Target interaction |
| --- | --- |
| The tool rail disables drawing when the active layer cannot accept edits. | Show the current tool and **Drawing on** layer together. Explain a blocked target and offer **Choose layer** or **New drawing layer** beside it. |
| Add vector, New overlay, Add raster layer and Add raster are separate actions. | Use one **Add** menu with **Drawing layer**, **Image** and **GeoJSON**. Put overlay family and image format details in properties. |
| Selection enables both moving and vertex changes. Alt-click removes a vertex. | Drag the selected shape to move it. Enter **Edit points** to change its outline. Expose point removal beside the selection. |
| The layer list, backgrounds, geometry tools and selected feature share a scrolling sidebar. | Keep layer order visible while editing a shape. Show properties for the current selection and relevant actions beside the map. |

### From the first click to a finished shape

- A fresh map opens on **Drawing 1** with a visible tool strip. Offer
  **Region**, **Line**, **Point**, **Freehand**, **Rectangle** and **Label**
  alongside Select and Hand. Show names and shortcuts on hover and keyboard
  focus. Keep measurement and advanced geometry operations available without
  crowding the drawing tools.
- While drawing a region, preview the closing edge, highlight the starting
  point and show **Finish**, **Undo point** and **Cancel**. Enable Finish at
  three distinct points for a region and two for a line. Clicking the first
  point closes a region. Enter finishes, Backspace removes the last draft
  point and Escape cancels the sketch. Keep invalid geometry in progress
  and mark the problem so the author can correct it.
- Space temporarily pans. Zooming or panning keeps the sketch and tool.
  Changing layer, tool or frame with a partial shape offers to continue
  drawing or discard it. Neither a shortcut nor a click in another pane
  should remove the last completed shape while correcting a sketch.
- Finish selects the new shape, reveals it in Layers and offers name, fill,
  stroke and label. Offer **Draw another** with the same tool and layer.
  Undo removes the finished shape in one step. Keep navigation out of edit
  history and respect text editing shortcuts inside fields.

### Selecting, reshaping and organizing

- A click selects the topmost eligible shape. Offer **Select underneath**
  for overlaps and show matching names and layers. Shift-click and box
  selection build a set. Highlight the matching rows in Layers. A row can
  select and fit a shape that is hard to hit. Never silently reveal or
  unlock a hidden reference.
- Double-click a selected shape or choose **Edit points**. Show handles
  for the chosen outline, including interior rings. Drag a point, click an
  edge to insert one, or choose **Remove point**. Preview snapping and its
  target. Reject edits that collapse a ring. Escape cancels a drag before
  leaving point editing. One completed drag is one undo step.
- Keep **Duplicate**, **Move to layer**, **Fit** and **Delete** available
  for eligible selections. Show mixed values for a multi-selection and
  change only the requested property. Explain disabled actions. Offer
  merge, subtract, intersect and split for compatible shapes with a preview
  and explicit Apply or Cancel.
- Expand a layer to browse its shapes by name or type, including unnamed
  imports. Support search, inline rename and moving selected shapes to an
  unlocked visible drawing layer by drag or keyboard. Retain IDs and links.
  Keep large imports collapsed and render only the visible rows.
- Show visibility, lock, shape count and a style swatch on compact layer
  rows. Mark the drawing destination separately from the inspected item.
  Reordering a layer or inspecting an image must never redirect a stroke.
  Show whether a style comes from the layer or a shape override and offer
  **Use layer style**. On narrow panes use switchable Layers and Properties
  panels while keeping the tool, target and sketch actions visible.

### Continuing from an import

- **Image.** Offer **Draw over image** with the reference locked, an opacity
  control and an active drawing layer. **Adjust image** explicitly enters
  placement mode. Dim, move or scale the reference without moving authored
  shapes. Drawing over pixels is manual. Reserve **Trace edge** for following
  actual vector geometry.
- **GeoJSON.** Fit the imported content and reveal its layer. Selecting a
  district offers the same point editing and styling as a hand-drawn region.
  Locking it enables reference use. For legacy read-only base land, offer
  **Copy to drawing layer** with fresh IDs and keep the original intact.
  Show which copy is selected and explain that existing links still refer
  to the original.

## What belongs to a frame

- **Blank.** Start with local world units, a positive extent matching the
  drawn aspect ratio and one visible, unlocked drawing layer. Offer a default
  size for keyboard creation. Scale can be calibrated later.
- **Image.** A first image establishes a pixel extent with a top-left origin.
  Keep the validated original as a locked background. Later images have
  placement handles, aspect-preserving resize, opacity and lock controls.
  Show backgrounds and ordinary layers in the same panel, with ordering
  limits visible. Today PNG can be a raster layer, while JPEG and passive
  SVG use the background path. Preserve these formats and distinguish
  placing an image from editing its pixels.
- **GeoJSON.** Preview the file name, geometry counts, bounds, coordinate
  interpretation and target. Accept FeatureCollections of points, lines,
  polygons and their multi forms. Preserve holes, names and supported scalar
  properties. Assign fresh Daena IDs and select the new editable layer.
  Reimporting creates another layer. Reject unsupported geometry, invalid
  values or combined resource overflows with the offending path and reason.
  Never silently skip features. One accepted file is one undoable edit.
- **Drawing.** Keep select, hand, point, line, polygon, rectangle, freehand,
  label and vertex editing close to the map. Reuse [existing authoring
  tools](../maps/MAPS.md#interactive-authoring) for snapping, tracing,
  measurement, styling and links. Allow add, rename, duplicate, reorder,
  hide, lock, change opacity and remove. Before removing a populated layer,
  show affected features and links, offer reassignment where valid and
  make removal reversible. Never draw onto a hidden or locked layer.

**Placement rule.** Board positions have no geographic meaning. Each map
keeps its own [coordinate space](../maps/MAPS.md#coordinates-and-anchors).
For a new GeoJSON frame offer longitude/latitude or local units with a
preview. On an existing map keep compatible coordinates exactly. When
placing districts over a scan, offer an explicit scale and translation
preview with the origin direction shown. Apply the confirmed transform to
the incoming features only. Explain when placement loses geographic meaning.
Block incompatible projections that require reprojection. Never stretch
data to fit without consent. Resizing a frame changes the viewport and
preserves the map's aspect ratio, coordinates, anchors and measurement scale.

## Ownership and saving checks

Use the [current layout and save rules](../maps/MAPS.md#map-canvases)
and [ownership decision](../adr/0009-map-canvas-ownership.md) to check the
following scenarios. Keep map relationships such as overview and detail
explicit author choices.

- Show canvases and standalone maps in Maps. Expand a canvas to reach its
  frames. Existing authored maps open directly with their original IDs,
  views, read-only base land, calibration and links. **Add existing map**
  places a clearly labelled live reference. Editing it changes that map.
  Never silently convert old base geography or duplicate a map on open.
- **Remove frame** removes a placement. The map remains accessible in Maps.
  Archiving a canvas also preserves the maps. Map archival follows project
  rules and shows affected placements. Offer restore or remove placement for
  an archived target. Validate references on save and checkpoint recovery.
- Keep separate layout and map histories with explicit **Save layout** and
  **Save map** states. Retain drafts when switching focus. Leaving the
  workspace lists pending changes, honors [save and departure
  rules](../maps/MAPS.md#commands-history-and-saving) and identifies which
  saves succeeded if another fails. Navigation alone leaves a canvas clean.
- When the layout includes unsaved new frames, offer **Save canvas and new
  maps**. Publish the layout, all new maps and their assets together,
  including the canvas on first creation. List the maps before saving.
  Keep edits to existing maps independent. Stage imports until save.
  Cancel, discard or retry must leave no orphaned assets, duplicate entities
  or dangling frames.
  Check all affected revisions and replay requests safely. Preserve drafts
  after conflicts. Follow [project storage](../storage/STORAGE.md).
- Use lightweight previews for inactive frames. Only the focused frame in
  each pane needs an interactive OpenLayers editor. Redisplay the latest
  draft on return and invalidate previews after changes. Keep physical
  generation, Studio, Atlas and accepted physical sources unchanged.

## Delivery and acceptance

Verify both entry points and the previously standalone import workflows
in a disposable project. Retain the outstanding packaged checks below.

### C0. Check the current editor and prototype the first edit

- [ ] Compare the previous packaged editor with the
  [current drawing workflow](../maps/MAPS.md#drawing-on-an-authored-map).
  Watch authors draw on an image,
  edit a boundary, find an overlapping shape and move it to another layer
  in the packaged app. Record where the current workflow blocks them,
  requires help or changes an unintended shape. Include an imported
  read-only base and a map with several editable layers.
- [ ] Test the [drawing and editing interactions](#drawing-and-editing-inside-a-map)
  in one focused map before building out the board. Use an empty drawing
  layer for the island task until blank creation is available. Test it
  alongside the image task and the GeoJSON base copy without hints
  from a facilitator. Track time to first completed shape, wrong-layer
  edits, accidental moves and successful corrections. Use the same tasks
  again in C1 and C2. Target zero unintended edits and completion without
  assistance before switching menus.
- [ ] Check sketch correction with snapping, invalid outlines and small
  panes. Compare finishing or cancelling before switching layers with a
  prompt to continue or discard. Check overlap selection, shape naming,
  style inheritance and keyboard access with large layers. Keep advanced
  placement and editable file import in C2.

### C1. Prove two independent maps on one board

Compare the original full-pane [blank-frame workflow](../maps/MAPS.md#map-canvases)
with the [C4 prototype](#c4-workspace-and-in-place-editing) before choosing
the final workspace.

- [ ] Reuse the shared tool and layer controls, sketch feedback, point
  editing and shape list for blank creation. Pan mid-polygon, remove
  a point, finish, reshape, change layer and undo. Check exactly which
  geometry changed, the highlighted row and the visible drawing target.
  Repeat on a standalone map and check shared physical overlay tools.
- [x] Start with an internal New canvas entry. Support blank frames, pan,
  zoom, Fit all, move, resize, enter, exit and drawing with the existing
  editor. Cover canvas identity, validated layout, draft switching and first
  save before adding file imports.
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
- [x] Add [file selection and drop previews](../maps/MAPS.md#canvas-imports)
  on empty space and within a frame. Use shared validation and placement,
  retain staged images for redo and release them on discard.
- [ ] Verify the native picker and OS file drops in the packaged app. Test
  both a new frame and a selected frame, including high-DPI displays and
  split panes. Check that a cancelled or late file stays out of other maps
  and that discarded images leave no project assets.
- [ ] Complete the North Coast example in both import orders. Try a polygon
  with a hole, mixed point and line features, repeated IDs, nested properties,
  oversize data, an unsafe SVG and cancelled alignment. Verify lock, edit,
  reorder, removal, undo, redo and saved alignment after reopening. Check
  old image and vector maps alongside newly imported ones.

### C3. Switch creation and verify recovery

- [x] Add live placement, navigation from search and Lore, restore and
  removal controls and keyboard frame switching. Use one shared menu for
  both Create map entry points.
- [ ] In the packaged app confirm direct links still work, physical generation
  opens separately and archived frames can be restored or removed. Follow
  the [Maps UX checks](maps-ux.md#checks-for-every-phase)
  across panes and themes. Test a file picker cancellation, a conflicting
  edit in another pane and a late import after changing frames.
- [x] Cover shared placements and archived targets in clean checkpoint
  rebuilds after deleting `.daena/` in disposable projects. Compare layouts,
  IDs, links, image bytes and geometry. Reject missing targets on save.
- [x] Cover external edits to a canvas checkpoint, missing target files
  and malformed asset paths. Protect a dirty runtime and allow retry after
  reconciling external changes. Run focused core, native-vector, host and
  module contract checks.
- [ ] Pan across 50 frames in the desktop app. Check that live editors
  remain bounded by focused panes and preview memory stabilizes.
- [x] Update [Maps](../maps/MAPS.md#map-canvases), the layout schema, menu
  help, [workflow audit](maps-ux.md#later-and-open-questions) and
  [ownership decision](../adr/0009-map-canvas-ownership.md).

### C4. Workspace and in-place editing

Can an author edit *North Coast* while keeping *Harbour* in sight and
still tell which map and layer will receive the next stroke?

- [x] Prototype the [two levels of interaction](#one-workspace-two-levels-of-interaction).
  Double-click or press Enter to draw inside a highlighted frame. Keep
  neighboring previews visible. Offer **Focus** for full-pane work and a
  visible return to the board. Switching views should preserve the current
  tool, sketch, selection and history. Keep one live renderer per pane.
- [x] Keep a frame list beside the board and expose the active map's layers
  and shapes while editing. Show properties for the selected frame or
  feature. Make panels collapsible so narrow panes retain drawing space.
  Make the active target, linked status and save scope visible in both views.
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

- [x] Mark the snap target, starting point and invalid region edges. Keep
  the sketch while correcting a crossing or pausing snap. Show handles
  for all rings and offer point removal, drag cancellation and one undo
  step per completed drag.
- [x] Offer selection underneath overlaps, inline naming and styling,
  mixed style indicators and multi-selection moves by grip or keyboard.
  Keep locked references protected and retain IDs and links on moves.
- [x] Check that undo and redo preserve the frame's zoom. In a rendered
  WebKit view, removing a point and undoing the removal restored the
  outline at the same zoom. The automated frame checks cover both
  directions of history.
- [x] Verify a batch move and undo in memory with 2,000 features. The
  locked feature stayed in place. IDs, a polygon hole, individual styles,
  custom properties and a pending Lore link survived the move and undo.
- [ ] Repeat the C4 desktop tasks in split panes. Correct a bad outline,
  pause snapping, pan and resume the sketch. Cancel a vertex drag and
  undo two more separately. Require zero lost completed shapes.
- [ ] On a large GeoJSON import, select through overlaps, reshape a hole,
  change one mixed style property and move the selection by both methods.
  Verify locked and hidden layers remain unchanged. Save and reopen to
  check shape IDs, holes, unaffected styles and Lore links.

### C6. Composition and reuse

- [x] Separate [independent vector copies](../maps/MAPS.md#copying-between-frames)
  from linked placements. Preview the destination, fresh ID policy, link
  ownership and coordinate changes. Copy an unsaved selection or layer,
  edit its copy and verify the original is unchanged. Undo a multi-layer
  copy as one map edit.
- [x] Offer [frame alignment, snapping and distribution](../maps/MAPS.md#map-canvases).
  Move a group, bypass snapping with Alt and undo an arrangement. Check
  frame positions and compare the map coordinates in the save request.
- [ ] Repeat the [North Coast task](#starting-with-an-existing-map-or-image)
  in the packaged app. Copy the port to *Harbour*, move the copy and
  reopen both maps. Confirm the Place link still opens the original.
  Check separate saves for linked and new maps, and verify the board
  layout after reopening. Try guides at several zoom levels in split panes.
- [ ] Evaluate loose reference images and improved registration against
  the [ownership and accuracy questions](#later-and-open-questions). Test a
  scan against known landmarks and verify alignment after reopening.

### C7. Presentation and export

- [x] Preview a [canvas sheet](../maps/MAPS.md#canvas-export) with one to four
  maps. Check full-extent clipping, titles, fonts, layer legends, labels,
  reference images, independent scale bars and geographic north arrows.
- [x] Render a 300 dpi A4 PNG and single-page raster PDF from the same
  captured page. Compare dimensions and pixels including geometry, labels
  and images. Reject incomplete buffers and stale previews. Preserve
  [Atlas export guarantees](../maps/MAPS.md#static-atlas-rendering).
- [ ] In the packaged desktop app, export *North Coast* and *Harbour* in
  both orientations. Cancel the native picker, retry, replace an existing
  file and check that no partial output remains. Refresh a linked map
  during rendering and check the final labels against the updated map.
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
