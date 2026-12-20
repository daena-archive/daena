# Map Canvas

The [current canvas](../maps/MAPS.md#map-canvases) supports independent frames,
blank maps and [image and editable GeoJSON imports](../maps/MAPS.md#canvas-imports).
The remaining proposal is to keep **Generate physical world** and replace
**Import vector map** and **Import image map** with **New canvas** in both
Create map menus after desktop verification.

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

## Proposed ownership and saving

Keep one normal [map entity](../maps/MAPS.md#product-model) per new frame,
with its own ordered layers, canonical GeoJSON, images, links and revision.
Propose a Maps canvas entity with a versioned layout containing stable frame
IDs, map IDs, finite positions, positive sizes and stacking order. The board
has no fixed edge in the UI. Bound zoom, numeric precision and frame count
in storage. Keep board navigation and previews disposable. Map relationships
such as overview and detail remain explicit author choices.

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

Keep both standalone import actions reachable. Verify each workflow in a
disposable project before switching menus.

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

The [blank-frame workflow](../maps/MAPS.md#map-canvases) currently opens one
map at full pane size. Test this focus model alongside the proposed in-place
editor and frame panels before committing to the final workspace.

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

- [ ] Add existing-map placement, frame navigation from search and Lore,
  archive handling and compact keyboard-accessible controls. Replace both
  menus together. Keep prior direct map links working and verify physical
  generation still opens independently.
- [ ] Run focused core, native-vector, host and module contract checks. In
  the packaged app follow the [Maps UX checks](maps-ux.md#checks-for-every-phase)
  across panes and themes. Test a file picker cancellation, a conflicting
  edit in another pane and a late import after changing frames.
- [ ] Round-trip a clean checkpoint and rebuild after deleting `.daena/`
  in a disposable copy. Compare layouts, IDs, links, image bytes and geometry.
  Exercise external edits, missing targets and malformed asset paths. Verify
  a dirty runtime is protected. Pan across 50 frames and check that live
  editors remain bounded by focused panes and preview memory stabilizes.
- [ ] Update [Maps](../maps/MAPS.md#map-descriptors-and-sources), schemas,
  help and the [workflow audit](maps-ux.md#later-and-open-questions) when
  behavior ships. Record any accepted storage decision in the ADR history.

## Later and open questions

- **Board-only objects.** Test whether authors need loose reference images,
  notes and connectors outside frames before adding another ownership model.
  First observe how often a reference-only frame gets in the way.
- **Cross-frame copying.** Defer independent map duplication and layer
  transfer until ID remapping, link choices and coordinate conversion can be
  previewed. Verify editing a copy cannot change its source.
- **Advanced registration.** Reprojection, rotation and control-point image
  alignment need accuracy and round-trip checks against known landmarks.
  Start with explicit placement and reject unsupported conversions.
- **Physical references and export.** Explore placing a physical map preview
  and exporting board selections separately after measuring preview costs
  and defining scale, clipping and output limits. Retain existing Atlas
  export guarantees.
