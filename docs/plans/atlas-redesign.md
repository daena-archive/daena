# Atlas redesign: layered maps on the world engine

Studio serves all schema 2 styles from canonical terrain through zoom 12.
World and regional PNG, SVG and PDF prints share that terrain. Older
recipes retain the zoom 8 renderer for diagnostics and stored constraints.
See the [remaining world engine work](world-engine.md#remaining-work)
for work outside Atlas.

Original design decisions (2026-11-21):

- Deterministic detail to zoom 12 (about 40 m per pixel at the equator).
- Hybrid layering: Rust renders raster terrain and thematic tiles, and
  OpenLayers draws vector layers.
- The old Atlas detail code is replaced, not retuned.
- The physical map view moves onto the same tiles in a later phase.

Authorities that still apply: ADR 0005 (Atlas is a deterministic derived
consumer, world-space geography, isolated PRF domains, captured sessions) and
the Atlas section of [`MAPS.md`](../maps/MAPS.md). This plan changes how Atlas
makes geography, not who owns it.

## Delivery order

[Atlas 8a](#8a-river-geometry), [8b](#8b-material-and-structure),
[8c](#8c-vegetation-snow-and-treelines), [8d](#8d-seasons),
[8e](#8e-oceans) and [8f](#8f-tributaries-and-lake-outlets) bring rivers,
geology, local climate, seasons, oceans and inland drainage to Studio
and regional Imagery exports. [Phase 9](#9-inspection-and-thematic-layers)
adds thematic views and inspection. [Phase 10](#10-cartography-and-exports)
extends Studio terrain to printed maps and keeps compatibility for older recipes.
The next three sections record the earlier deliveries.

### 3c. Preserve the visible layers

**Implemented.** Studio, the export panel and saved presets share the
[terrain layer selection](../../src/lib/maps/atlas/layer-selection.ts).
Rust supplies zoom limits, layer names and defaults per terrain style.
Visibility changes stay in each view. Saving a preset updates the list
in the originating Studio without changing the map's overlay defaults.

The [mounted component check](../../scripts/maps-atlas-layers.test.mjs)
exercises two views, an epoch change, style switching, preset reload and a
late status response after refresh. It checks regional and world requests
for Imagery with Streams off, Contours on and an overlay visible, then
with all six switches off, both with and without the overlay. It uses real
OpenLayers visibility with mocked IPC and skips canvas painting. Focused
Rust tests check base rendering, provenance and checkpoint recovery.

**Desktop verification.** An isolated Tauri run mounted two native map
editors on different worlds. It recovered a preset from a clean checkpoint,
saved an authored layer, rendered a PNG at −8,000 years and verified that
changing layers disabled Save for the previous render. It also checked
preset reload, an empty selection and stale refresh. The editors kept
their separate views and the unsaved overlay survived a fold and a
cancelled leave. The harness scripted pane visibility and dialog responses
and exercised duplicate-map redirection through the location controller.
Full shell gestures and the native file picker were outside this check.

### 5a. Regional Imagery PNG

**Implemented.** Regional Web Mercator Imagery previews and PNGs with
schema 2 use the [terrain compositor](../../crates/daena-atlas/src/terrain/export.rs).
The job captures the selected layers and saved overlay geometry and paint.
It reuses matching Studio terrain by project, map, physical identity and
epoch, or derives it from the captured source and forcing. The nearest
output zoom sets the detail up to zoom 12. The preview can therefore show
less detail than the full print. Authored paths draw above the graticule.
Phase 10 extends this to labels and the other styles and formats.

**Evidence.** On seed 831429 at `n = 64`, matched base pixels agree with
Studio tiles. Visible paths land on the exported pixels at the river mouth
(8/31/145), lake (7/125/74), contour (9/265/294) and stream (10/126/609).
Hiding Streams restores the base. Checks also cover wrap, a polygon hole,
cancellation, layer stacking, a high-latitude view and narrow split panes.
At −8,000 years, borrowing Studio terrain and rebuilding it from source
produce identical PNGs. Moving an authored line leaves the old capture
byte-identical without its cache. A new capture shows the edit and records
the updated generation. Oversized selections fail before rendering.
A separate visual check used a 1024×768 export over 12 tiles around
8/215/116 at `n = 512`.
The wider performance matrix below remains a release check.

### 2c. Water and ice

**Implemented.** [Stream routing](../../crates/daena-atlas/src/terrain/streams.rs)
checks nine positions on the central half of a shared edge. Both cells
pick the same low crossing. The tree keeps downhill paths to outlets,
uses downhill bypasses where available and connects the next pit by
the least additional ascent. Neighbouring pits can drain through the
same breach. Equal costs favour fewer climbs, then fewer steps.
A bend keyed to each grid link precedes smoothing. Joins stay fixed.
Very flat cells (maximum neighbour relief below 0.5 m/km) double the
threshold. [Phase 8f](#8f-tributaries-and-lake-outlets) replaces the dry
cell threshold with a continuous response to runoff. Streams remain
display-only.

A lake reaches only as far as its level and the quarter-weight contour
of its own wet cells allow. This rounds isolated lakes without changing
the canonical water level. The raster uses the actual water depth for
colour and smooths the bank separately from the terrain slope. Inspect
uses the raster class, including for dry basins below sea level.
Ice follows interpolated cover and local elevation relative to nearby
cells. Sea-ice detail fades with ground resolution. The `ice-edge` vector tile traces the same 50% mask
used for raster and inspect. Its visibility is independent of the coastline.
Elevation and detail amplitude blend adjoining cube faces in a narrow
band that excludes cell centres. These changes affect derived tiles
and regional Imagery PNGs. They leave physical sources unchanged.

**Evidence.** Seed 831429, `n = 64`, every 500th cell as in 2b. The 13
eligible cells yielded the following counts before curve subdivision.

| Rising steps | 2b | 2c |
| --- | --- | --- |
| Drawn at zoom 12 | 47 / 254 (18.51%) | 23 / 218 (10.55%) |
| Entire routed tree | 57 / 2833 (2.01%) | 53 / 2832 (1.87%) |

Pit escapes can still rise. Sharing breaches lowered total ascent from
1,002.5 m in the first 2c implementation to 837.8 m, including 697.4 m
on drawn links. The smaller drawn network omits 102 low-flow links at
zoom 10 across a separate sample of 12 wet plains. Checks cover 5,669
neighbouring stream-cell pairs, exact crossing coordinates wherever
flow is shared, drainage to outlets, cell-centre classes, horizontal
and vertical ice joins and the antimeridian.

Across the 12 cube edges the largest sampled base-height
difference fell from 465 m to 0.051 m at the same small offset. The
detailed difference stayed below 1 m at zooms 2, 5 and 12. Zoom-5
Imagery and Elevation checks used the ice margin at 5/1/20 and an
isolated lake at 5/31/13. On the optimized test build, single scale-1
samples took 9.7–11.6 ms for Imagery PNGs, 5.7–7.0 ms for Elevation PNGs
and 1.91–2.04 ms for the corresponding shore and ice vectors. The wider
release measurements remain open.

### Atlas and Studio priorities

Deliver the visible geography first. Include inspection and regional
Imagery PNG parity with each feature. Keep generated detail disposable
and use the same captured world, epoch and layer selection throughout.

| Order | Outcome | What to verify |
| --- | --- | --- |
| [8a](#8a-river-geometry) | Draw the [engine’s river sections](world-engine-realism.md#river-geometry). Vary width and depth along each channel. Show speed, direction and discharge in Studio. | At close zoom use local metres per pixel, including planetary radius and latitude. Keep overview lines legible and joins continuous at tributaries, mouths, tile edges and the antimeridian. |
| [8b](#8b-material-and-structure) | Let exposed material and tectonic structure guide rock colour, texture and relief detail. | Compare shields, volcanic arcs, sandstone, shale and sediment under comparable climate. Preserve canonical elevations and drainage. |
| [8c](#8c-vegetation-snow-and-treelines) | Use the planet's temperature extremes, elevation response and moisture for vegetation, snow and treelines. | Compare worlds with different gravity, pressure, tilt and maritime exposure. |
| [8d](#8d-seasons) | Add a season control independent of epoch, seasonal snow, sea ice cover and thickness, ice edges, vegetation and wind. | Match local seasons to orbital timing. Keep river dimensions at orbital mean until seasonal flows exist. |
| [8e](#8e-oceans) | Show bathymetric structure, contrasting margins, islands, currents and marine temperature. | Preserve water connectivity and distinguish shelves, trenches and deep basins. Defer regional salinity colours until regional budgets exist. |
| [8f](#8f-tributaries-and-lake-outlets) | Tie tributary density to runoff and terrain. Distinguish lake outlets, closed basins, salt flats and meltwater. | Keep connections stable across zooms. Defer depositional features until sediment transport can support them. |
| [9](#9-inspection-and-thematic-layers) | Inspect and map biome, geology, hydrology, seasonal climate, bathymetry and hazards. | Match point readings, units and legends to the captured epoch and season. Show unavailable measurements explicitly. |
| [10](#10-cartography-and-exports) | Complete cartography, exports and renderer consolidation. | Preserve saved selections, layer order, native save and cancellation, and existing authored work. |

### 8a. River geometry

Use the captured epoch’s directed river sections in Imagery, Elevation,
inspection and regional Imagery PNGs. Anchor the main channel and its
tributaries at their shared cell. Each incoming section ends there.
The next section carries the combined flow. The first lake or ocean
cell remains the routing endpoint. End the visible channel at the
rendered shoreline and let its bank highlights fade into open water.
Connect an outlet to its lake only where an overflowing lake cell
drains directly into the channel head. Use the lake surface to set
the outlet grade. Preserve the submerged bed beyond the shore.
Defer deltas and distributary channels until sediment transport can
support them.

Use the engine’s width and mean depth in the middle of each reach.
At each junction, ease the largest inflow and the outgoing channel
toward a common width and depth. Use the deeper of the two sections
and a width that can carry the combined flow without exceeding the
faster section’s speed. Leave room for wider side tributaries.
Retain the engine’s minimum width-to-depth
ratio of two. Keep each section’s routed discharge and derive local
speed from its changing cross-sectional area. The cut, inspection
and channel drawing share this transition.
Project widths with the planet’s radius and reach midpoint latitude
so adjacent tiles agree.
Preserve a minimum stroke for unresolved rivers and use order for
overview visibility. Combine consecutive subpixel stretches at overview
scales. Fade in a lighter margin between three and four pixels of
width. The deeper colour in Imagery indicates relative depth.

Studio reports orbital mean width, depth, speed and discharge. The arrow
and bearing follow the local downstream tangent of the displayed curve.
The source cell identifies the river for naming. Small generated streams
remain illustrative. Seasonal flow, surveyed bank profiles and floodplain
dynamics remain outside this stage.

### 8b. Material and structure

Use the engine's static material map across epochs. In Imagery, distinguish
crystalline basement, dark volcanic rock, warmer sandstone, muted shale
and loose sediment on exposed ground. Let moisture darken rock. Suggest
bedding on resolved sandstone and shale slopes. These colours and textures
are illustrative. The model does not resolve individual minerals, beds
or local weathering history.

Use plate motion and distance from the local contact or overriding
volcanic front to accentuate broken rock. Where belts overlap, use the
stronger influence for shading and report the local contact at the plate
edge. Loose fill softens relief.
Keep this shading separate from elevation, slope, drainage, shorelines
and ice extent. Elevation retains its height palette. Regional Imagery
uses the same ground colours, texture and shading as Studio.

Inspect reports the native material and regional tectonic setting on
ice-free land. Imagery blends contacts, so a point near a boundary can
show a mixture. Crystalline rock also occurs in collisions, and volcanic
rock occurs away from arcs. Use the categorical Geology map to see the
material at the sampled point.

### 8c. Vegetation, snow and treelines

Use the captured epoch's warmest and coldest monthly means. The engine
already accounts for maritime influence, atmospheric pressure and the
planet's seasons. Interpolate each month on the native climate grid
before taking extrema. Neighbouring cells can peak in different months.
Weight the annual mean by orbital month duration. Apply the planet's
gravity-dependent cooling once at the displayed height, using the water
surface over oceans and lakes. Inspect reports the height adjustment,
local extrema, precipitation and potential evapotranspiration (PET).
Water totals cover one orbit. The biome still describes the native cell.

In annual Imagery, taper trees around the engine's 10 °C warmest-month
threshold. Cold-month temperature influences forest colour. Water stress,
failed thaw and sustained heat limit green cover. Use precipitation
relative to PET and account for the length of the orbit when comparing
trace precipitation. Persistent snow needs both cold and a water supply.
Slope, shelter and summer exposure relative to axial tilt modify retention.
Keep transported land ice visible even without local accumulation.

These are visual estimates. Annual precipitation cannot resolve snowfall
timing or seasonal drought. Shading leaves the biome map, physical ice,
hydrology, elevations and drainage unchanged.

### 8d. Seasons

Studio opens on the annual overview. An optional `seasonMonth` from
1 to 12 selects a 30° solar-longitude sector of the captured orbit,
independently of epoch and calendar. Month 1 centres on the northern
spring equinox. Months 4 and 10 centre on the solstices. Local climate
determines when conditions peak. Sector durations vary on eccentric
orbits. Inspect reports duration in 86,400-second days.

Imagery uses monthly air temperature at the displayed height, regional
snow cover and precipitation rate to estimate snow retention and plant
dormancy. Keep the annual vegetation distribution and glacier extent.
Inspect distinguishes regional snow and precipitation from the local
temperature. Weight snow by land area and sea ice by ocean area.
Regional precipitation includes the entire atmospheric footprint. Snow
depth and daily weather remain unresolved.

Ocean pixels use end-of-month sea ice cover. Thickness is ice volume
per ocean area, including open water. It affects the colour of the pack.
Elevation, Inspect and the optional ice edge use the same 50% threshold.
The annual view retains perennial ice. Wind arrows point downwind and
lengthen with speed. Annual wind is the duration-weighted vector mean.
Keep river dimensions and discharge at orbital means until seasonal
flows exist.

Terrain presets retain the selection. Regional Imagery PNGs use the
same month and optional vectors as Studio and record the month in
provenance. Phase 10 extends the same choices to world prints, SVG and PDF.

### 8e. Oceans

Imagery colours the existing bed by depth below the captured sea level.
The continuous scale distinguishes shelves down to 200 m, basin slopes,
deep water and trenches below 6 km. The bed determines the width of
continental margins and the flanks of islands. Keep the same elevations,
ocean connections, lake boundaries and ice cover across views.

Ocean currents show upper-ocean velocity on Imagery and Elevation.
Longer arrows mean faster flow. Omit arrows that cross land, lakes or
the 50% ice edge. Inspect can still report the flow under ice, together
with water depth and the seafloor tectonic setting. Where the model
has no open connection, mark flow as unresolved. Show speeds below
0.001 m/s without a bearing.

Sea temperature replaces the depth colours in Imagery. Open water
follows the legend at every zoom without seabed shading or haze.
Estimate liquid temperature using the same lower bound as ocean heat
transport.
Apply the planet's freezing point to each monthly climate cell before
averaging. Weight the regional temperature estimate by ocean area.
Restrict current interpolation to locally connected water and average
velocity as a vector. Weight annual means by orbital duration. Grey
water indicates missing regional temperature data.

Keep both layers optional and preserve them in terrain presets and
Imagery prints. Independent sea surface temperatures, deep
currents and local salinity await the corresponding engine fields.

### 8f. Tributaries and lake outlets

Use the captured epoch’s runoff after evaporation and snow retention.
Include the local release of glacier ice delivered from upstream. Divide
orbital totals by the orbit’s duration in 24-hour days. Keep the same
mean supply and channel geometry across the season selector.

Below engine resolution, vary tributary density with local supply and
relief. Carry incoming flow from up to two upstream cells across dry
ground, including the final link to water. Keep larger branches on flat
plains and hold crossings, bends and joins fixed across zooms. The display
weight saturates near 0.25 mm/day to avoid drawing short spurs.
These streams add visual detail only.

Teal identifies the connection from an overflowing lake to a traced
river head. Cyan identifies reaches and tributaries in cells receiving
glacier melt. It makes no claim about the fraction of melt farther
downstream. A lake can overflow into another closed basin. Inspect
reports the local surface separately from the final drainage destination.
Where the rendered bank extends into a water cell, read drainage from
the strongest contributing land cell. Use the settled lake footprint for
fresh or saline water and keep dry salt crust on land. Suppress local
stream trees on salt flats.

Defer deltas, alluvial fans and other depositional forms until the
engine can account for sediment supply and transport.

### 9. Inspection and thematic layers

Use one captured terrain for all 16 thematic styles. The active legend,
point reading and prints use the same categories and colour stops.
Clamp colours at the ends of a scale and retain the measured value in
Inspect. Grey indicates unavailable data. A zero hazard index is valid.

- Biome groups follow warped land boundaries with a small relief tint.
  Inspect distinguishes the displayed group from the native biome.
  Geology shows the five engine materials on exposed land. The native
  slope, maximum height difference to a neighbour and strict local highs
  describe the surrounding terrain.
- Hydrology uses local mean runoff and distinguishes closed lakes,
  overflowing lakes and salt flats. A visible stream reports branch
  order and the runoff weight at the start of that segment. Only engine
  rivers have measured channel dimensions and discharge.
- Temperature follows the displayed surface. Precipitation shows land
  totals per orbit or regional totals for the selected orbital month.
  Northern solstice recipes select months 4 and 10. Freeze distinguishes
  no, some or all months below 0 °C across the orbit. Aridity shows the unmet
  share of annual evaporative demand. Demand below the reporting
  precision leaves the share unavailable.
- Bathymetry measures the ocean floor below the epoch's sea level.
  Storm genesis and passage density use separate annual maxima on the
  captured world. Earthquake and volcanic hazard use the engine's full
  index scale. None of these percentages are event probabilities.

Keep legacy thematic recipes available for named mountain features,
labels, plate lines, volcanic centres, watersheds and the residual,
erosion, sediment, runoff, drainage, sea-level, ice and feature debug
views. Wind arrows use the seasonal terrain field. The older winds layer, Political and Antique also remain available.

### 10. Cartography and exports

Schema 2 shares one terrain across Studio and every print style, extent,
projection and format. See the [Maps contract](../maps/MAPS.md#presets-styles-and-provenance)
for the layer choices and compatibility rules. Visible tiles retry temporary
queue saturation three times. Releasing a tile or replacing a session cancels
pending work. Prefetch stops when the map moves.

Keep schema 1 preparation until named ranges and peaks, plate and volcano
symbols, diagnostics and all stored constraints have terrain equivalents.
Check their identities, appearance, resource costs and cancellation before
removing the compatibility renderer. Existing projects must retain their
authored constraints throughout.

### Earlier roadmap commitments

Phase 10 covers 3d, 5b and 6.
Keep the editor migration (7) last.

| Earlier phase | Work | Acceptance |
| --- | --- | --- |
| 3d | Add stable labels, authored point and line composition, hillshade and ice controls. Handle queue saturation with bounded retry for visible tiles and cancel obsolete requests. | No duplicate labels or overlays at tile edges. Fast pans recover without holes. An expired session cannot paint into a new one. |
| 5b | Extend 5a to all supported styles, projections and extents. Add SVG and PDF with vector paths, labels and provenance. | Review a full world and a regional print across PNG, SVG and PDF. Check matching anchors, layer order, epoch, cache rebuild and native save or cancel. |
| 6 | Retire legacy preparation and detail after parity. Version the renderer and caches, then update ADR 0005 and Maps. | Test existing presets and stored constraints, including unsupported combinations. Measure cold and warm sessions, export and cancellation before deleting the old path. |
| 7 | Later, use the tiles in the physical editor. | Verify click readouts, claims, region proposals, routing, detachment and overlay undo against canonical cells. |

Preserve stored constraints
until the [open questions](#open-questions) are settled. In particular,
avoid dropping `ForceLake` or `FreezeErosion` during preset or cache migration.

For each renderer change, use seed 831429 and two contrasting worlds at
`n = 512` and `1024`, present and −8,000 years. Compare zooms 2, 5, 8,
10 and 12, including adjacent tiles and the antimeridian. Record cold
raster and vector timings separately by device scale. Compare the original
50 ms raster goal with the later scale-2 median/worst figures below and
check the 15 ms vector budget. Measure the shared tool surface, terrain,
stream cache and two live panes together. Recheck the [epoch preparation memory overrun](world-engine.md#epoch-response-and-resource-limits)
against the 1.5 GiB working limit on the new path.

## Original rendering problems

Rendered from seed 831429 at `n = 512` on 2026-11-21:

- **Whole world, relief style.** The coasts are blocky, there are no rivers
  and almost no relief, the ice shows as flat white rectangles, and the polar
  rows streak.
- **A 40°×30° region.** It is a blurred upscale. Lakes are staircase blobs and
  faint rectangular block seams show.
- **Studio zoom 6 and 8, standard and detailed.** Both are featureless beige
  blur with block seams. Zoom stops at 8.
- **Biome style, detailed level.** The biomes are pixel squares, with a hard
  horizontal band where the coarse climate grid steps. The rivers are one-pixel
  stair lines, and the bathymetry has dark streak artefacts offshore.

Causes:

1. **Atlas reads a 384×192 view (about 104 km per cell).** That is the size of
   the retired generator; the engine has 20 km cells at `n = 512` and 10 km
   at `n = 1024`. E5b kept the small view because the old refine stage could
   not afford more. Atlas discards five to ten times the real detail before
   it starts.
2. **The detail pipeline fakes what a 100 km world lacked.** `amplify`,
   `refine`, `erosion`, `drainage`, `detail` and `chunk`, about 7,000 lines,
   synthesize ridges and valleys, fill pits, and run a second erosion and
   drainage model over that blurred copy. The engine already has real
   erosion, rivers and lakes. The finest lattice is about 6.5 km, so past
   zoom 5 the tiles have nothing to show.
3. **Masks are thresholded from coarse cells.** Water, ice and biome are
   per-cell booleans or classes drawn as hard-edged pixels. Rivers are drawn
   on the lattice instead of as lines.
4. **Relief shading is clamped** to at least 78 % brightness, so mountains
   barely read.
5. **Everything is one baked raster.** Toggling rivers or contours means a
   new tile render, and lines can never be sharper than the tile pixels.

## Goals

- **Use the engine's full resolution.** Atlas samples the canonical cube
  cells directly, so at zoom 0–6 it shows the engine's own geography with
  nothing invented.
- **Add deterministic detail at zoom 7–12.** Detail is a fixed function of
  world position: zooming in only adds finer features and never moves
  coarser ones. Tiles, export size, threads and cache state cannot change a
  result, as ADR 0005 already requires.
- **Keep the canonical facts.** A canonical land cell stays land at its
  centre, a canonical river stays in its valley, and lakes keep the engine's
  water level. Detail stays inside each cell's relief envelope.
- **Layers.** One base raster: relief, biome, a climate variable or a hazard.
  Optional raster overlays, such as hillshade and ice. Vector layers:
  coastline, lakes, rivers, ice edge, contours, graticule and labels. Authored
  layers stay on top. Each can be toggled without re-rendering the others.
- **Same look in Studio and export.** PNG export composites the same layers;
  SVG and PDF draw the vector layers as vectors.
- **Budgets.**
  - A cold tile takes at most 50 ms at any zoom (release, 12 threads). Prepare
    is one world derivation.
  - The resident Atlas session is about 300 MB at `n = 1024`. The prepare
    peak is one world derivation, below today's 1.64 GB epoch-prepare peak.

## Design

### 1. Atlas surface (prepare)

Prepare derives the world for the chosen epoch once, the same way the tool
surface does. It keeps a compact `AtlasSurface` of canonical per-cell arrays
and then drops the world:

- elevation;
- the epoch sea level and the lake id with its level;
- ice cover and thickness;
- discharge and the receiver;
- biome;
- the continuous climate fields (annual and seasonal temperature,
  precipitation, aridity, storm fields);
- the hazard fields;
- the river polylines.

This is about 40–50 B per cell, or about 300 MB at `n = 1024`. It can share
the tool surface where the fields overlap.

The structure detail does not depend on the epoch, so a new epoch rebuilds
only its epoch fields. That keeps ADR 0005's structure/epoch split.

### 2. Sampling canonical fields

A world point is mapped to its cube face, then to fractional cell
coordinates. Fields are sampled with a C1 bicubic, using ghost cells across
face edges (the engine already has cross-face neighbours) so face seams don't
show:

- Continuous fields (elevation, temperature, precipitation and the rest) are
  interpolated.
- Classes (biome, lake id) are taken from the nearest cell, and the boundary
  between two classes is moved by a small world-space warp. Edges follow the
  terrain and noise instead of the pixel grid.

Polar distortion and the antimeridian disappear because sampling is done on
the sphere, not on an equirectangular view.

### 3. Deterministic elevation detail

Detailed elevation at point `p` is:

    h(p) = canonical(p) + Σ_k  a_k(p) · n_k(p)

where:

- **`n_k`** is a band-limited 3D gradient noise evaluated at the unit-sphere
  position, scaled by `R / λ_k`, with wavelength `λ_k = cell_size / 2^k`. A
  PRF keyed by physical identity, domain and octave makes it the same in
  every tile. 3D noise on the sphere has no face seams and no poles.
- **The amplitude `a_k`** comes from local canonical relief and terrain class:
  - mountains get ridged noise aligned with the slope direction;
  - plains are low and smooth, plateaus flat-topped with steep edges;
  - the continental shelf is gentle, and trenches stay smooth.

  Local relief caps the amplitude so that detail never exceeds the relief
  the canonical cell implies.

- **Mean preservation.** Each octave is zero-mean at the cell scale (wavelet
  noise, or subtracting the octave's low-pass), so the average over a
  canonical cell still matches the engine.
- **The canonical land/ocean split.** Near the shore the residual is clamped
  so that a canonical land centre stays above sea level and an ocean centre
  stays below.
- **Zoom.** A tile at zoom `z` evaluates the octaves whose wavelength is at
  least 2 pixels at `z`. Coarser octaves are identical at every zoom, so
  zooming adds features but never moves them.

### 4. Water that agrees with terrain

Water is the hard part, and it is prototyped first in phase 2:

- **Engine rivers.** They are canonical. Their polylines get a deterministic
  meander displacement, scaled by channel width and slope and bounded so the
  river stays in its canonical cells. The channel and a valley profile are
  carved into `h(p)` along the polyline, so the river always runs in a
  valley at every zoom.
- **Tributaries below engine resolution.** Each canonical cell gets a
  deterministic dendritic stream tree that drains toward the cell's receiver
  edge. Its branches are refined by zoom. Streams appear from zoom 8,
  leave the raster untouched and carry no hydrology claims.
- **Coastlines and lake shores.** They are contours of `h(p)`: the coast at
  sea level, and lake shores at the engine's lake level inside the lake's
  cells. Coves, headlands and islets come from the elevation detail, with no
  separate coastline algorithm.
- **Ice.** The ice edge is a contour of the interpolated cover field, and
  thickness adds a smooth surface over the ice.

### 5. Layers and tiles

| Layer                                       | Kind                      | Source                                                   |
| ------------------------------------------- | ------------------------- | -------------------------------------------------------- |
| Relief                                      | raster base               | hypsometric and bathymetric tint of `h(p)`               |
| Biome                                       | raster base               | warped class boundaries plus a small terrain tint        |
| Temperature, precipitation, aridity, storms | raster base               | interpolated fields, versioned colour ramps              |
| Earthquake and volcanic hazard              | raster base or overlay    | interpolated hazard fields                               |
| Hillshade                                   | raster overlay (multiply) | multi-directional shade of `h(p)`, no brightness clamp   |
| Ice                                         | raster overlay            | cover and thickness                                      |
| Coastline, lakes                            | vector                    | contours of `h(p)`                                       |
| Rivers, streams                             | vector                    | carved channels with section widths, illustrative streams              |
| Contours                                    | vector                    | `h(p)` at styled intervals                               |
| Ice edge                                    | vector                    | contour of the cover field                               |
| Volcanoes, graticule                        | vector                    | canonical points; lines                                  |
| Labels                                      | vector                    | stable feature ids: landmass rank, lakes, rivers, ranges |
| Authored layers                             | vector                    | unchanged Maps authoring model                           |

Tile format:

- Web Mercator XYZ, 256 px, zoom 0–12, as today. Raster tiles are PNG.
- Vector tiles are compact per-tile GeoJSON at first, with MVT only if size
  demands it. The Studio protocol gains `z/x/y.<layer>.json` next to `.png`,
  under the same token and path checks.
- Contours are extracted with marching squares on a lattice aligned to the
  tile grid, with a halo, so edges match across tile seams.
- Vector geometry is simplified to the tile's pixel scale.

The OpenLayers Studio view composes the layers. A style picks the base raster
and its ramp, which overlays are on, and the vector styles.

### 6. Export

- **Static export** evaluates the same layers at the requested extent and
  size.
- **PNG** composites the rasters and rasterizes the vectors.
- **SVG and PDF** embed the raster base and write the vector layers as paths.
- **Zoom-equivalent scale.** Export picks the zoom whose pixel size matches
  the output scale, so a print and the Studio view at that zoom show the same
  detail.

### 7. What stays and what goes

These stay:

- `request`, `style` (with new style schema fields for layers), `encode`,
  `cache`, `studio` (tile protocol extended), `provenance`, `labels`,
  `projection`;
- the frontend Studio, render panel and overlay panel;
- presets, staleness, captured sessions, provenance and safe export.

These are deleted:

- `amplify`, `refine`, `erosion`, `drainage`, `detail`, `chunk`;
- the 384×192 `AtlasInputs` path and the `control` lattice;
- `STUDIO_CHUNK_*`;
- detail levels as separate lattices. Detail now follows zoom.

`ATLAS_DETAIL_ALGORITHM_VERSION` and the renderer version are bumped. Old
caches miss, and old presets that named a removed detail level resolve to the
zoom-driven detail.

## Phases

The original phase numbers group related work. Follow the
[delivery order](#delivery-order) above for the next implementation steps.

Each phase is reviewed with rendered images, a tile-seam check and timings.

1. **Surface and terrain.** The `AtlasSurface`, the cube-face sampler, the
   elevation detail octaves, and the relief and hillshade rasters.
   - Gate: a comparison sheet at zoom 2, 5, 8, 10 and 12 for three seeds,
     with the 512 and 1024 versions of the same place.
   - Gate: tiles are seam-free, the same at every thread count, and stable
     across zoom.
   - Gate: tiles meet the 50 ms budget.
2. **Water.** River meanders and carving, per-cell tributary trees, coastline
   and lake contours, and ice. Gate: rivers stay in valleys at every zoom, and
   canonical land/ocean and lakes are preserved, checked on every canonical
   cell centre.
3. **Layers in Studio.** The vector tile endpoint, the layer model, the style
   schema, and OpenLayers composition with toggles. Labels move onto stable
   feature ids.
4. **Thematic layers.** Biome with warped boundaries, and the climate and
   hazard rasters with their legends.
5. **Export parity.** PNG, SVG and PDF from the same layers, plus provenance.
6. **Clean-up and budgets.** Delete the old code, measure, set the
   constants, and update ADR 0005 and `MAPS.md`.
7. **Later.** The physical map view switches to the Atlas tiles.

## Status

Phase 1 is done, plus an imagery style that was not in the original plan:

- **1 (`14f04b3`):** cube-sphere stencils, lake levels on the reference datum,
  the terrain module, relief tiles, and the `atlas-terrain` review bin.
- **1b (`3dd4f26`):** the imagery style.
  - Land colour comes from biome vegetation targets, nudged by climate.
  - Lighting is one sun plus sky light.
  - Water is coloured by depth.
  - Detail is eroded, with downhill gullies.
- **1c:** ice and lowlands.
  - Bright colours roll off instead of clipping.
  - Ice has snow and melt zones, and its surface is smoothed.
  - Ice edges follow terrain.
  - Sea ice is pack ice with a broken edge.
  - Lowlands get micro-relief and soft patches.
  - Vegetation targets are smoothed over land neighbours.

Lessons from 1b and 1c:

- Linear features made by thresholding noise look artificial, and were
  removed. These include drainage veins, glacier flow lines, crevasses and
  hard tree clumps. Real drainage and flow structure has to come from the
  engine's flow routing, which is phase 2.
- A domain warp must move each octave by less than its own wavelength, or it
  folds space into swirls.
- The biome map is per cell. At zoom 5 a cell is only a few pixels, so
  per-cell targets must be smoothed before they are interpolated.

Imagery uses almost the whole tile budget: about 49 ms of 50 at zoom 12,
n=512. Phase 3 needs headroom before it adds vector layers.

The original ice bars, sharp ice margins, staircase lakes, cube-face
creases and tributary defects are tracked in [2c](#2c-water-and-ice).

**Phase 3a (Studio base map).** Imagery (new, the default) and Elevation are
served by the terrain renderer up to zoom 12. A Studio session is either
`Terrain` or `Legacy`:

- **Terrain sessions** build `AtlasTerrain` from the physical tools' shared
  `ToolSurface` LRU. They cache at most two terrains, one per map, physical
  identity and epoch. Imagery, Elevation and all months share one. At n=1024 the
  terrain's per-cell arrays use 168 MiB, excluding river geometry and
  caches. Biomes, lake IDs and the native climate and geology grids stay
  on the shared tool surface. The twelve monthly temperatures and their
  face borders use less than 3 MiB in total at either product resolution.
  The other seasonal fields use less than 6 MiB per surface, shared
  across months. Ice-free cells share one empty year. A preset or overlay
  edit updates the session snapshot without duplicating physical terrain.
  Terrain sessions never run the legacy prepare, which peaks at about 1.6 GB.
- **Inspect and region proposal** read the terrain's `ToolSurface`. The
  inspect readout shows the detailed elevation, local climate,
  geology on ice-free land and nearby engine river measurements.
  It includes drainage, stream weights, local relief, monthly climate,
  wind, marine conditions, storm climatology and hazard indices.
- **Vectors** include the phase 3b coastline, lakes, rivers and contours,
  phase 2b streams and the existing graticule. Imagery turns rivers and
  streams on. Elevation also turns on coastline, lakes and contours.
  The graticule, ice edge, wind and current arrows start hidden. Vector
  toggles reuse the session. Sea temperature changes the Imagery raster
  and opens a new view of the same terrain.
- **Cartography** includes authored polygons, lines and points, labels,
  hillshade and ice tint. Studio composes live edits above the tiles.
  Prints use the saved snapshot. Legacy recipes retain their zoom 8
  limit and diagnostics. Studio reads the session's zoom limit.

**Phase 3b (vector tiles).** Terrain sessions serve
`/{z}/{x}/{y}.{layer}.json` for `coastline`, `lakes`, `rivers`, `contours`,
`streams`, `ice-edge`, `wind` and `ocean-currents`.
Each tile is a GeoJSON `FeatureCollection` in lon/lat. Coast, lakes, ice
edges and contours are marching squares on a lattice of one node every two scale-1
pixels, with a one-node halo, sampled the same way as the raster. Rivers are
the displaced centre-line from phase 2a, the same curve carved into `h(p)`.
Rivers end on the centre of the first ocean or lake cell, so they reach the
water. Vector tiles have their own render gate and queue, 4 renders and 128
waiting, so they never crowd out the raster tiles. Phase 10 adds bounded retries for visible tiles.
Legacy sessions reject the vector URL. On a release n=512 world, z12 median
tile time was 2.1 ms for the coastline, 0.7 ms for lakes, 0.004 ms for rivers
and 5.4 ms for contours (3.3 ms at the highest land site), all under the
15 ms budget. `TerrainVectors::new`
was 2.2 ms at n=512 (2.6 MiB) and 3.7 ms at n=1024 (4.5 MiB).

**Phase 2a (engine rivers carved into `h(p)`).** `AtlasTerrain::new`
builds one centre-line. Vectors sample it per tile, and the raster
carves it after detail and before the class pull. Two Chaikin passes,
then a `"meander"` offset, with vertex normals so the groove does not
kink. Since 8a, use the widest section between junctions for the
wavelength `λ = max(12·w, 1 km)` and the local width for the valley
`V = min(8·w, 0.3·cell)`. Expand the valley if needed to fit both banks
before the outer 40% fades into the terrain. The bed is the running
minimum of `canonical − 1.20·amplitude` (fixture detail/amplitude is
−0.35 at the 1st percentile and about −1.10 at a valley shoulder),
floored at sea + 1 m, with a mouth ramp. Wet lakes are not carved.
A foot clamped to a chord end also counts its along-track overshoot, so
the bank has no notch at the vertices. Release n=512 imagery, zoom 12,
scale 2, is 49.7 ms median and 50.9 ms worst (budget 55/85). The longest
order ≥ 4 river there is 49.4 ms median. On the n=1024 review world that
tile is 50.4 ms median.
Its z12 river vectors are 0.4 ms. Geometry is 13.6 MB at n=512 and
38.6 MB at n=1024, under 64 MB. Tributaries, ice edges, and coast and
lake contours stay later in phase 2.

**Phase 2b (tributaries below engine resolution).** Stream vectors follow
`h(p)` without carving the raster. Each ice-free land cell outside the
settled lake and salt flat footprints with local or incoming supply
builds one tree on a jittered
`k × k` grid, `k = clamp(round(cell_m / 1200 m), 4, 16)`, in the tangent
frame at the cell centre. Heights are `sample_pixel` at
`ground_m = spacing / 2`, so the tree does not depend on zoom. A node
drains by steepest descent. A pit, which has no lower neighbour,
breaches to the receiver edge, to detailed water, or to the grid node
nearest an engine-river centre-line. The breach is a priority flood:
minimum spill, then fewest steps, then node index. Grid nodes do not
drain into an inflow. An inflow carries the upstream flow, two cells
deep: `w(A→B) = R0(A) + Σ R0(u)` for inflow neighbours `u` whose node
reaches A's receiver. `R0` is that cell's grid-only share of its
receiver and is cached per cell. The inflow is added only when `w > 0`.
One Chaikin pass keeps outlets, inflows, and the river join fixed. A
river outlet ends on the nearest centre-line point. Trees sit in a
2048-cell LRU. One tree is about 26 KiB at `k = 16`, so a full cache
is about 52 MiB. `R0` and the exit weight sit in a side map, 512 KiB
at 65536 cells. Grid cores are scratch and capped at 2048. The bytes
do not depend on the cache or the thread count. Tiles below z8 are
empty. Phase 8f weights the grid contributions by the square root of
local supply up to the density cap. Thresholds in fully supplied nodes
are `k²/2` at z8–9 and `k` from z10 up, doubled on very flat terrain.
Both sides of a shared edge use the stricter threshold. Keep the z10
threshold at z12 to avoid short spikes and star junctions.

## Open questions

- **Atlas constraints.** `LockPath`, `ForceLake`, `FreezeErosion` and
  `PinShoreline` are stored by `daena-core` but no UI creates them.
  Recommendation:
  - retire `FreezeErosion`, because there is no Atlas erosion any more;
  - keep `PinShoreline` and `LockPath`, as zones where detail is suppressed
    or a path is carved;
  - retire `ForceLake`, because lakes are canonical.
- **Tributary density.** Revisit the display cap and local drainage density
  when the engine resolves differences in infiltration and substrate.
- **Zoom 12 at `n = 512`.** It means 9 octaves below a 20 km cell. Phase 1
  should show whether that still looks natural or needs more terrain-class
  variety.
