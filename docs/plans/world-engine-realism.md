# World engine realism

Judge a world by how its geography responds to its own planet, terrain
and water supply. Earth observations help diagnose the Earthlike preset.
They set no quota for temperature, rainfall, ice, islands or biome coverage.
Prioritize changes that visibly affect geography and preserve physical
budgets. The [engine decisions](world-engine.md#decisions) also apply.

## Decisions

### Planetary diversity

Use rocky planets with an atmosphere and a water cycle. Presets supply
starting conditions. Keep authored causes distinct from their consequences
and include every effective input in world identity.

| Decision | Physical meaning |
| --- | --- |
| A1–A2 Geology | Tectonic history determines exposed material. Rock resistance affects river incision and slope stability. Uplift responds to loading. |
| B1 Gravity | Radius and mean density determine surface gravity. Use the same gravity for climate, water and the displayed planet. |
| B2 Pressure | Surface pressure is independent of gravity. Together they determine atmospheric column mass. Elevation affects local pressure and temperature. |
| B3 Ocean salinity | Use a single absolute salinity across seas and epochs. It affects freezing, heat storage, evaporation and drag. Zero represents fresh water. |
| B4 Rivers | Estimate wetted width, mean depth and mean speed at orbital mean flow on fixed terrain. Preserve local discharge and the routed water budget. |

The supported radius is 1,000–20,000 km, density 1,000–12,000 kg/m³,
surface pressure 20–300 kPa and salinity 0–42 g/kg. The reference values
are 6,371 km, 5,514 kg/m³, 101.325 kPa and 35 g/kg. The atmospheric
assumptions are least reliable on very hot, low-gravity worlds. Airless
worlds, steam atmospheres, concentrated brines and non-water oceans
remain outside scope.

### Terrain and coasts

Plate contact geometry and relative motion should explain mountains,
arcs, trenches, rifts, island chains and shelf widths. Past motion can
shape the reference world. The inferred geological history is approximate
and does not establish a unique history of crust creation and loss.

Exposed material stays fixed during epoch playback. Crystalline basement
and sandstone resist incision more than shale and loose sediment.
Volcanic rock is near the reference resistance. The relative scales
for incision (0.70–1.60), critical slope (0.60–1.25) and smoothing
(0.65–1.80) are modelling assumptions. Fracturing, cementation,
bedding and groundwater can change that ordering.

### Climate and ice

- Seasonal winds, maritime heat and rainfall respond to rotation, orbit,
  land distribution, mountains and connected seas. Ocean heat and floating
  ice can move through water connections. They cannot cross land barriers.
- Track ice volume separately from area. Freezing and melting exchange
  latent heat. Moving ice conserves volume. Grounded ice cannot drift.
  A stable global mean temperature alone cannot establish local equilibrium.
- Keep land snow, glacier storage, meltwater and sea ice distinct.
  Only delivered ice can supply meltwater. A planet with no water supply
  must sustain no rain, lakes or rivers.

### Water and drainage

- Product generation targets exposed land area. The experimental water
  inventory measures capacity below a datum, including isolated depressions.
  It cannot yet guarantee a closed planetary water budget.
- Account for water over the actual orbital period. Compare flow in
  volume per second and erosion over equal elapsed time. Keep the physical
  duration of wet and dry seasons distinct from their accumulated rainfall.
- Lakes and permanent outlets must agree on water availability. Pass only
  surplus downstream after losses. Protect glacial and subsiding basins
  from automatic cuts. Keep equilibrium lakes as the reference until
  transient storage has a defensible starting inventory.

### River geometry

Each outgoing reach carries its own liquid discharge. Tributaries end
at a junction and the combined flow continues once. Use the receiving
water surface at lake and ocean mouths. Dry cells and sinks have no
outgoing section, including when the tracing threshold is zero.

Width × mean depth × mean speed must reproduce discharge. Channel shape
depends on material and valley confinement. Gravity, slope and resistance
affect flow speed. Equivalent rectangular sections, flat-reach gradients,
bed roughness and freshwater viscosity are estimates. A terrain cell's
width cannot determine the width of a channel.

[Atlas river views](atlas-redesign.md#8a-river-geometry) use these sections
for channel scale, depth shading and inspection. A seasonal change of snow
or ice leaves these orbital mean dimensions in place.

## Remaining work

### Planetary diversity roadmap

Start with C1. Use the [lake investigation](#basin-geometry-sediment-infill-and-filling-times)
to establish storage and spill levels before testing C2. C3 can use
prescribed river inflows while C2 is in progress. C4 can proceed
independently once radiation and moisture have a reliable baseline.
Use the final routed inflows when testing all four together in C5.

#### C1. Weathering and soil

- [ ] Estimate how material, temperature, available water and freeze–thaw
  exposure turn rock into mobile soil. Relate thickness to dry mass and
  bulk density. Check that loss of loose material exposes the bedrock.
- [ ] Hold climate fixed first. Compare bare, saturated, frozen and arid
  slopes. Balance stored water, evaporation, runoff and drainage. Water
  that infiltrates cannot also supply immediate runoff.
- [ ] Decide what soil history a saved world needs to reproduce storage,
  permeability and the exposed surface after recovery.

#### C2. Sediment transport and deposition

- [ ] Limit sediment transport by flow, slope and material. Follow excess
  deposits through channels, floodplains and lakes. Recheck drainage and
  spill levels whenever a deposit changes the bed.
- [ ] Account separately for bedrock removed, deposits retained or
  remobilized and material exported to the ocean. Separate infill from
  tectonic subsidence and glacial excavation. Establish ocean export
  before tackling coastal deposition.
- [ ] Compare a closed basin, an overflowing lake, a river entering a
  low-gradient plain and the large seed 5 lakes. Report changes in
  storage, first spill and downstream sediment yield.

#### C3. Regional salinity

- [ ] Start with two connected seas and an isolated control. Reconcile
  monthly precipitation, evaporation and river inputs with the annual
  water budget, including retention in lakes and closed basins.
- [ ] Balance salt and water separately. Explain what compensates for added
  or removed water if the mixed layer stays at a fixed depth. Heat exchange
  alone cannot establish how much water moved.
- [ ] Test dilution at a river mouth, salt rejection during freezing and
  reversal during melt. Check conservation across each connection and
  nonnegative inventories over long intervals. Track salinity drift
  separately from temperature drift and check the effect on freezing.
- [ ] Decide how to redistribute salt as coasts flood or emerge before
  extending regional salinity to epoch playback.

#### C4. Atmospheric composition

- [ ] Compare a reference atmosphere with a small set of dry gas mixtures.
  Reject invalid proportions. Compare mixtures at equal pressure, then
  vary pressure while holding composition fixed.
- [ ] Separate effects on heat storage, incoming sunlight and outgoing
  radiation. Keep water vapour in the moisture cycle. Document the reliable
  range of each choice and prevent Bond albedo, greenhouse forcing and
  retained heat from counting the same effect twice.

#### C5. Combined validation

- [ ] Compare individual effects with weak rock under heavy rain, cold
  saline oceans under high pressure and dry enclosed basins. Check short,
  long and eccentric years and identify which responses lag their causes.
- [ ] Report water, sediment, salt and energy balances independently.
  Compare ordinary and extended runs and set tolerances from sensitivity
  to elapsed time, step length and resolution. Reproduce the results from
  the accepted world before relying on them in Atlas.

### River research beyond orbital means

- [ ] Wait for flow variability before estimating seasonal and bankfull
  dimensions. Compare backwater, waterfalls, braided channels and
  sediment-covered beds with the current single-channel estimate.
- [ ] For very small flows, investigate how capillarity, infiltration and
  water temperature affect the minimum depth that can carry a discharge.
- [ ] Separate channel incision, bank erosion, sediment deposition and
  floodplain feedback. Check the effect on width and flow before changing
  the [appearance of banks and tributaries](atlas-redesign.md#work-that-depends-on-the-world-engine).

### Improving freeze and thaw integration

This is the next climate investigation. On Shattered seed 7, the direction
of regional ice change depended on the heat timestep. Establish when
freezing starts and melting finishes before attributing expansion to
geography or adjusting albedo.

- [ ] **Find the first divergence.** Start from the same Shattered seed 7
  terrain at resolution 256 and the same state at orbit 20. Compare one,
  two, four and eight intervals per orbital month with equal elapsed time
  and sunlight. At the first freeze or complete melt, compare absorbed
  sunlight, outgoing heat, ocean exchange, basal heat and latent heat.
  Separate errors in timing from later changes in reflectivity.
- [ ] **Test corrections.** Compare resolving the instant of transition
  with estimating average reflective cover over the interval. Account for
  the energy left in water after complete melt and the available water
  depth. Moving ice must conserve volume without counting it as local
  freezing or thaw. Exchanges between neighbours must balance.
- [ ] **Establish convergence.** Compare runs from initialization and from
  orbit 20 through orbit 200. Refine further where results still disagree.
  Check regional and global area, thickness, volume, perennial extent at
  15% cover, transition dates, peak and area-weighted temperature errors,
  and the remaining heat and mass imbalance.
- [ ] **Check other planets.** Include mixed coastal cells, fragmented
  seas, warm open water, seasonal ice and frozen oceans. Vary year length,
  eccentricity, tilt, rotation, radius and interior heat. Compare the
  usual run with settled ice and measure the cost of the correction.
- [ ] **Later research.** Assess snow on the pack, compression and ridging,
  multi-year land ice storage, deep heat redistribution and independent
  sea surface temperature. Deep circulation remains a research question
  outside the current [product scope](PHYSICAL_WORLD_ROADMAP.md#5-not-in-this-roadmap).

### Rainfall and seasonal circulation

Use the [circulation plan](world-engine-circulation.md#delivery-order) for
wind and current dynamics. Repeat these rainfall checks as the forcing
changes, keeping rainfall rates and orbital totals distinct.

- [ ] **Separate rates from totals.** Test the same 2 mm per 24 hours on
  circular orbits lasting a quarter, one and two reference years. Then use
  an eccentric orbit where the shortest month has less total rain but a
  higher rate than a longer month. Identify the driest and wettest rates
  over comparable time intervals. Preserve actual totals for lake budgets.
- [ ] Check tropical and temperate rainforest, Mediterranean versus
  grassland, drought, extreme rain and flood thresholds on both sides of
  each boundary. A change of interval alone should leave a rate-based
  classification unchanged. Model the length of a dry spell explicitly.
- [ ] Compare maritime and inland winter and summer temperatures at
  20–40° latitude, east and west coastal rainfall at 15–35° and dry
  high latitudes at 60–70°. Review hot versus cold deserts, rainforest
  extent, ocean dry-belt edges, storm tracks and polar precipitation.
  Repeat across basin shapes, including Earthlike seeds 5 and 7, before
  changing a global assumption.
- [ ] Test when changes in ice and ocean temperature justify updating
  seasonal circulation. Compare local changes, accuracy and cost before
  adding a separate sea surface temperature or deep circulation.

### Basin geometry, sediment infill and filling times

Start with the two largest Earthlike seed 5 lakes at resolution 512.
Compare a cold glacial basin, a subsiding rift and an arid closed basin.
Hold climate and water supply fixed first. Match basins by location and
overlap when their identifiers change.

- [ ] **Geometry.** Compare the bed before and after outlet cuts and a
  sea-level change. Trace divides, inner saddles, connected shores and the
  lowest route to the ocean. Compare area and storage against level, depth,
  elongation and spill elevation at neighbouring resolutions. Look for
  artificial barriers, cuts and narrow sea channels.
- [ ] **Infill.** Start with a fixed bed and prescribed sediment input.
  Then use the [sediment budget](#c2-sediment-transport-and-deposition).
  Relate retained mass to bed height using bulk density. Check changes to
  storage, outlet location and downstream yield.
- [ ] **Filling time.** Start empty and partly filled. Account for
  catchment inflow, evaporation over the changing water surface and
  shoreline changes at saddles. Pass only overflow downstream. Compare
  time to first spill, equilibrium or dry-out with the duration of wet
  and dry intervals in both planetary orbits and elapsed years. Check
  water balance and convergence with smaller time steps. Today’s overflow
  cannot establish a lake’s filling history.

### Planetary water, tectonic boundaries and coasts

- [ ] **Inventory-driven generation.** Hold crust fixed while varying
  water supply. Separate continental crust supply from the land target.
  Reconcile connected oceans, lakes, isolated depressions, land ice and
  atmospheric water. Check cases where lakes alone exceed the inventory.
  Include dry worlds, tiny seas, large inventories, moving erosion base
  levels and newly exposed seabeds before offering an author control.
- [ ] **Coasts and relief.** Compare Water world’s near-boundary shelves,
  Shattered’s large islands and seed 5’s flooded rifts across seeds and
  resolutions. Distinguish long paths through straits from wide shelves.
  Investigate shelf slopes narrower than a cell. Compare highland area,
  rift-lake elongation and island size with erosion and plate geometry
  varied separately. Look for arcs and continental fragments explained by
  subduction and rifting.
- [ ] **Longer-term research.** Investigate multiple contacts at plate
  junctions, crustal mass balance, changing plate motion and boundaries,
  exhumation, stratigraphy and underground karst drainage. Assess bedding,
  pore pressure and soil creep before revising slope stability. Keep these
  questions separate from [historical playback](world-engine.md#epochs).

### Evidence for future decisions

Compare matched causes on fixed terrain first, then regenerate contrasting
worlds. Use Earthlike and Frozen seed 7 at resolution 256 for continuity
with the ice studies. Keep tests focused on the affected process. Check
sensitivity to resolution and elapsed time, then apply the
[release checks](world-engine.md#release-checks) at both product resolutions.
