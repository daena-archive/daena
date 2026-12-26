# Circulation release checks and deferred research

## Delivery order

Verify [ocean transport](#phase-a-ocean-convergence), [regional winds](#phase-b-atmospheric-circulation),
[streamlines](#d1-streamline-verification) and [annual averages](#d3-seasonal-averages)
against the [physical model](../maps/WORLD_MODEL.md#seasonal-circulation).
Apply the [performance gates](#performance-gates) and
[release matrix](#verification-and-release) together. Keep new dynamics,
finer grids and snapshots [deferred](#deferred-research).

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

- [ ] **Check local channel flow.** On Earthlike seed 1 at 64 with a
  +10 °C offset, month 6 had a local speed difference of 0.167 m/s
  despite a basin error of only 0.402%. The other 119 sectors stayed
  below 0.028 m/s. Compare the signed flow at the affected opening with
  the 65,536-sweep reference and check for a reversal or a change in
  heat transport before relying on the basin average there.
- [ ] **Release checks.** Complete the [performance gates](#performance-gates)
  for live and retained allocations, concurrent desktop views and both
  platforms. Review compatibility before distributing changed V2 worlds.
  The longer warmup changes the climate hash for Earthlike seed 1 at
  64 with the default temperature offset. Include this case when checking
  older sources and downstream products. Keep hash validation intact.

For the performance matrix use the pre-A baseline `a2bdb9d5` and Phase A
comparison `a05dc852`. Keep seed 831429 on Earthlike and Shattered at
512 and 1024, Archipelago at 512 and Water World at 512. Repeat Water
World because broad seas are sensitive to solver settings. Measure
concurrent views separately. One 1024 Earthlike epoch can exceed 1.3 GiB.

### A1–A4 regression criteria

- **A1** Freeze final predictor winds, ice, wet edges, rotation and drag
  across all twelve sectors of the four 256 reference worlds. Compare
  32, 128, 512, 1,024, 2,048 and 4,096 sweeps with 8,192. Include
  Shattered at 128 and Water World and Archipelago at 512 against
  16,384 with seed 831429 and product eccentricity. Use 65,536 for
  Water World 7 at 64, the Atlas solstice fixture (831429 at 32, 85°
  tilt, 12-hour day, half solar mass, circular orbit and fresh water)
  and the warm Earthlike case above.
- **A2** Require L2 norms for basin transport change over 16 sweeps and
  constrained residual at most 0.001 and 0.0001 of the transport norm, with a
  10⁻⁸ m³/s floor in quadrature. Halve the accelerated residual limit.
  Check face limits, change within 0.5% of each limit and volume closure
  independently. Include capped and nearly still isolated pools.
- **A3** Test cold starts, narrow openings, shallow bottlenecks, grounded
  ice, barriers, seams and a rectangular gyre. Check cancellation every
  block and explicit numerical failure at 24,576 sweeps including retry.
  After 768 retry sweeps check the tighter relative change and residual
  limits of 0.00001 and 0.00005. Require a passing ordinary block after
  extrapolation.
- **A4** Compare western intensification, reversed and calm winds, heat
  storage, rainfall, evaporation, ice drift and coastal temperatures on
  matched beds and after regeneration. Require identical millimetre
  elevations against pre-A and identical hashes on reconstruction.

**Numerical acceptance.** Require less than 1% relative RMS transport
error in every active basin against the refined cold start and after
2,048 additional ordinary sweeps. Use 10⁻⁸ m³/s absolute error for
near-zero reference norms. Refine the reference again if the final
doubling changes transport by 0.5% or more. Check the signed transport at
the strongest reference face to within 1% and inspect local changes in
shallow or narrow openings.

## Phase B. Atmospheric circulation

Compare erosion and final-field forcing on matched beds before changing
the approximation. Annual land rainfall differed by 8–16% in relative
RMS despite a mean difference under 5%. Recheck local drainage.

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

## Phase D. Desktop and seasonal verification

### D1. Streamline verification

Compare preview, editor, Studio, compatible wind rendering and prints.
Keep layer IDs, visibility, saved presets, measurements, legends and
accessibility text consistent. Check the 0.1 m/s wind and 0.001 m/s water
cutoffs and direction marks against Inspect, including currents hidden
by ice. Check round stroke ends, thin islands and narrow isthmuses at
both scales. Check the 52-pixel trace limit in each direction and the
76-pixel tile margin. Sampling at pixel centres and half-cell intervals can miss
smaller features.

- [ ] **Verify visually and numerically.** Test constant flow, circular
  flow, opposing winds, stagnation and a coastal jet. Compare line tangents
  against projected point readings before and after simplification.
  Check for false joins, edge gaps, duplicate strokes, reversed direction,
  aliasing and labels obscured at both display scales. Compare Tauri views
  and independently opened PNG, SVG and PDF exports at matched locations.
  Preserve vector paths where supported. Run the
  [Atlas desktop checks](atlas-redesign.md#desktop-verification).

**Seams and cancellation.** Compare narrow crops with continuous paths at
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
[Atlas ocean checks](../maps/ATLAS_CHECKS.md#8e-oceans) aligned.

### D3. Seasonal averages

- [ ] **Release checks.** Reconstruct annual wind and current vectors from
  the twelve sector vectors in a common frame, weighted by duration.
  Test both circular and eccentric orbits. Check opposing flows that cancel, both
  solstices and continuity across the year boundary. Distinguish mean flow
  from mean speed and integrated heat transport. Strong opposing seasonal
  flows can produce a weak, smooth annual field.

## Verification and release

Keep the following checks open alongside the [performance gates](#performance-gates)
and [D1 desktop checks](#d1-streamline-verification). Apply the experimental checks
in B, C, D2 and D3 only if the corresponding research resumes.

Retain the [Atlas terrain checks](../maps/ATLAS_CHECKS.md#circulation-and-terrain)
and [slow ocean cases](#phase-a-ocean-convergence) when changing climate.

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
- [ ] **Identity and cancellation.** Follow [world identity and ownership](../adr/0004-physical-world-authority-and-determinism.md#decision).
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

## Deferred research

### B1–B5. Evolving atmosphere

Revisit only if a cheaper fast-wave treatment fits the generation budget.
The estimated cost of a single orbit at 64 cells per face edge already
exceeds the allowance. Require a shear-sensitive process before testing two layers.

- **B1–B2** Balance column mass, momentum, pressure, rotation, heating,
  terrain drag and energy across spherical faces. Choose stable substeps
  from spacing, wave speeds and rotation. Compare implicit treatment,
  rest and belt starts, half steps, actual sector durations and repeated
  orbits across year boundaries.
- **B3** Isolate a uniform atmosphere, pressure anomaly, heated continent,
  mountain range and ocean planet. Check both hemispheres, equatorial
  crossing, uplift and shelter. Vary rotation including zero and reverse
  controls, tilt, year length, radius, gravity and pressure independently.
- **B4–B5** Compare mean stress against stress from mean wind. Check ice,
  heat, evaporation, rainfall and storm steering for double counting.
  Compare the least expensive adequate balance with evolving layers on
  identical terrain and heating. Measure cross-mountain transport, seasonal
  reversals, pressure gradients and rotational flow.

### Phase C. Upper-ocean dynamics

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

Use C1's active upper layer over a resting interior as the control.
Start from rest with depth limited by the bed and 50 m, a 0.2% density
contrast, passive heat transport and prescribed ice shielding. Recheck
volume and tracer drift against the Shattered seed 7 replay at 64 cells
per edge, where both stayed below one part in ten billion.
Preserve positive depth, sill and grounded-ice barriers, accepted geography
and mean sea level. Track momentum, pressure, rotation, stress, drag and
mixing. Compare the jet after 180 and 360 days of forcing. At 128 the
return flow followed the cape within one cell, but a ten-day mean cannot
establish detachment or eddy shedding. Separate mean transport, correlated
fluctuations and numerical correction against the donor-cell control.
Require heat fluxes to settle under refinement and a cheaper single layer
within budget before C3 or further coupling.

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
- [ ] **C4. Couple conservatively.** Use the identical-stress replay of A and C
  as a baseline. Feed B into C and return ocean heat and ice changes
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

### D2. Choose the physical grids

Keep the atmosphere and ocean at 64 cells per face edge for
both Standard 512 and Detailed 1024 terrain. Doubling the climate grid to
128 quadruples its cell count to 98,304, beyond the current 16-bit seasonal
index limit. The two-world Detailed check on macOS left about 79 MiB of
the 1.5 GiB working limit during an epoch change, including WebKit. That
margin must also cover variation across worlds and platforms.

**Deferred research.** The [C2 headland experiment](#phase-c-upper-ocean-dynamics)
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

### D3. Within-season snapshots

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
