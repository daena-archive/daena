# Physical world model

[Maps](MAPS.md#current-physical-world-product) defines what authors can
create and inspect. [ADR 0004](../adr/0004-physical-world-authority-and-determinism.md)
governs world identity, determinism and ownership. These assumptions
guide interpretation of the physical fields and [future research](../plans/world-engine-realism.md).

## Planetary diversity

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

## Terrain and coasts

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

## Climate and ice

The world engine supplies climate to Maps and Atlas. Climate calculations
leave elevation unchanged. Apply historical epoch offsets after deriving
the reference climate. See the [physical-world contract](MAPS.md#physical-world-contract)
and [circulation checks](../plans/world-engine-circulation.md).

- Seasonal winds, maritime heat and rainfall respond to rotation, orbit,
  land distribution, mountains and connected seas. Ocean heat and floating
  ice can move through water connections. They cannot cross land barriers.
- Track ice volume separately from area. Freezing and melting exchange
  latent heat. Moving ice conserves volume. Grounded ice cannot drift.
  A stable global mean temperature alone cannot establish local equilibrium.
- Keep land snow, glacier storage, meltwater and sea ice distinct.
  Only delivered ice can supply meltwater. A planet with no water supply
  must sustain no rain, lakes or rivers.

## Water and drainage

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

## River geometry

Each outgoing reach carries its own liquid discharge. Tributaries end
at a junction and the combined flow continues once. Use the receiving
water surface at lake and ocean mouths. Dry cells and sinks have no
outgoing section, including when the tracing threshold is zero.

Width × mean depth × mean speed must reproduce discharge. Channel shape
depends on material and valley confinement. Gravity, slope and resistance
affect flow speed. Equivalent rectangular sections, flat-reach gradients,
bed roughness and freshwater viscosity are estimates. A terrain cell's
width cannot determine the width of a channel.

[Atlas river views](ATLAS_CHECKS.md#8a-river-geometry) use these sections
for channel scale, depth shading and inspection. A seasonal change of snow
or ice leaves these orbital mean dimensions in place.

Point queries use the containing cell's routed discharge. Only the
display raster interpolates it. A receiving ocean or lake cell has no
outgoing river reach.

## Geography and epochs

Use physical areas and distances on the equiangular cube sphere, including
at seams and poles. A missing feature remains unresolved at that epoch.
A selection saved as authored geometry retains its extent.

At [epoch zero](MAPS.md#epochs-and-history) the model reproduces the
accepted world. A direct seek and playback from either direction must
agree. Bedrock, tectonics and reference elevations stay fixed. Temperature
forcing, lagged land ice storage and thermal expansion can shift shorelines.
Floating ice and stored land ice affect sea level differently. An imposed
temperature offset can differ from the resulting global temperature change.

## Seasonal circulation

Both production resolutions use 64 cells per face edge for atmosphere
and ocean. Annual wind and current readings average the twelve orbital
sector vectors in a common frame, weighted by sector duration. The
[streamlines](MAPS.md#layers-and-inspection) show the selected field.
Within-sector motion remains unresolved.

### A. Ocean transport

Each sector starts from rest. Seeding from the previous month can lock a
narrow channel at a different limit. The basin solution conserves volume
and limits transport across each face. The same transport drives velocity,
relative wind evaporation, floating ice drift and conservative heat
limiting. Temporary erosion passes retain 32 sweeps to preserve terrain.
The final climate uses converged transport on the finished bed.

### B. Atmospheric circulation

The seasonal balance combines rotating belts, pressure from regional
temperature contrasts, surface drag and ridge resistance. The assumed
heated layer is 1.5 km deep at the equator and tapers with the cosine of
latitude. Temperature contrast fades linearly with height. The mixing
length is 100 km, drag time two hours and thermal response over open
water at most 5 m/s. Pressure and density scale together under fixed
heating. Pressure still influences energy balance and wind stress.

Seasonal maritime heat, ocean stress and ice drift use the predictor
temperatures. The same balance reads final temperatures
for published winds, evaporation and rainfall. Stress uses the sector
wind because the diagnostic model has no within-sector fluctuations.
Storm tracks still use its zonal component plus beta drift. Surface wind
alone does not establish vertical shear. Retain poleward eddy moisture
transport and zonal heat mixing for unresolved motion. The balance avoids
double counting heat and moisture transport. Only temporary erosion
passes retain the earlier wind correction.

See the [circulation release checks](../plans/world-engine-circulation.md)
for convergence tolerances, regional comparisons and deferred experiments.
