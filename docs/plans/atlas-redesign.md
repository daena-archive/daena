# Atlas and Studio

## Delivery order

For UI priorities, see the [Maps and Studio usability plan](maps-ux.md).

**Before retiring the older renderer, check what authors would lose.**
Start with a saved map that uses a named range, a linked feature and a
stored constraint. Compare what the author sees and can
recover in each view. Keep the compatible export available wherever the
shared terrain cannot reproduce the author’s intent.

| When | Work | How to decide |
| --- | --- | --- |
| Now | [Desktop checks](#desktop-verification) and [resource checks](#performance-and-memory) | Verify rapid navigation, save and cancellation. Investigate slow stream tiles and memory retained across epochs. |
| After beta | [8f. Uphill tributaries](#8f-uphill-tributaries-after-beta) | Use visual checks and beta feedback to prioritize conspicuous climbs. Keep the current routing for beta. |
| Before removing compatibility | [Phase 6](#6-compatibility-and-retirement) and [stored constraints](#open-questions) | Account for every saved choice, feature identity, link and constraint, including unsupported combinations. |
| After phase 6 | [Phase 7](#7-physical-editor) | Move the editor only when the same location produces the same physical answers and authors can recover their edits. |
| When physical data is available | [World-dependent features](#work-that-depends-on-the-world-engine) | Revisit each visual estimate when the engine can supply the missing measurement. |

[Maps](../maps/MAPS.md#atlas) defines the product contract.
[ADR 0005](../adr/0005-atlas-derived-rendering-and-studio.md) records why
Studio and export share geography. The [world engine plan](world-engine.md#remaining-work)
covers work outside Atlas.

## Decisions

- The accepted world fixes geography. Changing zoom, style, season or print
  size cannot move a river mouth, change a drainage destination or create a
  new feature identity. An epoch change can change the physical geography.
- Judge a view against its planet. Draw river widths at the local ground scale,
  accounting for planet size, latitude and projection. Treelines, snow and
  sea ice reflect local climate. Seasonal comparisons follow the orbit even
  when seasons differ in length.
- Keep measured quantities distinct from inferred detail. Small streams are
  illustrative. River sections describe orbital means. Hazard colours describe
  relative activity or potential. Only accepted events become history.
- Preserve authorship across refresh, export and recovery. A print captures
  saved content once. Each Studio view can keep its own layer selection.

## Atlas and Studio priorities

### Earlier roadmap commitments

Use the original phase numbers to find the decisions and checks for a change.

| Area | Reference |
| --- | --- |
| Terrain, Imagery and water (1, 1b, 1c, 2a, 2b, 2c) | [Water and ice](#2c-water-and-ice) and [river geometry](#8a-river-geometry) |
| Studio views and layers (3a–3d) | [Layer selection](#3c-preserve-the-visible-layers) and [cartography](#10-cartography-and-exports) |
| Thematic views (4 and 9) | [Inspection, units and legends](#9-inspection-and-thematic-layers) |
| Print (5a, 5b and 10) | [Regional Imagery](#5a-regional-imagery-png) and [print comparisons](#10-cartography-and-exports) |
| Planetary differences (8a–8f) | [Rivers](#8a-river-geometry), [geology](#8b-material-and-structure), [vegetation and snow](#8c-vegetation-snow-and-treelines), [seasons](#8d-seasons), [oceans](#8e-oceans) and [inland drainage](#8f-tributaries-and-lake-outlets) |

### Desktop verification

- [ ] **3c and 3d.** Open two panes on different worlds. Pan quickly across
  the date line, switch season and epoch, then refresh. Check for missing
  tiles, duplicate labels or overlays, and content from an expired session.
  Confirm that one pane’s changes leave the other pane and unsaved edits intact.
  Fold and reopen a pane, cancel leaving a map with unsaved edits and
  follow a location link back to the same map. Check that the original
  editor keeps its draft.
- [ ] **5b.** On macOS and Windows, save a world and a regional map in PNG,
  SVG and PDF through the native picker. Cancel and retry the same render.
  Check replacement of an existing file and recovery from a failed save.
  Confirm that changing settings prevents saving an outdated render.
  Open the saved documents independently and compare them against the
  [same captured view](#10-cartography-and-exports).

### Performance and memory

- [ ] Bring slow zoom 8 stream tiles within the 15 ms vector target without
  losing drainage connections. Check the 50 ms standard raster target and
  the double-resolution targets of 55 ms median and 85 ms worst case.
- [ ] Compare cold and warm sessions, epoch changes, print time and
  cancellation before retiring compatibility. Record raster and vector
  times separately at each display scale.
- [ ] Check the earlier [epoch memory overrun](world-engine.md#epoch-response-and-resource-limits)
  on macOS and Windows against the 1.5 GiB working limit.
  Measure generation, epoch preparation and export separately, then check
  peak and retained memory with two live panes, including shared terrain,
  tools and streams. Compare steady use with the original estimate of
  about 300 MB for a high-resolution session.

For comparable results, use seed 831429 and contrasting worlds at both
512 and 1024 cells per face edge, at present and 8,000 years before the
reference epoch. Include adjacent views and the date line at zooms 2, 5,
8, 10 and 12. For visual review, compare the same locations at both
resolutions across three seeds.

### 6. Compatibility and retirement

- [ ] Match named peak and range identities, labels and links. Compare
  plate boundaries, volcanic centres, watersheds and the older wind layer.
- [ ] Account for the diagnostic views for terrain detail, erosion,
  sediment, runoff, drainage, sea level, ice and feature identity.
- [ ] Check older presets, including saved detail levels, empty layer sets,
  Political and Antique maps. Verify appearance, layer order and authored
  content before and after recovery from a clean checkpoint.
- [ ] Resolve the [constraint questions](#open-questions). Verify all four
  constraint types and unsupported combinations. An unsupported export must
  explain the limitation and leave the project intact.
- [ ] Retire the older renderer only after these checks and the desktop and
  resource checks pass. Decide how saved detail settings translate to
  zoom-dependent detail. Confirm that a project opens with old caches
  present and after their removal. Record changes to compatibility in
  [ADR 0005](../adr/0005-atlas-derived-rendering-and-studio.md) and
  [Maps](../maps/MAPS.md#atlas). Confirm rebuilt views preserve saved choices.

### 7. Physical editor

- [ ] Move the physical map view to the same terrain as Studio. At a fixed
  epoch, compare a location selected in each view near a river, a lake
  shore, the date line and a high-latitude coast.
- [ ] Compare click readings, claims, region proposals and routing against
  the same physical cells at different scales and epochs.
- [ ] Verify that detachment preserves the chosen geometry and that overlay
  edits, undo and recovery leave the physical source unchanged.

## Open questions

The earlier proposals below remain undecided. Preserve every stored
constraint until its behavior is supported or an explicit migration exists.

| Constraint | Proposal to evaluate |
| --- | --- |
| `LockPath` | Keep the authored path fixed when surrounding terrain detail changes. |
| `PinShoreline` | Keep the pinned shore fixed by limiting nearby detail. |
| `ForceLake` | Consider retiring this option because the physical world defines lakes. Decide how existing forced lakes will remain visible. |
| `FreezeErosion` | Consider retiring this option because shared terrain has no separate Atlas erosion history. Determine how to preserve the author’s intended result. |

- [ ] At zoom 12 on standard-resolution worlds, decide whether lowlands,
  plateaus and mountains need more varied detail. Check that extra relief
  respects local elevation ranges and preserves mean elevation.
- [ ] Revisit the cap on tributary density. Compare wet plains, dry ground
  receiving upstream flow and steep terrain as infiltration and substrate
  data improve.

### 8f. Uphill tributaries after beta

**Defer changes until after beta.** Small illustrative streams can appear
to climb out of hollows. Most rises are under a metre, but a few cross
substantial relief. Their visibility in ordinary use remains unverified.
Keep the existing [stream tile performance work](#performance-and-memory)
active independently.

The world engine sets the downstream destination. Atlas samples finer
terrain between crossings and can encounter a depression with no downhill
path to an allowed outlet. Neighbouring depressions can share an escape
route, but drawing that route leaves the intervening ridge intact. In the
sample, every uphill step started where no level or descending path to an
outlet existed on the local grid. A different approach to the depression
may still avoid the climb. None of these cases had a higher downstream
cell centre in the physical world.

**Extent.** At the present epoch, the survey sampled 4,096 eligible land
cells per world. Seed 831429 covered Earthlike and Shattered at 512 and
1024 and Archipelago at 512. Earthlike at 512 also used seeds 5 and 7.
Of 361,647 links visible at zoom 12, 27,268 (7.54%) rose between routing
points. This affected 6,780 of 22,704 cells with visible streams (29.86%).
The median rise was 0.8 m. The 2,166 links (0.60%) that rose more than
10 m accounted for 60% of total ascent. The largest rise was 404 m.
At zoom 8, 8.04% of visible links climbed. These measurements precede
line smoothing. Sampling the same endpoints on the finer zoom 12 terrain
raised the uphill share to 10.82%.

- [ ] **Visual review.** In Studio, compare Imagery and Elevation at
  zooms 8, 10 and 12. Follow each stream downstream from the zoom where
  it first appears. The seed 7 branch appears at zoom 10. Toggle streams and
  hillshade, inspect heights along the drawn line and compare a matching
  [regional print](#5a-regional-imagery-png). Record obvious ridge
  crossings, broken joins and differences between scales. Compare the
  following sites with a wet plain and a dry cell carrying upstream flow.
  Coordinates locate the cell centre. Rises are between routing points.

  | World | Seed | Cell | Latitude, longitude | Rise |
  | --- | --- | --- | --- | --- |
  | Earthlike 512 | 7 | 1021227 | 35.354° N, 82.354° W | 404 m at an inflow |
  | Shattered 512 | 831429 | 22232 | 37.150° S, 6.943° W | 268 m inside the cell |
  | Earthlike 1024 | 831429 | 1460300 | 37.882° S, 170.376° W | 164 m at an outlet |

- [ ] **Evaluate remedies.** Investigate steering streams around deep
  pits earlier, locally adjusting derived relief or carving a shallow
  channel where a small cut would suffice. Avoid deep artificial trenches.
  Wider neighbour searches helped little once the intervening terrain
  was checked. Finer sampling cost more and gave mixed results. Removing
  bends barely changed ascent at equal sampling intervals. Minimizing
  ascent independently reduced large visible climbs but split shared
  escape routes and increased total ascent across the full grid.
- [ ] **Verify any candidate.** Repeat the survey with matching runoff and
  detail placement. Measure large climbs, total ascent and branch density
  on both the full network and visible links. Sample the drawn paths at
  equal distances. Preserve shared crossings, [drainage destinations](#8f-tributaries-and-lake-outlets),
  terrain classes and accepted elevations. Check tile seams, zoom
  continuity and the [time and memory limits](#performance-and-memory)
  with cold and warm caches before adopting a change.

## Work that depends on the world engine

- [ ] **8a and 8f.** Revisit seasonal flow, bankfull dimensions, bank
  profiles and floodplain changes when [river data](world-engine-realism.md#river-geometry)
  support them. Deltas, distributaries and alluvial fans depend on
  [sediment supply and transport](world-engine-realism.md#c2-sediment-transport-and-deposition).
- [ ] **8b and 8c.** Revisit exposed rock and plant cover with
  [weathering and soil](world-engine-realism.md#c1-weathering-and-soil).
  Keep local rock texture illustrative until the world resolves it.
- [ ] **8c and 8d.** Revisit snowfall timing, seasonal drought and snow
  depth as seasonal water data improve. Check ice margins again after
  [freeze and thaw changes](world-engine-realism.md#improving-freeze-and-thaw-integration).
- [ ] **8e.** Distinguish independently modelled sea surface temperatures,
  deep currents and [regional salinity](world-engine-realism.md#c3-regional-salinity)
  once the corresponding physical fields exist.
- [ ] **8f.** Recheck closed basins and lake outlets after changes to
  [basin geometry, infill and filling times](world-engine-realism.md#basin-geometry-sediment-infill-and-filling-times).

## Decisions and checks by feature

Use these comparisons when a change affects the corresponding feature.
The open tasks above remain separate from these recurring checks.

### 2c. Water and ice

A dry basin below sea level can still be land. An isolated lake takes its
level from its own basin. Check land, ocean and lake agreement at physical
cell centres. A river must stay in its valley as finer relief appears.
Compare isolated lakes, shared stream crossings, coastlines and ice edges
across adjacent views, cube faces, polar regions and the date line.

The annual ice view shows perennial cover. The displayed edge follows
50% sea ice cover, even when the tint is hidden. Keep this separate from
the 15% extent used in some [climate studies](world-engine-realism.md#improving-freeze-and-thaw-integration).

### 3c. Preserve the visible layers

An empty selection means the base map alone. A preset with no recorded
selection can use the applicable defaults. Test both cases with an authored
overlay, then switch styles, change epoch and reopen the preset in a second
pane. Saving a view must leave the map’s overlay defaults unchanged.

### 5a. Regional Imagery PNG

A regional print takes the saved geometry and paint at capture time. Edit a
line while the print is rendering, then rebuild the earlier capture without
its cache. It must still show the old line. A fresh capture must show the
saved edit. Compare terrain and visible paths with Studio at matching scale,
including a narrow region crossing the date line and a polygon with a hole.

### 8a. River geometry

A river keeps its source identity through bends and junctions. Tributaries
meet at the junction and the combined flow continues once. The visible
channel ends at the shore even though routing reaches the receiving water
cell. Check that a lake outlet connects to an overflowing lake.

At overview scale, keep small rivers legible. At close scale a 500 m
channel spans 50 pixels at 10 ground metres per pixel measured across
the channel. Compare eastward and northward reaches at high latitude and
on planets of different radii. Check both banks, depth shading, downstream
bearing, speed and discharge against the [river sections](world-engine-realism.md#river-geometry).

### 8b. Material and structure

Imagery can blend adjacent rock colours. Geology and inspection identify
the material at the point. Crystalline rock can occur in a collision belt
and volcanic rock away from an arc. Compare shields, volcanic arcs,
sandstone, shale and loose sediment under similar climates. Shading must
leave elevations, slopes, shorelines and drainage unchanged.

### 8c. Vegetation, snow and treelines

Trees respond to local warmth and water stress. Persistent snow needs a
water supply as well as cold. Transported land ice can persist without
local accumulation. Compare inland and maritime slopes across gravity,
pressure and tilt settings. Inspect the temperature at the displayed
height and the underlying biome separately near a treeline.

### 8d. Seasons

Follow [circulation phase D1](world-engine-circulation.md#d1-replace-arrows)
for the remaining streamline checks across views and prints. Compare
the new paths with the former arrows at matching seasons and scales.

Season and epoch answer different questions. Changing orbital month can
alter snow cover, dormancy, winds and sea ice at the same epoch. It keeps
the annual vegetation distribution, glacier extent and orbital mean river
sections. Compare unequal month lengths and local peaks on eccentric orbits.
Check that annual winds represent the mean direction and strength of the
flow, including cancellation of opposing seasonal winds.

### 8e. Oceans

Compare shelf widths, island flanks, trenches and deep basins at the same
sea level. Current streamlines must stay within connected open water.
Hiding a line under ice leaves the underlying measurement available where the
model resolves it. Check that estimated liquid temperatures respect each
planet’s freezing point. When sea temperature replaces depth colours, the
legend must remain readable over both shelves and trenches.

### 8f. Tributaries and lake outlets

A dry cell can carry water from upstream. Compare steep and flat ground
at similar runoff and follow a stream to its outlet across zooms. A lake
can overflow into a second, closed basin. Check the local lake and final
drainage destination separately. A glacier melt marker indicates a local
input and says nothing about the melt fraction farther downstream. Check
that salt flats remain dry and free of illustrative stream networks.

### 9. Inspection and thematic layers

Compare all 16 thematic styles with the selected epoch, season, units and
legend. A colour may saturate while inspection retains the measured value.
Zero hazard is valid. A missing measurement must stay distinguishable
from zero. Compare the displayed biome group and native biome at a boundary.
Check temperature and rain at both solstices and confirm that freeze and
aridity still describe the full orbit.

### 10. Cartography and exports

Compare world and regional PNG, SVG and PDF outputs in both projections.
Use a named feature, an authored point and a line crossing the date line.
Verify one label per feature, stable anchors, saved layer order, independent
hillshade and ice tint, calendar validity, epoch and provenance after cache
removal. Confirm SVG and PDF retain paths and label outlines. Check gaps
and duplicates at tile edges. Keep [phase 6](#6-compatibility-and-retirement)
open until older projects pass the same comparisons.
