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

## Atlas and Studio priorities

Apply the [feature regression checks](../maps/ATLAS_CHECKS.md) for the
affected phases alongside the following desktop checks.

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
  [same captured view](../maps/ATLAS_CHECKS.md#10-cartography-and-exports).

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
  [regional print](../maps/ATLAS_CHECKS.md#5a-regional-imagery-png). Record obvious ridge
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
  equal distances. Preserve shared crossings, [drainage destinations](../maps/ATLAS_CHECKS.md#8f-tributaries-and-lake-outlets),
  terrain classes and accepted elevations. Check tile seams, zoom
  continuity and the [time and memory limits](#performance-and-memory)
  with cold and warm caches before adopting a change.

## Work that depends on the world engine

- [ ] **8a and 8f.** Revisit seasonal flow, bankfull dimensions, bank
  profiles and floodplain changes when [river data](world-engine-realism.md#river-research-beyond-orbital-means)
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
