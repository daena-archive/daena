# Atlas regression checks

Use these comparisons when changing a feature or evaluating a replacement
renderer. Follow the [Atlas contract](MAPS.md#atlas), [ADR 0005](../adr/0005-atlas-derived-rendering-and-studio.md)
and [desktop and resource checks](../plans/atlas-redesign.md#atlas-and-studio-priorities).

| Area | Reference |
| --- | --- |
| Terrain, Imagery and water (1, 1b, 1c, 2a, 2b, 2c) | [Water and ice](#2c-water-and-ice) and [river geometry](#8a-river-geometry) |
| Studio views and layers (3a–3d) | [Layer selection](#3c-preserve-the-visible-layers) and [cartography](#10-cartography-and-exports) |
| Thematic views (4 and 9) | [Inspection, units and legends](#9-inspection-and-thematic-layers) |
| Print (5a, 5b and 10) | [Regional Imagery](#5a-regional-imagery-png) and [print comparisons](#10-cartography-and-exports) |
| Planetary differences (8a–8f) | [Rivers](#8a-river-geometry), [geology](#8b-material-and-structure), [vegetation and snow](#8c-vegetation-snow-and-treelines), [seasons](#8d-seasons), [oceans](#8e-oceans) and [inland drainage](#8f-tributaries-and-lake-outlets) |

## 2c. Water and ice

A dry basin below sea level can still be land. An isolated lake takes its
level from its own basin. Check land, ocean and lake agreement at physical
cell centres. A river must stay in its valley as finer relief appears.
Compare isolated lakes, shared stream crossings, coastlines and ice edges
across adjacent views, cube faces, polar regions and the date line.

The annual ice view shows perennial cover. The displayed edge follows
50% sea ice cover, even when the tint is hidden. Keep this separate from
the 15% extent used in some [climate studies](../plans/world-engine-realism.md#improving-freeze-and-thaw-integration).

## 3c. Preserve the visible layers

An empty selection means the base map alone. A preset with no recorded
selection can use the applicable defaults. Test both cases with an authored
overlay, then switch styles, change epoch and reopen the preset in a second
pane. Saving a view must leave the map’s overlay defaults unchanged.

## 5a. Regional Imagery PNG

A regional print takes the saved geometry and paint at capture time. Edit a
line while the print is rendering, then rebuild the earlier capture without
its cache. It must still show the old line. A fresh capture must show the
saved edit. Compare terrain and visible paths with Studio at matching scale,
including a narrow region crossing the date line and a polygon with a hole.

## 8a. River geometry

A river keeps its source identity through bends and junctions. Tributaries
meet at the junction and the combined flow continues once. The visible
channel ends at the shore even though routing reaches the receiving water
cell. Check that a lake outlet connects to an overflowing lake.

At overview scale, keep small rivers legible. At close scale a 500 m
channel spans 50 pixels at 10 ground metres per pixel measured across
the channel. Compare eastward and northward reaches at high latitude and
on planets of different radii. Check both banks, depth shading, downstream
bearing, speed and discharge against the [river sections](WORLD_MODEL.md#river-geometry).

## 8b. Material and structure

Imagery can blend adjacent rock colours. Geology and inspection identify
the material at the point. Crystalline rock can occur in a collision belt
and volcanic rock away from an arc. Compare shields, volcanic arcs,
sandstone, shale and loose sediment under similar climates. Shading must
leave elevations, slopes, shorelines and drainage unchanged.

## 8c. Vegetation, snow and treelines

Trees respond to local warmth and water stress. Persistent snow needs a
water supply as well as cold. Transported land ice can persist without
local accumulation. Compare inland and maritime slopes across gravity,
pressure and tilt settings. Inspect the temperature at the displayed
height and the underlying biome separately near a treeline.

## 8d. Seasons

Follow [circulation phase D1](../plans/world-engine-circulation.md#d1-streamline-verification)
for the remaining streamline checks across views and prints. Compare
the new paths with the former arrows at matching seasons and scales.

Season and epoch answer different questions. Changing orbital month can
alter snow cover, dormancy, winds and sea ice at the same epoch. It keeps
the annual vegetation distribution, glacier extent and orbital mean river
sections. Compare unequal month lengths and local peaks on eccentric orbits.
Check that annual winds represent the mean direction and strength of the
flow, including cancellation of opposing seasonal winds.

## 8e. Oceans

Compare shelf widths, island flanks, trenches and deep basins at the same
sea level. Current streamlines must stay within connected open water.
Hiding a line under ice leaves the underlying measurement available where the
model resolves it. Check that estimated liquid temperatures respect each
planet’s freezing point. When sea temperature replaces depth colours, the
legend must remain readable over both shelves and trenches.

## 8f. Tributaries and lake outlets

A dry cell can carry water from upstream. Compare steep and flat ground
at similar runoff and follow a stream to its outlet across zooms. A lake
can overflow into a second, closed basin. Check the local lake and final
drainage destination separately. A glacier melt marker indicates a local
input and says nothing about the melt fraction farther downstream. Check
that salt flats remain dry and free of illustrative stream networks.

## 9. Inspection and thematic layers

Compare all 16 thematic styles with the selected epoch, season, units and
legend. A colour may saturate while inspection retains the measured value.
Zero hazard is valid. A missing measurement must stay distinguishable
from zero. Compare the displayed biome group and native biome at a boundary.
Check temperature and rain at both solstices and confirm that freeze and
aridity still describe the full orbit.

## 10. Cartography and exports

Compare world and regional PNG, SVG and PDF outputs in both projections.
Use a named feature, an authored point and a line crossing the date line.
Verify one label per feature, stable anchors, saved layer order, independent
hillshade and ice tint, calendar validity, epoch and provenance after cache
removal. Confirm SVG and PDF retain paths and label outlines. Check gaps
and duplicates at tile edges. Keep [phase 6](../plans/atlas-redesign.md#6-compatibility-and-retirement)
open until older projects pass the same comparisons.

## Circulation and terrain

When climate hashes change, compare overview pixels using both the old
detail placement and the current world. Replay the original runoff and
detail for stream density and ascent limits, then inspect current visible
streams for downhill alternatives. Keep [uphill tributaries](../plans/atlas-redesign.md#8f-uphill-tributaries-after-beta)
separate. Compare canopy grain independently of rock and relief in the
original crop and nine current sites. Verify surrounded land ice retains
relief after smoothing on Frozen. Include both solstices and unusual
worlds in generation and rendering checks.
