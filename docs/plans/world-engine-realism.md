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

Defer seasonal and bankfull dimensions until flow variability can
constrain them. Investigate backwater, braiding, bank erosion, channel
incision, deposition and floodplain feedback separately. When Atlas and
Studio resume, keep rivers readable at overview scales. At close zoom,
show both banks at the local ground scale with continuous joins at
tributaries. Evaluate depth shading then.

## Remaining work

### Planetary diversity roadmap

Phases A and B are complete for the assumptions above. Start phase C
with weathering and soil. Regional salinity can proceed with prescribed
inflows while sediment work continues. Atmospheric composition is
independent. Reserve combined validation for the coupled results.

#### C1. Weathering and soil

Determine how exposed rock, temperature, water and freeze–thaw cycles
create mobile soil. Track dry mass and water storage. Check bare, frozen,
arid and saturated ground. Infiltrated water cannot also count as
immediate runoff. Decide what soil history must survive reconstruction
before making later processes depend on it.

#### C2. Sediment transport and deposition

Follow eroded material through channels, floodplains and lakes to the
ocean. Balance bedrock loss against storage, remobilization and export.
Check how deposits change drainage, lake capacity and spill elevations.
Distinguish deposition from tectonic subsidence and glacial excavation.
Address coastal deposition after ocean export is accounted for.

#### C3. Regional salinity

Balance salt and water separately across connected seas, including
rain, evaporation, river inflow, lake retention, freezing and melt.
Reconcile seasonal outlet totals with routed discharge. Check river-mouth
dilution, salt rejection during freezing, isolated seas and long-term
drift. Decide how newly flooded or exposed coastlines redistribute salt
before extending this to epochs.

#### C4. Atmospheric composition

Assess a bounded set of dry gas mixtures. Separate changes to heat
storage from changes to radiation. Keep water vapour in the moisture
cycle. Resolve the roles of Bond albedo, greenhouse forcing and retained
heat so the same effect cannot count twice. Compare mixtures at equal
pressure and pressure changes at fixed composition.

#### C5. Combined validation

Compare individual effects with weak rock under heavy rain, cold saline
oceans under high pressure and dry enclosed basins. Check short, long and
eccentric years. Report water, sediment, salt and energy balances
independently so errors cannot cancel across systems.

### Improving freeze and thaw integration

This is the next climate investigation. On Shattered seed 7, the direction
of regional ice change depended on the heat timestep. Establish when
freezing starts and melting finishes before attributing expansion to
geography or adjusting albedo.

- Compare the same terrain and forcing over equal elapsed time. Check
  both initial conditions and a mature pack. Require regional and global
  convergence in ice area, thickness, volume, transition timing and heat
  balance. Neighbouring heat and ice transfers must balance.
- Repeat across fragmented coasts, open water, seasonal ice and frozen
  oceans. Vary year length, eccentricity, tilt, rotation, radius and
  interior heat. Check the difference between scheduled and settled ice.
- Later, assess snow on the pack, compression and ridging, multi-year land
  ice storage, deep circulation and independent sea surface temperatures.

### Rainfall and seasonal circulation

- Review biome, drought, extreme-rain and flood thresholds that compare
  rainfall totals over unequal intervals. Identical rates should give
  consistent rate-based classifications. Model dry-spell duration
  explicitly. Preserve the actual water totals used for lake budgets.
- Compare coastal and interior rainfall across basin shapes. Revisit
  winter and summer temperature bias, dry-belt edges, storm tracks,
  polar rain and east–west coastal contrasts. Assess when changes in
  ice and ocean temperature warrant refreshing seasonal circulation.

### Basin geometry, sediment infill and filling times

Start with the two largest Earthlike seed 5 lakes at resolution 512.
Compare a cold glacial basin, a subsiding rift and an arid closed basin.

1. **Geometry.** Check divides, inner saddles, connected shorelines,
   area, depth, elongation and storage against level. Compare resolutions
   to identify artificial barriers, cuts or narrow sea channels.
2. **Infill.** Use the [sediment budget](#c2-sediment-transport-and-deposition)
   to separate retained sediment from exported mass. Determine how infill
   changes storage, outlet location and downstream yield.
3. **Filling time.** Compare empty and partly filled basins across wet
   and dry intervals. Track time to first spill, equilibrium or dry-out in
   both planetary orbits and elapsed years. Today's overflow alone cannot
   establish how long a lake took to fill.

### Planetary water, tectonic boundaries and coasts

- Before offering inventory-driven generation, separate continental crust
  supply from the land target. Reconcile connected ocean, lakes, isolated
  depressions, land ice and atmospheric water. Check very small and very
  large inventories, moving erosion base levels and newly exposed seabeds.
- Review Water world's shelves, Shattered's large islands and seed 5's
  flooded rifts. Distinguish wide shelves from long paths through narrow
  straits. Check highland extent and rift-lake shape across resolutions.
- Longer-term questions include multiple contacts at plate junctions,
  crustal mass balance, changing plate boundaries and motion, exhumation,
  stratigraphy and underground drainage. Keep these distinct from
  [historical playback](world-engine.md#epochs).

### Evidence for future decisions

Compare matched causes on fixed terrain first, then regenerate contrasting
worlds. Use Earthlike and Frozen seed 7 at resolution 256 for continuity
with the ice studies. Keep tests focused on the affected process. Check
sensitivity to resolution and elapsed time, then apply the
[release checks](world-engine.md#release-checks) at both product resolutions.
