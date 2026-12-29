# Maps, Physical Worlds, and Atlas

## Purpose and authority

This document defines Daena's durable product and architecture contracts for
maps, physical worlds, and Atlas. It is the single focused authority for:

- map identity, sources, layers, features, styles, and coordinates;
- interactive map authoring and revision-aware persistence;
- generated physical worlds and authored content above them;
- Atlas Studio and deterministic static Atlas rendering; and
- map integration with Daena entities, search, Timeline, plugins, and storage.

It is subordinate to [`ARCHITECTURE.md`](../ARCHITECTURE.md) for project-wide
boundaries and [`STORAGE.md`](../storage/STORAGE.md) for runtime authority, checkpoints,
recovery, and asset publication. Exact public field shapes are defined by the
plugin SDK and the Maps schema. Current planetary, climate, Find Place,
routing, and landmass behavior is defined below. Remaining physical-world
product work belongs in [`plans/PHYSICAL_WORLD_ROADMAP.md`](../plans/PHYSICAL_WORLD_ROADMAP.md).

The consolidated [`ADR history`](../adr/README.md) may lock narrower
compatibility, determinism, security, or numerical decisions, but it must not
create a second product model.

## Product model

Every map is a normal Daena entity. A map owns or references:

- a provider-neutral descriptor;
- an ordered set of vector, raster, physical, and semantic layers;
- one canonical authored GeoJSON source where author-created geometry lives;
- provider-specific source assets when the map represents an imported image or
  generated physical world;
- stable links between map features or normalized map anchors and Daena
  entities; and
- optional Atlas presets and physical-calendar bindings.

The relationships are:

```text
map entity
  +-- descriptor and default view
  +-- ordered layer definitions
  +-- authored GeoJSON and raster assets
  +-- entity links and normalized anchors
  +-- optional physical source
  |     +-- disposable epoch and presentation products
  +-- optional Atlas presets
        +-- disposable Studio tiles and render caches
```

The map entity is the shared identity. Providers do not create parallel map
tables or isolated ownership systems.

### Map canvases

An empty Maps library offers **New canvas** and **Generate physical world**
directly. Once a map exists, find both actions under **Create map** above
the list and notes. If the Maps view is unavailable or portable files need
review, creation stays disabled with the reason shown.

Choose **New canvas** to draw, [import files](#canvas-imports) or
place existing maps. **Draw a map** opens a 640 × 420 map ready to draw a
polygon on its first unlocked layer. **Draw frame** lets you drag a custom
rectangle, name the new map on the board and choose **Edit map**.

**Add existing map** searches saved authored maps by name. Clear a failed
search to see the list again. If no more maps can be placed, draw or import
directly from the picker. **Add drawing layer** appears beside the layers,
or in the toolbar when the list is hidden. **Snap** switches snapping on or
off. **Snap settings** opens options without changing that choice. Escape
closes settings or layer customization and returns focus to its button. Each linked
frame opens the original map. Saving edits updates that map wherever it
appears. A map can appear once on each canvas and on several canvases.
Opening the map directly in Maps still works. Its feature IDs, links,
calibration and any read-only base geography stay intact. Physical worlds
open separately.

Drag empty space to pan, scroll to zoom around the pointer and use **Fit all**
to recover the overview. Drag a frame to move it or its corner to resize it.
Arrow keys move a focused frame or resize it when its corner has focus.
Shift changes the step from one to ten board units. **Panels** toggles a
list of named frames with previews. On wide boards, edit the selected
frame's position and dimensions in Properties. These changes use layout
undo and leave the map's coordinates intact.

Shift-click frames on the board or in the frame list to select them
together. Shift+Enter toggles a focused frame. Drag the group or move it
with arrow keys. The selection toolbar aligns edges and centers to the
group bounds. With three or more frames, distribute horizontally or
vertically to equalize the gaps between frames. The two end frames stay
put. Move them farther apart if the others cannot fit. Each arrangement
is one layout undo step. Use **Export** to [preview the selected maps
on a print sheet](#canvas-export). Escape clears the board selection.

**Snap** on the board shows guides within six screen pixels of a matching
edge or center. Moving a group uses its outer bounds. Drawing or resizing
a frame snaps the moving edges. Hold Alt to bypass snapping during a drag
or toggle it off for the board. Keyboard moves and numeric edits stay
exact. [Snapping to map features](#drawing-on-an-authored-map) has its
own settings.

In the [workspace prototype](../plans/map-canvas.md#c4-workspace-and-in-place-editing),
double-click a frame or press Enter to edit inside its highlighted boundary.
Drag or scroll outside it to navigate the surrounding board. Inside,
the current map tool handles pointer gestures. **Center frame** brings the
frame back into view. **Fit map** shows the map bounds inside that frame.
On wide panes the active map's layers appear under Frames and the right
panel shows frame information or the selected shape's properties.

**Focus** expands the active map to the editing area. Choose **In place**
to see the surrounding previews again. Both views share the same
[drawing and shape controls](#drawing-on-an-authored-map), sketch,
selection and undo history. **Back to canvas** preserves completed edits.
Finish or cancel a partial shape before switching maps or returning to the
board. Escape handles active tools and selection first.

Select a name in the frame list to center it on the board or switch maps
inside the editor. **Previous frame** and **Next frame** also work with
Alt+[ and Alt+]. **Zoom to frame** fits the selected frame. Navigation
leaves the layout clean. Quick Open feature results and Lore locations
can focus the corresponding feature or pin in an open canvas, including
in another pane. An open standalone editor can receive the same links.
Without an open destination, the map opens directly.

Each blank frame starts in local world units with its own positive extent,
origin at the lower left, and independent geometry, layers, style and scale.
The dashed boundary marks the drawable area. Resizing a frame preserves the
map's aspect ratio and coordinates. Board previews show up to the first 500
vector features over visible backgrounds, with hidden layers suppressed.
Open the map to see all shapes and labels. Board navigation and previews are
temporary. Only the focused frame runs an interactive renderer.

A canvas is a separate entity of type `daena.maps:canvas`. Its version 1
`maps:canvasLayout` stores an ordered list of frames, each with a stable
UUID, a unique map entity reference, integer position and size. The board
has no page edge. A layout supports up to 100 frames, positions within
±10,000,000 and dimensions from 120 to 8,192 board units. Each frame's map
is a normal [authored vector map](#authored-vector-maps) in Maps. See the
[layout schema](../../schemas/maps-domain-v1.json) and
[ownership decision](../adr/0009-map-canvas-ownership.md).

- **Save canvas and new maps** publishes the listed drafts, their canonical
  sources and the layout together. Before the first save, return to the
  board to name the canvas and its maps. Linking requires a saved map.
  A newly saved frame shows **Linked map** immediately. **Linked · Unsaved**
  means the linked map itself has pending edits, even when the layout is
  saved. Removal of an unsaved frame is undoable until layout save.
- **Save layout** checks the layout revision independently of existing map
  revisions. Each saved map uses its own [history and save](#commands-history-and-saving).
  Saving the layout leaves edits to existing maps pending. Leaving with
  changes offers to save or discard them or stay. A failed save keeps
  pending drafts available. Repeating an identical request is safe.
- **Remove frame** keeps a saved map and its feature links. Save pending
  edits to the map first. Archiving a map warns about affected canvases.
  An archived frame offers **Restore map** or **Remove frame**. Existing
  layouts can still be saved, but new placements require an active map.
  Before permanent deletion or a type change, remove all placements and
  save their layouts, including any on archived canvases. Archiving or
  deleting the canvas leaves its maps in the project.

### Copying between frames

While editing a frame, select shapes and choose **Copy to frame…** or use
the copy-to-frame action on a visible vector layer to copy all its shapes.
Choose another map on this canvas or **New independent frame**. The preview
uses the current draft, including unsaved changes. It lists the destination
layers and highlights incoming shapes in blue. Cancel keeps the selection
in the source map.

Each contributing layer becomes a separate layer with a fresh ID. Copies
preserve layer styles and order, shape names, holes, individual overrides
and custom properties. A name such as *Districts copy* avoids a collision
with *Districts* in the destination. Copies start editable unless you
choose **Lock copied layers**. Each shape gets a fresh ID. Existing Lore
links continue to open the original shape. For example, copying a port
into a harbour detail map lets you reshape its shoreline without moving
the Place link on the regional map.

A new frame uses the source coordinate space and extent. For an existing
local or image map, review the source and placed bounds. Keep the coordinates
or use the [placement controls](#canvas-imports) to fit, translate, scale
or flip the incoming shapes. Geographic maps can copy only to another
geographic map at the original longitude and latitude. The copy excludes
backgrounds, raster layers and read-only base geography.

The destination opens with the editable copies selected. Undo there
removes the copied layers and shapes together. A new map saves with the
canvas. Copying into a linked frame edits that destination map, which
still saves separately and updates all its placements. Use **Add existing
map** to [place the same saved map](#map-canvases) on another canvas.

### Canvas export

On the board, select frames with Shift-click and choose **Export**. If the
selection contains no available maps, the preview starts with the first
available map. Use the checkboxes to include one to four frames on a single
A4 sheet. **Clear** resets only the sheet selection. Frames follow the
order of the board’s frame list. Each map fits its full authored extent
without stretching. The page clips shapes, images and labels at that extent.
Board positions, board zoom and the last editor view have no effect on the
print scale.

- Choose landscape or portrait. Two frames can sit side by side or stack.
  With three frames the first takes half the layout. Four form a grid.
  Change the sheet title and individual frame titles without renaming maps.
  The sheet title uses Georgia with a local serif fallback. Frame titles and
  other text use the system sans serif. Check the lettering at **100%**
  before saving.
- The preview includes completed, unsaved edits and all eligible shapes,
  including those beyond the board preview limit. Hidden layers stay hidden.
  **Backgrounds** controls visible reference images independently of raster
  layers. **Map labels** respects authored zoom limits at the fitted page
  scale. Line labels use the midpoint. Labels can overlap.
- Turn on **Legends** to show swatches for visible, nonempty layers.
  Individual feature styles appear on the map. If a layer name is too wide
  or the legend exceeds two rows, the preview stops. Try fewer frames,
  shorter layer names or turn off legends.
- **Scale bars** use each map’s coordinates. A scan shows source pixels,
  a calibrated world shows metres or kilometres, and an uncalibrated world
  shows its own units. Geographic maps show degrees of longitude because
  distance varies by latitude. Only geographic maps get a north arrow.

The page is opaque and rendered at 300 dpi, 3,508 × 2,480 pixels in landscape
or the reverse in portrait. **Export PNG** and **Export PDF** use the same
completed preview. The PDF contains a single raster page with flattened
lettering. [Static Atlas rendering](#static-atlas-rendering) has its own
physical-world export and provenance rules. Physical worlds are outside
the canvas frame picker.

Changing the frame selection, layout or map details rebuilds the preview,
as does refreshing a linked map. Wait for the preview to finish before
saving. Switching between PNG and PDF reuses the page. Cancelling the file
picker leaves the preview open. Closing the sheet discards presentation
settings and keeps the canvas, maps and their undo history intact.
See [remaining desktop checks](../plans/map-canvas.md#c7-presentation-and-export).

### Canvas imports

On the board, **Import file** or drop on empty space to create a new frame.
To add content to an existing map, select its frame and choose **Import
here**, drop on the frame or use **Import file** inside the editor.
While editing in place, drop files inside the active frame. Return to the
board to drop on another frame or create a new one. The preview names
the destination. **Reading map file…** appears only after a file is chosen.
The preview rounds scale and offsets for display. Focus a number to see
its full value. Moving through the controls preserves the exact placement.
Review one file at a time. Cancelling leaves the previous
selection and draft intact. Existing maps with
[read-only base land](#authored-vector-maps) keep that layer.

- **GeoJSON** accepts a nonempty FeatureCollection of points, lines,
  polygons and their multi-part forms. Every file creates a new editable
  layer with fresh feature IDs, even when source IDs repeat. Interior rings,
  names and supported scalar properties survive import. Select **Lock
  imported layer** for reference geography. The preview shows geometry
  counts, source bounds and up to 500 incoming features. Unsupported geometry,
  nested properties or budget violations reject the file as a whole.
- **PNG, JPEG and passive SVG** become locked backgrounds. A new image frame
  starts in pixels with a top-left origin and one editable drawing layer.
  Change opacity or visibility to trace over the image. Unlock a background
  to adjust its placement or remove it. Backgrounds stay below the vectors.
- **Placement** leaves an existing map's coordinate space and prior shapes
  unchanged. A new GeoJSON frame offers local world units or longitude and
  latitude (EPSG:4326). In an existing frame GeoJSON starts at its original
  coordinates and an image starts fitted proportionally. Drag in the preview,
  resize with the handle or enter a positive uniform scale and offsets.
  **Flip Y** reverses the incoming vector Y axis. For example, fitting
  north-up districts to a scan may require flipping Y before **Fit to map**.
  Alignment changes coordinates without performing projection conversion.
  An extent outside the target map must be adjusted before acceptance.
- **Undo and save** treat each accepted import as one edit. A new frame
  can also be undone on the board. Image bytes remain available for redo
  during the draft. Save publishes referenced images and their map together.
  Cancelling or discarding a new import creates no project assets. Changing
  the external file after acceptance has no effect on the draft.

See the [remaining canvas checks](../plans/map-canvas.md#c2-make-imports-part-of-authoring)
for desktop verification across panes and themes.

## Core principles

### Daena owns durable state

Daena owns map identity, geometry, layers, styles, labels, links, history, and
persistence. Renderer objects, interaction state, viewport tiles, browser
canvases, render jobs, and caches are runtime data and are never serialized as
project truth.

Only renderer-independent values cross the persistence boundary:

- canonical GeoJSON geometry with stable Daena feature IDs;
- coordinate-space and view values;
- layer and style definitions;
- asset identities and metadata;
- normalized anchors; and
- relationships to shared Daena entities.

### Runtime and portable authority remain distinct

SQLite and project-owned runtime assets are authoritative while a project is
open. Portable files are deterministic checkpoints sufficient to rebuild a
clean project. Map edits, physical acceptance, presets, and links follow the
same revision, request-ID, recovery, and checkpoint rules as other project
content.

Derived physical products, Atlas detail, search projections, previews, and
tiles are disposable. Deleting them must not delete or alter canonical map
content.

### One interactive map engine

OpenLayers is the in-window 2D rendering and geometry-interaction engine. It
renders Daena state; it does not own that state. There is no renderer-specific
project format or alternate persisted renderer model.

Atlas uses OpenLayers for interactive navigation of locally rendered tiles.
Static Atlas export is produced from captured Daena data, never by taking a
screenshot of the interactive viewport.

### Offline by default

Maps, physical derivation, Atlas Studio, and Atlas export operate without public
tiles, fonts, sprites, styles, telemetry, or other network resources. All
required assets are project-owned, generated locally, or bundled and licensed
with the application.

## Map descriptors and sources

A descriptor identifies the map provider and declares the coordinate space,
source assets, raster backgrounds, default view, and map-level settings. The
descriptor must contain plain validated data and must not contain renderer
objects, filesystem paths, temporary URLs, or cache identifiers.

Daena supports three principal map source models.

### Authored vector maps

An authored vector map stores canonical GeoJSON as its editable source. It may
begin blank or from imported GeoJSON. Import normalizes untrusted input into the
Daena feature contract; the imported file is not treated as a live external
authority after acceptance.

Older standalone GeoJSON imports contain read-only Polygon and MultiPolygon
base land with Daena IDs, interior rings, feature names and custom scalar
properties. **Copy to drawing layer** creates an editable feature with a
fresh ID. Links to the base feature stay with the original. For new files,
[canvas imports](#canvas-imports) create editable layers by default.

Authored vector maps may contain points, multi-points, lines, multi-lines,
polygons, and multi-polygons. Geometry collections remain unsupported until
their editing and semantic ownership have a defined product contract.

### Image-backed maps

An image-backed map preserves the original validated image as a Daena asset and
uses it as a raster background for authored GeoJSON. The image is not converted
into canonical vector geography.

Image maps use pixel-native coordinates by default. Replacing, calibrating, or
reordering a background must not silently reinterpret authored geometry.

### Physical worlds

A physical map owns an accepted physical source plus a separate authored
GeoJSON source. The physical source contains the generated world's canonical
terrain and causes. Coastlines, climate, water, ice, rivers, hazards, and other
view products are derived from that source for the requested epoch.

The accepted physical source is immutable. Rerolling creates another temporary
world and explicit acceptance creates a new map; neither action mutates an
accepted world. Authors place countries, settlements, routes, borders,
annotations, raster overlays, and entity links in ordinary authored layers
above the physical base.

### Previewing and creating a world

In **Maps → Generate physical world**, **Generate preview** uses the
displayed settings and seed. **Reroll** in the same position tries a
different seed with all other settings unchanged. Neither creates a map.
**Review map** and **About this world** appear with the first preview.
Before then, expand **Planet → Day and seasons** for year and rotation help.

- **World** and **Planet** keep their positions and edits when a preview
  arrives. World includes the seed and its copy action. To reproduce a world,
  use that seed with the same resolution, world preset and
  [planet settings](#planetary-configuration).
- The first preview fits the whole world and opens on **Terrain**. Hide
  settings to enlarge the map. Drag or use the arrow keys to pan and use
  **Fit world** to return to the overview. Changing a view or opening review
  preserves a manually chosen position and zoom.
- **View** switches between terrain and [climate views](#climate-biomes-and-storms).
  Temperature, rainfall and wind offer annual values and both solstices.
  Seasonal rainfall is the total for the solstice month. Wind streamlines
  follow the selected season in Wind and show the annual flow on other views.
  The repeated marks taper downwind. Wider lines between marks indicate
  stronger winds. The middle of the width scale corresponds to 6 m/s.
  **Layers** also controls inland water, ice on terrain and hazards.
  **Legend** explains the active colours and symbols. Storm formation and
  tracks are scaled to each world’s own peak. Compare annual storm counts
  in **World stats** to judge how common storms are across worlds.
- Terrain distinguishes seasonal sea ice from perennial sea ice and land
  ice. Freeze shows land below 0 °C at one or both solstices, regardless
  of which hemisphere is colder. That alone cannot establish year-round
  ice cover. **Biomes** includes marine and inland water classes, even
  when water overlays are hidden. A salt flat stays dry on terrain.
- Select a point or focus the map and press Enter to inspect its centre.
  **Details** shows local readings at those coordinates. **World stats**
  summarises the whole preview. Switching views updates the reading in place.
  A new seed fits the world and clears the location. Updating the same seed
  keeps the location for comparison. View, season and layer preferences
  survive either change and never trigger generation.
- If a view fails to draw, the previous view stays selected. **Redraw
  preview** retries that view without changing the seed. Review becomes
  available once the displayed world has rendered successfully.
- If a location is selected at creation, the new map centres on it once.
  Studio opens its spot inspector there. At the poles the camera stays
  within the projection while the reading uses the selected coordinates.
  This creates no saved pin and leaves the map’s default view unchanged.
- The preview reports the area above sea level on the generated world.
  For Custom worlds the caption also shows the land target used for that
  preview. Both values stay with the visible world while you edit a new target.
- A preview keeps the seed and settings that generated it. Editing a
  generation setting leaves the previous world visible and blocks review.
  **Update preview** uses the edited values. **Restore settings** returns
  to the visible world's inputs without running generation. Changing an
  overlay or inspecting a place leaves generation settings alone.
- Cancel stops a run and keeps the previous preview, as does a failed
  replacement. Leaving a prepared preview asks for confirmation. Temporary
  worlds belong to the open project session and expire 15 minutes after
  generation starts. Regenerate an expired preview with the same inputs
  and review it again before creating the map.
- **Review map…** opens the name and settings summary beside the map.
  Escape closes an open preview panel first. With panels closed, Escape or
  **Back to preview** returns to exploration and keeps the name.
  Enter in the name field does not save. Only **Create map** accepts the
  reviewed world and opens it for authoring. When the save outcome is
  uncertain, **Check creation** looks for the original result before
  another save is available.

See the [Mapper plan](../plans/mapper.md) for desktop checks and planned
preview improvements.

## Coordinates and anchors

Authored maps declare their coordinate meaning explicitly:

- image coordinates use a stored pixel extent and top-left origin;
- fictional-world coordinates use a stored extent, origin, and named units;
- geographic coordinates use the supported geographic projection and wrapping
  policy; and
- physical worlds use their declared global geographic extent.

Coordinates must be finite and extents must have positive area. Measurement
uses the declared units. Pixel maps display pixels until calibrated; arbitrary
world units do not silently become metres; geographic maps may use geodesic
measurement.

Entity links use renderer-independent normalized anchors. An anchor remains
portable even when a viewport, renderer, background, or derived Atlas product
changes. Feature links additionally use stable Daena feature IDs.

## Layers, features, styles, and labels

Layers are first-class Daena values with stable IDs and a canonical total
order. A layer declares its kind, name, visibility, lock state, opacity, blend
mode, and applicable style or raster asset. Array position alone is not layer
authority. Authored vector overlays may declare an optional overlay family
(`political`, `cultural`, `religious`, `linguistic`, `economic`, `military`,
or `custom`). Family is presentation and editing policy, not a second storage
silo; geometry remains ordinary GeoJSON on the map entity.

Each runtime vector layer has independent rendering, selection, visibility,
locking, hit testing, and snapping behavior. Raster bytes remain project-owned
assets. Semantic layers resolve shared project records rather than duplicating
them into GeoJSON.

Each authored feature has:

- a stable ID;
- renderer-independent geometry;
- an owning layer ID;
- a semantic type and optional name;
- optional style and label overrides;
- bounded safe custom properties; and
- optional links to shared Daena entities.

Daena styles cover fill, stroke, opacity, width, dash, point or icon
presentation, labels, and visibility rules. Styles and labels must remain plain
data, must use safe Daena-owned resources, and must not embed executable HTML or
remote URLs.

## Interactive authoring

The authoring surface supports:

- drawing points, lines, polygons, rectangles, freehand geometry, and labels;
- single and multiple selection, box selection, vertex editing, translation,
  duplication, deletion, and layer reassignment;
- snapping, tracing, fit-to-selection, and geometry measurement;
- layer creation, duplication, rename, reorder, visibility, locking, opacity,
  styling, and deletion;
- feature metadata, style, label, custom-property, and entity-link editing;
- map-local search and navigation to a selected feature; and
- geometry operations that validate and normalize their results before they
  enter authored state.

Hidden and locked layers remain non-editable at interaction, command, and core
validation boundaries. Locked layers may be eligible snapping references only
through an explicit setting.

### Drawing on an authored map

On image and vector maps, **New drawing layer** starts a region when no
layer is ready for drawing. **Draw on** identifies the destination for
new geometry. Only visible, unlocked drawing layers are eligible. Choose
another tool for points, lines, rectangles, freehand shapes or tracing.

While placing a line or region, **Undo point** (Backspace or the usual Undo
shortcut) removes the last sketch point. **Finish** (Enter) needs two
distinct points for a line or three for a region. A rectangle takes two
opposite corners. **Cancel** (Escape) drops only the unfinished shape.
Finish or cancel before switching tools or layers. Hold Space to pan
without dropping the sketch.

The first point of a region marks where to close it. Crossing or overlapping
edges appear in red, including a closing edge that would cross the outline.
**Finish** stays disabled until the outline is valid. Undo the last point
and continue drawing. A line can cross itself. Consecutive points must
occupy different positions on either kind of shape.

When snapping, a ring marks the exact target and identifies the point or
edge by shape or layer name. **Pause snap** or the backslash key suspends
snapping during a sketch. Resume it the same way. Finishing or cancelling
restores the map setting. In **Snap** settings, opt a visible locked drawing
layer into snapping for the session. Its shapes remain read-only.

After drawing, name the selected shape, change its fill or stroke, or choose
**Draw another**. In **Select**, drag to move the whole selection. Where
shapes overlap, **Select underneath** lists eligible shapes and their layers.
Shift-click on the map or in **Shapes** to extend a selection. Mixed colors
and style values are marked. Changing one property preserves the other
overrides on each shape. **Use layer style** clears shape style and label
overrides.

Double-click a selected outline or choose **Edit points**. Handles follow
the outline and any holes. The vertex count includes each ring’s first
handle once, so a rectangle has four vertices. Drag a handle or click an
edge to insert a point.
Click a handle and choose **Remove point** or press Delete. Alt-click also
removes a point. Keep at least three points per ring and two per line.
An edit that crosses a ring or moves a hole outside its outline reverts.
Escape during a drag restores the previous shape. Otherwise Escape or
**Done** returns to Select. Each completed drag is one undo step. In a
canvas frame, undoing or redoing a shape edit keeps the current map view.

**Layers and properties** toggles the sidebar. It starts closed in panes
up to 760 pixels wide. Expand **Shapes** to select, fit or rename a shape.
Search identifies hidden results so you can show their layer explicitly.
Drag a shape by its grip to a visible, unlocked drawing layer or choose
**Move to layer** with the keyboard. Dragging a selected row moves the
selection together. Moves retain shape IDs and Lore links and leave the
drawing destination unchanged. Shapes that inherit their style take on
the destination layer's appearance.

For example, move two districts from an imported layer to **Boundaries**
while drawing on **Roads**. A district with its own fill keeps that color.
The other inherits the fill from **Boundaries**. The next line still goes
on **Roads**.

On a previously imported vector map, select one base shape under
**Imported geography** and choose **Copy to drawing layer**. The copy
starts at the original coordinates on a new editable layer with a fresh
ID. Existing links stay with the read-only original. Undo removes the
copy and its layer together.

### Commands, history, and saving

Every authoring action is represented by a Daena command containing sufficient
plain data to apply and invert the change. Layer, feature, style, background,
link, coordinate, and default-view edits share one history. A continuous pointer
gesture or inspector scrub becomes one coalesced history entry.

Locking a layer makes its selected features read-only in the inspector.
On a world map, **Calibrate** accepts a positive number of metres per
unit without requiring a raster. Clear the value to return to uncalibrated
units. The scale participates in map history.

In the editor and Studio, linking and unlinking update the map draft.
**Undo** and **Redo** include those changes until **Save map**. Creating a
new Lore entry saves that entry immediately. Discarding the link keeps the
entry available in Lore. The same entity, anchor and role can be linked
only once on a map. Apply or reset edited coordinates before linking.

Dirty state is derived from the complete current document relative to the
loaded baseline. Undo and redo restore exact Daena state; they never store
OpenLayers objects.

Saving is one revision-aware mutation over the complete map edit: descriptor,
layers, authored GeoJSON, links, and view changes are validated before any part
is committed. A stale revision changes no canonical data. The complete local
draft remains available for retry or recovery export after a conflict.

Leaving a changed map offers **Save**, **Discard** and **Cancel** together.
Cancel keeps the editor open. Save leaves only after the completed edits
are saved. An unfinished shape, selection or pick cannot be saved with the
map. The departure prompt identifies it so the author can return and finish
it. If only a temporary task is pending, the choices are to continue or
discard it. After a conflict, reloading the saved map requires confirmation
because it replaces the local draft.

## Detach for editing

Generated physical geometry is not directly editable because it is a derived
view of the physical source. When an author wants to reshape generated
coastlines, rivers, lakes, borders, or other derived geometry, Daena uses an
explicit **Detach for editing** operation.

Detachment:

1. captures the chosen physical layer or bounded selection at the displayed
   epoch;
2. converts it to canonical authored GeoJSON with new stable Daena feature and
   layer IDs;
3. places the copy in an ordinary editable authored layer;
4. suppresses or hides the corresponding derived presentation so the detached
   copy is not drawn twice; and
5. records the change through normal command, revision, checkpoint, and recovery
   rules.

Detachment never rewrites the physical source. Detached geometry is a snapshot:
it no longer follows physical re-derivation or epoch changes. The UI must state
that consequence before completing the operation. The original physical map
remains recoverable, and an author may instead create a separate editable vector
map from a complete physical snapshot.

Imported GeoJSON uses [Copy to drawing layer](#drawing-on-an-authored-map)
for read-only base land. Editing the copy is independent of physical epochs.

## Physical-world contract

### Canonical world

The physical source represents one deterministic accepted world. Its core
physical truth is a signed elevation and bathymetry field plus the persisted
causes and settings required to reproduce and validate that world.

Physical generation follows a causal order: planetary geometry and seed,
tectonics and crust, terrain, climate and runoff, erosion and drainage, water
and ice, coastlines and hydrology, and hazards. Visible classifications must not
become an independent replacement for their upstream physical causes.

Generation presents one visible result. Bounded retries may repair named hard
invalid states, but hidden candidate scoring is not part of the product.
Cancellation or failure creates no durable map. Acceptance atomically commits
one complete validated world.

### Epochs and history

Physical time is expressed as a signed offset from the world's reference epoch.
Negative and positive offsets must not be mislabeled as Gregorian dates. An
optional validated calendar binding may translate authored calendar years into
physical offsets without JavaScript date coercion or an assumed year zero.

In Physical map, Studio and export, zero on the epoch slider is the
reference epoch. Dragging previews the offset and releasing applies it.
Arrow keys move by 10 years, or 1,000 with Shift. Enter a signed whole
year for finer control. For example, `-8003` means 8,003 years before
the reference epoch. Invalid entries and values outside −100,000 to
+100,000 leave the previous offset in place. Reset returns to zero.
If Physical map cannot load an epoch, the control returns to the year
still on the map.
When using an authored calendar year, enter that year directly.

Epoch changes may derive different climate, water, ice, coastlines, rivers,
lakes, biomes, and hazard products. Stable terrain and other epoch-independent
causes remain attached to the same physical identity.

Hazard fields are derived probability or rate products. A user may explicitly
materialize selected natural events into durable Timeline and Lore records.
Materialized events are authored history and are not regenerated merely because
a hazard derivation changes.

### Physical overlays

Physical layers remain read-only until explicitly detached. Authored vector,
raster, semantic, and relationship-backed layers render above them and may have
their own validity intervals. Editing an overlay cannot rewrite terrain,
climate, hydrology, or another physical product.

## Atlas

### Relationship to Maps and the physical world

Atlas presents the accepted world at a selected epoch. The physical map
determines continents, ocean connections, mountains, watersheds, lake levels,
river mouths and ice. Atlas can show finer detail while preserving those facts
and the identities used for claims, names and links.

Geographic features and label anchors stay in the same places across zooms,
styles, print sizes, projections and cache rebuilds. More detail can become
visible at larger scales. Painting a region or changing hillshade cannot move
a river. [ADR 0005](../adr/0005-atlas-derived-rendering-and-studio.md) records
the authority and reproducibility decisions.

### Atlas Studio

Studio displays local Web Mercator maps through zoom 12 in all
[20 terrain styles](atlas/styles/README.md). Authors can change epoch, season,
style and layers, inspect a point and open export with the current view.
Panes keep independent selections. Moving the view or switching sessions
must prevent obsolete requests from painting over the current map.
If the queue fills, Studio retries visible tiles up to three times.
Moving the map stops advance loading. Closing a view ends its retries and
releases queued tile requests even when all render slots are busy.

Studio opens directly from the world and its saved overlays. The first
switch to **Physical map** prepares the editor's separate background.
If that fails, Studio stays open with the current draft. Select **Physical
map** again to retry.

Changing season reuses the current terrain. With two Detailed maps open,
Studio can release the changing pane's previous epoch before preparing
a new one to limit peak memory. If preparation fails after that point,
retry the change to restore the view. The other map stays available.

A session captures a world and epoch. Studio can refresh saved names and
overlays when that world and epoch still match. A change to the underlying
world requires a fresh view. Physical features and generated detail remain
read-only. Drawing, naming, editing and saving overlays follow the shared
Maps authoring rules. Unsaved edits remain separate from a print.

**Layers** holds the full view settings. Terrain styles are grouped by
appearance, land and water, climate and hazards. The view summary shows
the style, date and season where applicable. Select it to return to Layers.
[Places](#find-place), [Routes](#suggested-routes), Draw and Inspect
are available directly from the same strip.

In a narrow pane, controls and spot actions move below the map so
the selected point stays visible. Hide the controls for a larger map
without cancelling the active tool. Select the same tab to reopen it.
Zoom and **Fit world** remain on the map. Home or 0 also fits the world.

### Editing in Studio

The map name, save status, Undo, Redo and **Save map** stay visible across
Studio tabs. **Ready** describes rendering. A ready map can still contain
unsaved edits. Map shortcuts apply to the focused Studio pane. Undo in a
name field belongs to that field.

Draw shows the target layer and tools above layer settings. A hidden
overlay can be shown in this view. A locked overlay must be unlocked in
Physical map before drawing on it. Visibility choices in Studio apply to
that pane and its export. Edit and save overlay defaults in Physical map.

A polygon or freehand region can cross the antimeridian. Studio splits
the geometry at 180° and keeps both sides in one region with one name
and the same Place links. Draw regions spanning more than 180° of
longitude as smaller regions. If Studio cannot split a shape it leaves
the drawing tool active for another attempt and the map draft unchanged.

**Place** identifies the region by name. On a custom layer the initial role
is `region`. Existing links keep their saved roles. Viewing a saved link
allows you to switch workspaces without a discard prompt. If you change
the role or new entry name, the prompt refers to the unfinished draft.
Existing saved links remain in place.

The active tool explains what the next click will do. For example, switching
from Polygon to Inspect before placing a vertex immediately restores point
inspection. With an unfinished shape, Studio asks whether to continue or
discard it. The same protection applies to landmass selections, a picked
route start and unfinished location link drafts. Discarding a task leaves completed edits
intact. Finish or cancel the task to use map history, save or export.

If the map has unsaved changes, opening export or linking an edited region
to a Place offers to save all completed map edits first. Cancelling or a
failed save leaves the draft in the editor and stops the requested action.

### Moving between Studio and Physical map

Each pane keeps its own view. Switching between Studio and Physical map
carries the geographic centre and zoom across, subject to the destination's
zoom and latitude limits. The projections can show different areas near
the poles. Studio keeps the original inspection coordinates even when
its Web Mercator camera cannot reach the selected latitude. Returning
to Studio restores its style, season, epoch and layer choices. Physical
map keeps its own epoch. If the two epochs differ, shorelines and features
can differ at the same coordinates.

Completed edits belong to the open map and survive a view switch or an
Atlas retry. An unfinished drawing in either view requires a choice to
continue or discard it before switching. Drawing over visible physical
features saves only the authored geometry. If Studio cannot open or
refresh a session, Retry requests a fresh view. Physical map and Back
remain available. A late result from the abandoned view cannot replace
the current one. A failed point reading can be retried independently.

### Layers and inspection

Imagery, Elevation, Political and Antique allow independent control of
hillshade and ice tint. Hiding a tint leaves the ice edge and measurements
available. Optional layers include rivers, streams, coastlines, lakes,
contours, the graticule, ice edges, wind, currents and labels. Imagery also
offers sea temperature in place of depth colours.

With default settings, Imagery shows rivers and streams. Elevation also
shows coasts, lakes and contours. Small streams appear from zoom 8.
Layers distinguishes zoom limits from missing features at this epoch.
The first zoom for rivers depends on the largest river order present.
A world with only small tributaries may have no visible rivers until
zoom 11. Zooming in cannot reveal an ocean on a dry world. A frozen ocean
can still have currents even when there is no open water for streamlines.
Wind, currents, the ice edge and the graticule start hidden. Switching
off an overlay leaves the underlying measurements available in Inspect.

Thematic views pair a legend with the class or value at the selected point.
Colours can reach the end of a scale while inspection retains the measured
value. Grey indicates unavailable data. Zero is a valid measurement.

| Subject | How to read the map |
| --- | --- |
| Terrain and vegetation | Exposed materials and tectonic setting influence the appearance of rock. Snow and treelines respond to local climate and relief. Where colours blend, inspection distinguishes the displayed class from the underlying material or biome. |
| Rivers | Close views show channel width at local ground scale and shade relative depth. Overview lines stay legible. Width, depth, speed and discharge are orbital means, even in a seasonal view. |
| Streams and lakes | Small streams illustrate local runoff and relief and carry no claims. Teal marks lake outlets and cyan marks local glacier melt inputs. An overflowing lake can drain to a closed basin. Inspection distinguishes the local water body or salt flat from the final drainage destination. |
| Climate | Runoff is mean depth per 24 hours over one orbit. Precipitation shows land totals per orbit or regional totals for the selected month. Freeze and aridity describe the full orbit. |
| Ocean and ice | Depth is relative to sea level at the selected epoch. Estimated sea temperature accounts for the planet’s freezing point. The ice edge marks 50% cover. Sea ice thickness is volume per ocean area, including open water. |
| Motion | Gold streamlines show wind and pale blue streamlines show upper-ocean currents. Repeated marks taper in the direction of flow. Wider strokes between marks indicate higher local speed. The middle widths correspond to 6 m/s for wind and 0.05 m/s for water. |
| Hazards | Storm formation and passage use separate annual maxima for this world. Earthquake and volcanic colours show a share of the full hazard index. These scales do not predict event probabilities. |

Each streamline follows the field at the selected epoch and season. It
does not predict where a moving object will travel. Line length and spacing
serve legibility. Wind below 0.1 m/s and currents below 0.001 m/s are
omitted. Water lines stop at land and visible ice. Inspect retains the
speed and bearing of resolved currents even under ice.

Studio opens on an annual view. Each of the 12 orbital months covers 30°
of solar longitude. Their durations can differ. Months 4 and 10 centre on
the northern summer and winter solstices. Solstice styles fix the month.
Other seasonal views can change independently of epoch and calendar year.
Annual winds reflect both the direction and duration of seasonal winds.
Opposing winds can produce a weak annual average even where individual
seasons have strong winds.

The large-scale wind belts shift with the seasonal temperature pattern.
Within each belt, warm regions relative to their latitude draw air
inward. Rotation turns that flow to the right in the north and left in
the south. Ridges slow flow across their slopes more than along them.
These winds describe a seasonal balance. They can turn around a warm
continent or a mountain range, but they do not track individual weather
systems. A uniform ocean can still have long stretches of steady wind.

Each seasonal upper-ocean current estimates a steady balance between
wind stress, rotation and drag in connected water. Land and grounded ice
block flow. Floating ice shields the water from wind and can drift with
the current. Heat carried through a channel can reach the local thermal
storage limit before the water reaches its speed limit. Inspect still
reports water velocity. A seasonal current does not predict individual
eddies or how a boat will travel.

The engine checks transport in each basin for the published climate.
If the solve reaches its work limit without converging, generation or
reconstruction fails with `physical.numeric.non-convergent`. No partial
world is accepted. During terrain generation, erosion keeps V2’s short
estimate of annual wetness. The engine discards these intermediate
currents and solves again on the finished terrain.

A calendar year uses the map’s calendar binding and the validity dates of
linked names. A name valid from 12 BCE through 7 CE appears in both
boundary years. Outside that interval the name no longer overrides the
generated label.

### Static Atlas rendering

A print captures one project revision with its saved overlays and names.
World and regional prints use the same terrain, style, epoch, season and
layer order as Studio. Equirectangular prints can include both poles.
Web Mercator ends near 85.05° north and south. Regional views can cross
the date line. A short route from 179° east to 179° west crosses the
date line in both Studio and print. The saved coordinates stay unchanged.
A preview can show less detail than the final print.

The top authored layer paints last. Linked names take precedence over
generated landmass, river and lake names. A sheet can show up to 256
non-overlapping labels. A selection over 2,048 overlay parts fails before
a partial image can be saved.

PNG flattens the map. Self-contained SVG and single-page PDF preserve
vector paths and label outlines over a terrain image. The author chooses
the destination after rendering. Cancelling the file picker keeps the
completed render available. Changing output settings requires a new render.
Saving a file leaves the project unchanged. Adding it as a project asset
requires a separate import.

### Presets, styles, and provenance

Presets belong to the map and travel with the project. They preserve style,
epoch, season, selected layers, projection, region when applicable, format
and output size. An explicitly empty selection keeps the base map alone.
Saving a preset leaves the map’s overlay defaults unchanged. Presets exclude
destination paths, temporary files, session credentials and generated images.

Older Imagery and Elevation presets use terrain defaults in Studio. Older
thematic recipes retain their legacy layers. The compatibility view supports
zoom 8 and preserves diagnostic layers and named mountain features. Legacy
prints use flattened output. Stored path, lake, erosion and shoreline
constraints require compatible export settings. Unsupported combinations
must fail explicitly and preserve the author’s work.

Styles are versioned offline resources. Missing styles are reported
explicitly. Export provenance identifies the captured project generation,
physical world, epoch, season where applicable, style, layers, level of
detail and output settings. Terrain prints also identify the saved overlay
content. Provenance excludes secrets and local paths.

## Daena ecosystem integration

### Entities, links, and search

Map features and normalized anchors may link to shared Daena entities. Deleting
a linked entity preserves geometry and surfaces an unresolved link that can be
repaired. Map-local and project search may index feature names, semantic types,
layer names, safe text properties, and linked entity names. Opening a result
reveals the map, layer, feature, and inspector context.

**Show on map** and feature search use the pane already editing that map
when available. A point opens at its stored coordinates. An authored
feature uses its current geometry. Studio can reveal an overlay for
inspection without editing its saved visibility. For a resolved physical
claim whose geometry is unavailable, the saved location gives geographic
context. Lore shows the map name and flags missing targets separately
from the linked count. An unresolved link offers **Rebind location** and stays unchanged
until the author chooses a replacement. If links cannot be read, retry
the lookup before deciding whether a link needs repair.

In the vector editor, **Link location** stays active while picking.
The strip below the toolbar offers **Cancel** until a pick replaces the
instruction with its target. Apply or reset edited coordinates before
linking a point. Feature links keep the feature identity. Choose
**Link entity** or **Create and link** to add the link to the map draft.
Save the map to keep it. Creating an entry saves the entry immediately.
Undo or Discard can remove its map link while keeping the new entry.

Picking a location uses Physical map on generated worlds so the author can
choose a point or feature. Cancel or Escape ends the pick without writing.
Rebinding updates the existing location and keeps its identity, role, label
and validity. Picking a feature on a changed map offers to save the edits
before linking. Declining or failing to save keeps the pick open. A location
removed in another pane during the pick stays removed. An inspection or
a switch between views never creates a link.

### Timeline and calendars

Timeline may provide validity intervals for authored or semantic map content,
bind an authored calendar to a physical reference epoch, and receive explicitly
materialized natural events. Maps must preserve literal fictional chronology
and must not substitute host-language date behavior.

### Lore, Language, and other modules

Lore and other modules use the shared entity-link and normalized-anchor
contracts. Language territory, political regions, routes, and similar domain
features remain authored or semantic layers over stable feature IDs rather than
special renderer objects.

### Plugins

Maps and Atlas capabilities are exposed through versioned, provider-neutral
services. Plugins receive only authorized plain data and narrow operations.
They do not receive renderer execution, database handles, arbitrary local URLs,
cache paths, destination paths, or ambient filesystem and network access.

Maps starts enabled in new projects. Existing projects keep their saved
choice. If an older project has no Maps setting, Maps stays off until the
author enables it. See [bundled module defaults](../plugins/PLUGIN_PLATFORM.md#bundled-module-defaults).

Disabling Maps removes its UI and service contributions without deleting map
entities, fields, sources, layers, presets, or links.

## Security and resource boundaries

- Validate MIME and file content before accepting raster or vector input.
- Passive SVG assets must not execute scripts, load remote references, or
  escape decoded-size budgets.
- Reject remote raster, tile, font, style, sprite, and glyph URLs.
- Enforce explicit limits for source bytes, decoded pixels, features,
  coordinates, rings, properties, labels, layers, rasters, tiles, render jobs,
  output dimensions, memory, temporary storage, and cache size.
- Generate and render outside database writer locks.
- Cancellation and failure must leave no partial canonical mutation or corrupt
  destination.
- Local tile and artifact delivery uses opaque bounded authority and exposes no
  project or cache paths.
- Cache cleanup operates only on validated application-owned cache entries and
  never accepts an arbitrary caller-supplied path.

## Recovery and determinism

A clean portable checkpoint must reconstruct:

- map entities, descriptors, layers, authored GeoJSON, raster assets, and links;
- accepted physical sources and the settings required to validate them;
- physical-calendar bindings, materialized events, and Atlas presets; and
- all stable IDs and revisions represented in portable state.

It need not preserve derived physical products, Atlas terrain caches, Studio
tiles, previews, search projections, or temporary export artifacts. Rebuilding
those products from the same canonical inputs must preserve their declared
deterministic identity.

Determinism is scoped to declared contracts. Geographic results must be stable
for the same canonical inputs and versioned algorithm choices. Encoded bytes
must be stable where the selected encoder contract promises byte identity.
Changes to a versioned physical, Atlas-detail, style, or encoding contract must
be explicit rather than silently reinterpreting existing project data.

## Product verification

Use the [Atlas regression checks](ATLAS_CHECKS.md) for rendering and export changes.

Changes to Maps, physical worlds, or Atlas require evidence at the boundaries
they affect:

- strict schema, validation, resource-limit, and canonicalization tests;
- command apply, inverse, coalescing, and dirty-baseline tests;
- atomic save, stale-revision, request replay, restart, and clean-checkpoint
  recovery tests;
- rendered editing checks for drawing, selection, snapping, labels, raster
  alignment, and layer order;
- physical generation and derivation invariants, cancellation, and deterministic
  replay checks;
- Atlas tile seam, order, cache deletion, epoch, style, overlay, and label
  stability checks;
- static output parsing, dimensions, embedded resources, provenance, and safe
  native save checks; and
- packaged desktop lifecycle checks where browser-only tests cannot exercise the
  native renderer, protocol, dialogs, or cleanup behavior.

Passing compilation or unit tests alone does not prove interaction, native
lifecycle, persistence, recovery, deterministic rendering, or output safety.

## Current physical-world product

Physical worlds use a cube sphere with 512 cells per face edge by default
or 1024 for high detail. Ground resolution depends on planetary radius.
See the [physical model](WORLD_MODEL.md) and [remaining world engine work](../plans/world-engine.md).

### Source and budgets

The accepted `DAENAPW2` source preserves the seed, resolved world and
planet settings, tectonic record, elevations and verification hashes for
terrain, tectonics, climate, hydrology, biomes and hazards. Rebuilding must
reproduce those hashes. Reject incompatible sources, including `DAENAPW1`,
and discard incompatible derived products.

Find Place, routes, regions, claims, Studio terrain and its prints refer to
the same physical cells. Display resolution cannot change a feature’s
identity or the location of a claim.

The physical-world resource limits apply at both supported resolutions.

| Limit                               | Value   |
| ----------------------------------- | ------- |
| Generation time                     | 8 s     |
| Working memory                      | 1.5 GiB |
| Source size                         | 32 MiB  |
| Derived GeoJSON                     | 4 MiB   |
| Top-level features and region rings | 4,096   |
| Coastline segments                  | 65,536  |

Asset import and export have their own 128 MiB limit.

### Planetary configuration

**World** offers Standard (512) and Detailed (1024) resolution. Earthlike,
Frozen, Hothouse, Desert, Archipelago, Water world, Pangea and Shattered
use their own land targets. Custom accepts a target from 5% to 95%. The
result can differ as the terrain and sea level settle.

**Planet** controls are independent of the world preset. Choosing Custom
keeps the current values. Editing a planet makes it custom. Applying a
named planet preset replaces all its settings, including pressure and
salinity. **Keep edits** cancels that replacement.

| Group | What changes |
| --- | --- |
| Day and seasons | Axial tilt and hours per rotation (2–2,160). Setting the year in Earth days adjusts orbital distance for the current star mass. The local day count uses the planet’s rotation. |
| Star and orbit | Brightness (0.05–20) and mass (0.1–5) relative to the Sun, distance (0.1–20 AU) and eccentricity (0–0.6). Changing mass or distance recalculates the year. Sunlight compares the flux at the mean orbital distance with Earth’s. |
| Size and gravity | Radius in kilometres and mean density determine surface gravity in Earth gravities. |
| Atmosphere and ocean | Retained heat (−26 to 50 °C), reflectivity (Bond albedo as a percentage), sea-level pressure in Pa and ocean salinity in g/kg. |

Retained heat adjusts temperature relative to the 14 °C reference.
Reflectivity is recorded with the planet. Changing it alone leaves the
simulated climate unchanged. The model derives reflection from land,
water, snow and ice. See the [atmospheric composition plan](../plans/world-engine-realism.md#c4-atmospheric-composition).

The summaries describe the pending settings. Invalid entries block generation
and review. The warning beside the generation action opens the affected
group and focuses the field with the correction.

### Climate, biomes, and storms

Seasonal climate responds to the planet’s orbit, rotation, atmosphere,
terrain and connected seas. Mountains change temperature and rainfall.
Heat carried inland from the sea can moderate coastal winters. Coastal
and inland locations at the same latitude can therefore have different
biomes. The 26 biome classes reflect local temperature, water availability
and seasonality.

Water supply limits what can persist. A cold slope needs moisture or
incoming ice to support a glacier. Lakes can retain water, overflow or
dry into salt flats. Only surplus water reaches an outlet. River flow
follows the drainage network at the selected epoch.

The climate views cover annual and solstice temperature, freezing,
wind, rainfall, aridity, biomes, storm formation and storm tracks.
Authors can also display ice, lakes, volcanic centres and the hazard
fields for earthquakes and eruptions. Inspection reports conditions at
a point.

Storm formation, tracks and intensity describe patterns over time.
Earthquake and volcanic hazard reflect the tectonic record. Changing
these views cannot create a historical event. A storm that an author
accepts remains a separate event even if a later model changes the
hazard map.

### Find Place

Find Place searches derived physical fields at the selected epoch. A query
needs at least one criterion. Results are candidates with the field values and
explanations that satisfied the query. Search does not write the project.
Pinning a result or creating an entity is a separate authored action.

In Studio, **Places** keeps the query when changing tabs. The summary
distinguishes required ranges from preferences used for ranking. A result
beyond a preferred maximum can still rank, with the excess explained.
A reversed range keeps the previous results labeled and the filters open. Select a
match to inspect its location or choose **Pin** to open the location link
options. Changing epoch clears matches and route suggestions so a late
result cannot be mistaken for a feature of the new geography.

### Suggested routes

The author can ask for route suggestions between two points. Suggestions respect
terrain and hydrology and may use biome cost. Accepting a suggestion stores
ordinary authored road geometry. A proposed route has no effect until
accepted. Changing the viewed epoch leaves the accepted road in place.
[Road validity and historical routing](../plans/PHYSICAL_WORLD_ROADMAP.md#4-l3-epoch-aware-road-history)
are planned separately.

In Studio, **Routes** shows the two chosen points, then the endpoints
of the selected suggestion. Coordinates are longitude followed by latitude.
Click on land or press Enter over the map to choose its centre. If no path
connects the points, both remain visible for comparison. **Accept as road**
adds the chosen route to the map draft. Use **Save map** to keep the edit.

### Landmass selection

At the viewed epoch, the author can select the connected landmass at a point,
add to it, or subtract from it. Saving captures that geometry as an authored
overlay. Later sea-level or epoch changes do not rewrite the saved geometry.
The selection must say which epoch it came from.

## Future work

The [Maps and Studio usability plan](../plans/maps-ux.md) prioritizes
editing, saving, navigation and workspace layout after world creation.
The [Atlas roadmap](../plans/atlas-redesign.md#atlas-and-studio-priorities)
tracks compatibility, desktop verification and the physical editor.
The [physical-world roadmap](../plans/PHYSICAL_WORLD_ROADMAP.md) covers
natural-event consequences, event presentation and road history. Both
must preserve the authority, authorship, detachment, persistence, offline
and recovery boundaries above.
