# World engine circulation and streamlines

Authors should see where winds turn around pressure systems and where
currents follow coasts, separate and recirculate. A steady trade wind or
a quiet basin should remain possible. Derive every turn from the planet
and its physical state. Never add noise, decorative vortices or curvature
to reach a visual target.

**Circulation development is closed for this iteration.** Keep the Phase A
ocean solver, Phase B winds and D1 streamlines. The
[Maps contract](../maps/MAPS.md#layers-and-inspection) defines what
authors see. Keep visibility defaults, saved choices, season controls
and point measurements. The remaining work is [release verification](#verification-and-release).
It does not require a new solver, finer grids or additional time selections.

## Delivery order

| Phase | Decision | What remains |
| --- | --- | --- |
| [A. Ocean convergence](#phase-a-ocean-convergence) | Keep the converged seasonal basin solution | Retain the slow-basin checks and verify compatibility and resource use |
| [B. Atmospheric circulation](#phase-b-atmospheric-circulation) | Keep the pressure and drag balance that drives A | Verify regional rainfall, biomes and storm tracks. Keep the evolving atmosphere experimental |
| [C. Upper-ocean dynamics](#phase-c-upper-ocean-dynamics) | Preserve the momentum and heat transport experiments in tests | Defer further work until a cheaper model can demonstrate a regional transport benefit within budget |
| [D1. Replace arrows](#d1-replace-arrows) | Keep streamlines over the A and B fields | Finish visual, export and desktop checks |
| [D2. Choose the physical grids](#d2-choose-the-physical-grids) | Keep 64 cells per face edge for both fields at both production terrain resolutions | Defer finer grids pending evidence of a physical benefit and enough memory |
| [D3. Preserve the meaning of time](#d3-preserve-the-meaning-of-time) | Keep twelve orbital sector means and duration-weighted annual vectors | Retain averaging checks. Defer snapshots until validated transient states exist |

Compare arrows and streamlines on the same reference worlds at fixed
scale before changing resolution. Keep the [freeze and thaw investigation](world-engine-realism.md#improving-freeze-and-thaw-integration)
open. Hold ice fixed when isolating circulation, then repeat the coupled
checks before attributing regional ice changes to currents. Preserve
[Atlas compatibility and desktop priorities](atlas-redesign.md#atlas-and-studio-priorities).

## Performance gates

Apply the [Maps limits](../maps/MAPS.md#source-and-budgets) and
[world engine release checks](world-engine.md#release-checks) to each
candidate and to all adopted phases together. No phase gets a fresh
allowance. A small increase must fit inside the existing limits.

| Measurement | Gate |
| --- | --- |
| Full release generation at Standard 512 and Detailed 1024, including physical product adapters | Under 8 s at each resolution |
| Peak working memory | At most 1.5 GiB (1,610,612,736 bytes). Measure generation, epoch preparation and rendering, including concurrent live views |
| Cancellation and epoch changes | Cancel within 100 ms. Target 1.5 s for a 512 epoch |
| Accepted source and derived products | 32 MiB source, 4 MiB derived GeoJSON. Keep the existing feature, coastline and [cache limits](../adr/0004-physical-world-authority-and-determinism.md) |
| [Atlas rendering](atlas-redesign.md#performance-and-memory) | Target 15 ms per vector tile, 50 ms standard raster, 55 ms median and 85 ms worst double-resolution raster |

- [ ] **Establish the baseline.** Build the unchanged release and candidate
  with identical settings on the same machine. Record revision, hardware,
  OS, worker count and build options. Alternate at least five fresh-process
  runs per matched case, excluding compilation. Record median and worst wall
  time, maximum process resident memory, peak live allocations and retained
  memory after release. Measure warm reuse separately. Include allocation
  overlap during worker batches, packing, scene replacement and cancellation.
- [ ] **Detect cumulative regressions.** Compare each case to both the
  original baseline and the preceding accepted phase. The proposed target
  is at most 5% cumulative growth in each of median generation time and
  peak working memory. Repeat measurements above 5% to establish variance
  and explain the benefit.
  Address any repeatable increase above 10% in either metric before adoption,
  even with spare budget. A hard limit breach blocks adoption at any delta.
  If the baseline already exceeds a limit, isolate and fix that overrun.
- [ ] **Find the cost.** Time climate passes during erosion, final spin-up,
  monthly solves, transport, product conversion, rebuild, epoch and first
  visible tiles separately. Measure cold and warm navigation with one and
  two panes on macOS and Windows. Include the known
  [epoch memory risk](world-engine.md#epoch-response-and-resource-limits).
  Verify that opening a map has not absorbed work removed from generation.
- [ ] **Screen expensive prototypes early.** Calculate remaining seconds
  and bytes per matched case from the measured baseline, crediting only
  the work and live buffers the candidate actually replaces. Measure one
  representative orbit, multiply by the required spin-up and erosion passes,
  then verify the estimate in a complete run. Stop scaling a prototype that
  cannot fit. Retain a slower reference solver only in focused experiments.
- [ ] **Recover headroom.** First remove redundant solves, reuse bounded
  scratch space and share immutable geometry. Then compare fewer concurrent
  months, reduced state and a coarser grid against the same accuracy tests.
  Keep the last validated model if a candidate fails. Never choose physics,
  iteration counts or resolution by elapsed time, free memory or worker count.

## Phase A. Ocean convergence

The former 32 passes preserved cell volume even when the basin circulation
was still changing. Refinement strengthens currents and can change regional
headings. Long straight stretches can persist under steady winds. The
[current model](../maps/MAPS.md#layers-and-inspection) still has no evolving
ocean momentum.

- [x] **A1. Reproduce and isolate.** The release study freezes the final
  predictor wind, ice, wet edges, rotation and drag in all twelve sectors
  of the four 256 reference worlds below. Replay the original alternating
  updates at 32, 128, 512, 1,024, 2,048 and 4,096 passes against 8,192.
  Also compare Shattered at 128 and Water World and Archipelago at 512
  against 16,384 passes with seed 831429 and the product's orbital
  eccentricity. On Water World, compare all twelve sectors against 65,536
  ordinary sweeps for seed 7 at 64 and seed 831429 at 32. The latter uses
  the Atlas solstice fixture with 85° tilt, a 12-hour day, half a solar
  mass, a circular orbit and fresh water. Use the same 65,536-sweep
  reference for Earthlike seed 1 at 64 with a +10 °C offset. Its slow
  current can drift almost uniformly until a channel reaches its limit.
  A narrow channel on Shattered can still reverse after the
  basin average appears stable. Broad seas stress the acceleration step.
  Check closed pools, a shallow bottleneck, coast barriers, cube seams,
  a rectangular gyre and grounded ice separately.
- [x] **A2. Define convergence.** Compare differences of streamfunction
  across faces so a constant offset cancels. For each connected basin,
  require the L2 norms of transport change over 16 sweeps and of the
  constrained update residual to be at most 0.001 and 0.0001 of the
  transport norm respectively, with an absolute floor of 10⁻⁸ m³/s
  added in quadrature. Halve the residual tolerance on the accelerated
  attempt because changes can briefly stall in a narrow strait under
  rotating wind stress. Require each face to respect its transport limit
  and change by at most 0.5% of that limit in the block. Two isolated
  pools with known solutions test both a capped and a nearly still flow.
  Test volume closure independently.
- [x] **A3. Compare algorithms.** Start each sector from rest. A previous
  month's solution can lock a narrow channel at a different limit. Share
  basin geometry and coefficients, allow boundary currents to develop
  under ordinary relaxation, then accelerate only with constrained updates.
  On grids with 64 cells per face edge, compare the largest and smallest
  active diagonal weights, excluding grounded corners. If their ratio
  exceeds 4,096, use 320 ordinary sweeps instead of 192 before acceleration.
  This calibration uses the same total work limit and convergence tests.
  Extrapolate separately in basins with aligned changes. Reduce acceleration
  by 5% of the boost above ordinary relaxation when the residual triples
  in the first two accelerated blocks. Restart
  from rest if still unsettled at 640 sweeps, or 2,560 with reduced
  acceleration. Start the retry with ordinary relaxation. After 768 retry
  sweeps, tighten the relative change limit to 0.00001 and the residual
  limit to 0.00005 because small block changes can hide substantial
  remaining drift. Every four blocks, if successive changes are nearly
  parallel and decay geometrically, extrapolate the remaining change
  together for all corners in a basin. If the decay is too small to
  estimate the remaining change reliably, wait until the last quarter
  of the sweep budget and advance by at most four blocks of aligned,
  decreasing drift. Stop either advance at the first face to reach
  its transport limit. Advancing corners independently can lock a narrow
  channel in the wrong direction. Require an ordinary block to pass all
  convergence checks after any such advance.
  Poll cancellation each block. Stop with an explicit numeric error after
  24,576 total sweeps, including the first attempt.
- [x] **A4. Validate the coupled result.** The same water transport drives
  velocity, relative wind evaporation, floating ice drift and the input to
  conservative heat limiting. Test western intensification, reversed and
  calm winds, impermeable barriers, balanced exchanges and storage limits.
  Compare rainfall, ice, drift and coastal temperatures on unchanged beds
  and after regeneration. Rebuild each generated world from its accepted
  elevations and require identical hashes.

**Terrain compatibility.** Keep the original 32 alternating sweeps in
the temporary erosion passes. These supply annual water estimates and
can be far from a settled circulation on broad seas. Changing the erosion
grid also moves coastlines. Verify identical millimetre elevations against
the pre-A engine, then solve the published climate on the finished bed.
Revisit the erosion approximation with the matched-terrain checks in B.

**Numerical acceptance.** Require less than 1% relative RMS transport
error in every active basin against the refined cold start and after
2,048 additional ordinary sweeps. Use 10⁻⁸ m³/s absolute error for
near-zero reference norms. Refine the reference again if the final
doubling changes transport by 0.5% or more. Check the signed transport at
the strongest reference face to within 1% and inspect local changes in
shallow or narrow openings. Across 120 reference sectors with Phase B
forcing, the largest basin error was 0.6813% and the largest error at
the strongest reference face was 0.8042%.

- [ ] **Check local channel flow.** On Earthlike seed 1 at 64 with a
  +10 °C offset, month 6 had a local speed difference of 0.167 m/s
  despite a basin error of only 0.402%. The other 119 sectors stayed
  below 0.028 m/s. Compare the signed flow at the affected opening with
  the 65,536-sweep reference and check for a reversal or a change in
  heat transport before relying on the basin average there.

**Cost carried forward.** Keep the pre-A release at `a2bdb9d5` as the
cumulative baseline and `a05dc852` as the Phase A comparison. Retain
Earthlike and Shattered at 512 and 1024, Archipelago at 512 and Water
World at 512 in the performance matrix. With Phase B forcing, all six
cases met the cumulative 5% targets on Apple M4 Pro with 12 workers
and seed 831429. Water World's broad ocean needs longer damped solves.
Keep repeating it because its median time is sensitive to solver
settings. Peak process resident memory grew by less than 2% against
the pre-A baseline across the generation cases. A single 1024 Earthlike
epoch can exceed 1.3 GiB, so concurrent views still need a separate
memory check.

- [ ] **Release checks.** Complete the [performance gates](#performance-gates)
  for live and retained allocations, concurrent desktop views and both
  platforms. Review compatibility before distributing changed V2 worlds.
  The longer warmup changes the climate hash for Earthlike seed 1 at
  64 with the default temperature offset. Include this case when checking
  older sources and downstream products. Keep hash validation intact.

## Phase B. Atmospheric circulation

**Current decision.** Use a [seasonal surface balance](../maps/MAPS.md#layers-and-inspection).
The rotating belts supply the background forcing. Temperature departures
from the zonal mean supply a regional pressure gradient. Limit the
thermal response over open water to 5 m/s. The assumed heated layer
is 1.5 km deep at the equator and tapers with the cosine of latitude.
The temperature contrast fades linearly with height. A two-hour drag
time and additional resistance across ridges describe the surface.
These are effective parameters for regional means.
Under fixed heating, pressure and density scale together. Surface pressure
still influences the energy balance and wind stress on water.

**Regional forcing.** A five-cell average spans roughly 780 km near
the centre of a face on an Earth-sized world at climate resolution 64.
It blurs contrasts across coastal plains and narrow seas. Use the
atmospheric mixing length of 100 km for a Gaussian average over the
cell and its immediate neighbours, weighted by surface area and physical
distance across face boundaries. This retains regional fronts while
attenuating isolated cell jumps. Rotation already reduces the response
away from the equator, so the former squared cosine taper is too strong
for this balance.

**Time and cost.** The single-layer comparison conserves column mass,
transports momentum through shared spherical faces and treats drag and
rotation implicitly. It tracks forcing work, drag, implicit damping and
the net energy change in the transport step. Even one orbit at 64 cells
per face edge exceeds the full generation allowance when projected from
timed steps. Keep this as a release experiment. Reconsider an evolving
layer if a cheaper treatment of fast waves passes the same tests. Defer
two layers until a shear-sensitive process justifies the extra cost.

- [x] **B1. Build the smallest useful rotating atmosphere.** Compare a
  single active layer with a two-layer prototype if vertical shear matters.
  Evolve column mass and horizontal momentum on the sphere. Derive pressure
  gradients from mass and thermal structure. Include planetary rotation,
  transport of momentum, surface drag, terrain blocking and differential
  heating. Account for each source and loss of energy. Avoid applying the
  old thermal wind correction a second time.
- [x] **B2. Resolve time in the comparison model.** Choose stable substeps from
  grid spacing, wave and flow speeds and rotation. Test a bounded implicit
  treatment of fast terms if explicit steps dominate. Use actual sector
  durations, integrate through the year boundary and compare spin-up from
  rest and from the belt solution. Compare halved timesteps at equal elapsed
  time. For unsteady states compare seasonal statistics over repeated orbits.
- [x] **B3. Establish causes.** Start with a resting uniform atmosphere,
  then isolate a pressure anomaly, a heated continent, a mountain range and
  an ocean planet. Check flow around highs and lows in both hemispheres,
  equatorial crossing, drag, windward uplift and lee shelter. Vary rotation,
  tilt, year length, radius, gravity and surface pressure separately. Use
  reversed and zero rotation as solver controls without expanding author inputs.
- [x] **B4. Verify the coupled result.** Publish tangent velocity means and derive
  ocean stress from the resolved winds. Compare mean stress with stress
  computed from mean wind. Use consistent steering for maritime heat, ice
  drift, evaporation, rainfall and storm tracks. Audit the existing poleward
  moisture correction and zonal mixing for duplicate transport. Compare
  cheaper erosion passes against final-field forcing on matched terrain.
  Rebuilding from the same elevations reproduces the new climate.
- [x] **B5. Choose the least costly adequate model.** Compare a pressure
  balance with drag, a time-evolving single layer and, only where justified,
  two layers. Use identical heating and terrain. Measure cross-mountain
  transport, seasonal wind reversal, pressure gradients and rotational flow.
  A diagnostic balance can improve regional means if transient dynamics
  exceed the budget. Keep transient weather claims out of that result.

**Coupling limits.** Seasonal maritime heat, ocean stress and ice drift
use the predictor temperatures. The same balance reads final temperatures
for published winds, evaporation and rainfall. Stress uses the sector
wind because the diagnostic model has no within-sector fluctuations.
Storm tracks still use its zonal component plus beta drift. Surface wind
alone does not establish vertical shear. Retain poleward eddy moisture
transport and zonal heat mixing for unresolved motion. The new balance
transports neither heat nor moisture a second time. Erosion retains the
old correction on temporary terrain only. On the eight temporary beds
from the four reference worlds, annual land rainfall differed from the
full solve by less than 5% in the mean but by 8–16% in relative RMS.
Use the full solve for published fields. Recheck local drainage before
changing the erosion approximation.

**Regional checks.** Compare neighbouring winds and the change in
heading 150 km downwind, transporting the initial vector along a great
circle before comparing it with the local wind. Weight by area and
sector duration and exclude speeds below 1 m/s. Holding temperature
fixed, the clearest gains in turning are over land and near coasts.
Open ocean winds can still turn less than in Phase A. A larger turning
angle alone does not justify deeper heating or weaker drag.

Between 15° and 35° the west coasts gained rain and the east coasts
lost rain in all four reference worlds. On Shattered seed 7, annual
east coast rainfall fell from about 1,358 to 1,074 mm. Review the
resulting biome changes before release. The share of storm tracks near
zonal wind jumps above 2 m/s across a cell edge increased but stayed
below 0.33% in these worlds. Recheck this on other basin shapes.

**Exit.** Demonstrate that moving a thermal contrast or mountain moves the
regional response, while uniform forcing creates no persistent grid-aligned
vortices. Bound mass drift, track energy input and dissipation, and verify
seasonal reversal and transport under refinement. Recheck the
[rainfall comparisons](world-engine-realism.md#rainfall-and-seasonal-circulation)
and [storm shear questions](world-engine.md#d2-additional-hazard-fields)
before releasing the changed downstream products.

## Phase C. Upper-ocean dynamics

**Deferred research.** Keep C1, the C2 fixtures and the identical-forcing
part of C4 available in tests. Defer the remaining C2 checks, C3, further
C4 coupling and C5. The regional return flow does not establish eddy
shedding, heat transport remains sensitive to resolution and the evolving
layer exceeds the regression allowance. Generation, reconstruction and
display continue to use A and B. D1 has no dependency on C.

The following questions and acceptance checks apply if research resumes.
Use A as the large-scale reference. The new question is whether a current
can carry momentum away from a coast, become unstable and shed a rotating
body of water. An eddy should draw energy from resolved flow or density
contrasts and decay through identifiable losses.

- [x] **C1. Isolate momentum.** Start with an active upper layer over a
  resting interior. Evolve layer thickness and horizontal momentum across
  connected wet faces. Include free-surface or interface pressure, Coriolis
  acceleration, wind stress, nonlinear momentum transport, drag and mixing.
  Keep layer thickness positive, respect sill depth and retain the fine
  coastline and grounded-ice barriers. Keep mean sea level and accepted
  geography fixed during this experiment.
- [ ] **C2. Test instability.** Compare a wind-driven basin, a boundary
  current leaving a headland, a jet with shear and a quiescent control.
  Measure separation location, cross-stream velocity, rotation, eddy energy,
  heat carried across the jet and decay after stress stops. Move the headland,
  weaken the shear and rotate the fixture across cube seams. Repeat at finer
  spacing and shorter steps to distinguish a physical instability from a
  grid artifact. Do not prescribe eddy positions or counts.
- [ ] **C3. Evaluate a second active layer only if needed.** Compare vertical
  shear and density-driven instabilities with the single-layer result at
  equal forcing. Account for heat exchanged across the interface. Keep the
  planet's uniform salinity until [regional salt budgets](world-engine-realism.md#c3-regional-salinity)
  are verified. Defer the extra layer if it adds cost without a reproducible
  improvement in regional transport.
- [ ] **C4. Couple conservatively.** First replay identical monthly stresses
  through A and C. Then feed B into C and return ocean heat and ice changes
  to the atmosphere on a bounded schedule. Accumulate volume and heat fluxes
  during substeps, including correlations lost by averaging velocities.
  Reconcile wind work, friction, ice shielding, freezing and melting. Replace
  overlapping heat redistribution only after checking the regional budget.
- [ ] **C5. Decide how often to couple.** Compare one-way forcing, a
  predictor followed by one correction, and a more frequent reference
  exchange over the same elapsed time. Measure changes in strait transport,
  coastal heat convergence, evaporation and ice-edge position. Keep the
  fewest exchanges that reproduce the reference response within the error
  seen when halving the reference timestep. Retest at extreme year lengths.

**Exit.** Verify stable basin volume, balanced heat and ice exchanges,
impermeable barriers and plausible boundary currents across presets.
Require repeatable separation and recirculation in adequately resolved
forced cases, and decay without sustained forcing. If eddies remain below
the affordable resolution, keep the verified large-scale circulation and
record the unresolved scales. Do not draw invented small currents.

### What the first layer resolves

Keep A driven by B for generated and reconstructed maps. The experimental
layer starts at rest, with a moving depth limited initially by the bed and
50 m. A trial density contrast of 0.2% sets the interface restoring force.
Heat travels with the water as a passive tracer. The prescribed ice cover
shields the water from stress and locks fully frozen columns. There is no
phase change or return of heat to the air in this experiment.

The first C4 replay uses the same twelve predictor winds and ice masks as
A. On Shattered seed 7 at 64 cells per face edge, volume and tracer drift
stay below one part in ten billion. One orbit from rest carries about 15%
of A's root mean square face transport. This measures initial adjustment.
One orbit costs about seven times the twelve serial A solves.
Repeating it at both published wind updates
would exceed the [regression allowance](#performance-gates) before adding
any erosion passes. Keep this solver limited to focused experiments.

The C2 jet loses energy after wind stops. Starting from
rest, neither the 32 nor the 64 grid shows a return current in the first
month. After 360 days of forcing, the 64 grid shows a weak reversal that
disappears when the basin crosses a cube seam. At 128 cells per face edge
in the regional test, the reversal follows the cape within one cell when
the cape moves, the basin rotates or the timestep shrinks. It disappears
when the cape is removed or the wind shear is weakened. This supports a
local return flow. A ten-day mean cannot establish eddy shedding or locate
the point where the current first leaves the coast.

Use the upstream temperature slope only in connected, unfrozen water
where both differences agree in sign. This reduces numerical smearing of
a gradual front while keeping heat conserved and temperatures within the
original range. A sharp front remains sensitive to grid spacing. Compare
equal-duration tracer releases after 180 and 360 days of forcing. Separate
mean transport, correlated fluctuations and the numerical correction.
Even with the smaller correction, cross-jet heat transport varies strongly
with spacing and adjustment time. Keep the donor-cell comparison.

Before coupling, verify detachment and track rotating water over longer
windows. Require regional heat fluxes to settle under spatial and temporal
refinement. Test a cheaper treatment of the coastal jet within the
[performance gates](#performance-gates). Defer C3 and the remaining C4–C5
comparisons until the single layer meets these checks.

## Phase D. Resolution, time and streamlines

### D1. Replace arrows

- [x] **Define one reading.** A streamline follows the selected velocity
  field at a fixed epoch and season. It is neither a travel route nor an
  object's path through changing weather. Use repeated tapered marks along
  the line for direction and a legible stroke-width scale for local speed.
  Distinguish air and water even when both layers are on. Explain the scales
  in legends, retain exact speed and bearing in Inspect, and avoid using
  line length or density as a speed cue.
- [x] **Trace shared geometry.** Sample the same vectors as Inspect through
  `daena-physical`. In `daena-atlas` integrate both ways in the local tangent
  plane with a midpoint step, transport directions across faces and project
  the result. Bound step length by field spacing and projected error. Stop
  at missing readings, calm flow, a closed loop or a bounded trace length.
  Start with the existing visibility cutoffs of 0.1 m/s for wind and
  0.001 m/s for water. Check the whole water stroke against connected open
  sea and visible ice, including thin islands, narrow isthmuses and bends.
  Preserve measurements under ice.
- [x] **Make tiles agree.** Use deterministic world-aligned starting points,
  stable spacing priorities and a bounded margin for neighboring traces.
  Clip after tracing. Preserve direction-mark spacing across tile boundaries,
  world wrap, poles and regional crops. Compare adjacent tiles requested
  in opposite orders with a single continuous render. Bound samples, vertices
  and cache bytes per scale. Key derived geometry by physical identity,
  epoch, sector, layer, projection, scale and renderer revision. Cancel stale
  work and skip hidden layers. Keep geometry out of accepted world data.
- [x] **Cover every existing surface.** Replace wind arrows in
  [physical preview](../maps/MAPS.md#previewing-and-creating-a-world)
  and editor views using their existing annual and solstice selections.
  Replace wind and upper-ocean arrows in Studio and
  [static prints](../maps/MAPS.md#static-atlas-rendering), including
  compatible wind rendering. Share the tracing rules across Rust and the
  frontend raster path with common fixtures. Preserve existing layer IDs,
  older presets, empty selections, projection and export provenance. Update
  help, hidden-layer reasons, legends, accessibility text and rendered tests.
  Leave river symbols and authored drawings alone.
- [ ] **Verify visually and numerically.** Test constant flow, circular
  flow, opposing winds, stagnation and a coastal jet. Compare line tangents
  against projected point readings before and after simplification.
  Check for false joins, edge gaps, duplicate strokes, reversed direction,
  aliasing and labels obscured at both display scales. Compare Tauri views
  and independently opened PNG, SVG and PDF exports at matched locations.
  Preserve vector paths where supported. Run the
  [Atlas desktop checks](atlas-redesign.md#desktop-verification).

**Current scope.** Studio and terrain prints share the same projected
paths. Compatible wind rendering uses the same tracer on its annual
raster. Preview and editor use their own sampled wind grid with the
same midpoint, direction and speed rules. The shared fixture checks
opposing directions, the taper and the calm cutoff. Each trace extends
at most 52 pixels in each direction. The 76-pixel margin covers tracing,
spacing and removal of short fragments. No geometry is saved in worlds.

Water strokes check the terrain and ice at pixel centres covered by the
line, including the round ends of direction marks, at both 1× and 2×.
At overview scales the centreline also samples at half a terrain cell
or less to catch small islands. These are finite samples. Narrower
features can still fall between them.

**Verification so far.** Compare narrow crops with continuous paths at
both poles and across the date line in both projections. The geometry
test checks the ordered segments and their widths. The release profile
compares concurrently rendered annual and solstice tiles with serial
renders of the same shared terrain. Keep the export cancellation and
cache rebuild check enabled for both motion layers.

The native protocol test pans two different worlds across the date line
at 1× and 2×, changes season and epoch in one pane and closes it with
every vector slot occupied. The other pane must keep serving the same
tiles. The release profile also cancels an admitted current tile. Host
measurements exclude WebViews. Measure the desktop process group separately.

**Desktop release checks.** The macOS check covers two live worlds at
each production resolution with both motion layers enabled, including an
epoch change in one pane. Sample the combined physical footprint of the
host and its WebKit helpers at the same instant. Keep peak process RSS
separate, since shared pages can appear in more than one process.
Repeat the [Atlas desktop checks](atlas-redesign.md#desktop-verification)
on Windows with WebViews included. Restore an occluded window while
its first frame is pending and check that it reaches Ready without Refresh.
Check fractional zoom around thin islands, polar crops and ice edges crossing
the date line at both display scales. Compare the [performance matrix](atlas-redesign.md#performance-and-memory)
with the native host profile, including open-ocean sites and large prints.
Keep the existing grids and seasonal means until a refinement earns its cost.

**Exit.** Authors can read direction and relative speed at world and
regional scales. Panning, print size and tile order leave the physical
answers unchanged. The display-only change preserves generation hashes,
adds no generation work and meets the rendering targets. Keep the
[Maps layer contract](../maps/MAPS.md#layers-and-inspection) and the
[Atlas ocean checks](atlas-redesign.md#8e-oceans) aligned.

### D2. Choose the physical grids

**Decision.** Keep the atmosphere and ocean at 64 cells per face edge for
both Standard 512 and Detailed 1024 terrain. Doubling the climate grid to
128 quadruples its cell count to 98,304, beyond the current 16-bit seasonal
index limit. The two-world Detailed check on macOS left about 79 MiB of
the 1.5 GiB working limit during an epoch change, including WebKit. That
margin must also cover variation across worlds and platforms.

**Deferred research.** The [C2 headland experiment](#what-the-first-layer-resolves)
supports a local return current at 128. The tracer tests still show strong
sensitivity to grid spacing and adjustment time. If coastal transport becomes
a priority, start with an ocean-only comparison on fixed terrain. Require a repeatable
improvement in separation, channel flow or heat transport under refinement
and apply the [performance gates](#performance-gates) before changing either
production grid. More curved lines alone do not justify the cost.

- [ ] Compare the existing 64 cells per face edge with 128 and 256 for
  atmosphere and ocean separately. Try 512 for ocean research only after
  estimating the cost. Vary terrain resolution independently. Report ground
  spacing and the smallest reliably resolved circulation scale for each
  planet size. Compare transport across grids using area and shared-face
  weights. Prevent coarse transfers from reopening a blocked channel.
- [ ] Budget memory before allocating. Six faces at 256 need 36 MiB for
  twelve months of two `f32` components. At 512 that single field needs
  144 MiB before ice, pressure, fluxes or worker scratch. Audit and widen
  16-bit indices and sentinels where needed in climate seam neighborhoods,
  ocean connectivity and seasonal current and ice storage before increasing
  the grid. Test dense wet and fully frozen worlds for overflow.
- [ ] Keep only necessary time levels live, accumulate means online and
  compare packed outputs against uncompressed readings near calms, poles
  and coasts. Check quantization, saturation, precision and reconstruction.
  Evaluate a finer transient solve with conservative restriction to the
  published grid. Reject it if the benefit disappears from both visible
  fields and transported quantities.

**If research resumes.** Choose the cheapest deterministic configuration
that preserves the verified response across resolutions and fits the
cumulative budgets.
Keep terrain choices at 512 and 1024. Zoom and hardware cannot select a
different physical solution.

### D3. Preserve the meaning of time

**Decision.** Retain the existing twelve orbital sector means. Annual wind
and current readings average vector components in a common frame, weighted
by sector duration. Recombining the twelve published readings reproduced
the annual vectors to floating-point precision on an Earthlike world with
a circular orbit and a Shattered world with an eccentric orbit. This check
verifies the published averages. Flow within a sector remains unresolved.

- [ ] **Release checks.** Repeat the weighted comparison for both fields
  with unequal sector durations. Check opposing flows that cancel, both
  solstices and continuity across the year boundary. Distinguish mean flow
  from mean speed and integrated heat transport. Strong opposing seasonal
  flows can produce a weak, smooth annual field.
- [ ] **Deferred snapshots.** A and B provide seasonal balances. Revisit a
  within-season view only when a validated evolving atmosphere or
  [upper-ocean model](#phase-c-upper-ocean-dynamics) resolves useful
  transient motion within budget. Compare a deterministic sample against
  its sector mean.
  A snapshot needs a reproducible sample time, bounded reconstruction,
  matching inspection and export, and a compatibility decision for presets.
  Keep it separate from the calendar, geological epoch and authored history.
  Leave it out if it requires unbounded replay or additional durable fields
  beyond the current contract.

Real-time weather, daily forecasts, a general-purpose fluid simulation and
deep-ocean circulation remain [outside the physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md#5-not-in-this-roadmap).

## Verification and release

Keep the following checks open alongside the [performance gates](#performance-gates)
and [D1 desktop checks](#d1-replace-arrows). Apply the experimental checks
in B, C, D2 and D3 only if the corresponding research resumes.

- [x] **Atlas generation.** Keep the [slow ocean cases](#phase-a-ocean-convergence)
  in the refinement study. The Atlas release tests exercise both solstice
  views and preparation and rendering of unusual worlds. Generation must
  succeed before the tests can check the views.
- [x] **Atlas terrain checks.** The generated source identity includes
  climate hashes, so changing climate can move fine detail even where
  elevation stays the same. Check exact overview pixels with both the
  original detail placement and the current source. Replay the original
  runoff and detail placement for the stream density and ascent limits.
  On the current world, also check the visible network and look for
  downhill alternatives to climbs. Keep the broader
  [tributary questions](atlas-redesign.md#open-questions) open.
  Check vegetation contrast in the original crop and across nine current
  sites. Isolate canopy grain from relief and rock texture. Verify that
  fully surrounded land ice in a Frozen world retains some relief after
  smoothing. Run these release checks alongside both Atlas generation cases.
- [ ] **Process checks.** Start with fixed terrain at 256 on Earthlike
  seeds 5 and 7, Shattered 7 and Frozen 7. Add ocean-only, dry, island,
  enclosed and connected controls. Compare local bearing changes, curvature,
  vorticity, persistent gyres and transports by latitude, coast distance and
  season. Count each moving neighbor pair once, excluding blocked edges and
  subthreshold flow. Use these diagnostics to find artifacts, never as a
  quota for turns. Compare Earth observations at matching scales and averaging
  intervals only for Earthlike settings.
- [ ] **Refinement checks for B and any future C research.** At fixed geometry compare one,
  two and four substeps per stable base interval, then refine space with
  time error controlled. Track area-weighted seasonal means, extremes and
  integrated fluxes across the same physical sections. Require shrinking
  errors on controlled fixtures. For unstable cases compare distributions
  over matched intervals and repeat with a longer sample. Set tolerances
  from the reference uncertainty before comparing cheaper candidates.
  Reject a model that reverses the measured regional response outside it.
- [ ] **Product checks.** Regenerate both production resolutions with
  contrasting presets and seed 831429. Include high tilt, short and long
  days and years, eccentric orbits and different radii. Use the
  [Atlas comparison matrix](atlas-redesign.md#performance-and-memory)
  for zooms, epochs and display scales. Check changed coastlines, rain,
  ice, runoff, rivers, biomes and hazards against matched controls.
- [ ] **Identity and cancellation.** Follow [world identity and ownership](world-engine.md#world-identity-and-ownership).
  Verify generation against reconstruction from accepted elevation, across
  worker counts, cache states and reloads. Check epoch zero, direct seeks
  and playback in both directions. Cancel during solves, packing and tile
  generation. Leave the prior map and authored content intact. Review source
  compatibility before distributing changed physics. Never silently reuse
  stale derivatives or rewrite accepted hashes to hide a mismatch.
- [ ] **Focused entry points.** Run the checks below alongside fresh-process
  peak memory measurements. The 512 and 1024 timing tests alone cannot
  establish the memory or desktop results.

```sh
rtk cargo test -p daena-worldgen --locked --offline wind_curl_drives_a_reversible_gyre
rtk cargo test -p daena-worldgen --locked --offline --release ocean_transport_refinement -- --ignored --nocapture
rtk cargo test -p daena-physical --locked --offline --release generation_meets_the_time_budget -- --ignored --nocapture --test-threads=1
rtk cargo test -p daena-atlas --locked --offline streamline -- flow_lines wind_lines cartography_cancel_and_cache_rebuild_for_vector_documents
rtk proxy env ATLAS_FLOW=1 cargo test -p daena-atlas --locked --offline --release cartography_profile -- --ignored --nocapture
rtk cargo test -p daena --locked --offline --lib independent_flow_panes
rtk proxy env ATLAS_N=1024 MallocLargeCache=0 cargo test -p daena --locked --offline --lib --release circulation_pane_profile -- --ignored --nocapture --test-threads=1
rtk deno task check:maps:physical
rtk deno task check:maps:atlas
rtk deno task check
rtk deno task build
```

Repeat the pane profile with `ATLAS_N=512`. On macOS the bundled app
sets `MallocLargeCache=0` through Launch Services to limit retention of
large freed buffers across epoch changes. This applies throughout the app.
Compare with the variable unset in separate test processes. Measure the
test executable separately from Cargo and record peak RSS, live heap and
physical footprint separately. On Windows omit the allocator setting.

The following studies remain available for deferred atmosphere and ocean
research. Run them when evaluating a new evolving layer.

```sh
rtk cargo test -p daena-worldgen --locked --offline --release atmospheric_orbit_study -- --ignored --nocapture
rtk cargo test -p daena-worldgen --locked --offline --release climate::ocean::dynamics
rtk cargo test -p daena-worldgen --locked --offline --release upper_ocean_ -- --ignored --nocapture --test-threads=1
```

For each phase record the chosen approximation, affected author-visible
behavior, limits and unresolved checks in the relevant domain document or
plan. Keep benchmark logs with the test results. Mark the phase complete
only after its physical, performance and applicable desktop checks pass.
