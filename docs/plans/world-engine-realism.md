# World engine realism

A plausible world should respond to its own geography, orbit and rotation.
Use Earth observations to diagnose the Earthlike preset. For any world, test
how a change in one cause changes its climate, including cases where the
direction reverses. A desert fraction, mean temperature or ice area is never
a quota. Additional hazards, Atlas and Studio are paused. See the
[engine plan](world-engine.md) for the wider project.

The [geological history study](#tectonic-boundary-geometry-and-geological-history)
builds on the [water inventory and margin study](#planetary-water-tectonic-boundaries-and-coasts).
The next climate question is
[how to integrate freeze and thaw](#improving-freeze-and-thaw-integration).
The [core priorities after ocean currents](#core-priorities-after-ocean-currents)
record the preceding work and its measurements.

[Uniform ocean salinity](#b3-uniform-ocean-salinity) and
[river width, depth and flow velocity](#b4-river-width-depth-and-flow-velocity)
complete phase B.
The [planetary diversity roadmap](#planetary-diversity-roadmap) covers
these changes and their interactions with geology and climate.

## Evidence and scope

- The original review measured `65423b0`. Its local files are
  `.agents/realism-check.md` (methods, verdicts and references),
  `.agents/realism-check-earth.rs` (Earth data processing) and
  `.agents/realism-check-example.rs` (the original engine measurements).
  These are ignored by Git. The Earth rasters are external.
- The local `.agents/realism-batch1-draft.md` proposed terrain targets.
  Commit `27af813` records what actually shipped. The [older gap list](world-engine.md#known-realism-gaps-deferred-to-after-e8)
  combines the original climate measurements with post-change terrain results.
- On 2026-12-17 the [tracked realism example](../../crates/daena-worldgen/examples/realism.rs)
  ran before and after maritime exchange at `n = 512`. The baseline is
  `9b2cc94`. The terrain and climate tables use Earthlike seeds 1–7.
  The same run included Pangea, Shattered and Archipelago at seed 7 as
  contrasts. The Earth references come from the example and original review.
  The comparisons reuse the original Earth references.

Reproduce the measurements from the workspace root with

```sh
rtk cargo run --release --locked --offline -p daena-worldgen --example realism -- suite 512
```

For one world, replace `suite 512` with `earthlike 5 512`. Setting
`REALISM_LAKES=1` prints the twelve largest lake records. The
[water example](../../crates/daena-worldgen/examples/realism_water.rs)
can render the ocean, lakes, rivers and ice for the same seed.

## Terrain before maritime exchange

The [phase B and C results](world-engine.md#phase-b-results-2026-11-09)
describe seasonal energy and moisture transport, rain shadows, drainage,
glaciers, sea ice, biomes and the eight presets. Later work added ocean heat
transport between latitude bands and smoothed sea-ice albedo. The
[spin-up study](world-engine.md#spin-up-and-sea-ice-creep-2026-11-11)
still found slow ice drift on some cold worlds.

Terrain batch 1 cut outlets through basin rims before fixing the canonical
elevation, preserved subsiding, glacial and dry basins, split continental
rifts into offset segments and raised plateaus behind collisions and arcs.
Two experiments with large islands produced artificial shapes and were dropped.

| Measurement per Earthlike world | Original review | Before exchange | Batch 1 target |
| --- | ---: | ---: | ---: |
| Lake area as a share of land | 3.2–9.9% | 2.3–5.9% | 1.5–3% |
| Lakes ≥100,000 km² | 13–33 | 6–17 | 1–3 |
| Longest continental rift trough | 2,500–12,600 km | 436–733 km | <1,000 km |
| Land ≥1,000 m | 8.3–20.4% | 15.1–30.2% | 18–27% |
| Land ≥2,000 m | 0.5–3.2% | 3.8–7.5% | 4–9% |
| Islands from 100,000 to <3 million km² | 0–2 | 0–1 | 5–20 |
| Islands from 10,000 to <100,000 km² | 2–17 | 2–12 | 20–60 |

Rift segmentation met the length goal. The longest qualifying rift lake
was 393 km, within the 700 km goal, but elongation (length²/area) was
1.8–6.7 against 8–20. Seeds 6 and 7 had no qualifying rift lakes.
Seed 5 had 17 giant lakes, the largest lake share and a maximum lake
length of 4,894 km. Its longest qualifying rift lake was only 273 km. Check
the lake geometry and flooded rift traces separately.

## Climate before maritime exchange

Ranges and medians are across seven worlds. Each world's temperature and
precipitation bands are area-weighted over land in both hemispheres.
The Earth column uses the review's WorldClim 2.1 monthly normals for 1970–2000.

| Measurement | Before exchange | Median | Earth reference |
| --- | ---: | ---: | ---: |
| Coldest month at 20–30° | 2.2–7.8 °C | 4.0 °C | 13.7 °C |
| Coldest month at 30–40° | −9.2 to −1.0 °C | −5.3 °C | 2.3 °C |
| Warmest month at 30–40° | 22.1–27.1 °C | 25.2 °C | 23.4 °C |
| Land at 30–40° with a coldest month below freezing | 58–91% | 79% | 33% |
| Annual precipitation at 60–70° | 114–268 mm | 212 mm | 423 mm |
| East/west coastal rain ratio at 15–35° | 0.72–3.88 | 2.21 | 3.07 |
| Hot desert (Köppen BWh) | 2.0–5.1% | 2.6% | 15.2% |
| Cold desert (BWk) | 5.5–24.1% | 11.5% | 3.7% |
| Tropical rainforest (Af) | 0.3–3.7% | 2.7% | 5.7% |

Before the change every Earthlike seed had cold winters and low high-latitude precipitation
against these references. Coastal contrast varies enough that seed 2 exceeds
the Earth ratio while seed 3 reverses it. A single seed would be misleading.

### Measurement caveats

- Engine land includes lakes and all latitudes. The Earth Köppen reference
  excludes land south of 60° S. The review compares high ground against
  ETOPO5 without Antarctica. Compare like masks and report each hemisphere
  before choosing calibration thresholds. Köppen classes are diagnostics
  separate from the engine's biome assignments.
- Use the harness's coastal ratio for the 500 km strips on land at least
  1,500 km wide. The printed west/middle/east precipitation values cover
  entire thirds, whereas the 284 and 870 mm references describe the strips.
- The printed lake count includes records ≥5,000 km². The area total includes
  salt flats. Keep wet surface area and basin footprint separate when
  comparing with HydroLAKES. Shelf width is estimated in grid steps and
  pools active and passive margins. The median ranges from 156 to 371 km
  across seeds, even though shelf area is 5.9–9.5% of the ocean.

## Maritime heat exchange

The [climate solver](../../crates/daena-worldgen/src/climate/maritime.rs)
in `13415d3` exchanges heat with actual upwind ocean cells in both the annual
initialisation and the seasonal steps. This replaces the extra heat capacity
formerly assigned to exposed land. Coastlines and terrain come from the
surface for that pass, including during erosion and epoch derivation.

- Rotation sets the wind belts. The prevailing wind gives the direction,
  with the same 1.6× steering speed factor as moisture transport. Trace
  along a constant bearing within the belt, using the planet radius to
  convert distance to angle. Sample 250, 500, 1,000 and 1,500 km upwind
  with weights 0.4, 0.3, 0.2 and 0.1. Stop at a calm boundary or pole.
  This matters most on small planets, where a single sample can span
  several degrees of latitude.
- Weight each connection by receiving land area and source ocean fraction.
  The heat flux depends on the provisional temperature difference and the
  fraction of the source free of sea ice. The highest intervening terrain
  barrier outside the receiving cell attenuates the flow exponentially.
  The effective air column (1.2 MJ/m²/K), mixing length (600 km) and
  barrier scale (1,500 m) are modelling assumptions. For continuity the
  geographic maritime index keeps its original great-circle samples,
  independent of ice and relief.
  It describes ocean exposure and can differ from effective heat exchange.
- Each link transfers equal and opposite power. The temperature response
  uses each cell's own area and implicit energy balance. A bound based on
  total open-water conductance at both endpoints keeps a small sea shared
  by many shores from overshooting. Frozen sources neither exchange heat
  nor restrict the contribution of nearby open water. All links read
  the same provisional temperatures.
  This baseline holds annual paths fixed through spin-up. The next
  [seasonal circulation experiment](#seasonal-wind-circulation) replaces
  those paths after the initial years.

### Controlled comparisons

The [continent test](../../crates/daena-worldgen/src/tests/climate.rs)
uses a flat, symmetric continent from 45° W to 45° E on a circular orbit.
The sampled plains lie at 40–45° in both hemispheres. Only the indicated
ridge or rotation period changes. Values are coldest / warmest month in °C.

| Plain | Before | After |
| --- | ---: | ---: |
| West, 24 h rotation | −3.68 / 26.13 | 1.64 / 23.43 |
| Centre, 24 h | −9.74 / 32.10 | −10.01 / 32.37 |
| East, 24 h | −10.12 / 32.02 | −10.40 / 32.30 |
| West behind a 3,000 m ridge, 24 h | −3.83 / 25.96 | −7.08 / 29.83 |
| West, 96 h | −7.67 / 33.44 | −7.87 / 33.76 |
| East, 96 h | −1.65 / 27.59 | 0.95 / 26.15 |

At 24 h the west plain's seasonal range fell from 29.81 to 21.79 K.
The ridge raised the new range to 36.91 K. At 96 h the wider Hadley
circulation puts these plains in easterlies and the eastern coast has
the smaller range. The regression test checks these relationships.

A separate paired run saved the seven baseline Earthlike surfaces at
`n = 512` in integer millimetres, then used `derive_world` on those surfaces
with the same settings and tectonics. All seven elevation hashes matched.
For each latitude band, group non-ocean cells up to 500 m by their
containing coarse cell's geographic maritime index, then area-average
each cell's warmest minus coldest month. The table gives the median
of these seven ranges.

| Latitude | Upwind ocean fraction | Before | After |
| --- | --- | ---: | ---: |
| 40–50° | ≥0.5 | 17.86 K | 16.28 K |
| 40–50° | ≤0.1 | 41.52 K | 41.97 K |
| 30–40° | ≥0.5 | 13.84 K | 15.95 K |
| 30–40° | ≤0.1 | 30.87 K | 31.57 K |

At 40–50° exposed lowlands had warmer winters and a narrower range on
all seven surfaces. At 30–40° exposed lowlands had a wider range on all
seven. The old capacity adjustment applied even in weak winds. Heat exchange
weakens near the model's wind-belt boundaries. Check seasonal wind shifts
there before drawing conclusions about summer temperatures.

### Regenerating complete worlds

When erosion also uses the new climate, the same seeds can produce
different elevations and drainage. Medians from the same `realism suite 512`
command on Earthlike seeds 1–7 follow.

| Measurement | Before | After |
| --- | ---: | ---: |
| Coldest / warmest month at 30–40° | −5.3 / 25.2 °C | −5.7 / 25.3 °C |
| Annual precipitation at 60–70° | 212 mm | 203 mm |
| East/west coastal rain ratio at 15–35° | 2.21 | 1.96 |
| BWh / Af land share | 2.6 / 2.7% | 2.6 / 1.4% |
| Lake area as a share of land | 3.0% | 3.6% |
| Lakes ≥100,000 km² | 9 | 9 |

The 30–40° winter bias persists. Seed 5 went from 17 to 18 giant lakes
and from 5.9% to 6.4% lake area. Rainfall and lake balance need separate
investigation. No thresholds for biomes or lakes changed.

For seed 7 at `n = 256`, the global mean moved by less than 0.22 °C in
seven of the eight presets. Frozen warmed from 1.70 to 3.43 °C and
perennial sea ice fell from 98.65 to 83.33 million km². Its final spin-up
RMS change fell from 0.085 to 0.056 K. Hothouse stayed warm (26.96 to
27.05 °C) and Desert stayed dry (232 to 245 mm annual land rain).
Water World's land rain fell from 1,753 to 1,452 mm on its small land area.

Frozen still reached the 20-year limit with a maximum local change of
1.69 K. Its ice sheet area fell from 21.83 to 11.02 million km². To
check the sensitivity to spin-up length, repeat the final coarse solve
on each build's own generated surface with the published options, both
stopping thresholds set to zero and a 200-year limit. The values below
are coarse sea-level temperatures and annual mean sea-ice area from the
solver's yearly diagnostics. The numbers above use the terrain grid and
perennial ice.

| Frozen, seed 7 | Mean °C before / after | Mean sea ice, million km² | RMS change, K |
| --- | ---: | ---: | ---: |
| Year 20 | 3.83 / 5.53 | 99.35 / 84.63 | 0.085 / 0.056 |
| Year 160 | 3.13 / 5.13 | 104.72 / 87.81 | 0.006 / 0.008 |
| Year 200 | 3.13 / 5.14 | 104.74 / 87.78 | 0.006 / 0.009 |

The warmer result persists. Both builds still have local fluctuations
at year 200 (maximum changes of 0.27 and 0.31 K). The published run
underestimates annual mean sea ice relative to year 200 in both builds.
The production spin-up limit is unchanged.

### Runtime and memory

Release builds on macOS, seed 7, no rendering, default workers. The table
compares the pre-maritime engine at `9b2cc94` with the revised solver.
Each row uses medians of alternating runs with identical inputs. Times
come from the engine's total and final coarse climate timers. Peak RSS
is from `/usr/bin/time -l` in decimal MB.

| World and size | Pairs | Total ms before / after | Final coarse ms | Peak RSS MB |
| --- | ---: | ---: | ---: | ---: |
| Frozen 256 | 3 | 1,040 / 993 | 278 / 264 | 152.6 / 147.6 |
| Shattered 256 | 3 | 1,026 / 1,019 | 240 / 220 | 151.3 / 146.8 |
| Earthlike 512 | 9 | 1,350 / 1,318 | 285 / 264 | 325.35 / 325.50 |
| Earthlike 1024 | 3 | 2,694 / 2,615 | 296 / 269 | 1,118.7 / 1,114.5 |

The 512 RSS ranges overlap (320.6–335.1 and 323.2–337.0 MB). The
0.15 MB difference between medians is smaller than run-to-run variation.
These measurements cover engine generation alone. The solver now sums
band terms in fixed chunks, stores published cover at output precision
and swaps temperature buffers between years. Heat links stay on the
coarse grid and are released before moisture transport.

## Seasonal wind circulation

The maritime baseline (`13415d3`) already diagnosed monthly winds for
rainfall. It used annual winds to move heat even at coasts where the
prevailing wind reversed. The [seasonal solver](../../crates/daena-worldgen/src/climate.rs)
uses the same circulation model for both processes.

1. Start with annual paths. Estimate the time for a local ocean temperature
   anomaly to decay from the mixed-layer heat capacity divided by the sum
   of radiative and zonal feedbacks. Allow three such times, rounded up to
   whole orbital years. Use at least one year and at most half the
   production pass (five years during erosion or ten in the final pass).
   The default orbit uses four years.
2. Use the last of those years to diagnose each month's winds. The
   area-weighted warm belt shifts the circulation by longitude. Search
   within the rotation-dependent Hadley edge so a hot polar summer cannot
   set the location of tropical convection. The latitude shift peaks at
   the reported ITCZ and tapers smoothly to zero at both poles. Smoothed
   regional temperature differences drive a capped flow toward warmer areas.
3. Trace upwind in steps no longer than half a coarse cell. Follow the
   local tangent wind across cube faces, stopping at calm or opposing
   flow or when travel time exceeds the current orbital month. Distance
   divided by integrated travel time gives the effective
   speed. Each ocean sample must feed the flow at the tap. Intervening
   terrain still shelters the coast.
4. Reuse those twelve sets of links through the remaining years. Each
   step uses current ocean ice and temperatures. Recompute winds from
   the published temperatures for precipitation and the output field.
   This avoids same-step feedback. The steering estimate can differ
   from the final winds, especially where ice is still changing.

The [symmetric continent test](../../crates/daena-worldgen/src/tests/climate.rs)
samples mirrored plains at 42.5° W and E within 2° of each longitude
and 2.5° of the rotation-dependent Hadley edge. On the northern plains
with a circular orbit and 24-hour rotation the solstice temperatures were

| Coast | Winter before / after | Summer before / after |
| --- | ---: | ---: |
| West | 5.74 / 4.45 °C | 30.69 / 31.81 °C |
| East | 4.40 / 3.36 °C | 31.58 / 26.16 °C |

The western coast stays warmer in winter. In summer the eastern coast
now gets the stronger cooling under easterly flow. The same ordering
holds in the southern hemisphere with seasons reversed. On a circular
orbit with zero tilt the RMS wind change between the two orbital phases
stays below 0.1 m/s near the Hadley edge.

### Planetary settings and wind prediction

The model keeps 12 sectors of equal solar longitude. On an eccentric
orbit the planet travels faster near perihelion, as described by
[Kepler's second law](https://science.nasa.gov/solar-system/orbits-and-keplers-laws/).
Differences in mean anomaly at sector boundaries give elapsed time.
Inverse-square flux cancels the distance factor in the swept area, so
each sector receives the same incident energy before declination is
applied. The solver divides this energy by sector duration and uses the
same duration for thermal response, travel, precipitation totals,
evaporation, melt and annual temperature and wind. Declination still
uses the sector centre. An eccentricity-0.6 test verifies the expected
1.25× annual energy at four perihelion positions.

A small planet (1,000 km radius, 2 h day, 60° tilt, eccentricity 0.2,
0.25 AU and 0.0625 solar luminosities) previously held its thermal
equator at 35° south all year on a symmetric continent. With the
corrections the longitude mean reaches 1.49° north and 1.89° south at
the two solstices. A 20,000 km planet with a 2,400 h day, 90° tilt,
4 AU and 16 solar luminosities reaches the existing ±35° model limit.

To check the steering approximation, use a separate asymmetric continent
at `n = 32`. Compare the predicted and final monthly surface wind vectors
over land. Count the fraction of land area × month samples with a negative
dot product when both speeds exceed 1 m/s. This comparison uses the
first seasonal implementation as its baseline, before review.

| Setting | Opposing winds before | After |
| --- | ---: | ---: |
| 24 h day, circular orbit, 23.44° tilt | 0.290% | 0.125% |
| Same with zero tilt | 0% | 0% |
| Same with −18 °C offset | 0% | 0% |
| Small, fast planet above | 4.024% | 0.543% |
| Large, slow planet above with eccentricity 0.1 | 0.105% | 0.121% |
| 96 h day, 60° tilt, 2 AU | 1.439% | 0.531% |
| 8 h day, 35° tilt, +15 °C offset | 0.210% | 0.018% |

The estimate can still miss local changes of direction. The model
approximates monthly mean circulation on a diurnally averaged planet.
It does not resolve weather systems or a permanent day and night side.

### Matched terrain and generated worlds

On the seven fixed surfaces from the maritime experiment, all elevation
hashes and geographic exposure groups matched. Within 5° of the Hadley
edge, count lowland area with eastward flow above 0.5 m/s in local winter
and westward flow above 0.5 m/s in local summer. Use solstice winds at
the containing climate cell, the local hemisphere, land up to 500 m and
the median across seeds. Reversals were already present in the published
winds. The change lets them affect heat transport.

| Fixed-surface median | Annual steering | Monthly steering |
| --- | ---: | ---: |
| Lowland area with reversing winds | 86.90% | 79.00% |
| Coldest / warmest month near Hadley edge | 4.17 / 29.57 °C | 3.80 / 28.14 °C |
| 30–40° seasonal range, exposed / inland | 15.95 / 31.57 K | 18.22 / 31.30 K |
| 40–50° seasonal range, exposed / inland | 16.28 / 41.97 K | 18.50 / 41.03 K |

Lowlands grouped by annual exposure now include coasts that lose their
onshore wind for part of the year. Exposed winters at 40–50° cooled from
1.91 to 0.60 °C. The controlled coast reversal works, but annual exposure
alone cannot predict seasonal moderation. Compare monthly wind direction
and ocean temperature together before tuning transport strength.

Regenerating Earthlike seeds 1–7 at `n = 512` also changes erosion. Median
30–40° coldest / warmest temperatures changed from −5.7 / 25.3 to
−5.6 / 26.0 °C. Median 60–70° precipitation rose from 203 to 209 mm.
The east/west coastal rain ratio at 15–35° went from 1.96 to 2.67.
BWh / Af land shares changed from 2.6 / 1.4% to 3.6 / 2.4%. The median
count of lakes ≥100,000 km² rose from 9 to 12.

Across all eight presets at seed 7 and `n = 256`, annual global mean
temperature moved by at most 0.42 °C. Frozen changed from 3.43 to
3.23 °C and Hothouse from 27.05 to 27.03 °C. Land precipitation was
more sensitive, especially on Water World's small land area (1,452 to
1,755 mm/year). Desert's largest same-month temperature change fell
from 0.36 K at year 16 to 0.14 K at year 15. Earthlike and Frozen
still reached the 20-year limit with local changes of 0.87 and 1.70 K
and area-weighted RMS changes of 0.041 and 0.062 K respectively.

### Seasonal runtime and memory

Each row gives medians for three release builds in order, the maritime
baseline (`13415d3`), the first seasonal implementation and the reviewed
solver. Each round rotated the build order. All runs used seed 7, no
rendering and the same timers as the maritime experiment. Climate time
sums both erosion passes and the final coarse solve within each run.

| World and size | Rounds | Total ms | Climate ms | Peak RSS MB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 512 | 6 | 1,367.5 / 1,381.5 / 1,385.7 | 612.8 / 632.6 / 629.3 | 324.9 / 327.4 / 328.2 |
| Earthlike 1024 | 3 | 2,645.6 / 2,639.4 / 2,619.3 | 750.2 / 747.2 / 733.0 | 1,113.4 / 1,119.5 / 1,098.1 |
| Frozen 256 | 6 | 1,056.2 / 1,040.7 / 1,031.6 | 611.1 / 600.6 / 587.9 | 147.1 / 148.6 / 141.0 |
| Shattered 256 | 3 | 1,010.2 / 1,102.2 / 1,000.3 | 532.8 / 609.0 / 519.2 | 151.6 / 148.7 / 139.2 |

At 512 the reviewed build took 4.2 ms more overall and used 0.8 MB more
peak RSS than the first seasonal build. The ranges overlap (1,292–1,824
and 1,318–1,555 ms, 318.1–333.2 and 326.9–336.6 MB). The other three
worlds had lower medians for both measures. Frozen's final coarse solve
alone rose from 270.8 to 278.0 ms. Shattered settled in 13 years instead
of 16. These runs cannot rule out small regressions on individual worlds.

Monthly paths are built once on the coarse grid. Moisture sweeps reuse
the geometry of upwind samples across cube edges while recomputing vapour
and slope limits. The solver reuses the last temperature buffer, keeps
one set of monthly winds through the moisture sweeps and stores rainfall
at output precision after accumulating in double precision. The memory
changes preserved all non-timing report values in these four cases.

## Local heat exchange and ice drift

The seasonal solver (`fd3b500`) could keep shifting an ice front for
hundreds of years. On Earthlike and Frozen seed 7, the largest year-20
changes were on glaciated land. At year 40 both maxima were at sea.
Smoothing only the ocean missed the early land changes. Extrapolating
the initial years reduced RMS changes but made some local maxima worse.

The [energy solver](../../crates/daena-worldgen/src/climate.rs) now
redistributes heat in two ways. The coefficients are model assumptions.
The albedos, freezing range, convergence thresholds and number of years
are unchanged.

- Ocean within each latitude band exchanges heat with its ocean-area
  mean at 4 W/m²/K. This gives an open mixed layer a relaxation time
  of about 610 days. Each cell contributes in proportion to its water
  area, so the band gains no net heat. The exchange is limited to half
  the storage term of fully insulated water for long time steps.
  As with the meridional solver, a band can include several basins.
- After maritime exchange, neighbours sharing an edge exchange heat
  based on their provisional sea-level temperatures. Conductance is
  the zonal coefficient times harmonic mean area times the squared
  ratio of a 100 km mixing length to centre spacing. For response
  `R = 1 / (area × k)` in K/W and conductance `G`, use
  `1 / max(1/G + 4 max(Rᵢ, Rⱼ), 4 (Rᵢ + Rⱼ))` in both directions.
  Each cell shares its response between its four edges. Each pair of
  shares can reach equilibrium without crossing it, even when a small
  radius or a long step makes the coupling strong. The powers cancel
  across every edge, including at cube corners.

In this experiment seasonal snow and sea ice relaxed with elapsed time. The half-life is
one twelfth of a Julian year, preserving the old response on a circular
one-year orbit. A short perihelion sector changes cover less than a long
aphelion sector under identical forcing. The annual equilibrium iteration
still uses numerical damping. Coastal ice albedo weights the neighbouring
cover by water area. Snow uses mean height over land alone.

The glacier contribution to albedo stays fixed during each annual cycle.
After a full summer in both hemispheres, apply the existing 0 to −4 °C
ramp at each fine land height using the warmest regional temperature.
Average by land area to determine next year's cover. This lets peaks
remain icy over bare valleys. It models fractional cover for albedo.
Land glaciers still have no thickness or latent heat of melting.

### Fixed surfaces

Save elevation and the ocean mask from the seasonal build at `n = 256`.
Reuse them in both coarse solvers with the same settings. Set both
early-stop thresholds to zero and integrate for 200 years. The peak
is the largest absolute change from the same month one year earlier.
RMS weights each cell by area. Sea ice is annual mean covered ocean
area on the coarse grid, in million km². Each pair is before / after.

| Surface | Year | Peak K | RMS K | Sea ice |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7 | 20 | 0.873 / 0.184 | 0.0406 / 0.0279 | 23.89 / 21.85 |
| Earthlike 7 | 200 | 0.000774 / 0.000007 | 0.000032 / 0.000001 | 22.47 / 19.57 |
| Frozen 7 | 20 | 1.704 / 0.921 | 0.0625 / 0.0231 | 84.78 / 83.00 |
| Frozen 7 | 200 | 0.144736 / <0.000001 | 0.003891 / <0.000001 | 88.05 / 84.15 |
| Earthlike 1 | 20 | 0.356 / 0.091 | 0.0181 / 0.0127 | 15.58 / 14.18 |
| Earthlike 5 | 20 | 0.260 / 0.056 | 0.0160 / 0.0098 | 11.70 / 10.19 |
| Desert 7 | 20 | 0.053 / 0.003 | 0.0012 / 0.0001 | 2.11 / 1.93 |
| Hothouse 7 | 20 | 0.00060 / 0.00038 | 0.00012 / 0.00012 | 0.079 / 0.056 |

Frozen's year-20 to year-200 ice gain shrank from 3.27 to 1.15 million
km². Earthlike 7 lost 2.29 million km² over that interval, up from 1.42
in the seasonal build and down from 3.10 in the first ice fix. Small
local changes can accumulate as the margin retreats. The fixed schedule
still does not guarantee steady ice area.

### Regenerated surfaces

Changing climate also changes erosion. At seed 7 and `n = 256` both
peak and RMS change fell in all eight presets versus `fd3b500`. The
global annual mean moved by at most 0.17 °C. The table separates the
impact of review from the entire change. Values are in K at the end of
the published pass, ordered as seasonal build / first ice fix / reviewed.

| Preset | Peak | RMS |
| --- | ---: | ---: |
| Archipelago | 0.047 / 0.020 / 0.011 | 0.0035 / 0.0033 / 0.0032 |
| Desert | 0.144 / 0.453 / 0.106 | 0.0049 / 0.0043 / 0.0041 |
| Earthlike | 0.873 / 0.215 / 0.178 | 0.0406 / 0.0327 / 0.0273 |
| Frozen | 1.704 / 0.612 / 0.677 | 0.0625 / 0.0249 / 0.0326 |
| Hothouse | 0.015 / 0.011 / 0.011 | 0.0032 / 0.0032 / 0.0032 |
| Pangea | 0.170 / 0.024 / 0.018 | 0.0068 / 0.0048 / 0.0039 |
| Shattered | 0.268 / 0.430 / 0.026 | 0.0042 / 0.0026 / 0.0039 |
| Water World | 0.019 / 0.025 / 0.013 | 0.0046 / 0.0045 / 0.0045 |

Frozen's peak and RMS increased relative to the first fix. Shattered
stopped at year 12 instead of 17 with a higher RMS but lower peak.
At year 200, the largest changes on regenerated Earthlike and Frozen
surfaces were both below 0.00001 K.

Repeat the two extended runs with the focused diagnostic.

```sh
rtk cargo test -p daena-worldgen --locked --offline --lib ice_front_drift_on_published_surfaces -- --ignored --nocapture --test-threads=1
```

### Other planetary settings

A separate `n = 32` experiment used a sea-level continent within 0.8
radians of the prime meridian. The stellar flux at the semi-major axis
was held constant. Two controls used all land or all ocean and zero
tilt. Values compare the first ice fix with the reviewed solver.
All temperatures stayed finite and covers remained within [0, 1].

| Settings | Peak change at year 20, K | Year-80 mean °C |
| --- | ---: | ---: |
| Default | 0.035 / 0.041 | 17.43 / 17.45 |
| 1,000 km radius, 2 h day, 60° tilt, 0.25 AU, e = 0.2 | 0.121 / 0.121 | 20.84 / 20.84 |
| 20,000 km radius, 2,400 h day, 90° tilt, 4 AU, e = 0.2 | <0.001 / <0.001 | 11.96 / 14.26 |
| 16 h day, 50° tilt, e = 0.6, −10 °C offset | 0.021 / 0.041 | 47.42 / 47.18 |
| Circular orbit, −15 °C offset | <0.001 / <0.001 | −45.44 / −45.44 |
| Circular orbit, +15 °C offset | <0.001 / <0.001 | 33.29 / 33.30 |
| Ocean | 0.016 / 0.018 | 17.64 / 17.57 |
| Land | 0.071 / 0.112 | 8.55 / 8.55 |

The eight-year orbit showed the largest shift. Its long seasons allow
more complete freeze and thaw. The short orbit had the largest remaining
year-80 change (0.0022 K). Those 80 orbits span only ten Julian years.
These are sensitivity checks of a diurnally averaged energy model.

### Cost of local heat exchange

Medians from three rotating release runs per build at seed 7 with no
rendering, ordered as seasonal build (`fd3b500`) / first ice fix /
reviewed. Climate time sums both erosion passes and the final coarse
solve within each run. The final solve overlaps routing.

| World and size | Total ms | Climate ms | Peak RSS MB |
| --- | ---: | ---: | ---: |
| Frozen 256 | 979.4 / 1,069.3 / 961.5 | 549.8 / 634.1 / 486.0 | 139.8 / 141.0 / 135.8 |
| Shattered 256 | 978.6 / 1,074.0 / 950.5 | 505.7 / 600.8 / 434.6 | 142.8 / 145.8 / 139.5 |
| Earthlike 512 | 1,312.7 / 1,362.6 / 1,277.8 | 576.4 / 644.6 / 521.8 | 325.8 / 327.2 / 309.9 |
| Earthlike 1024 | 2,624.9 / 2,639.4 / 2,597.2 | 742.8 / 813.3 / 684.3 | 1,107.5 / 1,103.7 / 1,066.4 |

The reviewed build used 1.1–2.9% less total time and 3.3–41.1 MB
less peak RSS than the seasonal build in these runs. Some timing ranges
overlap. The results do not guarantee a speedup on other machines or
surfaces.

The solver accumulates the next month's band sums while writing mixed
temperatures, in fixed chunks for reproducibility. It keeps one annual
maximum per cell instead of twelve regional temperatures and bounds
the number of parallel tasks in each moisture sweep. Erosion releases
old climate fields before replacing them. Final routing releases scratch
space before the flood and uses receiver IDs to mark visited cells.
Filled elevations are selected from the original single-precision
heights, so hydrology reuses that buffer and retains double precision
for spill comparisons. All twelve non-timing reports matched those
from the same solver before the flood storage change.

## Sea ice thickness and latent heat

The [review](#review-of-thickness-and-heat-exchange) below describes
the current depth limit, heat partition and measurements. The first
implementation provides a baseline for those changes.

[The sea ice solver](../../crates/daena-worldgen/src/climate/sea_ice.rs)
carries effective thickness `h` from month to month and across years.
It is ice volume divided by the ocean area of the coarse cell, including
open water. The annual equilibrium temperature ramp seeds up to 0.5 m.
Only real orbital sectors advance the ice. Dry cells store zero ice.

Each month starts with the previous cover for albedo, insulation and
maritime exchange. After transport, a local implicit solve uses the
actual sector duration `dt` in seconds. If `T*` is provisional air
temperature, `k` the coefficient of temperature in the local balance and
`w` the ocean fraction, then

```text
k (T − T*) = w ρ L (h_new − h_old) / dt
```

Freezing releases heat. Surface melting consumes heat until the pack
runs out. Growth slows as the conductive path through the ice lengthens.
The first implementation routed half of positive zonal and meridional
ocean heat convergence under the ice to its base. This heat is already in `T*`, so subtract it before
computing conduction. Only the net ice change enters the correction.
The corrected temperature feeds the next band means and the snow and
glacier calculations.

The [MITgcm sea ice description](https://mitgcm.org/public/r2_manual/latest/online_documents/node254.html)
describes the conductive resistance. Its
[thermodynamics documentation](https://mitgcm.readthedocs.io/en/latest/phys_pkgs/seaice.html)
gives the fusion heat of 334 kJ/kg and a 0.5 m scale for new ice.
The initial model used a density of 910 kg/m³, conductivity of 2.1 W/(m K),
air exchange of 10 W/(m² K) and freezing point of −1.8 °C. The basal split and the
smooth closure `cover = h / (h + 0.5 m)` are modelling choices. Closing
all leads at 0.5 m produced a 4.73 K year-20 peak on fixed Frozen 7.
Full cover now hides 90% of the extra ocean heat capacity. With the
old 70% and the new latent storage, the seasonal extent at Earthlike
64 was only 35% of perennial extent. At 90% it was 73%.

Evaporation uses the end-of-month open fraction. The fine grid counts
months with at least 15% cover, following the
[NSIDC convention for ice extent](https://nsidc.org/learn/ask-scientist/what-difference-between-sea-ice-area-and-extent).
Interpolation weights exclude dry land and account for partial coasts.
The previous count used air below −1.8 °C. A thaw can now leave ice
in place. The CLI reports separate annual means of covered area and
volume, weighted by water area and orbital duration, without an extent
cutoff. Floating ice has no effect on the land ice inventory or sea level.

### Matched terrain

Pairs compare `c6507b6` with the new solver on the same six
[fixed surfaces](#fixed-surfaces) above. Both used the same 200-year
integration with early stopping disabled. Temperatures here are global
sea-level means. Ice area is annual mean coverage in million km².

| Surface | Year-20 °C | Year-20 peak K | Year-20 RMS K | Year-20 ice | Year-200 ice |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earthlike 7 | 15.97 / 16.34 | 0.184 / 0.552 | 0.0279 / 0.0341 | 21.85 / 17.39 | 19.57 / 18.88 |
| Frozen 7 | 5.57 / 7.51 | 0.921 / 0.589 | 0.0231 / 0.0155 | 83.00 / 63.94 | 84.15 / 64.58 |
| Earthlike 1 | 16.65 / 16.97 | 0.091 / 0.267 | 0.0127 / 0.0065 | 14.18 / 10.58 | 13.97 / 10.52 |
| Earthlike 5 | 17.11 / 17.35 | 0.056 / 0.517 | 0.0098 / 0.0194 | 10.19 / 7.48 | 10.38 / 6.13 |
| Desert 7 | 15.99 / 16.08 | 0.0034 / 0.0030 | 0.00011 / 0.00008 | 1.93 / 0.94 | 1.93 / 0.94 |
| Hothouse 7 | 27.87 / 27.87 | 0.00038 / 0.00038 | 0.00012 / 0.00012 | 0.056 / 0.018 | 0.056 / 0.018 |

All six peaks fell below 0.00001 K by year 200. At year 20 Earthlike
had larger local changes on all three seeds. Earthlike 5 lost another
1.35 million km² of ice by year 200. The production schedule still
bounds the number of years and tests convergence of temperature only.

### Regenerated worlds with sea ice storage

The published pass includes erosion feedback. Run the following for
each preset, replacing `frozen` with the desired name.

```sh
rtk cargo run --release --locked --offline -p daena-worldgen --bin worldgen -- --preset frozen --seed 7 --n 256 --layers none
```

Global temperature includes terrain. The last two columns are new
diagnostics. The previous solver had no volume state.

| Preset | °C before / after | Rain mm/yr | Peak change K | Mean area M km² | Mean volume km³ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Archipelago | 22.61 / 22.62 | 1,569 / 1,570 | 0.011 / 0.018 | 0.175 | 139 |
| Desert | 9.95 / 10.02 | 458 / 454 | 0.106 / 0.041 | 0.957 | 929 |
| Earthlike | 14.48 / 14.82 | 1,027 / 1,036 | 0.178 / 0.682 | 18.635 | 39,930 |
| Frozen | 3.12 / 5.81 | 606 / 681 | 0.677 / 0.349 | 60.187 | 242,807 |
| Hothouse | 27.05 / 27.04 | 2,045 / 2,045 | 0.011 / 0.011 | 0.015 | 11 |
| Pangea | 14.79 / 15.01 | 1,039 / 1,042 | 0.018 / 0.015 | 1.602 | 1,169 |
| Shattered | 13.89 / 13.87 | 1,083 / 1,086 | 0.026 / 0.113 | 0.975 | 1,049 |
| Water World | 23.56 / 23.56 | 1,611 / 1,612 | 0.013 / 0.013 | 0.055 | 42 |

On the [eight planetary controls](#other-planetary-settings), the short
year, hot, eccentric and dry cases had no ice by year 80. The long-year
world reached 4.89 m peak thickness and warmed from 14.26 to 17.47 °C.
On the circular −15 °C world the pack reached 38.56 m after 80 years
and the peak temperature change was still 0.012 K. Persistent cooling
can keep thickening ice where ocean heating is weak. The first implementation omitted
ice export, salinity changes, snow on ice and bathymetric limits.

### Cost of sea ice storage

Medians of three alternating release runs per build, seed 7, no rendering.
Climate time sums both erosion climate passes and the final coarse solve.
Total time also includes other stages and overlapping work.

| World and size | Total ms before / after | Climate ms | Peak RSS MB |
| --- | ---: | ---: | ---: |
| Frozen 256 | 1,035.6 / 994.7 | 536.6 / 543.1 | 133.0 / 137.7 |
| Shattered 256 | 1,033.0 / 981.9 | 477.1 / 482.2 | 141.0 / 141.9 |
| Earthlike 512 | 1,354.7 / 1,345.1 | 557.1 / 566.2 | 307.4 / 311.8 |

The new monthly thickness and static ocean fraction together retain at
most 1.22 MiB per climate field. Peak process RSS increased by 0.9–4.7 MB.
Climate time rose by 1.1–1.6%. Total time fell in these runs, with
overlapping ranges on Earthlike.

### Review of thickness and heat exchange

The first implementation allowed unlimited freezing on shallow shelves
and applied surface melt across open water. The review bounds both the
initial layer and every monthly change by the available water. Only
submerged cells connected to the ocean contribute volume. The original
limit in metres was the mean depth over the wet area times 1,025 / 910.
[B3](#b3-uniform-ocean-salinity) replaces the fixed 1,025 kg/m³ with
the water mass per cubic metre of solution. As the pack grounds, the cover
denominator becomes the smaller of the ice limit and `h + 0.5 m`.
A fully frozen column releases no further latent heat. This bound is
local to each climate cell. The mixed layer still uses a bulk heat
capacity. [Lateral drift](#lateral-sea-ice-movement) was added after
this review. Salinity evolution remains open.

Surface melt now acts over the incoming ice fraction. Incoming ocean
heat reaches the base in proportion to the insulated fraction
`0.9 × cover`. The rest stays in the local balance. The original 50%
split left too much perennial pack after correcting the melt area.
The reviewed air exchange coefficient is 20 W/(m² K), within the range
discussed in [this review of ice growth models](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/A0972F8600E4C9CD9B8A84BD0DEBEE3F/S002214302100126Xa.pdf/div-class-title-a-review-of-level-ice-and-brash-ice-growth-models-div.pdf#page=5).
It represents monthly forcing. Local wind and snow on the ice could
modify it in a more detailed model.

Pairs below compare the **first implementation / reviewed solver**
on the identical terrain used above. Both ran for 200 years. Ice area
is the orbital mean in million km².

| Surface | Year-20 peak K | Year-20 RMS K | Year-20 ice | Year-200 ice |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7 | 0.552 / 0.100 | 0.0341 / 0.0107 | 17.39 / 14.58 | 18.88 / 14.49 |
| Frozen 7 | 0.589 / 0.117 | 0.0155 / 0.0069 | 63.94 / 56.06 | 64.58 / 55.95 |
| Earthlike 1 | 0.267 / 0.147 | 0.0065 / 0.0117 | 10.58 / 9.05 | 10.52 / 8.70 |
| Earthlike 5 | 0.517 / 0.073 | 0.0194 / 0.0068 | 7.48 / 7.03 | 6.13 / 6.96 |
| Desert 7 | 0.0030 / 0.0019 | 0.00008 / 0.00005 | 0.94 / 1.00 | 0.94 / 1.00 |
| Hothouse 7 | 0.00038 / 0.00038 | 0.00012 / 0.00012 | 0.018 / 0.019 | 0.018 / 0.019 |

All six peak changes were below 0.00001 K by year 200. Earthlike 1
had higher year-20 RMS despite its lower peak. With regenerated terrain
at seed 7 and n = 256, Earthlike warmed from 14.82 to 15.21 °C and
Frozen from 5.81 to 6.71 °C. Annual mean volumes went from 39,930 to
19,895 km³ and 242,807 to 134,229 km³ respectively. The peak changes
fell from 0.682 to 0.114 K and from 0.349 to 0.124 K. On Shattered a
land glacier margin continued moving, requiring 16 years instead of
12 under the existing stop criteria.

The eight planetary controls now specify 1,000 m of water in wet cells.
The prior flat fixtures specified only a mask. At year 80 the cold
circular case still had 38.55 m peak ice with 0.012 K peak temperature
change. The eight-year orbit reached 4.49 m. The hot, short-year,
eccentric and land-only cases remained ice free. A separate cold
zero-tilt test freezes a 12.5 cm shelf through while deeper water
retains more than a metre of ice. It also exercises longitude wrapping
on a 16-cell face where rounding could index past the final wind bin.

### Runtime and memory after review

Each entry is the median of three rotating release runs with seed 7
and no rendering, in order **drift commit / initial sea ice / reviewed**.
All three builds were timed again together. Climate time sums the two
erosion climate passes and the final coarse solve within each run.

| World and size | Total ms | Climate ms | Peak RSS MB |
| --- | ---: | ---: | ---: |
| Frozen 256 | 962.8 / 955.3 / 928.6 | 485.4 / 492.9 / 493.3 | 138.4 / 143.1 / 135.9 |
| Shattered 256 | 944.5 / 941.1 / 959.5 | 430.0 / 463.2 / 483.0 | 137.0 / 139.0 / 135.5 |
| Earthlike 512 | 1,278.1 / 1,241.7 / 1,255.6 | 519.8 / 521.2 / 530.0 | 309.7 / 310.9 / 305.6 |

The solver skips snow over pure ocean and avoids sea ice work on
warm open water. Moisture sweeps use contiguous tiles. The published
cover planes are allocated after the moisture workspace is released.
Erosion skips interpolating ice months it never reads. The annual
discharge buffer is converted in place and the routed ice buffer is
released before classifying ice sheets. Smaller visit stamps and reuse
of the density buffer reduce the peak while the climate fields are live
during the hazard pass. The nine reports matched the same revised
physics before these optimisations after excluding timing fields.

Peak RSS fell in all three cases. The new monthly fields still retain
up to 1.22 MiB per world. Coarse climate time remains higher than at
`c6507b6`, especially for Shattered. Its final solve took 243.3 ms for
16 years versus 204.1 ms for 12 years at that commit. Its total times
overlapped (947–974 ms versus 940–972 ms). The existing residual
thresholds and year limits were kept.

## Lateral sea ice movement

[Ice transport](../../crates/daena-worldgen/src/climate/ice_drift.rs)
moves solid volume before each monthly energy balance. Annual band
winds steer the predictor years. The seasonal solve uses the same
twelve predicted winds as maritime heat exchange, including a seasonal
wind calculation on all-ocean planets. The artificial equilibrium
iterations move no ice. Imported ice changes albedo and insulation
immediately. Only local growth and melt release or consume latent heat.

The free-drift scale follows the [NSIDC wind estimate](https://nsidc.org/learn/parts-cryosphere/sea-ice/science-sea-ice).
For wind **u**, outward unit vector **r** and rotation period *P*,
the model uses `0.02 (u + q u × r) / (1 + q²)`, where
`q = 4π sin(latitude) × 1 hour / P`. The one-hour drag time is a
model assumption. Faster rotation reduces speed and turns the drift
farther right in the north and left in the south. This gives drift relative
to water. The [current](#wind-driven-ocean-currents) now adds the
motion of the water before pack resistance and transport limits.

The [upwind transport scheme](https://cicea.readthedocs.io/en/latest/science_guide/sg_modelcomps.html)
uses one signed normal velocity per shared edge. The width is the
spherical edge length times the fraction of paired fine cells with
submerged ocean on both sides. A coarse cell with disconnected wet
patches blocks drift because its single thickness cannot distinguish
the patches. This can understate export along fragmented coasts.

The first implementation reduced the speed in compact pack before
capping the swept area. A long enough step could therefore export an
entire nearly grounded column. The solver now caps swept area at the
wet area **before** multiplying by the open fractions at the donor and
receiver. This simple resistance to compression survives even when
the sweep reaches the cap. Converging donors share available depth
in proportion to their offers. Rejected ice stays upstream. Each
substep conserves volume while cover can change.

Initially, ice could also cross several warm cells before any melt.
Each substep now reserves up to `20 × cover × max(T + 1.8, 0) × dt /
(910 × 334,000)` metres in place. This uses incoming air temperature,
the existing surface transfer coefficient and latent heat. It only
limits what can leave. The subsequent energy balance still determines
actual melt and its cooling once per sector. Temperatures may change
during the sector, so this is an estimate of survival in transit.

Substeps resolve 0.08 m/s over the nominal cell width up to eight per
sector. The area bound can slow fast drift on small planets and long
orbits. Pack stress, deep circulation, ridging, snow on ice and regional salinity remain
open. The CLI reports `ice.sea_ice_gross_transport_km3` for the last
simulated year. Each edge crossing counts, including repeat crossings
of the same ice. The value depends on climate grid spacing.

### Measurements against `692f0f9`

On the six fixed n = 256 surfaces from the [thickness review](#review-of-thickness-and-heat-exchange),
both builds ran 200 years with early stopping disabled. Each pair is
**local ice / moving ice**. Area is the orbital mean in million km².
Peak and RMS are same-month temperature changes from year 19 to 20.

| Surface | Peak K | RMS K | Year-20 area | Year-200 area |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7 | 0.100 / 0.125 | 0.0107 / 0.0108 | 14.58 / 14.55 | 14.49 / 14.41 |
| Frozen 7 | 0.117 / 0.148 | 0.0069 / 0.0075 | 56.06 / 56.87 | 55.95 / 56.76 |
| Earthlike 1 | 0.147 / 0.135 | 0.0117 / 0.0112 | 9.05 / 8.90 | 8.70 / 8.63 |
| Earthlike 5 | 0.073 / 0.113 | 0.0068 / 0.0062 | 7.03 / 7.09 | 6.96 / 7.05 |
| Desert 7 | 0.00185 / 0.00174 | 0.00005 / 0.00005 | 0.997 / 1.003 | 0.997 / 1.003 |
| Hothouse 7 | 0.00038 / 0.00038 | 0.00012 / 0.00012 | 0.0185 / 0.0182 | 0.0185 / 0.0182 |

All six peak changes remained below 0.00001 K at year 200. On the
eight n = 32 planetary controls with 1,000 m wet depth, the hot,
short-year, eccentric and land-only cases remained ice free at year
80. The zero-tilt all-ocean case lost 0.55 million km² of cover. The
eight-year orbit gained 4.60 million km² and peak thickness rose
from 4.49 to 4.66 m. The cold circular case reached 40.63 m versus
38.55 m and still changed by 0.012 K at year 80.

Four more n = 32 controls kept ice under the same depth assumption.
On 1,000 km radius planets the slow, high-tilt case (2,400 h day,
4 au, 60° tilt, eccentricity 0.3, −15 K offset) and eccentric case
(24 h, 2 au, 20°, 0.6, −40 K) had peak changes below 0.00002 K
by year 80. Two zero-tilt, circular ocean worlds with 2 h days were
still cooling. Peak changes were 0.042 K at 1,000 km (1 au, −10 K)
and 0.040 K at 20,000 km (0.25 au, −15 K). Each control scales stellar
luminosity with the square of the orbit in au.

Regenerating terrain with seed 7, n = 256 and `--layers none` includes
the feedback of climate on erosion. The temperature includes terrain.
The last column is gross transport with movement enabled, previously
zero in every case.

| Preset | Global °C | Mean area M km² | Mean volume km³ | Crossings km³/yr |
| --- | ---: | ---: | ---: | ---: |
| Archipelago | 22.617 / 22.613 | 0.186 / 0.184 | 145 / 142 | 196 |
| Desert | 9.893 / 9.942 | 1.040 / 1.061 | 981 / 1,003 | 2,975 |
| Earthlike | 15.210 / 15.105 | 14.510 / 14.979 | 19,895 / 21,063 | 41,353 |
| Frozen | 6.709 / 6.550 | 52.459 / 53.032 | 134,229 / 134,356 | 104,715 |
| Hothouse | 27.043 / 27.042 | 0.016 / 0.016 | 11.7 / 11.5 | 16 |
| Pangea | 14.984 / 14.994 | 1.868 / 1.889 | 1,375 / 1,398 | 9,560 |
| Shattered | 13.797 / 13.831 | 0.781 / 0.791 | 741 / 779 | 876 |
| Water World | 23.557 / 23.556 | 0.055 / 0.054 | 41.3 / 40.6 | 38 |

Compared with the first movement solver, the revised limits reduced
annual crossings on Frozen from 124,920 to 104,715 km³. The year-20
peak change rose from 0.136 to 0.180 K on that regenerated world.
On Earthlike the corresponding changes were 42,276 to 41,353 km³
and 0.130 to 0.123 K.

### Runtime and memory after the movement review

Medians of six release runs per build in rotating order, seed 7, no
rendering. The three values are **local ice at `692f0f9` / initial
movement / reviewed movement**. Climate time includes the two erosion
passes and the final coarse solve. Repeated reports within each build
matched after removing timing fields.

| World and size | Total ms | Climate ms | Peak RSS MB |
| --- | ---: | ---: | ---: |
| Frozen 256 | 970.2 / 1,027.6 / 910.5 | 526.0 / 588.3 / 468.6 | 135.8 / 135.1 / 133.0 |
| Shattered 256 | 983.6 / 962.8 / 847.0 | 496.3 / 474.4 / 363.9 | 135.0 / 135.6 / 135.8 |
| Earthlike 512 | 1,301.0 / 1,313.7 / 1,206.3 | 539.0 / 571.2 / 466.1 | 314.7 / 308.8 / 299.4 |

The reviewed build was faster in all three comparisons. Shattered
took 14 seasonal years compared with 13 initially and 16 with local
ice. Its median peak RSS was 0.2 MB above the first movement build.
The observed ranges overlapped (129.9–139.4 versus 134.6–137.8 MB).

The drift cache holds one signed rate per connected edge, at most
2.25 MiB for twelve months on the 64-cell faces, plus 192 KiB for
shared indices. The solver accumulates incoming and outgoing volumes
in two heat buffers. Only oversubscribed receivers need a second
look at the offers. The heat solver gathers maritime exchange in
parallel, preserving the order of each endpoint's heat contributions
and applying insulation at the sea end even on mixed coasts.

Land ice and runoff routing now reuse one full-grid discharge buffer.
The grid caches four interior distance planes and reads the opposite
directions by rotating the face 180 degrees. This saves 1 MiB for a
256-cell face grid or 4 MiB at 512, independently of ice extent.
Reports for all eight regenerated presets matched the revised physics
before these optimisations after excluding timings.

## Wind-driven ocean currents

The [upper-ocean solver](../../crates/daena-worldgen/src/climate/ocean.rs)
uses a [Stommel wind-driven balance](https://paleodyn.uni-bremen.de/study/Dyn2/dyn2script_chapter4_5.pdf#page=55).
The curl of wind stress drives circulation. Linear friction damps it.
The change in Coriolis frequency across each pair of cells accounts
for latitude and rotation and produces [western intensification](https://uhslc.soest.hawaii.edu/ocn620/notes/western-boundary-currents.html)
in the rectangular basin test. No current locations are prescribed.

The engine computes twelve steady flows from the predictor year's
winds and ice, then reuses them for the seasonal years. Wind stress
scales with open water and the square of wind speed. Air density scales
from 1.2 kg/m³ at reference pressure under B2. The drag coefficient is
0.0013 and the damping time three days. The moving layer reaches 50 m or the shallower water depth on
the two sides of a crossing. The solver uses the same connected wet
openings as sea ice, including across cube seams. Fully grounded
predictor cells block flow.

A difference of corner streamfunction values gives volume transport
in m³/s. Blocked edges have equal endpoint values. The four signed
differences cancel around every cell, even with a fixed budget of 32
alternating relaxation sweeps. This bounds work but can underestimate
flow in broad basins. Normal speed is limited to 1 m/s and small wet
fractions further constrain discharge.

Ice moves with the water plus wind drift. Upwind heat transport uses
the local temperature floored at the liquid freezing point (originally
−1.8 °C, now set by [salinity](#b3-uniform-ocean-salinity)).
Incoming water replaces an equal volume locally. The first limiter
let a single fast crossing cut the main Earthlike ocean's thermal
transport to 0.58–0.82% of its unrestricted rate in the final pass.

The revised solver divides the range of streamfunction in each
constrained basin into 64 equal intervals. Each cell limits the heat
capacity per unit volume on the intervals it intersects. Even under
full ice, advective and zonal exchange together cannot consume more
than the local heat storage in a sector. Integrating those nonnegative
slopes gives a thermal streamfunction. Its differences conserve heat,
preserve flow direction and leave unaffected intervals at full strength.
Separate loops in the same interval can still share a limit. Very
long orbital sectors can strongly limit transport. Ocean heat convergence
also contributes to basal melt. The [rainfall and ocean feedback pass](#rainfall-and-ocean-feedback)
later separated background mixing by water connectivity and added a
steering correction. Independent sea surface temperature, deep overturning
and regional salinity remain open.

`ClimateField.ocean_current_ms` stores monthly east and north velocity
in m/s. The reconstruction inverts the two local normal projections.
Treating the grid axes as perpendicular biased the first version near
cube corners. Only the signed edge fluxes drive transport. The CLI reports
`ocean.mean_current_ms` weighted by wet area and orbital duration and
`ocean.peak_current_ms` over all cells and months.

### Measurements against wind-only ice drift

Pairs below give results before and after adding currents to `4f208d7`.
These seed 7, n = 256, `--layers none` runs regenerate terrain, including
erosion feedback. Area is mean ice cover in million km². Crossings
are gross ice volume in km³/yr. The last column gives the new mean
and peak speeds in m/s.

| Preset | Global °C | Precipitation mm/yr | Area | Crossings | Mean, peak |
| --- | ---: | ---: | ---: | ---: | ---: |
| Archipelago | 22.613 / 22.611 | 1569 / 1571 | 0.184 / 0.186 | 196 / 210 | 0.057, 0.666 |
| Desert | 9.942 / 9.951 | 456 / 455 | 1.061 / 0.974 | 2975 / 3330 | 0.054, 0.598 |
| Earthlike | 15.105 / 15.116 | 1046 / 1044 | 14.979 / 14.731 | 41353 / 49947 | 0.053, 0.650 |
| Frozen | 6.550 / 6.567 | 694 / 693 | 53.032 / 53.628 | 104715 / 109510 | 0.052, 0.534 |
| Hothouse | 27.042 / 27.090 | 2045 / 2041 | 0.016 / 0.017 | 16 / 18 | 0.054, 0.829 |
| Pangea | 14.994 / 15.005 | 1038 / 1040 | 1.889 / 1.798 | 9560 / 12039 | 0.054, 0.572 |
| Shattered | 13.831 / 13.875 | 1085 / 1084 | 0.791 / 0.935 | 876 / 1221 | 0.054, 0.487 |
| Water World | 23.556 / 23.552 | 1612 / 1609 | 0.054 / 0.058 | 38 / 64 | 0.058, 0.557 |

Peak year-to-year temperature change fell from 0.180 to 0.081 K
on Frozen and 0.480 to 0.043 K on Shattered. It rose from 0.123 to
0.127 K on Earthlike and 0.073 to 0.177 K on Desert. The stopping
year can vary. Shattered stopped at year 12 after review and reached
the 20-year limit with the original basin-wide cap (0.655 K).
On the six fixed surfaces used in the ice study above, peak changes
stayed below 0.00001 K by year 200 in both runs.

On the twelve n = 32 controls above, the land-only planet had zero
current. Mean ice area at year 80 fell from 41.32 to 38.86 million km²
on the zero-tilt ocean and rose from 622.22 to 623.00 million km²
on the long orbit. The cold 1,000 km ocean with a two-hour day was
still cooling at year 80. Its peak change rose from 0.042 to 0.165 K,
then fell to 0.0095 K at year 160 and 0.0021 K at year 320 with
currents. The default spin-up does not guarantee equilibrium.

The regenerated Earthlike, Frozen and Shattered surfaces reached peak
changes below 0.00001 K by year 160 and stayed there at year 200.
Across all twelve planetary controls, the largest peak change still
present at year 320 was 0.00452 K on the cold, large, fast ocean.

### Current solver cost

Release medians of three runs per build, rotating the order of builds,
seed 7, `--layers none`. Each column lists the ice commit, the first
current implementation and the reviewed solver in that order. Climate
sums the three CLI climate timings per run. Peak resident memory uses
decimal MB from `/usr/bin/time -l`.

| Preset | Total ms | Climate ms | Peak MB |
| --- | ---: | ---: | ---: |
| Earthlike 512 | 1183 / 1211 / 1130 | 449 / 475 / 439 | 300.7 / 305.7 / 294.1 |
| Frozen 256 | 893 / 925 / 895 | 457 / 486 / 466 | 134.6 / 139.9 / 126.7 |
| Shattered 256 | 809 / 862 / 803 | 343 / 386 / 332 | 135.9 / 144.2 / 126.3 |

The Frozen climate passes still cost about 9 ms more than wind-only
drift. Total time differed by 2 ms, smaller than the run-to-run spread
(877–921 ms before, 885–919 ms after). Shattered also needed fewer
seasonal years, so these timings include physical feedback.

The solver packs edge and corner indices, reuses six wind buffers
for ice drift and the final wind diagnosis, and handles four-neighbour
rows directly. The climate downscaler skips the limiter for strictly
positive bilinear weights. The monthly velocity field adds 2.25 MiB at
64 cells per face edge. Peak memory occurred downstream with these
fields still live. Computing slope only for wetland candidates and
reading quake positions directly from the grid removed full-size
temporary arrays. The three CLI reports matched before and after those
memory changes when timing fields were excluded.

## Core priorities after ocean currents

Review baseline `29820fe`, 2026-12-18. Terrain already includes outlet
carving, segmented rifts and plateau uplift. Climate now includes maritime
exchange, seasonal winds, local mixing, sea ice storage and drift, and
wind-driven currents. The older tables above are historical measurements.
Recheck the affected cases on this baseline before drawing conclusions
about present-day lake sizes or rainfall.

### 1. Orbital water balance implemented

[Climate](../../crates/daena-worldgen/src/climate.rs) integrates rain,
evaporation and ice balance over the twelve unequal orbital sectors.
[Hydrology](../../crates/daena-worldgen/src/hydrology.rs) now routes
runoff and lake overflow in m³ per orbit, then divides once by
[`PlanetSettings::year_seconds()`](../../crates/daena-worldgen/src/planet.rs)
before testing river thresholds. Previously the divisor was always
31,557,600 seconds. On the eccentric two-year case below at n = 32,
land runoff after lake losses supplied 228.43 trillion m³ per orbit.
Integrating the old ocean discharge gave 456.85 trillion m³. The corrected
budget closes within a relative error of 10⁻⁹ in fresh generation, source
reconstruction and an epoch with a −3 °C offset.

Erosion uses a fixed geological time unit. `surface_water` converts runoff,
net lake evaporation and ice balance to rates per Julian year before the
400 mm runoff weighting and glacier overdeepening law. Final ice cover
uses the sign of routed ice and the area of accumulation. It needs no
time conversion. Climate and lake products retain their per-orbit totals.
Uplift, erosion timesteps and physical relaxation times are unchanged.

[Controlled checks](../../crates/daena-worldgen/src/tests/hydrology.rs)
give 0.011574 m³/s for 1 mm of runoff per 24 hours over 1 km² on all three
orbit lengths. A fixed volume gives inverse scaling. The tests bracket
the river threshold by 0.1% and check a spilling lake losing a quarter of
its inflow. [Erosion checks](../../crates/daena-worldgen/src/tests/climate.rs)
hold rainfall rate and temperature fixed across unequal sectors and test
both snow accumulation and melt.

Release CLI against `29820fe`, Earthlike preset, seed 7, 100 m³/s river
threshold, no rendered layers. The quarter-year case uses 0.5 AU, 2 solar
masses and 0.25 solar luminosity. Both double-year cases use 1 AU and
0.25 solar masses. These are controlled inputs with equal irradiance at
the semi-major axis. Each pair shows **before → after**.

| Orbit in Julian years | Peak river m³/s at n = 32 | Peak river m³/s at n = 256 | River segments at n = 256 |
| --- | ---: | ---: | ---: |
| 0.25 | 32,298 → 129,190 | 21,458 → 95,658 | 744 → 2,666 |
| 1 | 106,038 → 106,038 | 66,735 → 66,735 | 2,738 → 2,738 |
| 2 | 193,888 → 96,944 | 135,070 → 64,075 | 5,451 → 3,283 |
| 2, eccentricity 0.3 | 440,482 → 220,241 | 377,643 → 181,698 | 19,285 → 10,627 |

At n = 32 there is no climate-driven erosion. Terrain, climate and lake
statistics matched across each pair. At n = 256 the correction also
changes terrain, so discharge can depart from simple inverse scaling.
The reference orbit matched in every non-timing field at both resolutions.

At n = 256, alternating release binaries gave the following medians over
three pairs per case and nine for the reference orbit. Peak resident
memory comes from macOS `/usr/bin/time -l` in decimal MB.

| Orbit | Generation ms | Hydrology ms | Peak MB |
| --- | ---: | ---: | ---: |
| 0.25 | 854.82 → 855.61 | 2.53 → 2.69 | 125.89 → 126.24 |
| 1 | 966.76 → 949.25 | 2.68 → 2.68 | 125.39 → 125.04 |
| 2 | 842.72 → 847.87 | 2.71 → 2.58 | 129.84 → 125.53 |
| 2, eccentricity 0.3 | 822.00 → 813.08 | 3.46 → 2.95 | 127.47 → 126.63 |

The median of the 18 paired percentage changes was +0.09% for generation
time and +0.06% for peak memory. The conversion reuses the discharge
buffer. The number of traced river segments can change its own cost.

#### Orbital water balance review

The generated-world checks also close the runoff budget within 10⁻⁹
relative error at radii of 1,000, 4,000 and 20,000 km, with land targets
of 10–80%, rotations of 8–96 hours and orbits from 0.125 to 8 Julian
years. The budget starts at the climate model’s runoff. It checks delivery
to the ocean and losses in lakes, leaving precipitation and the lake
evaporation model to their own checks.

The zero river threshold used to count cells with no water. Tracing,
rendering, flood routing and the tool surface now require positive finite
flow at or above the threshold. A prescribed ice-only basin produces no
rivers even with a zero threshold. A trickle through the same channel
produces one.

During the priority flood, the heap entry carries the depression ID
until the cell pops. During settlement the final lake ID buffer holds
pending exits until all their upstream cells have drained. Each change
removes a separate four-byte-per-cell allocation at its respective
stage. River tracing uses one byte per cell for reach state, down from
three. The lake exit mask is now test-only.

Release medians below compare the initial orbital change with the
reviewed build using six threads, seed 7, no rendered layers and the
default 100 m³/s threshold. All non-timing CLI fields matched between
these two builds. The cold case uses the Earthlike preset at 2 AU,
4 solar luminosities, eccentricity 0.3, 60° tilt, 96-hour rotation,
55% land and a −15 °C offset.

| Orbit and resolution | Runs per build | Generation ms | Hydrology ms | Peak MB |
| --- | ---: | ---: | ---: | ---: |
| Quarter, 256 | 8 | 820.87 → 820.28 | 2.62 → 2.53 | 127.75 → 125.93 |
| Double, 256 | 4 | 829.90 → 795.34 | 2.65 → 2.40 | 130.15 → 127.80 |
| Cold, 256 | 4 | 1,053.87 → 1,045.07 | 4.27 → 4.22 | 128.37 → 126.67 |
| Quarter, 512 | 3 | 1,243.79 → 1,242.50 | 11.72 → 11.72 | 291.49 → 286.44 |
| Reference, 512 | 3 | 1,266.15 → 1,247.77 | 11.74 → 11.29 | 286.08 → 286.61 |

The 512 runs rotated the baseline, initial and reviewed builds. Baseline
`29820fe` took 1,237.26 ms and 292.62 MB on the quarter orbit, 1,256.78 ms
and 285.79 MB on the reference orbit. The quarter orbit now traces
3,397 segments versus 991 at baseline. The 0.53 MB increase over the
initial reference build falls within the observed ranges of 285.46–294.60
and 281.51–292.77 MB. Small timing differences also vary between runs.

#### Open issue — precipitation thresholds in biomes and hazards

[Climate](../../crates/daena-worldgen/src/climate.rs) accumulates rain
over twelve 30° orbital sectors. A longer year gives each sector more
time to collect rain. On an eccentric orbit, even sectors in the same
year have [different durations](../../crates/daena-worldgen/src/planet.rs).
Several decisions compare these totals against fixed depths, so a change
in elapsed time alone can change the result.

For example, prescribe 2 mm of rain per 24 hours on circular orbits,
hold P/PET at 1.1 and keep the coldest month above 18 °C. The driest
sector collects 15.22, 60.88 and 121.75 mm on quarter-, one- and
two-Julian-year orbits. The tropical rule selects seasonal forest on
the short orbit and rainforest on the others. This is a calculation
from the rule, before local wetland or mangrove overrides.

| Consumer | Current precipitation test |
| --- | --- |
| [Tropical and temperate rainforest](../../crates/daena-worldgen/src/biome.rs) | Tropical requires at least 60 mm in the driest sector and P/PET ≥ 1. Temperate requires at least 1,800 mm per orbit and P/PET ≥ 1.4. |
| Mediterranean vs grassland | For 0.35 ≤ P/PET < 0.65 in the temperate branch, the driest sector must receive less than 15% of the mean sector total for Mediterranean. Unequal sector lengths can shift this ratio. |
| [Drought](../../crates/daena-worldgen/src/hazards.rs) | The dry-season contribution falls from full to zero between 10 and 60 mm in the driest sector. |
| Extreme rain and flood potential | The wettest coarse sector’s share of annual rain scales the local annual total. The score uses an 80–450 mm ramp, a 30 mm cutoff for subzero warmest months and a 15–35% peak-share ramp. Flood potential also uses this score alongside discharge in m³/s. |

**Proposed rainfall-pass check.** Divide each sector’s depth by its
elapsed seconds before choosing the driest and wettest rates. The
minimum total alone cannot recover the minimum rate. Express rates
over a common reference interval (365.25 days for annual thresholds
and one twelfth of that for monthly thresholds). Review seasonal
contrasts against the time-weighted mean rate. Keep P/PET and the
per-orbit water totals used for lake settlement intact.

Test identical prescribed rates on short, reference and long circular
orbits, then on an eccentric orbit where the shortest sector has less
total rain but a higher rate than a longer sector. Verify that the
rate-based decisions agree, then vary the rates across each threshold
to check sensitivity. Model any effect of sustained dry spells explicitly
through their duration.

### 2. Reconcile lake and outlet decisions

**Implemented.** [Erosion routing](../../crates/daena-worldgen/src/routing.rs),
permanent outlet cuts and [lake settlement](../../crates/daena-worldgen/src/hydrology.rs)
now share a [water budget](../../crates/daena-worldgen/src/water.rs).
Previously routing sampled evaporation at the pit, carving summed depths
over a catchment and settlement averaged the precipitation deficit by
cell count. The outlet pass also read old pit ranges after the routing
stack had been reordered.

For a given sill and catchment, accumulate local runoff times cell area
plus the surplus from upstream lakes. Land runoff R already contains
liquid supply P minus actual evapotranspiration AET. P excludes positive
snow storage in the [revised budget](#fixed-water-inventory). A flooded cell
contributes P − PET, so its additional loss is R + PET − P, or PET − AET.
Charge this loss once, weighted by the area below the sill. Both stages
ignore elevation differences of 1 mm or less. Only a positive balance
beyond input precision spills. Erosion compares volumes per Julian year
and published lake fluxes cover one orbit. `Lake.evaporated_m3` reports
the additional loss against the runoff budget.

A closed lake fills by elevation band with a fractional shoreline at zero
depth. Its area can exceed the area of fully submerged cells in the mask.
The salt-flat footprint represents one dry bottom cell with zero storage.
Exact balance at the sill is closed. The fresh/saline label describes
drainage, without tracking salt concentrations.

An inner pass below the outer sill is submerged when the whole basin
overflows. Routing charges loss on the combined footprint at that level,
including deficits across the pass. A higher upstream lake supplies only
its surplus. Before permanent cuts the engine rebuilds catchments on the
finished erosion surface. It checks subsidence and ice by submerged area
and requires a descending path to a lower cell without cutting protected
beds. At n = 32 the erosion schedule has no climate input and leaves pits
for settlement. The erosion and published stages use different terrain,
sea levels and climate, so their outlet counts can differ.

The priority flood now visits each connected bed below a sill as a block.
Disconnected beds draining to the same cell keep separate budgets. For
a partially filled depression, sweep cells from low to high and record
the saddles that join local minima. Route runoff down exposed slopes.
Resolve the highest divides first, delivering only available overflow
into the receiving branch. A submerged divide permits a common lake.
A dry pass can carry runoff without creating a zero-depth fresh lake.
Closed lakes terminate the water receiver graph. The filled terrain
still records the potential priority-flood surface.

On a flat, start at cells with downhill neighbours and work inward.
At equal-height passes, split the beds until the common shoreline is
submerged. Compute fractional area from the entire connected elevation
band. If one lake feeds multiple basins across a level divide, the
receiver graph represents the primary outlet. The other transfers enter
the receiving cells directly. The lake's reported outflow includes both.

[Matched basin tests](../../crates/daena-worldgen/src/tests/hydrology.rs)
cover unequal areas, dry slopes, exact balance, two-way transfer at an
inner saddle, a shared outlet between disconnected beds, tied shorelines,
blocked channels and geological exemptions. The review also checked
connectivity and area against evaporation on 2,500 small terrains with
uniform loss and 10,000 with variable loss. The focused suite retains
64 small cases and a three-basin example with two equal-height passes.

#### Lake and outlet measurements

The following pairs compare **the first lake implementation → reviewed
implementation** on the same orbital baseline (`6573bc9`). The release
CLI ran with six threads and no rendered layers. Earthlike seed 5 uses
n = 512. The other worlds use seed 7 at n = 256. The two-year Earthlike
orbit has star mass 0.25 and eccentricity 0.3.

| World | Wet area km² | Salt flats km² | Volume km³ | Maximum depth m |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 4,474,028 → 12,033,103 | 5,568 → 7,489 | 606,708 → 853,982 | 1,205 → 1,089 |
| Desert | 5,176,783 → 5,924,416 | 142,987 → 208,319 | 869,832 → 1,058,493 | 1,609 → 1,630 |
| Frozen | 1,280,839 → 3,979,556 | 58,977 → 73,297 | 194,034 → 643,886 | 1,651 → 1,547 |
| Two-year orbit | 2,046,542 → 2,383,126 | 6,426 → 3,682 | 503,509 → 357,217 | 1,746 → 1,857 |

| World | Permanent cuts | Lakes with outflow | Wet lakes ≥100,000 km² | Largest lake km² |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 676 → 674 | 48 → 91 | 5 → 18 | 1,853,018 → 4,150,375 |
| Desert | 123 → 87 | 31 → 53 | 10 → 13 | 1,465,778 → 1,459,327 |
| Frozen | 41 → 16 | 28 → 27 | 5 → 7 | 308,839 → 1,349,083 |
| Two-year orbit | 87 → 78 | 17 → 27 | 4 → 5 | 632,667 → 821,796 |

For comparison, the original orbital baseline had 7,347,507, 6,168,165,
1,586,620 and 3,402,262 km² of wet area respectively. Its cut counts
(88, 9, 0 and 15) included attempts without a through-channel.

On seed 5 the first implementation grouped three disconnected bodies
into its largest lake. Five lake IDs had multiple components, 14 links
jumped to non-neighbours and 395 dry river cells at or above 100 m³/s
routed uphill. All three counts fell to zero. The reviewed world's
largest lake is connected and spills at 55.34 m. Of 3,861.8 km³/orbit
of runoff entering its budget, 173.4 km³/orbit crosses the sill. The
large change in wet area also reflects changed erosion. The steady
flux balance does not establish whether the bed geometry, infill or
time required to fill the lake is realistic.

The nine-world diagnostic checked those three spatial conditions and
ocean export plus lake losses against runoff. Maximum relative budget
error was 2.11 × 10⁻¹⁴. It included Earthlike at both resolutions, Desert,
Frozen, Hothouse and Archipelago, plus three n = 128 worlds varying
radius (1,000–20,000 km), land fraction (0.1–0.8), rotation (8–96 hours),
tilt (0–80°), temperature offset (−15 to +12 °C) and orbital period.
All nine had connected lake masks, neighbouring links and no positive
dry flow climbing more than 1 mm.

Medians of three alternating release pairs per case and nine for the
two-year orbit, measured before the follow-up fix for flat passes. Peak
resident memory comes from macOS `/usr/bin/time -l` in decimal MB. The
follow-up release check reproduced the same terrain and hydrology hashes
and lake measurements in all four cases.

| World | Generation ms | Final erosion level ms | Final routing ms | Hydrology ms | Peak MB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earthlike | 1,259.79 → 1,214.67 | 230.93 → 206.30 | 74.73 → 66.72 | 10.46 → 17.77 | 286.13 → 284.21 |
| Desert | 939.72 → 865.59 | 155.70 → 141.47 | 36.05 → 30.77 | 4.05 → 6.61 | 130.11 → 126.86 |
| Frozen | 856.53 → 816.76 | 96.83 → 88.46 | 20.84 → 18.86 | 2.49 → 3.55 | 127.71 → 126.68 |
| Two-year orbit | 761.86 → 725.50 | 90.84 → 81.27 | 23.37 → 18.86 | 2.87 → 3.02 | 125.42 → 126.27 |

Resolving inner saddles costs 0.15–7.31 ms in hydrology. Building donor
lists directly from receiver links and reusing the pass traversal saves
time across erosion levels. The flood heap stores only the dry frontier.
The settlement order also serves as the bed queue and is released before
hazards. For the two-year orbit the peak RSS ranges overlapped (122.60–128.79
and 121.21–131.32 MB). The difference of medians was +0.85 MB and the
median paired difference was −0.16 MB.

#### Open investigation — basin geometry, sediment infill and filling times

Use the two largest Earthlike seed 5 lakes at n = 512 as starting cases.
Keep the accepted bed, sea datum, climate, spill paths and per-orbit
budgets as controls. Repeat on a cold glacial basin, a subsiding rift
and an arid closed depression. Report individual basins by location
and overlap even if their IDs change.

1. **Basin geometry.** Compare the bed before outlet cuts, after cuts
   and after the sea-level shift. Trace divides, inner saddles, shoreline
   connectivity and the lowest route to the ocean. Plot area and volume
   against water level. Check depth, elongation and spill elevation at
   adjacent resolutions to identify narrow artificial barriers or cuts.
2. **Sediment infill.** Start with a fixed bed and prescribed sediment
   input, then use [C2](#phase-c-interacting-physical-systems). Track dry
   mass delivered, retained, remobilised and exported. Convert deposition
   to bed height with explicit bulk density and recompute storage and
   outlets. Separate infill from tectonic subsidence and glacial excavation.
3. **Filling times.** Integrate stored volume from empty and partially
   filled initial states with level-dependent evaporation and catchment
   inflow. Update the wetted footprint at each saddle and pass only
   overflow downstream. Compare first spill, equilibrium or dry-out
   times against the duration of the forcing. Report planetary orbits
   and elapsed years. A volume divided by today's spill rate cannot
   recover a filling history.

Check mass closure, convergence with smaller timesteps and sensitivity
to wet and dry intervals. Keep the steady-state lake results as a
reference until a transient model has a defensible starting inventory.

### 3. Material-dependent erosion and follow-up work

1. **Bedrock and erosion implemented.** [A1 and A2](#phase-a-geological-diversity)
   cover the static material map, incision, slope stability and contact
   diffusion. [The erosion review](#uplift-and-coastal-review) covers
   elevation clipping and coastal erosion. Check island and shelf geometry
   separately from erosion.
2. **Rainfall and ocean feedback implemented.** See the
   [fixed surfaces and release comparisons](#rainfall-and-ocean-feedback).
   [Cold-world pack storage](#cold-world-pack-storage) now has a
   conductive starting estimate. Check the cost of refreshing circulation
   before adding a separate sea surface temperature or deeper circulation.
3. **Planetary inputs.** [B1 and B2](#phase-b-planetary-physics) now drive
   climate from gravity and pressure. B3 adds uniform ocean salinity.
   For inventory-driven generation, hold crust fixed first. Today
   [crust allocation](../../crates/daena-worldgen/src/tectonics.rs) and
   [sea level](../../crates/daena-worldgen/src/sealevel.rs) both depend on
   the land target. Epochs already have a volume solver.
4. **Epoch correctness.** Independently test the short-offset overshoot
   and long-offset remainder in [history](../../crates/daena-physical/src/history.rs)
   before interpreting ice lag or sea-level changes. Include both signs
   and direct seeks. Keep land ice storage distinct from floating ice.
5. **Coupled processes.** Follow [phase C](#phase-c-interacting-physical-systems)
   once the individual water, material and energy balances are measurable.

Use the [measurement rules](#measurements-and-release-checks) for each
change. Start with the affected units and matched fixtures. Record runtime
and peak memory alongside the physical results. Keep versions unchanged.

## Rainfall and ocean feedback

Baseline `de70ee0` with currents enabled. This pass changes the atmospheric
moisture source and the heat and ice that steer it. No input, source
layout or version changed.

- [Ocean mixing](../../crates/daena-worldgen/src/climate/mixing.rs) uses
  the current solver's connected water components. Previously two equal
  areas of isolated water at 10 and 20 °C in the same band would exchange
  20 W/m² each through the 4 W/m²/K zonal term alone on a 30-day step.
  In the two-sea fixture both background terms together now give less
  than 1e−10 W/m² in either isothermal sea. With a gradient in one sea,
  net power there is below 1e−10 of gross exchange and the other remains
  unaffected. This includes fractional coasts and an isolated wet cell.
- Air can transport heat across land. Current advection and background
  ocean mixing both use the liquid anomaly above the local freezing
  point, originally −1.8 °C. The first
  implementation let subfreezing air over ice pull heat through water.
  That artificially warmed the ice pack. The correction mixes the
  incoming liquid anomaly after current advection, using the local
  thermal response and identical wet-area weights in both directions.
  A band that needs more cooling than zonal exchange provides draws
  from cells in proportion to remaining liquid heat. The ice calculation
  receives exactly the ocean convergence used in the energy step.
  Narrow straits can still connect entire bands.
- [Seasonal steering](../../crates/daena-worldgen/src/climate.rs) first
  uses four seasonal paths centred on equinoxes and solstices. Each
  three-sector group uses the shortest duration to limit travel and the
  longest to bound current heat export. Insolation, ice, temperature
  and water depths retain the actual duration of every sector. The
  published pass corrects all twelve circulation paths together from the
  preceding complete year by the midpoint of seasonal transport, sooner
  when the predictor settles. Short erosion runs use one twelve-sector
  diagnosis. The final solve must compare two years with the same steering.
- Open-water exchange scales with
  `sqrt((|wind − current|² + 3²) / (4² + 3²))` for velocities in m/s.
  The gust and reference speeds are modelling assumptions. Evaporation
  cannot exceed the available vapour deficit, even at maximum precipitation
  scaling. Open leads use saturation over liquid water at or above freezing.
  Condensation uses air temperature. B2 now caps the exponential at
  10% of local column mass. This is a numerical guard. Steam atmospheres,
  independent ocean surface temperatures, evaporative cooling and deep
  overturning are outside the model.

### Fixed continent with currents

Run the [matched diagnostic](../../crates/daena-worldgen/src/climate/feedback.rs)
with `rtk cargo test -p daena-worldgen --locked --offline --lib feedback_study -- --ignored --nocapture`.
At n = 32 the same 100 m continent sits above a 1,000 m ocean. Temperate
uses radius 6,371 km, 24 h rotation and 23.44° tilt. Cold adds −15 °C.
Fast uses 2,000 km, 8 h, 35° and eccentricity 0.1. Slow uses 12,000 km,
72 h, 50° and 0.3. All other inputs use the default planet.

Compare the year used for steering against the published state, weighting
by area and sector duration. Reversals count land winds over 1 m/s in
both states with a negative dot product. The edge is within 8° of the
local moving Hadley boundary. Ice RMS is the local cover difference in
percentage points over water. Coastal heat is mean absolute advective
convergence in W/m² on water touching land. Recompute both currents on
the same published temperatures within each run.

| Surface | Edge reversals % before → after | Elsewhere % | Ice RMS pp | Coastal heat steering / final before → after | Final land to upwind water contrast, open / ice K |
| --- | ---: | ---: | ---: | ---: | ---: |
| Temperate | 0.660 → 0 | 0 → 0 | 10.92 → 2.99 | 1.30 / 1.32 → 1.33 / 1.33 | 3.34 / 10.23 |
| Cold | 0.021 → 0 | 0.007 → 0 | 3.88 → 0.87 | 0 / 0 → 0 / 0 | 7.03 / 7.04 |
| Fast | 0.783 → 0.094 | 0.248 → 0.166 | 3.89 → 0.56 | 1.29 / 1.29 → 1.49 / 1.48 | 6.70 / 11.06 |
| Slow | 0.891 → 0.137 | 0.053 → 0 | 0 → 0 | 1.43 / 1.40 → 1.43 / 1.43 | 8.44 / no ice |

Contrast uses the absolute temperature difference to water 500 km
upwind, split by open and frozen area. With an annual-only predictor
the temperate and fast cases had 0.625% and 0.849% edge reversals.
Using four seasonal phases retains much of the benefit of two full
monthly diagnoses. The original feedback pass had lower temperate ice
RMS (0.70 pp) but mixed air below freezing as water.

A 60-year reference keeps the same correction schedule and disables
early stopping. Temperature changes compare the last two complete years.

| Surface | Published → year 60 peak / RMS change K | Ice volume km³ | Wet area covered % |
| --- | ---: | ---: | ---: |
| Temperate | 0.4025 / 0.0346 → 0.0516 / 0.0034 | 28,885 → 25,766 | 4.53 → 4.04 |
| Cold | 0.1169 / 0.0831 → 0.0209 / 0.0146 | 6,857,464 → 12,367,932 | 97.30 → 98.49 |
| Fast | 0.0107 / 0.0042 → <0.0001 / <0.0001 | 103 → 102 | 0.33 → 0.32 |
| Slow | 0.0062 / 0.0041 → <0.0001 / <0.0001 | 0 → 0 | 0 → 0 |

Cold pack thickness keeps increasing under nearly complete cover.
Temperate ice retreats slowly. A small air temperature residual alone
cannot establish equilibrium. Investigate deep heat supply and pack
storage separately from steering frequency before interpreting volumes
as long-term inventories.

### Rainfall sensitivity

Rain is mm per orbit on land. Polar samples cover 60–70° N. West and
east strips lie within 500 km of the coast at 15–35° absolute latitude.
Interior samples are over 1,000 km inland at those latitudes. The dry
belt sample uses ±5° around the nominal Hadley edge.

| Surface | Polar before → after | West | East | Interior | Dry belt | Final polar at 0.5× / 1.5× eddy speed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Temperate | 217 → 218 | 1,148 → 1,052 | 812 → 801 | 987 → 948 | 900 → 857 | 154 / 284 |
| Cold | 1.3 → 2.5 | 2.3 → 8.0 | 3.6 → 10.9 | 2.8 → 7.0 | 2.5 → 6.7 | 1.9 / 3.4 |
| Fast | 337 → 353 | 2,657 → 2,592 | 1,577 → 1,452 | 1,302 → 1,162 | 1,439 → 1,343 | 226 / 525 |
| Slow | 347 → 340 | 922 → 866 | 2,965 → 2,693 | 631 → 643 | 552 → 573 | 329 / 348 |

Keep the existing 3 m/s peak eddy speed. Increasing it affects polar
moisture and continental interiors very differently across rotations.
At 15–35° N, temperate west/east coastal water has northward winds
−0.60 / −0.98 m/s, currents −0.024 / +0.293 m/s and temperatures
20.78 / 24.17 °C. The cool eastern boundary of the ocean lies off the
continent's west coast. The slow world's weak temperature contrast
(25.97 / 25.95 °C) still accompanies strong rainfall asymmetry.
Setting only the water velocity in evaporation to zero changes temperate
east coast rain from 801.0 to 803.1 mm. Most of the change involves
wind exposure and the thermal and circulation response.

### Regenerated worlds and runtime

Matched release CLI, six threads, no layers. Seed 7 at n = 256 except
Earthlike seed 5 at n = 512 and 1024. The two-year orbit uses stellar
mass 0.25 and eccentricity 0.3. Rain is mm per orbit. The following
changes include the effect of rainfall on erosion and drainage.

| World | Global rain | Land rain | Midlatitude land | Mean ice volume km³ | Peak temperature change K |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earthlike | 1,066.5 → 1,040.3 | 640.7 → 598.9 | 552.9 → 521.0 | 18,908 → 72,414 | 0.13 → 0.43 |
| Desert | 460.3 → 447.2 | 243.6 → 246.5 | 251.7 → 252.4 | 802 → 1,158 | 0.10 → 0.27 |
| Frozen | 694.4 → 723.8 | 349.8 → 372.9 | 235.4 → 263.9 | 136,887 → 436,287 | 0.16 → 0.36 |
| Two-year orbit | 4,454.6 → 4,431.6 | 3,553.6 → 3,534.2 | 2,836.2 → 2,737.5 | 1,668 → 1,950 | 0.02 → 0.02 |
| Earthlike 512 | 982.6 → 965.0 | 775.4 → 743.1 | 639.4 → 646.1 | 7,520 → 27,758 | 0.17 → 0.55 |
| Earthlike 1024 | 985.0 → 966.7 | 779.3 → 744.5 | 659.9 → 682.5 | 7,563 → 29,196 | 0.20 → 0.58 |
| Hothouse | 2,050.2 → 2,021.7 | 1,448.2 → 1,359.1 | 1,386.3 → 1,317.3 | 14 → 27 | 0.01 → 0.02 |
| Archipelago | 1,572.9 → 1,571.6 | 1,153.2 → 1,168.0 | 1,903.6 → 2,001.5 | 140 → 223 | 0.02 → 0.02 |

The larger ice inventories and higher local temperature residuals on
some surfaces warrant follow-up. The Earthlike seed 7 ice-free desert
share rose from 23% to 32%, while seed 5 at 512 moved from 9% to 10%.
Check more coast geometries before changing a global coefficient.

The table gives medians of three runs per build. Each sequence is
`de70ee0` → initial feedback implementation → reviewed implementation.
The first two builds alternated in the initial comparison. The final
build ran separately after the memory change. Small differences can
reflect machine load.

| World | Coarse climate ms | Downscale ms | Total generation ms | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 186.6 → 220.1 → 199.6 | 29.7 → 29.6 → 25.6 | 756.4 → 790.1 → 752.1 | 121.0 → 121.4 → 116.7 |
| Desert | 159.5 → 215.8 → 182.1 | 32.3 → 31.8 → 28.9 | 870.3 → 919.0 → 870.6 | 123.8 → 122.2 → 117.5 |
| Frozen | 224.8 → 251.5 → 216.7 | 29.5 → 29.3 → 26.5 | 832.6 → 837.0 → 790.0 | 121.3 → 121.2 → 116.4 |
| Two-year orbit | 137.9 → 190.6 → 155.5 | 30.0 → 29.7 → 25.5 | 712.2 → 758.2 → 733.0 | 120.9 → 122.4 → 118.0 |
| Earthlike 512 | 199.6 → 233.1 → 185.0 | 116.8 → 116.7 → 99.4 | 1,182.0 → 1,223.6 → 1,129.4 | 269.0 → 266.2 → 263.6 |
| Earthlike 1024 | 217.5 → 265.7 → 234.4 | 475.9 → 487.4 → 441.5 | 2,730.4 → 2,760.3 → 2,696.2 | 913.1 → 918.9 → 887.0 |
| Hothouse | 132.5 → 173.9 → 147.0 | 29.1 → 29.6 → 25.6 | 717.8 → 775.7 → 742.2 | 117.5 → 118.4 → 116.8 |
| Archipelago | 128.0 → 159.6 → 140.0 | 27.6 → 27.3 → 23.4 | 640.4 → 671.0 → 652.2 | 118.6 → 123.6 → 115.4 |

A further four alternating pairs against `de70ee0` gave median total
times of 748.5 → 743.8 ms for Hothouse and 724.3 → 720.3 ms for the
two-year orbit. Both ranges overlapped. Their coarse climate stages
still rose by 5.7 and 7.4 ms respectively. Across the eight settings
the reviewed build reduced total generation time and peak memory
relative to the first feedback implementation. The correction still
costs time on rapidly settling climates.

The reviewed pass reuses seam neighbourhoods across wind solves, bounds
the cost of the first steering estimate and uses chart slope lookups
to trace wind paths. Both ends of each maritime link read the same
single-precision coefficient. Heat sums use double precision. Nested
grids share exact cell-centre coordinates, and fixed-order area totals
are collected while writing the fine climate fields.

Peak memory occurred after publishing the full climate. The volcanic
hazard traversal now stores the maximum directly in output bytes and
uses 16-bit visitation stamps with a clear on wrap. Quantization
preserves the ordering of the contributions. Before and after that
storage change the elevation, climate, hydrology, biome and hazard
hashes matched for all eight settings.

## Cold-world pack storage

At `78233f8`, even oceans that stayed below freezing all year started
with at most 0.5 m of ice. Once the liquid anomaly disappeared there was
no deep heat supply. Conduction could keep adding ice for centuries
while the surface temperature and covered area appeared nearly steady.

The [ice balance](../../crates/daena-worldgen/src/climate/sea_ice.rs)
now assumes a seafloor flux of 0.08 W/m² of ocean, the reference value
in [Warren et al. (2002)](https://doi.org/10.1029/2001JC001123).
This is a terrestrial prior shared across worlds until interior heating
has an independent input. The ocean receives the flux once. Its covered
share heats the base of the ice, alongside the insulated fraction of
positive ocean heat convergence. The monthly latent heat equation still
uses the change in mass after transport.

The published pass waits for a complete orbit with seasonal currents
before estimating slow storage. It revisits the estimate midway through
the intermediate circulation if still running. Short erosion passes
have only an annual-wind predictor before their final circulation.
All estimates use actual sector durations and corrected air temperatures.
Ice must survive both transport and the heat step every month. Require
both net local freezing and a growing inventory over the orbit.

```text
A = Σ dt κ max(Tf − T, 0)
growth = Σ (h_after_heat − h_after_transport)
M = Σ dt [basal heat at full cover + H max(T − Tf, 0)]
loss = M + ρ L max(growth − Δh, 0)
h_balance = A / loss − κ / H
```

Here κ is ice conductivity, H the air transfer coefficient and Δh the
total thickness change over the orbit. The difference between growth
and Δh measures net export independently of phase changes. Imports
cannot erase melt or justify seeding ice in a locally melting cell.
Leave up to 20 orbits of losses for the seasonal solver to resolve.
Only increase the starting inventory, bounded by the local
water mass. This prevents the estimate from replacing ordinary seasonal
ice with thick ice. The initialization adds no latent heat pulse. The
final circulation years use ordinary transport and thermodynamics.

### Ice drift on fixed terrain

Orbital mean volume in km³ at publication and year 200. References
disable early stopping and retain the production steering schedule.
The four synthetic surfaces use the same continent as the
[rainfall study](#rainfall-and-ocean-feedback). For the three seed 7
surfaces, both solvers used the original elevations and ocean mask
at n = 256. The temperature columns give the largest and area-weighted
RMS same-month changes in K at publication.

| Surface | Previous volume | New volume | Previous peak / RMS | New peak / RMS |
| --- | ---: | ---: | ---: | ---: |
| Cold | 6,857,464 → 23,106,876 | 393,710,352 → 393,722,134 | 0.1169 / 0.0831 | 0.0039 / 0.0001 |
| Temperate | 28,885 → 25,141 | 25,652 → 22,598 | 0.4025 / 0.0346 | 0.4089 / 0.0358 |
| Fast | 103 → 102 | 101 → 100 | 0.0107 / 0.0042 | 0.0107 / 0.0042 |
| Slow | 0 → 0 | 0 → 0 | 0.0062 / 0.0041 | 0.0062 / 0.0041 |
| Frozen | 436,287 → 1,071,600 | 2,371,876 → 2,461,549 | 0.3552 / 0.0181 | 0.5377 / 0.0133 |
| Earthlike | 72,414 → 74,886 | 69,619 → 70,489 | 0.4333 / 0.0185 | 0.4313 / 0.0183 |
| Shattered | 933 → 985 | 921 → 968 | 0.1353 / 0.0027 | 0.1350 / 0.0027 |

The cold surface published at year 14 instead of 20. At year 60 the
old and new volumes were 12,367,932 and 393,713,270 km³. This ocean has
1 km of water and no summer thaw. Much of it can now freeze to the bed.
The estimate describes an established cold climate. It cannot predict
how long freezing took. The model has no deep circulation, ice dynamics
for kilometre-thick sheets, snow insulation or light penetration into
the ice. Residuals in air temperature alone still cannot establish
storage equilibrium.

The short- and long-orbit test compares each cell and month with
year 80, weighting by area and time and summing absolute changes.
The change stayed below 1% of the published volume at 0.5 and 2 AU
with eccentricity 0.2 and luminosity scaled to maintain the same
irradiance at the semimajor axis. The short orbit also ran with a
2,000 km radius, 8-hour rotation and 35° tilt. The long orbit also
ran with a 12,000 km radius, 72-hour rotation and 50° tilt.

### Regeneration and cost of pack initialization

The first implementation estimated persistent ice before diagnosing
seasonal currents and could mistake ice imported by drift for local
growth. On fixed Frozen 7, correcting those assumptions changed the
volume increase from 3.1% to 3.8%. On the completely cold ocean it
fell from 0.014% to 0.003%. These comparisons measure numerical drift,
not the accuracy of the absolute inventory.

On regenerated Frozen 7, volume rose from 2,332,336 km³ to 2,422,939
by year 200 (+3.9%). The peak same-month temperature change at publication
fell from 0.639 K in the first implementation to 0.146 K after review.
The peak at year 200 was 0.0013 K.

Shattered 7 remains sensitive to geography. The first regenerated
surface gained ice from 5,881 to 22,281 km³. The previous solver on
that same terrain gave 6,147 → 23,372 km³. After review, regeneration
gave 6,027 → 22,241 km³ and mean cover rose from 2.18 to 2.83 million
km². Follow the late expansion of these fronts separately. The
perennial estimate cannot initialize ice that forms after the predictor.

Five alternating runs per build with six threads, release CLI, no
layers, medians from the CLI and macOS `time -l`. All are n = 256
seed 7 except Earthlike 5 at n = 512. The long orbit uses 0.25 solar
masses and eccentricity 0.3. Values compare `78233f8` with the new
solver, including regeneration.

| World | Published km³ | Coarse climate ms | Total ms | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 72,414 → 70,285 | 191.9 → 195.8 | 760.7 → 754.3 | 118.1 → 117.3 |
| Frozen | 436,287 → 2,332,336 | 214.2 → 213.2 | 800.4 → 807.1 | 118.0 → 117.9 |
| Desert | 1,158 → 1,231 | 177.3 → 175.4 | 887.0 → 874.6 | 118.7 → 119.7 |
| Long orbit | 1,950 → 1,891 | 147.6 → 150.2 | 710.0 → 709.6 | 117.8 → 116.5 |
| Earthlike 5 | 27,758 → 25,328 | 188.9 → 199.3 | 1,139.5 → 1,157.6 | 260.9 → 262.6 |

The first comparison showed increases across all five cases. After
review, total time ranged from −1.4% to +1.6% and peak RSS from −1.3
to +1.7 MiB. Individual run ranges overlap. Repeating the two slower
cases brought the sample to ten runs per build for each. Frozen
measured 804.1 → 805.5 ms and 118.6 → 117.3 MiB. Earthlike 5 measured
1,163.8 → 1,158.3 ms and 259.1 → 260.7 MiB. The latter still showed
a small increase in median peak memory.

The solver now limits ice-albedo work to the affected neighbourhoods
when cover is sparse. It reuses the circulation seam geometry and row
offsets, defers monthly snow storage, and releases the older temperature
year and ice budgets before constructing the final circulation. No
additional years, persistent fields or source bytes are required.

## Shattered regional ice expansion

On `1c031cd`, Shattered seed 7 at n = 256 gains 16,215 km³ of ice
between publication at orbit 20 and orbit 200. **One northern sea
accounts for 91% of that gain. The direction of change reverses when
the solver takes shorter steps.** Extending the monthly solve alone
would reinforce a result that depends on the timestep.

The [opt-in study](../../crates/daena-worldgen/src/climate/regional_ice.rs)
generates one surface, ranks connected seas by volume gain and follows
the same cells in every comparison. Run it separately from routine tests.

```sh
rtk cargo test --locked --offline -p daena-worldgen --lib shattered_regional_ice -- --ignored --nocapture --test-threads=1
```

### Where ice grows

The leading sea spans 97 climate cells from 59.32° to 77.13° N,
roughly 140° to 68° W. Its wet area is 1.600 million km². A separate
flood of submerged ocean cells sharing fine-grid edges placed this
sea in a 1.752 million km² body disconnected from the main ocean.
Closing split coastal cells reduces its resolved area but does not
explain the isolation. A diagonal touch alone carries no heat or ice.

At orbit 20 the sea already has 849,707 km² of ice. Across the world,
cells that retained some ice every month at orbit 20 account for
about 85% of the subsequent volume increase. Virtually all the rest
comes from cells that already froze seasonally. Only five previously
ice-free cells acquire ice, together contributing less than 0.1 km³.
The change is mainly thickening and the closing of open water between
floes. In this sea, extent above 15% cover in every month grows from
736,287 to 1,507,724 km².

### Matched interventions after orbit 20

Every branch reproduced the control's drift record through publication.
Refinement divides each sector's physical duration into equal steps
and updates heat, snow and ice each step. The stellar forcing and
steering plans stay fixed within a sector. All runs sample the same
twelve sector endpoints and weight them by wet area and orbital duration.
The last column is one six-thread test-profile coarse climate run
through orbit 200, excluding terrain generation.

| Treatment | Regional ice km² | Regional km³ | Global km³ | Seconds |
| --- | ---: | ---: | ---: | ---: |
| Starting point, orbit 20 | 849,707 | 3,178 | 6,027 | — |
| Monthly control | 1,439,574 | 17,937 | 22,241 | 1.27 |
| Hold regional albedo input at orbit 20 | 886,305 | 4,839 | 8,393 | 1.36 |
| Two steps per sector | 707,369 | 2,246 | 4,396 | 2.10 |
| Four steps per sector | 671,636 | 1,668 | 3,584 | 3.97 |
| Eight steps per sector | 647,818 | 1,396 | 3,255 | 9.20 |

Replaying the regional post-transport cover only for reflected sunlight
removes 94% of the regional area gain and 89% of the volume gain.
Insulation, latent heat, drift and the surrounding seas still respond
to live ice. This identifies ice-albedo feedback as a strong amplifier.
It does not establish which term first introduces the timestep bias.

In separate one-off controls, refreshing steering at orbits 21, 41,
61 and 121 left 16,934 km³ in the sea at orbit 200. Disabling drift
after orbit 20 gave 20,342 km³. Omitting the perennial estimate from
the outset gave 17,936 km³. Two heat steps with one full drift step
per sector after orbit 20 still gave 2,213 km³. None of the first
three changes produced the reversal seen with shorter heat steps.

### Implications for publication

With two steps from the start, regional volume rose from 1,955 to
2,181 km³ between orbits 20 and 200. Four steps gave 1,565 to
1,643 km³. The corresponding global increases were 8.0% and 2.4%,
compared with 269% in the control. The refined integrations agree
on the absence of a large late expansion but still differ on thickness.
Even four to eight steps after orbit 20 reduce final regional volume
by another 16%.

## Improving freeze and thaw integration

**Planned.** Production still takes one heat step per orbital sector.
The [Shattered study](#shattered-regional-ice-expansion) shows that the
step length can reverse the trend in regional ice volume. The first question
is where the coarse and refined energy budgets begin to diverge.

1. **Locate the first error.** Reuse the fixed Shattered 7 surface at
   n = 256 and the common state at orbit 20. Compare one, two, four and
   eight steps per sector with the same steering, elapsed time and
   incident solar energy. In cells that start freezing or finish melting,
   record the timing of the transition and integrate absorbed sunlight,
   outgoing heat, ocean exchange, basal heat and latent heat separately.
   Compare temperatures and thickness at matching sector boundaries.
   Vary the timing of radiation, heat exchange and ice transport one at
   a time to separate the initial error from later albedo feedback.
2. **Test a cheaper correction.** Compare splitting a step at the predicted
   onset of freezing or exhaustion of ice with estimating mean reflective
   cover over the step. Keep albedo interactive. Account for latent heat
   only on local freezing and melting after transport, apply basal heat
   over the actual elapsed time and return any energy left after complete
   melt to the water. Respect the depth limit. If neighbours use different
   steps, their integrated heat and ice transfers must still cancel across
   each shared edge. Prevent transport across disconnected seas and drift
   of grounded ice.
3. **Establish convergence.** Repeat from initialization and from orbit 20
   through orbit 200. Refine beyond eight steps where the last two runs
   still disagree materially. Use successive refinements to set tolerances
   for regional and global volume, ice area, perennial extent at 15% cover,
   transition timing, peak and area-weighted RMS temperature errors, and
   energy and mass residuals. A smaller global drift alone can hide
   compensating regional errors.
4. **Check other worlds and cost.** Start with focused freeze, complete
   melt and mixed coastal cells. Repeat on other fragmented coasts, warm
   open water, seasonal ice and fully frozen oceans across short and long
   years, eccentricity, tilt, rotation and radius. Compare fixed surfaces
   first, then regenerated worlds. Keep monthly outputs and measure the
   erosion and publication passes separately against the monthly control.
   Apply the [release checks](#measurements-and-release-checks) for elapsed
   time, peak memory, cancellation, worker counts and reconstruction
   before adopting a production schedule.

## Planetary water, tectonic boundaries and coasts

Baseline `0e87a8d`. The terrain changes apply to ordinary generation.
The water experiment is opt-in. Keep the current product inputs, presets
and source versions. Reproduce the comparisons from the workspace root with

```sh
rtk cargo run --release --locked --offline -p daena-worldgen --example realism -- margins 256 7
rtk cargo run --release --locked --offline -p daena-worldgen --example realism -- earthlike 5 256
rtk cargo run --release --locked --offline -p daena-worldgen --bin worldgen -- --n 256 --seed 7 --preset earthlike --threads 6 --water-m3 1500000000000000000 --layers none --out /tmp/daena-water
```

### Fixed water inventory

[`generate_with_water_inventory`](../../crates/daena-worldgen/src/lib.rs)
takes cubic metres as a separate input. Save that value with the settings
to repeat a generation. The default solver still targets exposed land.
In inventory runs the land setting determines the area of continental
cores. The same water volume controls both erosion climate passes, their
downscaled surface water and the final sea level. This allows the sea to
recede below the original rock datum. The published surface retains the
usual zero at sea level and reconstructs from canonical millimetres.

The [solver](../../crates/daena-worldgen/src/sealevel.rs) integrates
`area × max(level − bed, 0)` across the cube sphere. Start at the
area-weighted mean bed height plus the global equivalent water depth.
Dividing excess volume by wet area lowers the level until the next change
is under 0.01 mm. The solve uses constant extra storage. Final elevations
still have millimetre rounding and floating-point limits. A dry world or
one with less than half a millimetre at the deepest point has no ocean
cells after rounding.

The [fixed-bed sweep](../../crates/daena-worldgen/src/tests/e2.rs)
checks inundation from empty to fully submerged, including equal-height
terraces, a deep pit and radii of 1,000, 6,371 and 20,000 km. Water never
retreated as the inventory increased. The generated test also compares
one and four workers and reconstructs the flooded terrain.

All runs below use seed 7 at n = 256 and radius 6,371 km. The first
two columns show the global equivalent depth in metres implied by the
same preset land target before and after the terrain changes. The last
two use a common inventory of 1.5 × 10¹⁸ m³ (about 2,941 m) on the new
terrain. Land here means area strictly above sea level. The signed
residual is achieved minus requested capacity divided by planet area.

| Preset | Before m | After m | Land at common volume | Residual mm |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 3,055 | 3,203 | 31.90% | −0.009 |
| Frozen | 2,925 | 3,064 | 34.56% | −0.012 |
| Hothouse | 3,195 | 3,383 | 28.01% | +0.143 |
| Desert | 1,639 | 1,794 | 10.04% | −0.007 |
| Archipelago | 3,641 | 3,703 | 13.65% | +0.097 |
| Water world | 4,492 | 4,386 | 4.25% | +0.102 |
| Pangea | 3,098 | 3,268 | 32.11% | +0.125 |
| Shattered | 2,449 | 2,543 | 21.57% | +0.042 |

This is the epoch model's **all-cell capacity**. The ocean flood still
excludes isolated depressions, so some of that capacity can be dry or
occupied by lakes. For example, Frozen retained 461 disconnected cells
at or below sea level. The CLI reports `reference_capacity_m3` separately
from connected ocean and settled lake volumes. Positive
`ocean_and_lakes_minus_target_km3` means these two stores exceed the
target. For the common volume above, the largest excess was about
426,200 km³ on Hothouse (0.028%). A sparse ocean can do much worse.
Earthlike 7 at n = 64 and 10¹² m³ has a 1,000 km³ target but predicts
24.81 million km³ of equilibrium lakes. Even a small inflow can fill a
cold basin over unlimited time. A closed planetary budget needs finite
[filling times](#open-investigation--basin-geometry-sediment-infill-and-filling-times),
exchange with the ocean, ice storage and atmospheric water.

At zero inventory, half-saturation initialization previously left
0.239 mm of precipitation per orbit and 17 river segments on Earthlike
7 at n = 64. Starting with an empty column and requiring positive water
depth removes rain, lakes and rivers on all five dry checks (Earthlike,
Frozen, Hothouse, Desert and Water world). Land recycling cannot exceed
65% of recent rain or potential evaporation even at 4× precipitation.
Local runoff draws on liquid precipitation and melted seasonal snow.
Positive snow balance supplies downhill ice. A cell with a negative
balance melts the smaller of its remaining melt capacity and the volume
of ice actually received. Only the surviving ice continues downhill
as ice. The erosion pass uses this melt in stream power and in the
pre-cut catchment budget. Published drainage repeats the calculation on
the final flood receivers before settling lakes. These routes can differ.
The approximation assumes steady transport within one orbit and has
no multi-year glacier reservoir. The CLI reports the additional liquid
supply as `glacier_melt_km3_per_orbit`. At the common volume it was
803 km³ for Earthlike, 3,055 km³ for Frozen and zero for Hothouse.

Before precipitation is available, the snow albedo model limits land
cover using ocean area and depth, nominal evaporation over one cover
half-life and a 10 mm water-equivalent reflective layer. This is a
global supply estimate. It does not locate individual snow storms.
On Earthlike 7 at n = 64 the dry and 10¹² m³ temperatures now differ
by 1.7 K. Previously a tiny ocean could trigger near-global snow cover.

The erosion domain and its base level also remain fixed. An exposed
abyssal plain has no history of subaerial incision. Separate the supply
of continental crust from the land setting before proposing a product
control. Very large wet planets can exceed the existing u64 m³ range.

### Boundary geometry and coastal response

[Tectonics](../../crates/daena-worldgen/src/tectonics.rs) adds regional
bends to the weighted plate partition. Their scale is at most 350 km
or 12% of planet radius. When that scale spans fewer than six cells,
the warp weakens and its wavelength increases. Boundary contacts use
edge neighbours across cube corners. Continental cores move 30% of the
way toward their unwarped plate site, capped at 30% of core radius.
The outlines can cross plate boundaries. Changing the plate count alone
now moves continental cores on the Archipelago test.

The previous six percentage point allowance for submerged crust is now
an estimate from the perimeter of the provisional continental mask.
Count exposed edges, approximate their lengths with the square root of
cell area and apply π/4 for grid orientation. A nominal 125 km band
sets the extra crust area, capped at a quarter of the remaining sphere.
The ranked crust field distributes that area. Near plate boundaries,
the offshore slope narrows from 200 to 80 km and the inland rise from
400 to 140 km. These are model parameters. Distance to a boundary is
only a proxy for activity and sediment supply remains unmodelled.

The [realism example](../../crates/daena-worldgen/examples/realism.rs)
counts boundary cells at the same resolution as a proxy for trace
length. Shelf width is the mean grid distance to water at least 200 m
deep from coastal ocean cells adjoining continental land. Near means
within 250 km of a plate boundary. Far includes the remaining continental
coasts. Enclosed bays and straits can produce long paths. One grid step
is about 39 km. Each pair below compares the default land-target runs.

| Preset | Boundary cells | Near km | Far km | Shallow share of ocean |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 7,724 → 7,981 | 503 → 240 | 816 → 411 | 8.8 → 4.0% |
| Frozen | 7,724 → 7,981 | 220 → 117 | 616 → 349 | 8.8 → 4.1% |
| Hothouse | 7,724 → 7,981 | 402 → 227 | 878 → 391 | 8.6 → 3.6% |
| Desert | 7,724 → 7,981 | 166 → 125 | 790 → 439 | 14.7 → 5.8% |
| Archipelago | 11,347 → 11,749 | 282 → 144 | 689 → 418 | 7.5 → 3.3% |
| Water world | 9,238 → 9,561 | 61 → 362 | 75 → 243 | 1.4 → 1.3% |
| Pangea | 5,971 → 6,167 | 543 → 100 | 1,076 → 357 | 8.6 → 2.9% |
| Shattered | 13,293 → 13,713 | 357 → 313 | 612 → 472 | 10.3 → 5.4% |

Small islands cover 10,000 to <100,000 km² and large islands cover
100,000 to <3 million km². The rift column measures the longest connected
subsiding continental trough. Highland share includes land above 1,000 m.

| Preset | Small islands | Large islands | Rift km | Highland share |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 7 → 4 | 0 → 0 | 523 → 500 | 21.1 → 24.4% |
| Frozen | 6 → 5 | 0 → 0 | 523 → 507 | 28.7 → 28.9% |
| Hothouse | 12 → 9 | 0 → 0 | 483 → 500 | 12.9 → 11.4% |
| Desert | 12 → 2 | 1 → 1 | 901 → 630 | 49.3 → 52.2% |
| Archipelago | 17 → 45 | 0 → 0 | 551 → 397 | 19.5 → 13.1% |
| Water world | 12 → 22 | 6 → 5 | 178 → 136 | 22.3 → 9.2% |
| Pangea | 8 → 4 | 0 → 1 | 534 → 555 | 26.5 → 34.8% |
| Shattered | 36 → 60 | 3 → 0 | 588 → 588 | 32.2 → 35.7% |

These shifts vary with the world. Water world reverses the near/far
width difference. Shattered loses its three large islands while gaining
small ones. No island quotas or new volcanic platforms were added.
Earthlike 7's longest qualifying rift lake shrank from 740 to 551 km,
but its elongation range fell from 7.4–10.1 to 1.3–5.8. Earthlike 5
went from zero to five qualifying rift lakes, the longest 323 km.
Its largest lake overall grew from 2.54 to 2.81 million km² even as
lake share fell from 6.6% to 5.1%. Investigate interior sills and
basin geometry before interpreting those outlines.

Moving the shelf break half a cell offshore in a trial removed shallow
water from coarse cells wider than the slope. At n = 64 the Frozen
and Earthlike temperature difference fell below the existing 8 K
preset check. Retaining the first offshore cell at the shelf break
restored the contrast. Resolving the slope within a cell remains open.

The revised boundaries also exposed a sampling problem in the existing
earthquake belts. At n = 512, two adjacent high-rate cells had a density
ratio of 2.617, exceeding the smoothness check of 2.6. The tectonic grid
has a nominal 39 km cell at this radius and the narrowest belt has
a 40 km Gaussian width. Approximate cell averaging by adding the cell
footprint variance to the Gaussian variance on each axis. The resulting
squared width is the physical squared width plus cell size squared
divided by six. Use it for the kernel, cutoff and normalization.
The smoothness, rate calibration and resolution checks pass. On
Earthlike 7 at n = 256, revised plate geometry raised the estimated
annual M ≥ 5 rate from 1,500.0 to 1,537.5. Cell averaging alone gave
1,537.4. Normalizing the sampled density to the integrated contact
rate gives 1,541.6. At both 1,000 and 20,000 km radius the integral
including the 2% background agrees with the sources to one part per
million. The physical rate coefficients stay fixed.

### Generation cost with revised margins

Alternating release CLI runs on macOS with six workers and no layers.
Each pair gives medians for `0e87a8d` and the land-target generator
before routing glacier melt. The timing columns use the CLI report. Peak RSS comes from
`time -l`. Earthlike 7 at n = 256 has seven runs per build to check a
small initial slowdown. The other land targets have three per build.

| Preset, seed, n | Tectonics ms | Final sea level ms | Generation ms | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7, 256 | 130 → 125 | 5.3 → 4.8 | 744 → 737 | 119.3 → 117.1 |
| Shattered 7, 256 | 172 → 145 | 5.6 → 4.8 | 822 → 811 | 120.1 → 117.3 |
| Earthlike 5, 512 | 134 → 127 | 21.9 → 19.2 | 1,144 → 1,094 | 258.4 → 249.3 |
| Earthlike 7, 1024 | 131 → 127 | 92.1 → 73.1 | 2,670 → 2,605 | 894.5 → 842.0 |

For the experimental path the baseline is the initial implementation
before review. Earthlike 7 with zero inventory at n = 512 fell from
1,075 to 885 ms and 284.0 to 255.5 MiB over three pairs. At n = 1024
with 1.63 × 10¹⁸ m³, seven pairs gave 2,555 to 2,550 ms and 841.3 to
838.4 MiB. The latter differences are within run-to-run variation.
The largest observed cancellation gaps at n = 512 were 52 ms during
generation and 26 ms during reconstruction against a 100 ms budget.

After routing glacier melt, repeat the comparison against `0e87a8d`
with the same release settings. The ice and water passes reuse
existing discharge and drainage storage. The optimized erosion pass
reproduced the field hashes from the first melt implementation in
all three cases.

| Preset, seed, n | Runs per build | Melt km³ per orbit | Generation ms | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7, 256 | 5 | 270 | 767 → 747 | 118.2 → 113.6 |
| Frozen 7, 256 | 3 | 2,565 | 791 → 779 | 118.6 → 116.7 |
| Earthlike 7, 1024 | 3 | 969 | 2,653 → 2,545 | 892.4 → 836.9 |

The melt total is sensitive to resolution. Finer terrain changes the
accumulation area, available downhill paths and the locations where
ice reaches water. Check the balance on a fixed bed at multiple
resolutions before using the totals for long-term ice storage.

The first terrain pass pushed a smaller Earthlike erosion domain below
the parallel threshold at n = 256. One matched generation spent 124 ms
on that level. Starting parallel work at six 16,384-cell chunks instead
of eight brought it to 76 ms with matching field hashes. The plate
search rejects distant sites using a chord bound before evaluating the
exact angle. In that version the connectivity flood and crust construction ran together.
The land-target solve selects weighted height bins in three passes and
resolves terraces in descending cell order. Its 16 KiB histogram replaces
a 24 MiB cell index at n = 1024. The inventory solver uses repeated
area sums in place of sorting.
Reporting the canonical inventory also avoids a second elevation buffer.
These figures include changed geography and subsequent climate work and
measure generation only. The extra inventory report follows the CLI timer.

## Tectonic boundary geometry and geological history

Baseline `5a21981`. The experiment reconstructs an earlier continental
pattern from today's plate geometry. It changes generation and the
terrain reproduced from a seed. Epochs still use fixed tectonics.

### Contacts and motion

Each plate is connected through shared edges. At a junction each
boundary cell chooses the other plate sharing the most edges and then
the closest neighbouring centre. The normal at the edge midpoint
uses area-weighted centroids of the two plates in overlapping local
stencils. Both velocities are evaluated at that same midpoint.
After the 250 km along-boundary average, opposite records of the same
edge agree on opening, closing and shear. Collision, rift, transform,
trench and volcanic arc fields propagate on the plate that holds their
source. Arc uplift, exposed rock and eruptive sources share the
overriding contact's axis and width. A cell still represents only
one contact. Junctions can have additional unrecorded edges.

With fixed Euler poles, rotate the sites and sample positions back
five million years. Sample the ancestral continental pattern, basement
relief, old belts and lithology variation at those positions. Relative
motion offsets material across contacts while the present partition
stays fixed. The crust area ranking and margin allowance still apply.
The reconstruction does not close a crustal mass budget, resolve
individual terranes or simulate plate births, mergers and changing poles.

Treat plumes as stationary. Older centres move with the host plate,
as in the [USGS explanation of volcanic trails](https://www.usgs.gov/observatories/hvo/evolution-hawaiian-volcanoes).
Sample every six million years, stopping at the first detected exit
from the host plate. Within a trail take the strongest local contribution
so slow motion cannot stack overlapping volcanoes indefinitely. Older
centres leave fading relief on the host plate. Only the current plume
drives dome uplift and contributes a volcanic source, consistent with
the [USGS description of a migrating volcanic chain](https://www.usgs.gov/geology-and-ecology-of-national-parks/geology-hawaii-volcanoes).
The age interval and the five-million-year reconstruction are model choices.

For oceanic crust, average half the positive opening speed along each
connected basin's ridges, weighted by estimated segment length. Separate
basins on one plate cannot exchange rates across continental crust or
a corner contact. Use distance to a ridge through connected oceanic
crust on that plate. At 1,000 km,
full opening speeds of 40 and 80 mm/year imply ages of 50 and 25 Myr.
Apply [square-root cooling subsidence](https://moodle2.units.it/pluginfile.php/571535/mod_forum/attachment/48585/ThePhysicalStateLithosphere.pdf#page=22)
until the existing mature floor depth is reached at 100 Myr. The
volcanic exposure window is nominally 12 Myr with local lithology
variation. A basin without a ridge source defaults to mature crust.
This estimates age from present spreading. Distances are shortest
paths, and rates can differ between segments on the same plate.

### Measurements against the previous margins

Run the following in a release build with seed 7. The history example
overrides each preset's activity. The margins example retains it.

```sh
rtk cargo run --release --locked --offline -p daena-worldgen --example realism -- history 256 7
rtk cargo run --release --locked --offline -p daena-worldgen --example realism -- margins 256 7
```

At unit activity, count opposing records once per mutual edge.
Mixed records place continental and oceanic crust on opposite sides.
The last columns give mean depth in metres at 0.5×, 1× and 2× activity
for oceanic cells 500–1,000 km from a ridge and more than 250 km from
the crust edge. Depth is measured before erosion and sea-level shifts.
The sampled areas change as the continental pattern moves.

| Layout | Conflicting pairs | Mixed records | Previous depths | Revised depths |
| --- | ---: | ---: | ---: | ---: |
| Earthlike | 36 → 0 | 59 → 387 | 4,027 / 4,017 / 4,005 | 4,764 / 4,136 / 3,673 |
| Archipelago | 32 → 0 | 33 → 450 | 4,022 / 4,011 / 3,999 | 4,909 / 4,299 / 3,798 |
| Shattered | 29 → 0 | 82 → 930 | 4,014 / 3,997 / 3,983 | 4,896 / 4,250 / 3,769 |
| Pangea | 18 → 0 | 47 → 344 | 4,035 / 4,025 / 4,015 | 5,065 / 4,521 / 4,005 |

All 29 trails with a surviving second point across the twelve revised
cases initially followed the host plate. Previously zero of 32 did.
The counts include repeated plume origins across different layouts.
Island outcomes differ. Shattered gained two 100,000–3 million km²
islands while its 10,000–100,000 km² count fell from 60 to 50. Earthlike
went from four to five small islands and retained zero in the larger bin.
Use shared edges to count land bridges, including at cube corners.

### Generation cost

Compare release CLI medians against `5a21981` in rotating order with
`--threads 6 --layers none`. The generation column is the engine's
`total` timer. Peak resident memory comes from macOS `/usr/bin/time -l`
for the whole process. Geography and downstream climate work change
with the reconstruction.

| Preset, seed, n | Runs per build | Tectonics ms | Generation ms | Peak RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7, 256 | 3 | 128.3 → 111.6 | 749 → 735 | 113.3 → 112.5 |
| Shattered 7, 256 | 3 | 143.8 → 121.5 | 760 → 721 | 118.4 → 110.5 |
| Earthlike 5, 512 | 3 | 128.5 → 112.5 | 1,106 → 1,077 | 251.1 → 233.9 |
| Earthlike 7, 1024 | 5 | 126.7 → 111.7 | 2,542 → 2,525 | 840.8 → 825.9 |

An earlier run at n = 1024 showed a 4.5 MiB peak increase. To check
the fix, the five runs at this size also included the pre-review build
(841.3 MiB and 2,521 ms). The revised grid reflects interior edges and
reverses endpoints to share distance entries. Each resolution retains
`n²` floats in place of `4n²`, saving 12 MiB at n = 1024 and nearly
16 MiB across the cached levels through 1024. Border links keep their
own distances. The grid change alone preserved the reported output
hashes across all four cases. The basin, deformation and hotspot
corrections intentionally change the terrain and hazard products.

Plate connectivity now precedes crust construction. The local contact
stencils replace a wider flood, and ridge and crust-edge distances run
in parallel. Seismic density uses batches of six with the original
summation order. When a weighted site is completely hidden there may
be no contacts and the seismic source rate is zero.

The ocean flood marks all submerged external seeds but queues only the
first submerged ring inside the erosion domain. The discharge conversion
skips ocean cells with no inflow and still converts river mouths. These
two optimizations preserved the elevation, climate, hydrology, biome and
hazard hashes in all four cases.

## Recommended experiments

1. **Seasonal transport.** Start with [freeze and thaw integration](#improving-freeze-and-thaw-integration).
   Check sensitivity to interior heating and deep heat redistribution.
   Measure the cost and accuracy of updating only the parts of the
   circulation that still change.
2. **Rainfall.** Repeat the coast and interior comparisons on other basin
   shapes. Check the [orbital rate thresholds](#open-issue--precipitation-thresholds-in-biomes-and-hazards)
   separately in biomes and hazards.
3. **Lakes.** Follow the [basin geometry, sediment infill and filling
   times investigation](#open-investigation--basin-geometry-sediment-infill-and-filling-times).
   Protect deep glacial and tectonic lakes.
4. **Tectonics and coasts.** Repeat the [margin measurements](#boundary-geometry-and-coastal-response)
   across seeds and resolutions. Check Water world's near-boundary
   shelves, Shattered's large islands and rift lake elongation. Separate
   long distances through straits from wide open shelves.
5. **Ice, epochs and planet settings.** Measure the gap between scheduled
   and settled ice area across rotation rates and orbital periods.
   Compare imposed and realised temperature change,
   lagged ice volume and sea level in both playback directions. In
   [history.rs](../../crates/daena-physical/src/history.rs), investigate
   offsets shorter than one integration step and longer than the 4,096-step
   limit. The first can overshoot the requested year and the second can
   collapse the remaining history into one update. Extend the
   [inventory experiment](#fixed-water-inventory) to account for
   disconnected basins, ice and an evolving erosion base level.
   [Epoch limitations](world-engine.md#epochs) also cover plate motion,
   spatial ice loading and slow geological drivers.

For each experiment compare the same seeds before and after, retain the
contrast presets, and run the affected model tests. Before adopting physics
changes verify deterministic generation and reconstruction, cancellation and
the [production budgets](world-engine.md#release-checks).

## Planetary diversity roadmap

**Phases A and B implemented. Phase C is next.**
The phase letters below are local to this roadmap.
The [original engine phases](world-engine.md) retain their historical
meaning. Start with rocky planets, an atmosphere and a water cycle. Defer
airless worlds, methane or magma oceans and arbitrary chemical mixtures.
Atlas, Studio and additional hazards remain outside this work.

To isolate bedrock effects, hold uplift, rainfall and initial relief
fixed and compare valleys and slopes. Apply the same method to planetary
settings before allowing several processes to interact.

### Sequence and dependencies

These are rough engineering estimates for one developer, including
focused tests and measurement. Reassess after each phase, especially if
a new field must survive reconstruction.

| Phase | Deliverable | Estimated effort |
| --- | --- | ---: |
| [A](#phase-a-geological-diversity) | Material-dependent incision and slope stability | 1–2 weeks |
| [B1–B3](#phase-b-planetary-physics) | Gravity, surface pressure and uniform ocean salinity | 2–4 weeks |
| [B4](#b4-river-width-depth-and-flow-velocity) | River width, depth and flow velocity | Implemented |
| [C](#phase-c-interacting-physical-systems) | Weathering, sediment, regional salinity and atmospheric composition | 4–8 weeks |

| Step | Depends on | First independently verifiable result |
| --- | --- | --- |
| A1 Material distribution | Existing tectonics and erosion levels | Reproducible bedrock map |
| A2 Erosion | A1 | Measured response to rock resistance and slope limits |
| B1 Gravity | Existing radius and mean density | One gravity value shared by generation and reconstruction |
| B2 Atmospheric pressure | B1 | Pressure and heat storage respond to gravity and height |
| B3 Ocean properties | Monthly sea ice thickness and latent heat | Salinity changes freezing and mixed-layer storage |
| B4 River hydraulics | B1, routed discharge, terrain and bed material | Width, mean depth and velocity reproduce local discharge |
| C1 Weathering and soil | A2, B2, existing seasonal climate | A bounded mobile surface layer |
| C2 Sediment | C1, B1, [lake balance experiment 3](#recommended-experiments) | Eroded mass reaches deposits or a measured outlet |
| C3 Regional salinity | B3, monthly freshwater fluxes, ocean connectivity | Independent salt budgets for isolated seas |
| C4 Atmospheric composition | B2, validated radiation and moisture baselines | Composition affects heat storage and radiation consistently |
| C5 Coupled validation | C1–C4 | Reproducible worlds under combined changes |

Start phase C with weathering and soil (C1).
C3 can start with prescribed river inflows while C2 is in
progress. Use the final routed inflows for C5. C4 can proceed independently
of the sediment and ocean work.

The original estimates total roughly **7–14 developer-weeks** for A,
B1–B3 and C in sequence. They cover generation, reconstruction and
verification. They exclude B4, new authoring interfaces and geological playback.

### Shared implementation rules

- Record authored causes, units, allowed ranges and defaults. Derive
  dependent quantities once per world or per climate step as appropriate.
  Keep the current presets as controls. Separate physical inputs from
  artistic offsets and report both in diagnostics.
- For each new input, trace the path through
  [planetary configuration](../../crates/daena-physical/src/planetary.rs),
  [settings, snapshot and source codec](../../crates/daena-physical/src/engine.rs)
  and [world generation](../../crates/daena-worldgen/src/lib.rs).
  Include every effective input in the relevant identity and cache keys.
  Check validation, exact round trips and invalidation when one input changes.
  Keep the current versions during this realism pass.
- Decide which fields are transient before adding storage. Rebuild static
  properties from the seed, settings and tectonics. The accepted surface
  stores elevation and reload skips erosion. If a later calculation needs
  the history of a deposit or soil layer, prove it can be reconstructed
  or budget a compact canonical representation before enabling that use.
- Distinguish erosion during generation from [epoch playback](world-engine.md#epochs).
  Epochs start from the accepted reference elevation. Keep bedrock fixed
  across playback and derive seasonal conditions from that epoch's inputs.
  Defer geological evolution across epochs until a separate time model
  can reproduce the same state forwards, backwards and by direct seek.

### Phase A. Geological diversity

**A1. Static material field implemented.** [Tectonics](../../crates/daena-worldgen/src/tectonics.rs)
selects exposed material on the plate grid at `min(n, 256)`. Seeded
spherical noise varies the extent of provinces. Overriding arcs, hotspot
cores and young oceanic ridges favour volcanic rock. Older ocean floors
and subsiding rift axes carry sediment. Continental collision cores and
shields tend to expose basement. Low margins can retain loose sediment
and the remaining continental cover includes sandstone and shale. These
are proxies for initial exposure. Eroded elevation, sea level and climate
do not select rock.

The [material table](../../crates/daena-worldgen/src/material.rs) holds
dimensionless multipliers. IDs are stable and occupy one byte per tectonic
cell. The final surface shares this array and maps finer coordinates to
their parent on demand.

| ID | Material | Incision | Critical slope | Diffusivity |
|---:|---|---:|---:|---:|
| 0 | Crystalline basement | 0.70 | 1.25 | 0.65 |
| 1 | Volcanic rock | 0.95 | 1.10 | 0.85 |
| 2 | Resistant sandstone | 0.85 | 1.00 | 1.00 |
| 3 | Weak shale | 1.25 | 0.80 | 1.35 |
| 4 | Loose sediment | 1.60 | 0.60 | 1.80 |

All five rows are model assumptions. Incision scales the world's stream
power coefficient (default `4.2e−5` in the metre/year model). Fracturing
and cementation can change the ordering. The critical slope scales
rise/run (default 0.35, giving 0.21–0.4375). It approximates unresolved
failure and omits bedding orientation and pore pressure. Diffusivity
scales a numerical smoothing step (default fraction 0.02). Actual creep
would depend on regolith, water and freezing. The numbers have no
empirical confidence intervals. Compare causal responses before tuning
any of them. Exhumation, stratigraphic stacks, evolving sediment cover
and underground karst drainage remain open.

`k_rock` combines the incision factor with `exp(0.18 × lithology noise)`.
Coarser erosion grids take the spherical area mean of all three properties
over the same tectonic children. Finer grids inherit their parent's ID
and coefficient, then apply the existing fine incision detail
`exp(0.25 × detail noise)`. The tectonic hash covers IDs and incision.
Generation and `prepare_surface` use the same sampler. Reload and epoch
playback keep the material fixed without adding bytes to the accepted
source or changing versions.

**A2. Material-dependent erosion implemented.** [Landscape evolution](../../crates/daena-worldgen/src/evolution.rs)
uses `K × k_rock` once in stream power, independently of uplift, effective
runoff and glacier enhancement. The upstream cell's rock limits its
slope to the receiver. For diffusion, each of four reciprocal edges
uses harmonic conductance `2 d_i d_j / (d_i + d_j)` and the old height
difference. Opposite volume transfers divide by the respective cell
areas. Ocean boundaries remain fixed. Edge length divided by centre
distance is approximated by one. For uniform properties and equal cell
areas this reduces to the original four-neighbour mean step. The old
operator lacked area conservation on unequal cells and could skip an
edge at cube corners.

The integrated reference step in m² is
`D dt = min(kappa × mean_area, min_area / max_diffusivity) / 4`.
The fastest material bounds all harmonic contacts, so the sum of the
four neighbour weights cannot exceed one. `kappa` already represents an
iteration. Changing the years per iteration alone leaves this smoothing
fraction unchanged. This limits interpretation as a physical creep rate.

#### Uplift and coastal review

High uplift with little incision repeatedly reached the hard ceiling,
especially in cold and dry collision belts. Applying the ceiling only
after the river solve also let an excessive receiver height propagate
upstream. Keep the authored support height `H = erosion.max_elevation_m`
(default 9,500 m above the erosion datum) and the safety check. Model
resistance to further thickening with a quadratic dependence on the
height fraction. This is a phenomenological load feedback. It does
not derive crustal strength from planetary radius or rescale the
empirical coefficients with surface gravity.

For positive uplift `U` and a positive unconstrained result `b`, set
`a = U dt / (1 + F)` and solve `z + a (z/H)² = b` for the new elevation.
Here `b = (old_height + U dt + F × receiver_height) / (1 + F)` and
`F` includes the material factor exactly once. The positive root is
`b / (0.5 + sqrt(0.25 + (a/H)(b/H)))`. This reduces the uplift term
as topography builds. It leaves zero uplift, subsidence and below-datum
uplift unchanged. Lakes and roots use the same law with `F = 0`.
The prescribed uplift map remains the unloaded rate. A smooth taper
also constrains newly exposed initial heights above half the support
scale and positive roughness above half the remaining headroom.
Inherited relief does not go through the initial-height taper again.

Channel incision and slope failure use the same receiving water level
at lakes and coasts, with the existing −300 m fjord datum for glaciers.
The fixed coastline uses the bank's diffusivity. A submerged substrate
cannot supply a mobile hillslope or justify a through-cut below sea level.
The deep-ocean outlet test now rejects a cut starting only 0.25 m above
sea level. The existing test still accepts overflowing unprotected beds
at 50 and 200 m.

Keep the actual terrain gradient for choosing the downhill neighbour.
Flattening the offshore ring before comparing slopes favoured short
grid directions. In Archipelago seed 7 at `n = 128` it left 87 small
islands, including only 67 with volcanic summits on oceanic crust.
Preserving the gradient gave 98 and 77 respectively. The erosion base
level remains independent of offshore depth.

The CLI records `clamped_cells` for the last iteration of each level
and `clamp_events` across every iteration of that level. Repeated clips
of the same cell count separately. The focused high-activity test
uses seed 7, activity 2 and `n = 64`. Across both erosion levels it
recorded zero clips in all three cases.

| Preset | Radius km | Support m | Highest final domain cell m |
|---|---:|---:|---:|
| Desert | 20,000 | 9,500 | 6,929 |
| Frozen | 6,371 | 6,000 | 5,524 |
| Shattered | 1,000 | 2,500 | 2,369 |

#### Material measurements against `f3a0e7f`

The [focused valley test](../../crates/daena-worldgen/src/tests/material.rs)
uses the same starting valley, zero uplift, unit runoff weight and
10,000-year steps. The reviewed fixture puts a 4 km offshore trench
beside the mouth and measures drops to sea level. Moving the uniform
incision coefficient into global `K` and giving every cell unit properties reproduced the same elevations,
receivers and drainage areas exactly. With diffusion disabled and slope
limits inactive, one step cut 47.74 m into crystalline rock and 62.00 m
into shale at the mouth. Both matched the implicit one-step equation.
Separate steep slopes met the local thresholds.

After four default steps the 12-cell channel stayed strictly downhill
in both contact directions. All four runs drained 43,044 km² at the
mouth with no final pits. Relief measures head elevation above the outlet.

| Lower / upper channel | Relief m | Channel slope p10 / p50 / p90, m/km |
|---|---:|---|
| Crystalline / crystalline | 1,142.5 | 1.16 / 6.12 / 6.86 |
| Shale / shale | 1,094.1 | 0.41 / 5.24 / 7.85 |
| Crystalline / shale | 1,095.6 | 1.16 / 4.98 / 7.14 |
| Shale / crystalline | 1,142.2 | 0.41 / 6.71 / 8.60 |

A cube-corner pulse across mixed rock conserved area-weighted volume
within 1e−7 relative error, including at the stability limit. Flat
contacts stayed flat. Compact and full routing and serial and chunked
basins agreed. The seed 1 world at `n = 64` matched across one and four
threads. Changing the seed changed the material map.

Run `rtk cargo run --release --locked --offline -p daena-worldgen --example realism_materials`
for the following comparisons. The baseline uses the same terrain
statistics without the new material diagnostics. Earthlike seed 7 at
`n = 256` gave these areas and percentages within each setting. The
groups are disjoint in row order. The arc group uses the continental
80–320 km belt and the margin extends 800 km inland.

| Setting | Million km² | Basement % | Volcanic % | Sandstone % | Shale % | Sediment % |
|---|---:|---:|---:|---:|---:|---:|
| Oceanic crust | 331.54 | 0 | 12.8 | 0 | 0 | 87.2 |
| Subsiding continental | 0.25 | 0 | 0 | 0 | 0 | 100 |
| Continental arc | 0.64 | 5.8 | 94.2 | 0 | 0 | 0 |
| Continental margin | 58.44 | 20.0 | 0.1 | 62.5 | 6.5 | 11.0 |
| Continental interior | 119.20 | 78.0 | 0 | 12.9 | 9.0 | 0 |

Independent 128 and 256 builds agreed on 96.41% of surface area.
Every cell at `n = 512` inherited the correct parent ID from `n = 256`.
Within faces, 3.82% of 783,360 edges crossed materials and mean absolute `k_rock`
jump was 0.0195. Across faces, 3.97% of 3,072 edges crossed materials
and mean jump was 0.0213. This sample checks for a large seam bias.

The next table compares regenerated seed 7 worlds at `n = 256`. Percentiles
count cells. Incision multipliers use the pre-erosion domain. Slopes use
published non-ocean cells with a neighbouring receiver, with negative
drops set to zero and the ocean at zero. Relief is p90 minus p10 of
non-ocean elevation. Arrows show baseline → material erosion.

| Preset | `k_rock` p10 / p50 / p90 | Median slope m/km | Relief m | River segments | Lakes |
|---|---|---:|---:|---:|---:|
| Earthlike | .663 / .733 / 1.036 → .683 / .708 / 1.291 | 2.63 → 2.63 | 1,366 → 1,326 | 2,668 → 3,012 | 55 → 68 |
| Desert | .655 / .714 / .996 → .682 / .704 / 1.289 | 3.42 → 3.36 | 2,862 → 2,739 | 2,041 → 1,777 | 262 → 233 |
| Frozen | .661 / .729 / 1.030 → .683 / .708 / 1.291 | 3.21 → 3.23 | 1,829 → 1,769 | 1,740 → 1,874 | 101 → 97 |

The first material implementation still reached the 9,500 m ceiling.
The following columns compare the lake commit, the initial material
implementation and the reviewed solver. Clipped cells count the last
iteration at 256, the common diagnostic. The reviewed solver also
recorded **zero safety clips across all iterations at every level**
for all six performance cases below. The ceiling is unchanged.

| Preset | Clipped cells | Land p99 m | Reviewed pre-shift peak m |
|---|---:|---:|---:|
| Earthlike | 48 → 41 → 0 | 3,893 → 4,189 → 3,440 | 7,626 |
| Desert | 2,398 → 2,520 → 0 | 9,366 → 9,360 → 7,034 | 9,208 |
| Frozen | 461 → 994 → 0 | 6,457 → 8,353 → 5,658 | 8,797 |

#### Material runtime and memory

Matched release CLI runs with six threads and no rendering. Values are
medians in the same order as above, alternating build order over seven
runs per build at 256 and three at 512 and 1024. Timing uses engine
stages and peak RSS uses macOS `/usr/bin/time -l`. The eccentric case
uses Earthlike with stellar mass 0.25 and eccentricity 0.3. Each build
reproduced its elevation and hydrology hashes across repeated runs.

| Preset, seed, n | Tectonics ms | Last erosion level ms | Total ms | Peak MiB |
|---|---:|---:|---:|---:|
| Earthlike 7, 256 | 136.2 → 136.5 → 130.8 | 80.0 → 80.7 → 80.5 | 776.6 → 769.3 → 765.9 | 121.3 → 121.5 → 120.0 |
| Desert 7, 256 | 143.6 → 142.7 → 136.2 | 145.6 → 146.1 → 144.3 | 883.6 → 882.7 → 888.0 | 119.6 → 120.0 → 120.5 |
| Frozen 7, 256 | 139.2 → 139.3 → 132.5 | 90.3 → 89.4 → 89.9 | 832.2 → 830.1 → 821.7 | 120.5 → 120.7 → 123.0 |
| Eccentric 7, 256 | 136.9 → 136.5 → 131.2 | 82.0 → 83.8 → 81.8 | 719.1 → 717.5 → 709.2 | 119.9 → 122.1 → 120.0 |
| Earthlike 5, 512 | 139.8 → 141.2 → 135.1 | 209.0 → 215.9 → 212.7 | 1,197.8 → 1,208.6 → 1,196.6 | 269.2 → 270.0 → 268.0 |
| Earthlike 5, 1024 | 140.4 → 142.7 → 135.5 | 710.9 → 708.9 → 686.7 | 2,850.3 → 2,862.9 → 2,761.8 | 938.6 → 949.5 → 916.6 |

The shared material map retains at most 0.375 MiB of IDs. It removes
the extra 6 MiB of repeated IDs at 1024. Only coarse cells need temporary
mixed coefficients. Plate and crust arrays expand only on the final
surface. Level constants are computed once, interior edge neighbours
use direct offsets and diffusion counts safety clips during its write.
Final routing frees the basin graph before expanding drainage fields.

Both larger grids improved in time and peak memory. Small differences
at 256 remain. Against the initial material build, Desert took 5.3 ms
longer and used 0.5 MiB more. Frozen used 2.3 MiB more. Run ranges
overlap, and the peak includes climate, routing and allocator behaviour.

### Phase B. Planetary physics

**B1. Surface gravity implemented.** The [planet settings](../../crates/daena-worldgen/src/planet.rs)
use `g = 4πGρR / 3` for a spherical planet. Mean density is 1,000–12,000
kg/m³ and radius is 1,000–20,000 km. The default 5,514 kg/m³ and 6,371 km
give about 9.82 m/s². The product rounds to milli-g only for display.
The source carries density and pressure through reload and epoch solves.
B1/B2 added eight bytes to the six-row header. B3 brings it to 360 bytes. Pre-release V2 sources
using the old header require regeneration. Version numbers are unchanged.

**B2. Atmospheric pressure implemented.** Reference pressure at sea level
is 20,000–300,000 Pa, default 101,325 Pa. The CLI accepts `--radius-m`,
`--density-kg-m3` and `--pressure-pa`. Its planet report includes gravity
and sea-level column mass. The [climate model](../../crates/daena-worldgen/src/climate.rs)
uses the following assumptions.

- [Hydrostatic balance](https://www.atmos.washington.edu/~dennis/321/Chapter_01_Text.pdf#page=9)
  gives mass per area `p/g`. The fixed dry mixture uses specific heat
  1,004 J/(kg K) and gas constant 287.05 J/(kg K). Dry column storage
  adds to effective ground storage of 1.5 MJ/(m² K) or mixed-layer storage
  of about 205 MJ/(m² K) at the B3 default. Average the air term over individual terrain heights
  and sea level. Applying pressure to the mean height loses valley air.
  Over compact ice the surface term represents an effective 3 m active
  layer at 910 kg/m³ and about [2,100 J/(kg K)](https://cice-consortium-icepack.readthedocs.io/en/icepack1.3.0/science_guide/sg_thermo.html).
  This fixed depth approximates seasonal storage. It does not set ice
  thickness or latent heat. Bound current and zonal heat transport by
  the combined storage of this layer and the air above it.
- A [reference profile](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/earth-atmosphere-equation-metric/)
  starts at 288.15 K. The lapse is 6.5 K/km times the gravity ratio, a
  fixed fraction of the dry adiabat. Integrate pressure through this linear
  profile, then an isothermal layer after a 71.5 K drop. Temperature
  anomalies, snow, glaciers, terrain samples and orographic rain share
  the same cooling law. Dry depressions retain their signed heights.
- At fixed stirring, meridional sensible transport scales with reference
  air mass. The dilute humidity fraction varies inversely with pressure.
  Saturated vapour depth scales inversely with gravity and the ocean
  exchange fraction compensates to preserve the flux for the same relative
  deficit at fixed temperature and wind. Surface wind belts remain empirical.
  At fixed reference temperature, ocean wind stress scales with pressure
  and wind-driven ice speed relative to the current with its square root.
  The lowest kilometre of marine air carries heat capacity `cp Δp/g`.
  Ridge attenuation depends on gravitational work per unit mass `g Δz`.
  Worlds without ocean water have sensible heat transport alone.
- Limit open-water evaporation to the lesser of the wind-driven supply
  and annual mean absorbed shortwave energy divided by [2.45 MJ/kg](https://www.fao.org/4/x0490e/x0490e04.htm).
  Weight sectors by elapsed time and allow stored heat to support winter
  evaporation. Land potential evaporation uses local surface temperature
  and the sector's absorbed energy. These are supply limits. The energy
  model does not explicitly subtract evaporative cooling.
- Back-tracing the wind can sample a vapour column more than once.
  Restore area-integrated water after each six-hour remap, before surface
  exchange and condensation. Minimize squared fractional changes, with
  uniform scaling if any column would become negative. The correction
  is global. The 48 sweeps per month estimate a rate extrapolated to
  the actual sector duration. Fine orographic scaling also redistributes
  rainfall without enforcing an exact annual water budget.
- The liquid-water calculation is intended for dilute water vapour over
  unfrozen water below local boiling. Use 0–40 °C at reference sea level
  as a working range, subject to that dilution condition. Ocean freezing
  uses the B3 salinity-dependent threshold. Vapour is limited to 10% of
  dry column mass outside the dilute range. Very thin highland columns,
  extreme heat and low gravity can exceed the assumptions. Atmospheric
  escape, steam, pressure-dependent greenhouse warming and gas composition
  are outside this pass. Erosion responds through water and ice. Stream
  power, slope failure and creep retain their calibrated coefficients.

#### Fixed terrain comparison

Run `rtk cargo run --release --locked --offline -p daena-worldgen --example atmosphere`.
At n = 64, seed 7, one hemisphere is ocean and the other a 100 m plain
with a 3 km ridge. Area-weighted means cover both hemispheres at absolute
latitudes 30–60°. Range is the mean warmest minus coldest month per cell.
The previous engine had one result for all five density and pressure cases.

| Case at fixed radius | Plain range K | Ridge range K | Ridge mean °C | Plain rain mm/orbit | Ridge rain mm/orbit |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before B1/B2 | 42.92 | 41.75 | −17.01 | 294.27 | 523.39 |
| Default | 41.16 | 43.78 | −16.38 | 240.85 | 279.32 |
| 50,662 Pa | 48.29 | 50.71 | −17.08 | 247.21 | 317.52 |
| 202,650 Pa | 31.21 | 33.89 | −14.50 | 239.48 | 220.23 |
| Half density | 30.98 | 33.70 | −0.69 | 402.25 | 136.16 |
| Double density | 49.33 | 43.70 | −45.70 | 148.66 | 352.41 |

Double pressure and half gravity give the same sea-level column mass.
Their rainfall differs because gravity also changes the lapse and vapour
scale height, while surface pressure changes wind stress. These are
controlled comparisons on one geography. Other layouts can reverse a rainfall trend.

#### Regenerated worlds and resource use

The release CLI used six workers, `--layers none` and three runs per build
in rotating order. Each entry shows `3dc177a` → initial B1/B2 → reviewed
B1/B2. All runs regenerate terrain and include erosion. Times are medians
from `timings_ms`. Peak RSS is the median of macOS `/usr/bin/time -l`
process peaks including allocator caching.

| Preset, seed, n | Global °C | Rain mm/orbit | Generation ms | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7, 256 | 14.820 → 14.773 → 14.545 | 1026.7 → 1020.0 → 906.3 | 702.1 → 711.7 → 712.0 | 105.8 → 114.5 → 106.7 |
| Frozen 7, 256 | 6.126 → 6.184 → 6.135 | 696.0 → 693.1 → 637.6 | 746.2 → 752.8 → 756.5 | 107.9 → 114.5 → 117.3 |
| Earthlike 5, 512 | 16.101 → 16.087 → 15.935 | 1003.0 → 1003.7 → 863.0 | 1067.7 → 1039.9 → 1031.4 | 237.5 → 237.9 → 244.9 |
| Earthlike 7, 1024 | 14.105 → 14.098 → 13.955 | 1038.9 → 1033.6 → 914.7 | 2425.2 → 2437.0 → 2385.9 | 828.3 → 829.4 → 823.7 |

The extra reduction for vapour conservation takes place on the climate
grid (n ≤ 64). Final coarse climate, overlapping routing, took 223.8 →
229.8 ms at n = 1024 during review. Checking positive interpolation
weights once per terrain cell cut downscaling from 433.0 to 403.1 ms.
Erosion skips the published maritime index, drops ice and currents
after moisture and uses no new fine-grid atmosphere arrays.

The smaller time and RSS ranges overlap between the two B1/B2 builds.
To separate allocator caching, three more runs per build with
`MallocLargeCache=0` measured the following medians.

| Preset, seed, n | Generation ms | Peak MiB |
| --- | ---: | ---: |
| Earthlike 7, 256 | 722.9 → 723.4 → 727.1 | 94.08 → 94.78 → 94.98 |
| Frozen 7, 256 | 794.4 → 779.0 → 768.6 | 96.70 → 95.84 → 95.25 |
| Earthlike 5, 512 | 1078.3 → 1053.9 → 1041.2 | 201.72 → 201.59 → 201.27 |

Both n = 256 cases reached the 20-year limit. During review, Earthlike
maximum and area-weighted RMS same-month changes went from 0.791/0.0411
to 0.961/0.0443 K and mean ice volume from 101,182 to 92,335 km³.
Frozen went from 1.128/0.0207 to 0.574/0.0192 K and from 3,859,097 to
3,054,181 km³. These are finite-duration climates. Local drift remains
a concern for the freeze/thaw integration study.

At n = 64, seed 7, a stress case with 1,000 km radius, 1,000 kg/m³,
20,000 Pa, 80° tilt, eccentricity 0.5 and 36-hour rotation gave 31,549
mm/orbit before review. Bounding evaporation alone gave 7,352 mm.
With the remap correction and revised storage it gives 2,847 mm.
This is a numerical stress case outside the dilute model's reliable
range. Two zero-inventory runs (Desert and Shattered) remained rainless.
At the opposite gravity extreme of 20,000 km and 12,000 kg/m³ with
20,000 Pa, mean rainfall was 459 mm, with a 3.41 K maximum and 0.020 K
RMS same-month change. Local temperature estimates there are uncertain.

#### B3. Uniform ocean salinity

The [ocean properties](../../crates/daena-worldgen/src/seawater.rs) use
absolute salinity, grams of salt per kilogram of solution. The editor and
`worldgen --salinity-g-kg` accept 0–42 g/kg in 0.001 increments. The
default is 35 g/kg. Fresh water is an explicit zero. The product stores
`oceanSalinityMgKg` as a whole number of mg/kg. Generation, source
validation, cache identity and epochs use the same value. The default
six-row source header now occupies 360 bytes. No version changed during
this pre-release work. Earlier V2 sources require regeneration.

The fits use [TEOS-10](https://www.teos-10.org/) GSW 3.6.23 at 0 dbar
sea pressure, with [air-saturated freezing](https://teos-10.github.io/GSW-R/reference/gsw_t_freezing.html)
and [liquid density](https://www.teos-10.org/pubs/gsw/html/gsw_rho_t_exact.html)
and [specific heat](https://www.teos-10.org/pubs/gsw/html/gsw_cp_t_exact.html)
at a reference 10 °C. Fit `t_freezing(S,0,1)`, `rho_t_exact(S,10,0)`
and `cp_t_exact(S,10,0)` every 0.01 g/kg, fixing the fresh endpoint
to 0 °C for freezing. Comparing the rounded coefficients at all 42,001
accepted values gave maximum absolute errors below 0.000122 K,
0.000059 kg/m³ and 0.000001 J/(kg K), respectively. Those errors
describe the fits at the reference state only.

| Salt g/kg | Freezing °C | Liquid kg/m³ | Specific heat J/(kg K) | Open layer MJ/(m² K) | Water activity |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 999.70 | 4195.14 | 209.69 | 1.0000 |
| 10 | −0.538 | 1007.46 | 4132.82 | 208.18 | 0.9952 |
| 35 | −1.912 | 1026.83 | 3990.94 | 204.90 | 0.9816 |
| 42 | −2.314 | 1032.27 | 3954.17 | 204.09 | 0.9774 |

- Multiply volumetric heat capacity by the active depth. Cap each
  fine ocean column at 50 m before averaging by wet area. For a shelf
  10 m deep next to an equal area of deep water this gives 30 m of
  heat storage. Seawater properties alone would give very little
  thermal inertia in ankle-deep water. Include a shallow-bed contribution
  there by retaining the compact pack's minimum 5.733 MJ/(m² K).
  This is an effective lower bound for stable transport, equivalent to
  about 1.4 m of liquid. It adds no water for freezing. The moving
  layer respects shallower sills. Density enters wind stress per unit
  water mass and ice drag relative to the current.
- The equilibrium ramp, seasonal phase change, drift melt allowance,
  perennial ice estimate, ocean heat convergence and open leads share
  one freezing temperature. Only the water mass `ρ (1 − S/1000)` is
  available to freeze per cubic metre of solution. Ice retains its own
  density of 910 kg/m³ and fusion heat of 334 kJ/kg. Existing cover
  controls albedo, insulation, exposure and extent.
- [Nayar et al.](https://www.sciencedirect.com/science/article/pii/S0011916416300807)
  give the salinity correction for vapour pressure. Apply it to the
  open-water saturation depth, including exposed leads, before limiting
  vapour to 10% of the dry column mass. This keeps the numerical ceiling
  independent of salinity on hot, low-pressure worlds. Use near subzero
  freezing is a small extrapolation. Condensation, land snow, runoff,
  rivers and lake water-budget classes retain freshwater rules.
- Report zero land runoff and land ice balance over the ocean. Renormalize
  interpolation over land up to the shore. The physical runoff raster
  and its global volume now exclude spurious marine runoff. The erosion
  pass still estimates potential land rates over its fixed domain. A
  trial that removed runoff there based on the initial ocean mask left
  later-emerging terrain without local incision. At n = 256, Earthlike 7
  median land height rose from 563 to 796 m. A moving erosion datum
  needs an updated mask as topography changes.

Salinity remains fixed across all seas and epochs. Local temperature
and pressure do not change the reference material properties. There is
no evolving brine reservoir, salt transport, or thermohaline circulation.
The water inventory still describes solution volume. Regional dilution,
concentration and budgets belong to C3. Concentrated brines above the
supported range need a different property model.

##### Controlled runs

Run `rtk cargo run --release --locked --offline -p daena-worldgen --example salinity`.
Seed 7 uses fixed n = 128 terrain with mixed coasts on the n = 64 climate
grid, an all-ocean bed or dry land. The cold and warm coasts use −5 and
+6 °C offsets. The shelf repeats the warm coast at 10 m water depth
instead of 3,000 m. The ocean and dry beds use eccentricity 0.25. Results compare
`f9302a3` with the same surfaces and forcing at four salinities. Range
averages per-cell seasonal sea-level air temperature ranges. Ice cover
and volume are weighted by wet area and sector duration. The last column
is the area-weighted RMS same-month temperature change.

| Surface | Salt g/kg | Global °C | Range K | Rain mm/orbit | Ice M km² | Volume km³ | RMS K |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold coast | Before | 4.842 | 14.579 | 496.58 | 98.447 | 9,283,972 | 0.02015 |
| Cold coast | 0 | 3.246 | 15.281 | 471.23 | 114.340 | 16,664,084 | 0.01913 |
| Cold coast | 10 | 3.741 | 15.087 | 475.99 | 109.511 | 14,170,763 | 0.01776 |
| Cold coast | 35 | 4.931 | 14.589 | 485.77 | 97.517 | 8,797,500 | 0.01912 |
| Cold coast | 42 | 5.275 | 14.436 | 487.70 | 93.870 | 7,615,459 | 0.01673 |
| Warm coast | Before | 23.513 | 10.820 | 1118.53 | 0.037 | 26 | 0.00352 |
| Warm coast | 0 | 23.516 | 10.826 | 1118.61 | 0.187 | 122 | 0.00353 |
| Warm coast | 10 | 23.515 | 10.847 | 1110.03 | 0.108 | 72 | 0.00345 |
| Warm coast | 35 | 23.513 | 10.895 | 1085.78 | 0.038 | 26 | 0.00331 |
| Warm coast | 42 | 23.513 | 10.907 | 1078.31 | 0.030 | 21 | 0.00327 |
| Warm shelf | 0 | 22.810 | 18.810 | 1156.86 | 11.412 | 12,027 | 0.00071 |
| Warm shelf | 10 | 22.883 | 18.904 | 1151.38 | 10.299 | 10,638 | 0.00096 |
| Warm shelf | 35 | 23.049 | 19.117 | 1134.52 | 7.796 | 7,620 | 0.00067 |
| Warm shelf | 42 | 23.090 | 19.172 | 1128.89 | 7.183 | 6,906 | 0.00060 |
| Ocean | Before | 18.345 | 6.994 | 1101.62 | 19.770 | 57,237 | 0.04343 |
| Ocean | 0 | 16.612 | 7.436 | 1058.15 | 44.442 | 407,753 | 0.15846 |
| Ocean | 10 | 17.393 | 7.254 | 1066.46 | 32.807 | 186,705 | 0.13023 |
| Ocean | 35 | 18.436 | 7.130 | 1067.90 | 18.814 | 50,191 | 0.05898 |
| Ocean | 42 | 18.873 | 7.048 | 1067.54 | 10.739 | 20,012 | 0.01634 |
| Dry | All | 20.678 | 61.471 | 0 | 0 | 0 | 0.00216 |

The warm shelf stopped in 10–11 orbits. At 35 g/kg the shallower
water increased the seasonal range from 10.90 to 19.12 K, with ice
forming over a larger area in winter. The deep warm coast stopped
at 15 orbits and dry land at five. The cold
coast and ocean reached the 20-orbit limit. The largest local residual
on the eccentric ocean rose from 0.487 K to 0.829 K at 35 g/kg and
2.983 K at zero. Treat those ice quantities as finite-duration estimates
and include fresh oceans in the freeze/thaw integration study.

##### Regenerated worlds and resource use

Regenerating terrain includes the rainfall feedback into erosion. Compare
the gravity and pressure commit `f9302a3` with the new 35 g/kg default.
Temperature and rain are global means. Ice volume is the orbital mean.

| Preset, seed, n | °C before → after | Rain mm/orbit | Ice km³ |
| --- | ---: | ---: | ---: |
| Earthlike 7, 256 | 14.545 → 14.619 | 906.3 → 887.8 | 92,335 → 81,849 |
| Frozen 7, 256 | 6.135 → 6.096 | 637.6 → 623.7 | 3,054,181 → 2,838,013 |
| Earthlike 5, 512 | 15.935 → 15.921 | 863.0 → 837.6 | 12,482 → 11,186 |
| Earthlike 7, 1024 | 13.955 → 14.028 | 914.7 → 892.7 | 105,676 → 94,678 |

Release CLI, six workers, `--layers none`, five alternating pairs per
case. Report medians of `timings_ms.total` and macOS `/usr/bin/time -l`
peak resident memory. The second memory column repeats the comparison
for three pairs with `MallocLargeCache=0`.

| Preset, seed, n | Total ms | Peak MiB | Peak MiB, cache off |
| --- | ---: | ---: | ---: |
| Earthlike 7, 256 | 722.27 → 711.01 | 112.47 → 107.80 | 94.50 → 91.81 |
| Frozen 7, 256 | 757.10 → 753.89 | 112.92 → 104.92 | 95.19 → 94.22 |
| Earthlike 5, 512 | 1057.72 → 1049.84 | 243.50 → 241.77 | 201.47 → 198.39 |
| Earthlike 7, 1024 | 2391.09 → 2279.53 | 815.53 → 826.75 | 648.50 → 637.22 |

The solver derives bulk properties once outside the cell loops. Moisture
transport uses separate advection and exchange buffers, reuses liquid
saturation over open water and skips that calculation over dry cells.
Downscaling shares the Gaussian between degree-day terms and skips
the land balance over ocean. At n = 1024 the downscale fell from
402 to 288 ms. Routing reuses the erosion domain mask, converts the
slot map to final receivers in place and hands the active cell list
to the priority flood. No salinity grid is allocated. This buffer reuse
preserved the elevation, climate, hydrology and biome hashes and the
ice, ocean and hazard diagnostics across all eight runs per world.

The 1024 runtime ranges were 2386–2411 ms before and 2250–2294 ms
after. The other three timing ranges overlapped. Default peak RSS at
1024 still rose by 11.22 MiB (1.4%). With the large allocation cache
disabled, peak RSS fell by 11.28 MiB there and 1–3 MiB on smaller runs.
The n = 512 cancellation checks had maximum gaps of 35 ms during
generation and 26 ms during reconstruction.

#### B4. River width, depth and flow velocity

**Implemented on fixed terrain.** [River sections](../../crates/daena-worldgen/src/river.rs)
use the upstream cell's orbital mean liquid discharge on each directed
edge of a traced river. A tributary stops at the junction. The continuing
path owns the single outgoing edge with the combined flow. A lake outlet
uses the routed surplus after losses. Water retained in ice contributes
only when it melts. Dry cells, lakes, the ocean, sinks and flows below
the tracing threshold have no outgoing section. Physical tools flag
only cells with outgoing sections as rivers. Point queries take Q from
the same cell so neighbouring tributaries cannot change a sample's flow.

The equivalent rectangular channel has width `W`, mean depth `D` and
hydraulic radius `R = WD/(W + 2D)`. Solve the
[Darcy–Weisbach open-channel relation](https://directives.nrcs.usda.gov/sites/default/files2/1712931090/7330.pdf#page=23)
`v² = 8gRS/f` together with `Q = WDv` at the planet's surface gravity.
Two modelling assumptions close this system.

- Estimate the energy slope `S` from bed fall per metre along the receiver
  link. Use the settled lake surface or sea level at a mouth. Allow an
  unresolved gradient of 0.00001 on flat or adverse reaches carrying flow.
  Turbulent friction `f = f₀ + 8S` includes form losses that keep a coarse
  reach below critical flow even across a steep drop.
- Use `W/D = max(2, 25 (Q/100)^0.10 M (1 − 0.65 B/(0.03 + B)))` with Q
  in m³/s. B is the smaller positive transverse grade, zero if either
  side is open. Both grades use physical neighbour distances. Exposed
  material supplies roughness and bank mobility proxies `(f₀, M)` ranging
  from (0.05, 1.15) for sediment to (0.10, 0.75) for crystalline rock.
  These coefficients and the slope floor are estimates. The model cannot
  resolve backwater, waterfalls, braiding or the sediment cover of a bed.

At very low discharge, take the greater depth required by turbulent
and [laminar rectangular flow, equation 9](https://www.mdpi.com/2073-4441/15/10/1877).
Both depths carry the same Q. The laminar calculation uses nominal
freshwater kinematic viscosity of 10⁻⁶ m²/s and includes sidewall drag.
The switch is continuous. For Q = 10⁻⁹ m³/s, g = 2 m/s², f₀ = 0.12
and a flat bed, depth rises from 0.82 to 3.65 mm and speed drops from
0.74 to 0.037 mm/s. These are estimates for the zero-threshold limit.
Capillarity, infiltration and water temperature remain unresolved.

**Controlled reaches.** Change one input from the open plain with
Q = 100 m³/s, g = 9.81 m/s², S = 0.001, f₀ = 0.07 and M = 1.

| Change | Width m | Mean depth m | Speed m/s |
| --- | ---: | ---: | ---: |
| Open plain | 44.15 | 1.77 | 1.28 |
| Both flanks rise 6% | 31.75 | 2.24 | 1.41 |
| Q = 1,000 m³/s | 126.94 | 4.03 | 1.95 |
| Half gravity | 50.71 | 2.03 | 0.97 |
| S = 0.0001 | 68.63 | 2.75 | 0.53 |
| Double bed friction | 50.18 | 2.01 | 0.99 |

Between 10 and 1,000 m³/s the open-plain width, depth and speed scale
with discharge to powers 0.459, 0.359 and 0.183. These fall within the
modal downstream ranges in the [USGS hydraulic geometry comparison](https://pubs.usgs.gov/pp/1277/report.pdf#page=114).
This checks scaling only. It does not establish absolute dimensions
for a particular basin. Doubling n from 32 to 64 at equal physical
grade and flow changes width and speed by less than 10⁻⁷ relative.
At n = 64, seed 7 and zero threshold, four incoming edges at cell 3
carry 2,810.63 m³/s. The single outgoing edge carries 2,811.09 m³/s.

**Generated worlds.** Baseline `c92b519` had paths and discharge only.
The [physical diagnostic](../../crates/daena-physical/examples/river_profiles.rs)
reports one observation per directed edge, with no length weighting.
Each pair below gives the median and 95th percentile.

| Preset, seed, n | Edges | Width m | Depth m | Speed m/s |
| --- | ---: | ---: | ---: | ---: |
| Earthlike 7, 256 | 10,315 | 77 / 479 | 3.50 / 15.59 | 1.61 / 3.38 |
| Frozen 7, 256 | 7,174 | 79 / 448 | 3.63 / 14.99 | 1.63 / 3.16 |
| Earthlike 5, 512 | 17,496 | 92 / 611 | 4.38 / 20.22 | 1.09 / 3.29 |
| Earthlike 7, 1024 | 52,056 | 88 / 741 | 4.32 / 22.31 | 1.70 / 3.46 |

Maximum relative error in `WDv` was 2.19 × 10⁻¹⁶. Source sizes, all six
generation hashes and path and edge counts matched before and after.
Separate CLI comparisons preserved the complete hydrology and hazard
reports, including Frozen's 3,452 km³ of glacial melt per orbit.

A zero-threshold check at n = 64, seed 7 covered Desert, WaterWorld,
Shattered, Frozen, Hothouse, Archipelago and Pangea. Varying radius
(1,000–20,000 km), density (1,000–12,000 kg/m³) and pressure
(20–300 kPa) spanned 0.28–67.10 m/s². All 47,636 outgoing sections
matched their routed flows to floating-point precision. They included
1,518 flows below 10⁻⁵ m³/s and 573 reaches in ice-covered cells.
All 3,973 receiving ocean cells lacked outgoing sections.

Release builds, six workers, three alternating pairs. Physical time
includes generation and product construction through `engine::generate`.
Peak memory is process RSS from macOS `/usr/bin/time -l`. Both are
medians. The last column is a single CLI `--layers none` comparison of
the routing stage alone, which does not build profiles.

| Preset, seed, n | Physical ms | Peak MiB | Routing ms |
| --- | ---: | ---: | ---: |
| Earthlike 7, 256 | 1327 → 1315 | 310.08 → 303.97 | 3.21 → 3.19 |
| Frozen 7, 256 | 1364 → 1358 | 311.69 → 306.44 | 3.33 → 3.29 |
| Earthlike 5, 512 | 1634 → 1615 | 450.86 → 436.61 | 16.38 → 16.42 |
| Earthlike 7, 1024 | 3413 → 3394 | 1128.86 → 1069.53 | 59.53 → 57.09 |

The table uses the final build. Earlier runs varied substantially under
load, including a 3.46–10.14 s baseline at 1024. The final 1024 timing
ranges overlapped at 3.39–3.43 s before and 3.36–3.42 s after. The
median CPU cost over all workers changed by −0.01 to +0.08 s per world.
The hydrology build frees the root and island maps before computing
river orders, releases orders before polygon extraction and computes
hillshade pixels in parallel. Separately, the worldgen display raster
samples the f64 discharge directly, saving a 24 MiB temporary at 1024
and rounding to f32 only at the pixel.

A separate optimized
test on seed 7 compared the original Strahler pass against the revised
pass plus all sections on the same world, alternating ten times. Times
were 0.57 → 0.75 ms at 256, 2.19 → 1.97 ms at 512 and 8.60 → 4.80 ms
at 1024. Every cell's order matched. The pass now visits traced cells
directly and reuses its queue and order buffer. The eight-neighbour
grid bounds donor counts, so two bytes per cell hold both counters.

The derived cache stores Q, W and D as three f64 values per edge and
recovers velocity by continuity. At 1024 this adds 1.19 MiB of samples
and leaves the source at 25,166,184 bytes. Old caches without the
section marker rebuild. Generation, reconstruction, worker counts,
cache round trips, cancellation and changed epochs have focused tests.

Defer seasonal and bankfull dimensions until flow variability can
constrain them. Investigate feedback into incision, bank erosion,
sediment deposition and floodplains separately.

**Rendering is deferred until Atlas and Studio resume.** Keep a readable
line at overview scales. At closer zooms use local ground metres per
pixel and the engine's wetted width to show both banks, with continuous
joins at tributaries. Evaluate depth shading then. A 500 m channel
should span 50 pixels at 10 ground metres per pixel.

### Phase C. Interacting physical systems

**C1. Weathering and soil.** Add a mobile layer above A1 bedrock.
Track dry mass per area and derive thickness from bulk density. Use
temperature, available water, freeze–thaw exposure and material properties
to limit conversion of rock to loose material. Remove the mobile layer
before exposing bedrock. Start with prescribed climate, then let storage
and permeability partition rainfall into runoff, evaporation and drainage.
Check mass and water balances on bare, saturated, frozen and arid slopes.
Avoid counting infiltration as both immediate runoff and stored water.

**C2. Sediment transport and deposition.** Start from the
[shared lake and outlet budget](#2-reconcile-lake-and-outlet-decisions).
Use the receiver graph in upstream-to-downstream order. Route mobile
sediment under a transport limit based on flow, slope and material.
Deposit excess in channels and lakes. Record ocean export explicitly
before attempting coastal deposition. Recompute receivers after elevation
changes and preserve mass across erosion levels.

Close the dry-mass budget over bedrock removed, change in stored sediment
and export, including remobilised deposits. Test a closed basin, an
overflowing lake, a river entering a low-gradient plain and seed 5's large
lakes. Measure infill, spill elevations and downstream sediment yield.
Keep tectonic subsidence and glacial excavation separately attributable.

**C3. Regional salinity.** Start with two connected ocean boxes, then
use coarse ocean cells and water-only connections. First expose the actual
monthly evaporation and precipitation used by the moisture balance.
Accumulate runoff by outlet and month, allowing for lake retention and
closed basins. Compare the sum with annual routed discharge before feeding
it to the ocean. Keep monthly totals at coastal outlets to avoid twelve
additional terrain grids.

Track salt mass and water inventory in each cell. Account for precipitation,
evaporation, river discharge, freezing and melt. Define the compensating
water exchange if mixed-layer depth stays fixed. Do not infer a volume
flow directly from a heat flux.

Use equal and opposite transfers across shared ocean edges. Keep isolated
seas separate and prevent negative inventories on long steps. Feed the
updated salinity into B3 on the next step. Test dilution at river mouths,
salt retention during freezing, reversal during melt and conservation in
a closed sea. Track salinity drift independently of temperature drift.
Define how a new coastline initializes or redistributes salt before using
regional salinity in epoch playback.

**C4. Atmospheric composition.** Introduce a small set of dry gas mixtures
with validated mole fractions. Derive molecular weight, gas constant and
specific heat for B2. Treat water vapour through the existing moisture
cycle. Introduce composition-dependent longwave and shortwave effects
separately, documenting calibration ranges and how retained heat,
greenhouse forcing and Bond albedo interact. Avoid applying one forcing
through multiple controls. Test the reference mixture, invalid fractions,
equal-pressure mixtures and fixed-composition pressure sweeps.

**C5. Verify the combined model.** Preserve the order of updates and
document which fluxes use the previous month or erosion iteration. Compare
each isolated change with combinations such as weak rock under heavy rain,
a cold saline ocean under high pressure and a dry enclosed basin. Report
the water, salt, sediment and energy residuals separately. Verify that
short and long years remain stable without using Earth coverage as a target.

### Measurements and release checks

- For each step record the baseline revision, settings, seeds and changed
  inputs. Start with small analytical fixtures and focused tests. Compare
  fixed terrain for climate changes and fixed tectonics for erosion changes,
  then regenerate complete worlds. Use Earthlike and Frozen seed 7 at
  `n = 256` for comparison with the ice studies. Add other presets and
  seeds where they exercise the changed process.
- Compare scheduled and extended spin-up for slow feedbacks. Record peak
  and area-weighted RMS temperature change alongside ice volume and any
  new inventories. Set tolerances from numerical precision, timestep and
  resolution studies before accepting the coupled run.
- Measure per-stage elapsed time, total generation time, peak resident
  memory and source size on matched release builds. Prefer compact material
  IDs, shared property tables and coarse monthly fields. At `n = 1024`,
  one extra byte per terrain cell costs 6 MiB and one `f32` costs 24 MiB.
- Before adoption, follow the [engine release checks](world-engine.md#release-checks)
  at `n = 512` and `1024`. Retain the 8 s generation, 1.5 GiB working memory
  and 32 MiB source budgets. Verify cancellation, worker-count identity,
  fresh generation versus reload, cold and warm caches and epoch path
  independence. Exercise checkpoint recovery when durable state changes.
