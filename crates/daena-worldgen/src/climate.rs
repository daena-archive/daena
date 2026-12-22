//! Seasonal climate on a coarse cube-sphere, then a lapse onto the terrain grid.
//!
//! The energy balance and the moisture sweeps read the finished surface. They
//! do not write elevation. Reductions use fixed cell and chunk order.
//! Worker count never determines the grouping of floating-point sums.

mod atmosphere;
#[cfg(test)]
mod feedback;
mod ice_drift;
mod maritime;
mod mixing;
mod ocean;
#[cfg(test)]
pub(crate) mod regional_ice;
mod sea_ice;

use crate::par::for_each_cell_mut;
use maritime::Maritime;
use rayon::prelude::*;

use crate::grid::{cross, dot3, normalize, ChartStencil, CubeSphere, NONE};
use crate::{PlanetSettings, WorldError};

/// Month index of the northern-hemisphere summer solstice. Month 0 is the spring equinox.
pub const NH_SUMMER_SOLSTICE: usize = 3;
/// Month index of the northern-hemisphere winter solstice.
pub const NH_WINTER_SOLSTICE: usize = 9;

const MONTHS: usize = 12;
const BANDS: usize = 32;
const LON_BINS: usize = 64;
/// Largest same-month change that keeps the old `converged` meaning, K.
const SPINUP_TOLERANCE_K: f64 = 0.02;
/// Published pass: 20 years. Step 2's annual-equilibrium k = 20 worst
/// `t_rms` is 3.71 K; step 4's R3 sea-ice tail can outlast it, so this is a
/// fixed schedule state, not convergence.
const PUBLISHED_SPINUP_LIMIT: u32 = 20;
/// Published pass: 0.005 K RMS. Step 2's Earthlike drift reaches it at years
/// 23-42; with the 20-year cap this is a guard, not the usual stop.
const PUBLISHED_STOP_RMS_K: f64 = 0.005;
/// Published pass: 0.5 K largest change. Step 2's first max < 0.5 K is years
/// 6-31 on the warm worlds; this bounds flicker without the 0.02 K meaning.
const PUBLISHED_STOP_MAX_K: f64 = 0.5;
/// Published pass: 12 warm-up months. Step 2's worst land-rain error is
/// 2.33 % at 12 months against 6.27 % at 6.
const PUBLISHED_MOISTURE_WARMUP_MONTHS: usize = 12;
/// Erosion pass: 10 years. Step 2's annual k = 10 worst `t_rms` is 4.66 K;
/// erosion weights need the annual pattern, not the long tail.
const EROSION_SPINUP_LIMIT: u32 = 10;
/// Erosion pass: 0.01 K RMS. Step 2's Earthlike first crossing is years
/// 19-36 on most seeds; conservative for erosion weights.
const EROSION_STOP_RMS_K: f64 = 0.01;
/// Erosion pass: 0.5 K largest change, the same flicker bound as published.
const EROSION_STOP_MAX_K: f64 = 0.5;
/// Erosion pass: 12 warm-up months to establish vapour and soil water.
const EROSION_MOISTURE_WARMUP_MONTHS: usize = 12;
/// Sea-ice albedo from the 3x3 cover mean. Step 4's R3 keeps Earthlike sea
/// ice at 19.9 M km2 against 20.7 for R0 and halves the tail.
const SEA_ICE_ALBEDO_SMOOTHED: bool = true;
/// Minimum fractional cover for a month to count towards sea ice extent.
pub(crate) const SEA_ICE_EXTENT: f64 = 0.15;
/// Time step for the annual-equilibrium solve. The heat-capacity term is
/// `C / dt`, so about 30,000 years removes it to the rounding of `B + gamma`.
const EQUILIBRIUM_DT_S: f64 = 1.0e12;
/// Largest cell change that ends the annual-equilibrium solve, K.
const EQUILIBRIUM_TOLERANCE_K: f64 = 0.01;
const EQUILIBRIUM_LIMIT: u32 = 60;
const B_FEEDBACK: f64 = 2.09;
/// Ocean heat transport between bands, W/m²/K in `sin φ` units like the
/// atmospheric diffusivity, scaled by the sea the two bands share.
const OCEAN_DIFFUSION: f64 = 0.12;
/// Fraction of positive ocean heat available for basal melt.
const SEA_ICE_INSULATION: f64 = 0.9;
/// Cold end of the seed ramp for the annual equilibrium only.
const SEA_ICE_RAMP_END_C: f64 = -8.0;
/// Zonal mixing inside a latitude band, W/m²/K. Not an upwind coupling.
/// Zonal flow crosses a continent in days, so land and sea in one band
/// exchange heat about as strongly as they radiate (`B`). At 1 W/m²/K polar
/// land under the summer sun reached 20 °C next to perennial sea ice.
const GAMMA_ZONAL: f64 = 3.0;
/// Local atmospheric diffusion uses the zonal feedback over a 100 km
/// mixing length. It acts on sea-level temperatures on both surfaces.
const MIXING_LENGTH_M: f64 = 100_000.0;
/// Relax a mixed-layer anomaly toward the ocean in its own latitude
/// band on a roughly 610-day timescale for open water (C / 4 W/m²/K).
const OCEAN_ZONAL: f64 = 4.0;
// Effective seasonal ground layer, separate from the overlying air.
const LAND_HEAT: f64 = 1.5e6;
// A seasonally active surface layer of about 3 m of compact sea ice.
const PACK_HEAT: f64 = 3. * 910. * 2100.;
const THERMAL_SCALE: f64 = 3.0e5;
const THERMAL_CAP_MS: f64 = 5.0;
/// Speed of the lower-troposphere steering flow relative to the surface wind.
const STEERING_SPEED_FACTOR: f64 = 1.6;
const MOISTURE_SWEEPS: usize = 48;
const STEP_SECONDS: f64 = 6.0 * 3600.0;
/// Tasks per monthly temperature output and fused cover pass. The M4 Pro
/// has 8 performance cores. Splitting this small grid 12 ways leaves work
/// on the efficiency cores.
const FUSED_TASKS: usize = 8;
/// Below this many cells the monthly temperature fill is faster on one
/// thread.
const FILL_PARALLEL_CELLS: usize = 8192;
/// The fused cover pass does enough work (9-neighbour mean plus the annual
/// maximum on land) to pay for a split at the smallest climate grid.
const FUSED_PARALLEL_CELLS: usize = 4096;
const FU_W: f64 = 2.6;
const PDD_SIGMA_K: f64 = 4.5;
const MELT_MM_PER_PDD: f64 = 4.0;
// Spec cold-land albedo is 0.62 and the snow target ends at -12 °C. Albedo
// 0.62 cannot melt at 45 °N in summer, so continents lock cold. 0.45 still
// brightens snow. The land target runs to -22 °C.
const LAND_ALBEDO_COLD: f64 = 0.45;
const LAND_SNOW_RAMP_C: f64 = -22.0;
/// Ice-sheet albedo at the climate-cell scale (ice, firn, margins and cloud).
const LAND_ICE_ALBEDO: f64 = 0.5;
// Six-hour exchange at full deficit, 50 mm saturation and reference wind.
const EVAP_MM_PER_6H: f64 = 4.0;
const VAPORIZATION_J_KG: f64 = 2.45e6;
const OPEN_WATER_ALBEDO: f64 = 0.28;
const BARE_LAND_ALBEDO: f64 = 0.32;

/// Area-weighted climate numbers for the JSON report and the calibration tests.
#[derive(Clone, Copy, Debug)]
pub struct ClimateStats {
    /// Global area-mean annual temperature, °C.
    pub t_global_c: f64,
    /// Area-mean annual temperature for `|lat| < 10°`.
    pub t_equator_c: f64,
    /// Area-mean annual temperature for `|lat| > 70°`.
    pub t_polar_c: f64,
    /// Global area-mean annual precipitation, mm.
    pub p_global_mm: f64,
    /// Area-mean annual precipitation for `|lat| < 10°`.
    pub p_equator_mm: f64,
    /// Area-mean annual precipitation on land with `|lat|` in `15°..=35°`.
    pub p_subtropical_land_mm: f64,
    /// Years integrated during spin-up, including the year that converged.
    pub spinup_years: u32,
    /// True when the same-month change fell below `0.02 K`.
    pub spinup_converged: bool,
    /// Largest same-month change on the last raw year, K.
    pub spinup_residual_k: f64,
    /// Hadley-cell edge, degrees.
    pub phi_h_deg: f64,
}

/// Monthly coarse climate. Layouts are month-major and cell-major.
///
/// `t_c`, `p_mm`, `q_wm2`, `s_land`, `s_ocean` and `sea_ice_thickness_m` use index `month * cell_count + cell`.
/// `wind` stores tangent `(x, y, z)` in planes: `(month * 3 + component) * cell_count + cell`.
/// `itcz_lat_deg` uses `month * 64 + longitude_bin`. `maritime` is one value per cell.
#[derive(Clone, Debug)]
pub struct ClimateField {
    /// Coarse grid, `min(resolution, 64)`.
    pub grid: CubeSphere,
    /// Sea-level temperature, °C, twelve months.
    pub t_c: Vec<f32>,
    /// Precipitation, mm, twelve months.
    pub p_mm: Vec<f32>,
    /// Surface wind, m/s, tangent vectors, twelve months.
    pub wind: Vec<f32>,
    /// Daily-mean insolation, W/m², twelve months.
    pub q_wm2: Vec<f32>,
    /// Hadley edge, degrees.
    pub phi_h_deg: f64,
    /// Ferrel edge, degrees.
    pub phi_f_deg: f64,
    /// Spin-up years.
    pub spinup_years: u32,
    /// Largest same-month change on the last raw spin-up year, K.
    pub spinup_residual_k: f64,
    /// Area-weighted RMS same-month change on the last raw spin-up year, K.
    pub spinup_rms_k: f64,
    /// True when the largest temperature change fell below `0.02 K`.
    /// Ice volume can still be changing.
    pub converged: bool,
    /// Raw previous-year then last-year temperature, only when the run did not
    /// converge. Empty after a converged spin-up. Test-only.
    #[cfg(test)]
    pub(crate) spinup_pair_t: Vec<f32>,
    /// Per spin-up year `[largest, area-weighted RMS same-month change,
    /// global annual mean, glacier, land snow, sea ice]`. The last three are
    /// million km². Test-only.
    #[cfg(test)]
    pub(crate) spinup_drift: Vec<[f64; 6]>,
    /// Annual-equilibrium iterations before the seasonal spin-up. Test-only.
    #[cfg(test)]
    pub(crate) spinup_eq_iters: u32,
    /// Smoothed ITCZ latitude, degrees, twelve months by 64 longitude bins.
    pub itcz_lat_deg: Vec<f32>,
    /// End-of-month snow cover over land, in `[0, 1]`. Zero on pure ocean.
    pub s_land: Vec<f32>,
    /// Sea-ice cover after each month of the final spin-up year, in `[0, 1]`.
    pub s_ocean: Vec<f32>,
    /// End-of-month sea ice volume per unit ocean area, metres, zero on land.
    pub sea_ice_thickness_m: Vec<f32>,
    /// Gross volume crossing climate cell edges in the last simulated year.
    /// Ice crossing multiple edges counts once per crossing.
    pub sea_ice_transport_m3: f64,
    /// Wind-driven upper-ocean velocity `[east, north]` in m/s, indexed
    /// by `month * cell_count + cell`. Zero on land and closed cells.
    pub ocean_current_ms: Vec<[f32; 2]>,
    /// Open faces in CubeSphere::edge_neighbors order, one bit per side.
    /// This includes barriers inside mixed coastal cells.
    pub ocean_open_faces: Vec<u8>,
    /// Fraction of each coarse cell occupied by ocean, constant across months.
    pub ocean_fraction: Vec<f32>,
    /// Maritime index from land, sea, and the annual band wind. One value per cell.
    pub maritime: Vec<f32>,
}

/// Runoff, lake evaporation and ice balance on one erosion level.
/// Rates use the same Julian years as uplift and erosion timesteps.
pub(crate) struct SurfaceWater {
    /// Routing weight derived from runoff. Zero outside the domain.
    pub weight: Vec<f32>,
    /// Runoff, m/yr.
    pub runoff_m_yr: Vec<f32>,
    /// Extra evaporation over flooded cells relative to land, m/yr.
    pub lake_loss_m_yr: Vec<f32>,
    /// Ice balance, m water equivalent per year. Negative is ablation.
    pub ice_m_yr: Vec<f32>,
}

/// Full-resolution climate summary. Temperatures are surface values after the lapse.
/// Annual water depths are totals over one planetary orbit.
#[derive(Clone, Debug)]
pub struct ClimateSummary {
    /// Annual mean temperature, °C.
    pub t_annual_c: Vec<f32>,
    /// Warmest month, °C.
    pub t_warm_c: Vec<f32>,
    /// Coldest month, °C.
    pub t_cold_c: Vec<f32>,
    /// Annual precipitation, mm.
    pub p_annual_mm: Vec<f32>,
    /// Driest month, mm.
    pub p_dry_month_mm: Vec<f32>,
    /// Annual potential evapotranspiration, mm.
    pub pet_annual_mm: Vec<f32>,
    /// Annual land runoff after snow retention and evaporation, mm. Zero at sea.
    pub runoff_mm: Vec<f32>,
    /// Annual land ice mass balance, mm water equivalent. Zero at sea.
    pub ice_balance_mm: Vec<f32>,
    /// Ocean months with at least 15% sea-ice cover. Land is `0`.
    pub sea_ice_months: Vec<u8>,
    /// Area-weighted report.
    pub stats: ClimateStats,
}

impl ClimateSummary {
    /// The source climate hash; one implementation lives in
    /// `crate::hash_climate_with_cancel`.
    pub(crate) fn hash_bits(&self) -> u64 {
        crate::hash_climate_with_cancel(self, &|| false)
            .expect("a never-cancelled hash cannot be cancelled")
    }
}

#[derive(Clone, Copy)]
struct Geo {
    lat: f64,
    lon: f64,
    area: f64,
    band: usize,
    pos: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
    /// Grid neighbours, `NONE` where missing.
    neighbors: [u32; 8],
}

#[derive(Clone, Copy)]
struct CoarseLand {
    land_frac: f64,
    /// Area means of the actual columns. Cooling applies to land alone,
    /// heat storage includes sea-level air over the ocean fraction.
    cooling_k: f64,
    air_heat: f64,
    /// Effective mixed-layer and shallow-bed capacity per wet m², J/(m² K).
    ocean_heat: f64,
    /// Lower bound for the cold-summer shortcut, including dry depressions.
    elev_min: f64,
    elev_barrier: f64,
    /// Ocean volume per unit wet area converted to metres of solid ice.
    max_ice_m: f64,
}

impl CoarseLand {
    fn ice_cover(&self, h: f32) -> f32 {
        sea_ice::cover(f64::from(h), self.max_ice_m) as f32
    }
}

#[derive(Clone, Copy)]
struct Rotation {
    phi_h_deg: f64,
    phi_f_deg: f64,
    diffusion: f64,
}

#[derive(Clone, Copy)]
struct Frame {
    pos: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
}

struct Spinup {
    circulation: Circulation,
    temperature: Vec<f64>,
    /// End-of-month land snow cover for the final spin-up year.
    s_land: Vec<f32>,
    thickness_m: Vec<f32>,
    transport_m3: f64,
    ocean_current_ms: Vec<[f32; 2]>,
    ocean_open_faces: Vec<u8>,
    years: u32,
    delta_k: f64,
    rms_k: f64,
    converged: bool,
    #[cfg(test)]
    pair_t: Vec<f32>,
    #[cfg(test)]
    drift: Vec<[f64; 6]>,
    #[cfg(test)]
    eq_iters: u32,
}

/// The source geometry stays fixed through all sweeps of this month.
/// Store either a local stencil or a point that needs the cross-face fit.
#[derive(Clone, Copy, Default)]
enum Upwind {
    #[default]
    Calm,
    Interior {
        left: [u16; 2],
        weights: [f64; 4],
        sum: f64,
    },
    Edge {
        face: u32,
        x: f64,
        y: f64,
    },
}

impl Upwind {
    fn new(grid: &CubeSphere, point: [f64; 3]) -> Self {
        let (face, x, y) = grid.face_coords(point);
        let interior = 0.5..grid.n as f64 - 0.5;
        if !interior.contains(&x) || !interior.contains(&y) {
            return Self::Edge { face, x, y };
        }
        let (u, v) = (x - 0.5, y - 0.5);
        let (i, j) = (u as u32, v as u32);
        let (tx, ty) = (u - i as f64, v - j as f64);
        // Each row is contiguous. At n ≤ 64 all six faces fit in u16.
        debug_assert!(grid.n <= 64);
        let left = [grid.id(face, i, j) as u16, grid.id(face, i, j + 1) as u16];
        let weights = [
            (1.0 - tx) * (1.0 - ty),
            tx * (1.0 - ty),
            (1.0 - tx) * ty,
            tx * ty,
        ];
        Self::Interior {
            left,
            weights,
            sum: weights.iter().sum(),
        }
    }

    fn sample(&self, cell: usize, column: &[f64], halo: &crate::grid::ChartHalo<'_>) -> f64 {
        match self {
            Self::Calm => column[cell],
            Self::Edge { face, x, y } => halo.sample(column, *face, *x, *y).max(0.0),
            Self::Interior { left, weights, sum } => {
                // Same corner order as sample_chart. Vapour and bilinear
                // weights are nonnegative and finite, including zero weights.
                let [a, b] = left.map(usize::from);
                let acc = column[a] * weights[0]
                    + column[a + 1] * weights[1]
                    + column[b] * weights[2]
                    + column[b + 1] * weights[3];
                if *sum == 1.0 {
                    acc
                } else {
                    acc / sum
                }
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct MoistureCell {
    /// Fraction of the open-water vapour deficit supplied in a sweep.
    ocean_factor: f64,
    /// Energy available to evaporate open water, mm per sweep.
    ocean_limit: f64,
    /// Saturation over liquid water, mm. The air can be colder than this.
    w_sat: f64,
    land_pet: f64,
    land_weight: f64,
    convect: f64,
    rain_threshold: f64,
}

/// Temperature state the seasonal spin-up starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpinupStart {
    /// 15 °C everywhere, no snow, sea ice or glacier. Studies still use it.
    #[cfg_attr(not(test), allow(dead_code))]
    Uniform,
    /// Annual-mean energy balance from the same warm start.
    AnnualEquilibrium,
}

/// Tunables for one coarse climate pass.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClimateOptions {
    /// Internal erosion passes need only temperature, rain, sun and wind
    /// after precipitation has consumed the ice and current fields.
    pub water_only: bool,
    /// State the seasonal spin-up starts from.
    pub start: SpinupStart,
    /// Maximum seasonal spin-up years.
    pub spinup_limit: u32,
    /// Area-weighted RMS same-month change that ends a year, K.
    pub stop_rms_k: f64,
    /// Largest same-month change that ends a year, K.
    pub stop_max_k: f64,
    /// Discarded moisture months before the published year.
    pub moisture_warmup_months: usize,
    /// Annual equilibrium seeds a full layer of new ice here, starting at the ocean freezing point.
    pub sea_ice_ramp_end_c: f64,
    /// Use the 3×3 neighbourhood mean of sea-ice cover for its albedo.
    pub sea_ice_albedo_smoothed: bool,
    #[cfg(test)]
    pub(crate) ice_study: regional_ice::Experiment,
}

impl ClimateOptions {
    /// Final published pass. Annual equilibrium start from step 2 cuts the
    /// worst low-k `t_rms` from 13.65 to 5.63 K; step 4's R3 smoothing keeps
    /// the ice and roughly halves the tail.
    pub(crate) fn published() -> Self {
        Self {
            water_only: false,
            start: SpinupStart::AnnualEquilibrium,
            spinup_limit: PUBLISHED_SPINUP_LIMIT,
            stop_rms_k: PUBLISHED_STOP_RMS_K,
            stop_max_k: PUBLISHED_STOP_MAX_K,
            moisture_warmup_months: PUBLISHED_MOISTURE_WARMUP_MONTHS,
            sea_ice_ramp_end_c: SEA_ICE_RAMP_END_C,
            sea_ice_albedo_smoothed: SEA_ICE_ALBEDO_SMOOTHED,
            #[cfg(test)]
            ice_study: regional_ice::Experiment::Control,
        }
    }

    /// Climate passes inside erosion. Shorter and coarser than published:
    /// erosion needs the annual pattern and wetness, not the settled state.
    pub(crate) fn erosion() -> Self {
        Self {
            water_only: true,
            start: SpinupStart::AnnualEquilibrium,
            spinup_limit: EROSION_SPINUP_LIMIT,
            stop_rms_k: EROSION_STOP_RMS_K,
            stop_max_k: EROSION_STOP_MAX_K,
            moisture_warmup_months: EROSION_MOISTURE_WARMUP_MONTHS,
            sea_ice_ramp_end_c: SEA_ICE_RAMP_END_C,
            sea_ice_albedo_smoothed: SEA_ICE_ALBEDO_SMOOTHED,
            #[cfg(test)]
            ice_study: regional_ice::Experiment::Control,
        }
    }
}

impl Default for ClimateOptions {
    fn default() -> Self {
        Self::published()
    }
}

/// Coarse climate with explicit spin-up and moisture options.
///
/// The annual-equilibrium start is solved from 15 °C with no snow or sea ice,
/// so a cold bistable world does not inherit its branch from the terrain.
pub(crate) fn coarse_with(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    planet: &PlanetSettings,
    options: &ClimateOptions,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<ClimateField, WorldError> {
    if elevation.len() != fine.cell_count() || ocean.len() != fine.cell_count() {
        return Err(WorldError::Internal(
            "climate inputs do not match the terrain grid".to_string(),
        ));
    }
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    let n_c = fine.n.min(64);
    let grid = CubeSphere::new(n_c, fine.radius_m).map_err(WorldError::Internal)?;
    let air = planet.atmosphere(grid.radius_m);
    let land = aggregate(fine, elevation, ocean, &grid, planet)?;
    let geo = build_geo(&grid);
    let n = geo.len();
    let rotation = rotation_of(planet.rotation_hours);
    let (maritime, index) =
        Maritime::annual(&grid, &geo, &land, &rotation, air, !options.water_only);
    let maritime_index = to_f32(&index);
    drop(index);
    let insolation = monthly_insolation(&geo, planet);
    let mut wind = MonthlyWind::default();
    let mut spin = spin_up(
        &mut wind,
        #[cfg(test)]
        None,
        Some(&Relief {
            fine,
            elevation,
            ocean,
        }),
        &grid,
        planet,
        &geo,
        &land,
        maritime,
        &insolation,
        &rotation,
        options,
        cancelled,
    )?;
    let itcz = diagnose_circulation(
        &spin.circulation,
        &mut wind,
        &grid,
        &geo,
        &spin.temperature,
        planet.axial_tilt_deg,
        &rotation,
    );

    drop(spin.circulation);
    let p_mm = precipitate(
        &PrecipIn {
            planet,
            grid: &grid,
            geo: &geo,
            land: &land,
            temperature: &spin.temperature,
            thickness_m: &spin.thickness_m,
            insolation: &insolation,
            wind: &wind,
            current: &spin.ocean_current_ms,
            itcz: &itcz,
            phi_h_deg: rotation.phi_h_deg,
            phi_f_deg: rotation.phi_f_deg,
            warmup_months: options.moisture_warmup_months,
            eddy_scale: 1.0,
        },
        cancelled,
    )?;
    drop(geo);
    // No later water-balance calculation reads these fields. Release
    // them before converting wind, and skip building the cover planes.
    if options.water_only {
        spin.s_land = Vec::new();
        spin.thickness_m = Vec::new();
        spin.ocean_current_ms = Vec::new();
    }
    let wind_planar = planar_wind(wind, n);
    // Delay the published cover planes until the moisture and wind
    // workspaces have been released. Both paths use the same rounding.
    let s_ocean: Vec<f32> = spin
        .thickness_m
        .iter()
        .zip(land.iter().cycle())
        .map(|(&h, l)| l.ice_cover(h))
        .collect();
    let ocean_fraction = if options.water_only {
        Vec::new()
    } else {
        land.iter().map(|l| (1.0 - l.land_frac) as f32).collect()
    };
    drop(land);
    let out = ClimateField {
        grid: grid.clone(),
        t_c: to_f32(&spin.temperature),
        p_mm,
        wind: wind_planar,
        q_wm2: to_f32(&insolation),
        phi_h_deg: rotation.phi_h_deg,
        phi_f_deg: rotation.phi_f_deg,
        spinup_years: spin.years,
        spinup_residual_k: spin.delta_k,
        spinup_rms_k: spin.rms_k,
        converged: spin.converged,
        #[cfg(test)]
        spinup_pair_t: spin.pair_t,
        #[cfg(test)]
        spinup_drift: spin.drift,
        #[cfg(test)]
        spinup_eq_iters: spin.eq_iters,
        itcz_lat_deg: itcz_to_f32(&itcz),
        s_land: spin.s_land,
        s_ocean,
        sea_ice_thickness_m: spin.thickness_m,
        sea_ice_transport_m3: spin.transport_m3,
        ocean_current_ms: spin.ocean_current_ms,
        ocean_open_faces: spin.ocean_open_faces,
        ocean_fraction,
        maritime: maritime_index,
    };
    Ok(out)
}

/// Spin-up on `grid` with sea-level land of the given fraction per cell.
/// Returns the published monthly temperature, `month * cells + cell`.
#[cfg(test)]
pub(crate) fn spin_up_on_land(
    grid: &CubeSphere,
    land_frac: &[f64],
    planet: &PlanetSettings,
) -> Vec<f64> {
    let land: Vec<CoarseLand> = land_frac
        .iter()
        .map(|frac| CoarseLand {
            land_frac: *frac,
            cooling_k: 0.,
            air_heat: planet.atmosphere(grid.radius_m).heat_capacity_j_m2_k(0.),
            ocean_heat: planet.ocean_properties().volumetric_heat_j_m3_k() * ocean::LAYER_M,
            elev_min: 0.0,
            elev_barrier: 0.0,
            max_ice_m: if *frac < 1.0 { 1000.0 } else { 0.0 },
        })
        .collect();
    let geo = build_geo(grid);
    let rotation = rotation_of(planet.rotation_hours);
    let (maritime, _) = Maritime::annual(
        grid,
        &geo,
        &land,
        &rotation,
        planet.atmosphere(grid.radius_m),
        false,
    );
    let insolation = monthly_insolation(&geo, planet);
    spin_up(
        &mut MonthlyWind::default(),
        None,
        None,
        grid,
        planet,
        &geo,
        &land,
        maritime,
        &insolation,
        &rotation,
        &ClimateOptions::published(),
        &|| false,
    )
    .unwrap()
    .temperature
}

/// Runoff, net lake evaporation and ice balance on `fine`, using `field`.
///
/// `elevation` is already relative to this level's sea level. The lapse and the
/// orographic factor read that height, through the same chart stencil as [`downscale`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn surface_water(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    domain: &[u8],
    index: &crate::routing::DomainIndex,
    planet: &PlanetSettings,
    field: &ClimateField,
    cancelled: &dyn Fn() -> bool,
) -> Result<SurfaceWater, WorldError> {
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    let m = index.len();
    // The climate integrates over an orbit. Erosion compares the resulting
    // depths with fixed runoff and glacier flux scales per Julian year.
    let orbits_per_year = crate::planet::JULIAN_YEAR_SECONDS / planet.year_seconds();
    let ctx = DownCtx {
        icy: &[],
        air: planet.atmosphere(fine.radius_m),
        fine,
        field,
        elevation,
        ocean,
        month_days: planet.month_seconds() / 86_400.0,
        weights: planet.orbital_month_weights(),
    };
    let mut weight = vec![0.0f32; m];
    let mut runoff_m_yr = vec![0.0f32; m];
    let mut lake_loss_m_yr = vec![0.0f32; m];
    let mut ice_m_yr = vec![0.0f32; m];
    let batch_cells = crate::scaled_chunk(DOWNSCALE_COLUMNS) * DOWNSCALE_COLUMN;
    for start in (0..m).step_by(batch_cells) {
        if cancelled() {
            return Err(WorldError::Cancelled);
        }
        let end = (start + batch_cells).min(m);
        weight[start..end]
            .par_iter_mut()
            .zip(runoff_m_yr[start..end].par_iter_mut())
            .zip(lake_loss_m_yr[start..end].par_iter_mut())
            .zip(ice_m_yr[start..end].par_iter_mut())
            .enumerate()
            .for_each(|(offset, (((weight, runoff_m), evap), ice))| {
                let slot = start + offset;
                // Erosion uses potential land rates over the fixed uplift
                // domain. A cell submerged at the initial sea level can
                // emerge during this level's subsequent uplift steps.
                let cell = index.cell(slot);
                if domain[cell as usize] == 0 {
                    return;
                }
                let row = downscale_cell(&ctx, cell as usize, None);
                let runoff = f64::from(row.runoff).max(0.0) * orbits_per_year;
                let loss = crate::water::lake_loss_mm(row.runoff, row.p_annual, row.pet, row.ice);
                *weight = runoff_weight(runoff);
                *runoff_m = (runoff / 1000.0) as f32;
                *evap = (loss * orbits_per_year / 1000.0) as f32;
                *ice = (f64::from(row.ice) * orbits_per_year / 1000.0) as f32;
            });
    }
    Ok(SurfaceWater {
        weight,
        runoff_m_yr,
        lake_loss_m_yr,
        ice_m_yr,
    })
}

const RUNOFF_REF_MM: f32 = 400.0;
const WEIGHT_MIN: f32 = 0.02;
const WEIGHT_MAX: f32 = 4.0;

/// Drainage weight of runoff in millimetres per Julian year.
pub(crate) fn runoff_weight(runoff_mm: f64) -> f32 {
    (runoff_mm / f64::from(RUNOFF_REF_MM)).clamp(f64::from(WEIGHT_MIN), f64::from(WEIGHT_MAX))
        as f32
}

/// Downscale columns per cancellation batch. One column is 4096 cells; at
/// `n = 1024` a batch takes about 45-60 ms in release on a 12-thread machine.
const DOWNSCALE_COLUMNS: usize = 160;
/// Cells per column.
const DOWNSCALE_COLUMN: usize = 4096;

/// Lapse, orographic precipitation and the annual water balance on the terrain grid.
pub(crate) fn downscale(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    planet: &PlanetSettings,
    field: &ClimateField,
    cancelled: &dyn Fn() -> bool,
) -> Result<ClimateSummary, WorldError> {
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    let n = fine.cell_count();
    // A positive weighted average cannot reach the extent threshold if
    // no source ever does. Skip twelve cover samples per neighbour over
    // open water, using one flag per coarse cell.
    let mut icy = vec![false; field.grid.cell_count()];
    for month in field.s_ocean.chunks_exact(icy.len()) {
        for (flag, &cover) in icy.iter_mut().zip(month) {
            *flag |= f64::from(cover) >= SEA_ICE_EXTENT;
        }
    }
    let ctx = DownCtx {
        icy: &icy,
        air: planet.atmosphere(fine.radius_m),
        fine,
        field,
        elevation,
        ocean,
        month_days: planet.month_seconds() / 86_400.0,
        weights: planet.orbital_month_weights(),
    };
    let mut summary = ClimateSummary {
        t_annual_c: vec![0.0; n],
        t_warm_c: vec![0.0; n],
        t_cold_c: vec![0.0; n],
        p_annual_mm: vec![0.0; n],
        p_dry_month_mm: vec![0.0; n],
        pet_annual_mm: vec![0.0; n],
        runoff_mm: vec![0.0; n],
        ice_balance_mm: vec![0.0; n],
        sea_ice_months: vec![0; n],
        stats: ClimateStats {
            t_global_c: 0.0,
            t_equator_c: 0.0,
            t_polar_c: 0.0,
            p_global_mm: 0.0,
            p_equator_mm: 0.0,
            p_subtropical_land_mm: 0.0,
            spinup_years: 0,
            spinup_converged: false,
            spinup_residual_k: 0.0,
            phi_h_deg: 0.0,
        },
    };
    let batch_cells = crate::scaled_chunk(DOWNSCALE_COLUMNS) * DOWNSCALE_COLUMN;
    // Keep reduction order independent of both thread and batch count.
    let mut totals = [Accum::default(); 6];
    for start in (0..n).step_by(batch_cells) {
        if cancelled() {
            return Err(WorldError::Cancelled);
        }
        let end = (start + batch_cells).min(n);
        let col = DOWNSCALE_COLUMN;
        let partial: Vec<_> = summary.t_annual_c[start..end]
            .par_chunks_mut(col)
            .zip(summary.t_warm_c[start..end].par_chunks_mut(col))
            .zip(summary.t_cold_c[start..end].par_chunks_mut(col))
            .zip(summary.p_annual_mm[start..end].par_chunks_mut(col))
            .zip(summary.p_dry_month_mm[start..end].par_chunks_mut(col))
            .zip(summary.pet_annual_mm[start..end].par_chunks_mut(col))
            .zip(summary.runoff_mm[start..end].par_chunks_mut(col))
            .zip(summary.ice_balance_mm[start..end].par_chunks_mut(col))
            .zip(summary.sea_ice_months[start..end].par_chunks_mut(col))
            .enumerate()
            .map(
                |(
                    column,
                    (
                        (((((((t_annual, t_warm), t_cold), p_annual), p_dry), pet), runoff), ice),
                        sea_ice,
                    ),
                )| {
                    let first = start + column * col;
                    let mut stats = [Accum::default(); 6];
                    for offset in 0..t_annual.len() {
                        let cell = first + offset;
                        let row = downscale_cell(&ctx, cell, Some(&mut stats));
                        t_annual[offset] = row.t_annual;
                        t_warm[offset] = row.t_warm;
                        t_cold[offset] = row.t_cold;
                        p_annual[offset] = row.p_annual;
                        p_dry[offset] = row.p_dry;
                        pet[offset] = row.pet;
                        // Leave ocean pages zeroed. Sea ice is accounted
                        // for separately from the land water budget.
                        if ocean[cell] == 0 {
                            runoff[offset] = row.runoff;
                            ice[offset] = row.ice;
                        }
                        if row.sea_ice != 0 {
                            sea_ice[offset] = row.sea_ice;
                        }
                    }
                    stats
                },
            )
            .collect();
        for chunk in partial {
            for (total, part) in totals.iter_mut().zip(chunk) {
                total.area += part.area;
                total.sum += part.sum;
            }
        }
    }
    if cancelled() {
        return Err(WorldError::Cancelled);
    }
    summary.stats = area_stats(totals, field);
    Ok(summary)
}

/// Climate and terrain faces share the same equiangular chart. Scale
/// cell centres directly, avoiding a round trip through spherical angles
/// (and tiny spurious contributions at coincident cell centres).
fn climate_stencil(fine: &CubeSphere, coarse: &CubeSphere, cell: usize) -> ChartStencil {
    let (face, i, j) = fine.decode(cell as u32);
    let scale = f64::from(coarse.n) / f64::from(fine.n);
    coarse.chart_stencil(
        face,
        (f64::from(i) + 0.5) * scale,
        (f64::from(j) + 0.5) * scale,
    )
}

/// One month of the downscaled surface at one fine cell.
pub(crate) fn month_at(
    fine: &CubeSphere,
    field: &ClimateField,
    elevation: &[f32],
    ocean: &[u8],
    planet: &PlanetSettings,
    cell: usize,
    month: usize,
) -> (f32, f32) {
    months_at(fine, field, elevation, ocean, planet, cell, [month])[0]
}

/// A fine cell's terrain gradient and sampling stencil are independent of season.
pub(crate) fn months_at<const N: usize>(
    fine: &CubeSphere,
    field: &ClimateField,
    elevation: &[f32],
    ocean: &[u8],
    planet: &PlanetSettings,
    cell: usize,
    months: [usize; N],
) -> [(f32, f32); N] {
    assert!(months.iter().all(|&m| m < MONTHS), "month must be in 0..12");
    assert!(cell < fine.cell_count(), "cell is outside the grid");
    let stencil = climate_stencil(fine, &field.grid, cell);
    // Away from shore the fine surface is at sea level with zero
    // gradient. Both lapse and upslope corrections vanish. Point queries
    // need neither the wind projection nor potential evaporation here.
    if ocean[cell] == 1
        && fine
            .neighbors(cell as u32)
            .iter()
            .all(|&i| i == NONE || ocean[i as usize] == 1)
    {
        let n = field.grid.cell_count();
        return months.map(|m| {
            let plane = m * n..(m + 1) * n;
            (
                stencil.sample(&field.t_c[plane.clone()]) as f32,
                stencil.sample(&field.p_mm[plane]).max(0.) as f32,
            )
        });
    }
    let pos = fine.position(cell as u32);
    let (east, north) = east_north(pos);
    let gx_gy = tangent_gradient_with(
        fine,
        cell,
        &Frame { pos, east, north },
        |i| surface_height(elevation[i as usize], ocean[i as usize]),
        |index| fine.position(index),
    );
    let cooling = planet
        .atmosphere(fine.radius_m)
        .cooling_k(surface_height(elevation[cell], ocean[cell]));
    let days = planet.month_seconds() / 86_400.0;
    months.map(|month| {
        let value = downscale_month(
            field,
            &|plane| stencil.sample(plane),
            field.grid.cell_count(),
            month,
            &Frame { pos, east, north },
            gx_gy.0,
            gx_gy.1,
            cooling,
            days,
        );
        (value.t_m as f32, value.p_m as f32)
    })
}

#[derive(Clone, Copy)]
struct Downscaled {
    t_annual: f32,
    t_warm: f32,
    t_cold: f32,
    p_annual: f32,
    p_dry: f32,
    pet: f32,
    runoff: f32,
    ice: f32,
    sea_ice: u8,
}

fn aggregate(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    coarse: &CubeSphere,
    planet: &PlanetSettings,
) -> Result<Vec<CoarseLand>, WorldError> {
    if !fine.n.is_multiple_of(coarse.n) {
        return Err(WorldError::Internal(format!(
            "climate grid {} does not nest in {}",
            coarse.n, fine.n
        )));
    }
    let scale = fine.n / coarse.n;
    let air = planet.atmosphere(fine.radius_m);
    let sea = planet.ocean_properties();
    Ok((0..coarse.cell_count())
        .into_par_iter()
        .map(|cell| coarse_land(fine, elevation, ocean, coarse, scale, cell as u32, air, sea))
        .collect())
}

/// Test-only: land fraction of each coarse climate cell. Keeps [`CoarseLand`]
/// private while the spin-up study needs the same aggregation the pass uses.
#[cfg(test)]
pub(crate) fn land_fractions(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    coarse: &CubeSphere,
) -> Result<Vec<f64>, WorldError> {
    Ok(
        aggregate(fine, elevation, ocean, coarse, &PlanetSettings::default())?
            .into_iter()
            .map(|cell| cell.land_frac)
            .collect(),
    )
}

#[allow(clippy::too_many_arguments)]
fn coarse_land(
    fine: &CubeSphere,
    elevation: &[f32],
    ocean: &[u8],
    coarse: &CubeSphere,
    scale: u32,
    cell: u32,
    air: crate::Atmosphere,
    sea: crate::OceanProperties,
) -> CoarseLand {
    let (face, i, j) = coarse.decode(cell);
    let mut area_sum = 0.0;
    let mut land_sum = 0.0;
    let mut ocean_volume = 0.0;
    let mut missing_layer = 0.0;
    let mut cooling = 0.;
    let mut heat = 0.;
    let mut barrier_sum = 0.0;
    let mut elev_min = 0.0f64;
    let mut elev_max = 0.0f64;
    for dj in 0..scale {
        for di in 0..scale {
            let id = fine.id(face, i * scale + di, j * scale + dj);
            let area = fine.area_m2(id);
            let height = f64::from(elevation[id as usize]);
            area_sum += area;
            if ocean[id as usize] != 0 {
                let depth = (-height).max(0.);
                ocean_volume += area * depth;
                // Limit each fine column before averaging. A deep channel
                // cannot supply the missing mixed layer over a shelf.
                missing_layer += area * (ocean::LAYER_M - depth).max(0.);
                continue;
            }
            land_sum += area;
            // Pressure decreases nonlinearly. A plateau at the mean height
            // can contain much less air than a valley beside a high ridge.
            heat += area * air.heat_capacity_j_m2_k(height);
            cooling += area * air.cooling_k(height);
            elev_min = elev_min.min(height);
            barrier_sum += area * height.max(0.);
            elev_max = elev_max.max(height);
        }
    }
    let (land_frac, footprint_mean) = if area_sum > 0.0 {
        (land_sum / area_sum, barrier_sum / area_sum)
    } else {
        (0.0, 0.0)
    };
    CoarseLand {
        land_frac,
        air_heat: (heat + (area_sum - land_sum) * air.heat_capacity_j_m2_k(0.)) / area_sum,
        ocean_heat: if area_sum > land_sum {
            let depth = ocean::LAYER_M - missing_layer / (area_sum - land_sum);
            // In very shallow water include a thermally active bed.
            // Keep the lower bound assumed by explicit ocean transport.
            (depth * sea.volumetric_heat_j_m3_k()).max(PACK_HEAT)
        } else {
            0.
        },
        cooling_k: if land_sum > 0.0 {
            cooling / land_sum
        } else {
            0.0
        },
        elev_min,
        elev_barrier: 0.5 * footprint_mean + 0.5 * elev_max,
        max_ice_m: if area_sum > land_sum {
            sea_ice::limit_m(ocean_volume / (area_sum - land_sum), sea)
        } else {
            0.0
        },
    }
}

fn build_geo(grid: &CubeSphere) -> Vec<Geo> {
    (0..grid.cell_count())
        .into_par_iter()
        .map(|cell| {
            let pos = grid.position(cell as u32);
            let (east, north) = east_north(pos);
            Geo {
                lat: pos[2].clamp(-1.0, 1.0).asin(),
                lon: pos[1].atan2(pos[0]),
                area: grid.area_m2(cell as u32),
                band: band_index(pos[2]),
                pos,
                east,
                north,
                neighbors: grid.neighbors(cell as u32),
            }
        })
        .collect()
}

fn monthly_insolation(geo: &[Geo], planet: &PlanetSettings) -> Vec<f64> {
    let n = geo.len();
    let mut q = vec![0.0; MONTHS * n];
    let tilt = planet.axial_tilt_deg.to_radians();
    // Inverse-square irradiance cancels the r² in the time spent per
    // degree of orbit. Divide each sector's energy by its actual duration.
    let annual_flux = planet.solar_constant() / (1.0 - planet.eccentricity.powi(2)).sqrt();
    for (month, weight) in planet.orbital_month_weights().into_iter().enumerate() {
        let lambda = std::f64::consts::TAU * (month as f64) / MONTHS as f64;
        let delta = declination(tilt, lambda);
        let scale = annual_flux / weight;
        let slice = &mut q[month * n..(month + 1) * n];
        for_each_cell_mut(slice, n >= FUSED_PARALLEL_CELLS, |cell, dest| {
            *dest = daily_insolation(scale, geo[cell].lat, delta);
        });
    }
    q
}

fn rotation_of(hours: f64) -> Rotation {
    let scale = (hours / 24.0).sqrt();
    let phi_h = (30.0 * scale).clamp(12.0, 70.0);
    Rotation {
        phi_h_deg: phi_h,
        phi_f_deg: phi_h + 0.5 * (90.0 - phi_h),
        // Atmospheric share of Earth's meridional transport; the ocean channel
        // (`OCEAN_DIFFUSION`) carries the rest.
        diffusion: 0.375 * scale.clamp(0.5, 3.0),
    }
}

/// Fine land heights for the annual glacier-albedo calculation. The
/// atmosphere sees a regional summer temperature, but high ground and
/// valleys in the same coarse cell need not retain the same ice cover.
struct Relief<'a> {
    fine: &'a CubeSphere,
    elevation: &'a [f32],
    ocean: &'a [u8],
}

impl Relief<'_> {
    fn glacier_fraction(
        &self,
        air: crate::Atmosphere,
        grid: &CubeSphere,
        cell: usize,
        land: &CoarseLand,
        warm: f64,
    ) -> f64 {
        let scale = self.fine.n / grid.n;
        if scale == 1 {
            return glacier_target(warm, land.cooling_k);
        }
        // The barrier is half the sum of the footprint mean and the
        // maximum. Twice the barrier bounds every land height from above.
        if warm >= air.cooling_k(2.0 * land.elev_barrier) {
            return 0.0;
        }
        if warm <= -4.0 + air.cooling_k(land.elev_min) {
            return 1.0;
        }
        let (face, x, y) = grid.decode(cell as u32);
        let mut covered = 0.0;
        let mut area = 0.0;
        for j in y * scale..(y + 1) * scale {
            for i in x * scale..(x + 1) * scale {
                let id = self.fine.id(face, i, j);
                if self.ocean[id as usize] == 0 {
                    let a = self.fine.area_m2(id);
                    let h = f64::from(self.elevation[id as usize]);
                    covered += a * glacier_target(warm, air.cooling_k(h));
                    area += a;
                }
            }
        }
        // Called only for cells with positive land area.
        covered / area
    }
}

fn glacier_target(warm: f64, cooling: f64) -> f64 {
    smoothstep(0.0, -4.0, warm - cooling)
}

/// Snow and glacier cover have a fixed physical half-life (one
/// twelfth of a Julian year), independent of orbital speed.
const COVER_HALF_LIFE_S: f64 = crate::planet::JULIAN_YEAR_SECONDS / 12.0;

fn cover_step(seconds: f64) -> f64 {
    1.0 - (-seconds / COVER_HALF_LIFE_S).exp2()
}

// Snow albedo is predicted before rain. A tiny remnant sea should not
// instantaneously brighten an entire cold continent. Estimate the maximum
// area that can receive a reflective layer in one cover response time.
// The 10 mm water equivalent is a model scale for optically thick snow.
fn land_cover_supply(land: &[CoarseLand], geo: &[Geo]) -> f64 {
    let mut supply = 0.0;
    let mut area = 0.0;
    let exchange_mm = EVAP_MM_PER_6H * COVER_HALF_LIFE_S / STEP_SECONDS;
    for (cell, place) in land.iter().zip(geo) {
        let depth_mm = cell.max_ice_m * sea_ice::ICE_KG_M3;
        supply += place.area * (1.0 - cell.land_frac) * depth_mm.min(exchange_mm);
        area += place.area * cell.land_frac;
    }
    if area > 0.0 {
        (supply / (10.0 * area)).min(1.0)
    } else {
        0.0
    }
}

/// Shared inputs of the one per-month cover pass.
struct CoverCtx<'a> {
    geo: &'a [Geo],
    land: &'a [CoarseLand],
    next: &'a [f64],
    previous_t: &'a [f64],
    base: usize,
    thickness_m: &'a [f64],
    cover_step: f64,
    cover_supply: f64,
}

impl CoverCtx<'_> {
    /// Annual peak neighbourhood temperature, land snow and sea ice for one cell,
    /// then the month's temperature and published cover. Returns the absolute
    /// same-month change.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn step(
        &self,
        cell: usize,
        regional_slot: &mut f64,
        t_slot: &mut f64,
        s_land_slot: &mut f32,
        thickness_slot: &mut f32,
        snow_slot: &mut f64,
        ice_slot: &mut f64,
    ) -> f64 {
        let place = &self.geo[cell];
        let land_cell = &self.land[cell];
        if land_cell.land_frac > 0.0 {
            let regional_now = neighbourhood_mean(&place.neighbors, self.next, cell);
            let t_elev = regional_now - land_cell.cooling_k;
            let land_target = self.cover_supply * smoothstep(-2.0, LAND_SNOW_RAMP_C, t_elev);
            *snow_slot += self.cover_step * (land_target - *snow_slot);
            *regional_slot = regional_slot.max(regional_now);
            *s_land_slot = *snow_slot as f32;
        }
        let h = self.thickness_m[cell];
        *ice_slot = sea_ice::cover(h, land_cell.max_ice_m);
        *thickness_slot = h as f32;
        *t_slot = self.next[cell];
        (self.next[cell] - self.previous_t[self.base + cell]).abs()
    }
}

#[allow(clippy::too_many_arguments)]
fn spin_up(
    steering: &mut MonthlyWind,
    #[cfg(test)] mut capture: Option<&mut feedback::Prediction>,
    relief: Option<&Relief<'_>>,
    grid: &CubeSphere,
    planet: &PlanetSettings,
    geo: &[Geo],
    land: &[CoarseLand],
    maritime: Maritime,
    insolation: &[f64],
    rotation: &Rotation,
    options: &ClimateOptions,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Spinup, WorldError> {
    let n = geo.len();
    let mean_dt = planet.month_seconds();
    let air = planet.atmosphere(grid.radius_m);
    let sea_heat = air.heat_capacity_j_m2_k(0.);
    let sea = planet.ocean_properties();
    let weights = planet.orbital_month_weights();
    let a_coeff = 203.3 - planet.greenhouse_wm2 - B_FEEDBACK * planet.temperature_offset_c;
    let mut state = vec![15.0; n];
    let mut snow = vec![0.0; n];
    let mut ice = vec![0.0; n];
    let mut glacier = vec![0.0; n];
    // Warmest regional temperature so far this year.
    let mut regional = vec![f64::NEG_INFINITY; n];
    let annual_step = cover_step(planet.year_seconds());
    let mut temperature = vec![15.0; MONTHS * n];
    // The predictor uses snow directly. Materialize monthly snow only
    // once a year can be returned (or sampled by the drift diagnostic).
    let mut s_land = Vec::new();
    let mut thickness_m = vec![0.0; MONTHS * n];
    let mut previous_t = temperature.clone();
    // Band geometry and the per-month buffers stay fixed for the whole spin-up.
    let band_geo = band_geo(geo, land);
    let mut scratch = StepScratch::new(grid, geo, &band_geo, &state);
    let has_ocean = land.iter().any(|c| c.max_ice_m > 0.0);
    let cover_supply = land_cover_supply(land, geo);
    let mut coast =
        has_ocean.then(|| ocean::Coast::new(grid, relief, land, &scratch.edges, planet));
    // Retain only the open-face bits for sampling the published fields.
    // The solver releases the circulation graph after final steering.
    let ocean_open_faces = if options.water_only {
        Vec::new()
    } else if let Some(coast) = &coast {
        coast
            .sides
            .iter()
            .map(|sides| {
                sides
                    .iter()
                    .enumerate()
                    .fold(0u8, |mask, (k, &slot)| mask | (u8::from(slot != 0) << k))
            })
            .collect()
    } else {
        vec![0; n]
    };
    let mut basin = coast
        .as_ref()
        .map(|c| ocean::Basin::new(c, grid, geo, land, &scratch.edges, planet.rotation_hours));
    #[cfg(test)]
    let mut held = options
        .ice_study
        .albedo(coast.as_ref().zip(basin.as_ref()), n);
    let mut mixing = mixing::Mixing::new(coast.as_ref().zip(basin.as_ref()), &band_geo);
    let mut next = vec![0.0; n];
    #[cfg(test)]
    let mut drift = Vec::with_capacity(options.spinup_limit as usize);
    #[cfg(test)]
    let mut eq_iters = 0u32;
    let area_sum = {
        let mut sum = 0.0;
        for place in geo {
            sum += place.area;
        }
        sum
    };
    if options.start == SpinupStart::AnnualEquilibrium {
        // Annual insolation per cell, summed in month order.
        let annual: Vec<f64> = (0..n)
            .into_par_iter()
            .map(|cell| {
                let mut sum = 0.0;
                for month in 0..MONTHS {
                    sum += weights[month] * insolation[month * n + cell];
                }
                sum / MONTHS as f64
            })
            .collect();
        let mut iterations = 0u32;
        loop {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            step_temperature(
                &EnergyIn {
                    air,
                    freezing_c: sea.freezing_c,
                    has_ocean,
                    geo,
                    land,
                    maritime: &maritime,
                    current: None,
                    temperature: &state,
                    snow: &snow,
                    ice: &ice,
                    glacier: &glacier,
                    insolation: &annual,
                    dt: EQUILIBRIUM_DT_S,
                    evolve_ice: false,
                    nearby_ice: None,
                    #[cfg(test)]
                    albedo_override: None,
                    a_coeff,
                    diffusion: rotation.diffusion,
                },
                &band_geo,
                &mut mixing,
                &mut scratch,
                &mut next,
                options.sea_ice_albedo_smoothed,
            );
            // Half-relax this algebraic solve. There is no elapsed
            // physical time in an equilibrium iteration.
            // The regional temperature seeds snow and sea ice. Glaciers
            // require a complete summer and start out absent.
            let max_change = next
                .par_iter()
                .zip(snow.par_iter_mut())
                .zip(ice.par_iter_mut())
                .with_min_len(512)
                .enumerate()
                .map(|(cell, ((new_t, snow_slot), ice_slot))| {
                    let place = &geo[cell];
                    let land_cell = &land[cell];
                    let regional_now = neighbourhood_mean(&place.neighbors, &next, cell);
                    let t_elev = regional_now - land_cell.cooling_k;
                    let land_target = smoothstep(-2.0, LAND_SNOW_RAMP_C, t_elev);
                    let ocean_target =
                        smoothstep(sea.freezing_c, options.sea_ice_ramp_end_c, regional_now);
                    if land_cell.land_frac > 0.0 {
                        *snow_slot += 0.5 * (cover_supply * land_target - *snow_slot);
                    }
                    if land_cell.max_ice_m > 0.0 {
                        *ice_slot += 0.5 * (ocean_target - *ice_slot);
                    }
                    (*new_t - state[cell]).abs()
                })
                .reduce(|| 0.0, f64::max);
            std::mem::swap(&mut state, &mut next);
            iterations += 1;
            if max_change < EQUILIBRIUM_TOLERANCE_K || iterations >= EQUILIBRIUM_LIMIT {
                break;
            }
        }
        #[cfg(test)]
        {
            eq_iters = iterations;
        }
        // Initialize one layer of newly formed ice on the seeded fraction.
        for ((h, fraction), l) in scratch.thickness_m.iter_mut().zip(&mut ice).zip(land) {
            *h = sea_ice::HALF_COVER_M.min(l.max_ice_m) * *fraction;
            *fraction = sea_ice::cover(*h, l.max_ice_m);
        }
        // Seasonal years start from the equilibrium temperature. Month 0 is the
        // spring equinox, where the annual mean is a fair start.

        for month in 0..MONTHS {
            let base = month * n;
            temperature[base..base + n].copy_from_slice(&state);
        }
    }

    // Let the mixed layer develop a seasonal cycle before diagnosing
    // the winds. Refresh once after seasonal currents have developed, with
    // no same-step feedback from heat transport into its own steering.
    // Three local mixed-layer relaxation times leave about 5% of a
    // starting anomaly in the continuous balance. Reserve at least half
    // of each production pass for the seasonally steered solution.
    let surface_heat = land.iter().map(|l| l.ocean_heat).fold(LAND_HEAT, f64::max);
    let relaxation_s = (surface_heat + sea_heat) / (B_FEEDBACK + GAMMA_ZONAL);
    let predictor_years = (3.0 * relaxation_s / planet.year_seconds()).ceil().clamp(
        1.0,
        f64::from((options.spinup_limit.min(PUBLISHED_SPINUP_LIMIT) / 2).max(1)),
    ) as u32;
    // Correct by the midpoint of the seasonally steered years, sooner
    // when the intermediate solution settles. Short erosion runs retain
    // one diagnosis. Reference runs keep the published steering schedule.
    let seasonal_years = options
        .spinup_limit
        .min(PUBLISHED_SPINUP_LIMIT)
        .saturating_sub(predictor_years);
    let first_steering = predictor_years + 1;
    let mut final_steering = if options.spinup_limit >= PUBLISHED_SPINUP_LIMIT {
        first_steering + seasonal_years / 2
    } else {
        first_steering
    };
    let refine_pack = (first_steering + final_steering) / 2;
    let circulation = if options.water_only {
        Circulation::Erosion(SeamRings::new(grid, geo))
    } else {
        Circulation::Published {
            filter: atmosphere::ThermalFilter::new(grid, geo),
            balance: atmosphere::coefficients(grid, geo, land, planet),
        }
    };
    let mut paths = vec![maritime];
    let mixed = land.iter().any(|c| c.land_frac > 0.0) && land.iter().any(|c| c.land_frac < 1.0);
    let mut currents = Vec::new();
    let mut ocean_current_ms = vec![[0.0; 2]; MONTHS * n];
    let mut plans = Vec::new();
    if let Some(c) = &coast {
        plans.push(c.plan(geo, planet.rotation_hours, |i| {
            let g = &geo[i];
            let (u, v) = band_wind(g.lat.to_degrees(), rotation.phi_h_deg, rotation.phi_f_deg);
            std::array::from_fn(|k| u * g.east[k] + v * g.north[k])
        }));
    }
    let mut pack_budget = Vec::new();
    let mut nearby_ice = vec![false; n];
    let mut transport = ice_drift::Transport::default();
    let mut transport_m3 = 0.0;
    let mut years = 0;
    let mut delta_k = f64::MAX;
    let mut rms_k = f64::MAX;
    let mut converged = false;
    for year in 1..=options.spinup_limit {
        if cancelled() {
            return Err(WorldError::Cancelled);
        }
        years = year;
        transport_m3 = 0.0;
        let seasonal = (mixed || has_ocean) && year > predictor_years;
        // Equinox and solstice steering is sufficient for the intermediate
        // predictor. Resolve every sector for the final circulation.
        let quarterly = seasonal && year < final_steering;
        let build_paths = seasonal && (year == first_steering || year == final_steering);
        if build_paths {
            if year == final_steering {
                pack_budget = Vec::new();
            }
            // Release the preceding links before building monthly paths.
            if mixed {
                paths.clear();
            }
            plans.clear();
            currents.clear();
        }
        // Each month overwrites its entire slice. Retain the preceding year
        // for the convergence check and two-year publication without copying.
        std::mem::swap(&mut temperature, &mut previous_t);
        if build_paths {
            #[cfg(test)]
            if let Some(record) = capture.as_deref_mut() {
                record.temperature.clone_from(&previous_t);
                record.ice.clone_from(&thickness_m);
            }

            // Both circulation solves read only previous_t. Release
            // the older year until the concurrent solvers finish.
            drop(temperature);
            // Each sector owns its solve and polls cancellation inside the
            // relaxation. Collect in calendar order, independent of workers.
            let count = if quarterly { 4 } else { MONTHS };
            let months: Vec<_> = ocean_current_ms[..count * n]
                .par_chunks_mut(n)
                .zip(steering.par_iter_mut())
                .enumerate()
                .map(|(offset, (velocity, wind))| {
                    if cancelled() {
                        return Err(WorldError::Cancelled);
                    }
                    let month = offset * if quarterly { 3 } else { 1 };
                    let base = month * n;
                    let dt = mean_dt * weights[month];
                    let (travel, storage) = if quarterly {
                        // Shortest sector sets the fetch time and longest
                        // sector the explicit heat-transport bound.
                        let a = mean_dt * weights[(month + MONTHS - 1) % MONTHS];
                        let b = mean_dt * weights[month + 1];
                        (a.min(b).min(dt), a.max(b).max(dt))
                    } else {
                        (dt, dt)
                    };
                    wind.resize(n, [0.0; 3]);
                    monthly_circulation(
                        &circulation,
                        wind,
                        grid,
                        geo,
                        &previous_t[base..base + n],
                        planet.axial_tilt_deg,
                        rotation,
                    );
                    let heat_path =
                        mixed.then(|| Maritime::seasonal(grid, geo, land, wind, travel, air));
                    let ocean_plan = if let Some((c, b)) = coast.as_ref().zip(basin.as_ref()) {
                        let cover: Vec<_> = land
                            .iter()
                            .enumerate()
                            .map(|(i, l)| l.ice_cover(thickness_m[base + i]))
                            .collect();
                        let (heat, flow) = b.month(
                            c,
                            geo,
                            wind,
                            &cover,
                            &band_geo.ocean_by_cell,
                            storage,
                            velocity,
                            if options.water_only {
                                ocean::Transport::Erosion
                            } else {
                                ocean::Transport::Published
                            },
                            cancelled,
                        )?;
                        Some((
                            heat,
                            c.seasonal_drift(geo, planet.rotation_hours, wind, &flow),
                        ))
                    } else {
                        None
                    };
                    Ok::<_, WorldError>((heat_path, ocean_plan))
                })
                .collect();

            for month in months {
                let (path, ocean_plan) = month?;
                if let Some(path) = path {
                    paths.push(path);
                }
                if let Some((heat, plan)) = ocean_plan {
                    currents.push(heat);
                    plans.push(plan);
                }
            }
            if year == final_steering {
                coast = None;
                basin = None;
            }
            temperature = vec![0.; MONTHS * n];
        }

        // Use seasonally steered ocean heat before estimating a long-lived
        // pack. Revisit it halfway through the intermediate years, after
        // the surface has responded. Short erosion passes have only the
        // annual-wind predictor before their final circulation diagnosis.
        let seed = has_ocean
            && ((final_steering == first_steering && year == predictor_years)
                || (quarterly && (year == first_steering || year == refine_pack)))
            && options.start == SpinupStart::AnnualEquilibrium
            && year < options.spinup_limit;
        if seed {
            for (i, &h) in scratch.thickness_m.iter().enumerate() {
                if h > 0. && h < land[i].max_ice_m {
                    pack_budget.push((i, sea_ice::PackBalance::new(h)));
                }
            }
        }
        let keep_snow = cfg!(test)
            || (!options.water_only
                && (year >= options.spinup_limit || !has_ocean || year > final_steering));
        s_land.resize(if keep_snow { MONTHS * n } else { n }, 0.);
        let mut max_change = 0.0f64;
        // The diagnostic repeats the same forcing and steering for each
        // substep. Monthly outputs always retain the sector endpoint.
        #[cfg(not(test))]
        let steps = 1;
        #[cfg(test)]
        let steps = options.ice_study.steps(year);
        for step in 0..MONTHS * steps {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            let month = step / steps;
            let base = month * n;
            let dt = mean_dt * weights[month] / steps as f64;
            let phase = if quarterly {
                ((month + 1) % MONTHS) / 3
            } else if seasonal {
                month
            } else {
                0
            };
            // Transport before the energy balance so imported ice can
            // melt this month. Only phase changes exchange latent heat.
            if has_ocean {
                let plan = &plans[phase];
                transport_m3 += transport.advance(
                    plan,
                    dt,
                    &band_geo.ocean_by_cell,
                    &state,
                    land,
                    &mut ice,
                    &mut scratch,
                );
            }
            for (i, item) in &mut pack_budget {
                item.before_heat(scratch.thickness_m[*i]);
            }
            step_temperature(
                &EnergyIn {
                    air,
                    freezing_c: sea.freezing_c,
                    has_ocean,
                    geo,
                    land,
                    maritime: &paths[if mixed { phase } else { 0 }],
                    current: if has_ocean && seasonal {
                        Some(&currents[phase])
                    } else {
                        None
                    },
                    temperature: &state,
                    snow: &snow,
                    ice: &ice,
                    glacier: &glacier,
                    insolation: &insolation[month * n..(month + 1) * n],
                    dt,
                    evolve_ice: true,
                    nearby_ice: transport.nearby_ice(geo, &mut nearby_ice),
                    #[cfg(test)]
                    albedo_override: held.as_mut().and_then(|h| h.sample(year, month, &ice)),
                    a_coeff,
                    diffusion: rotation.diffusion,
                },
                &band_geo,
                &mut mixing,
                &mut scratch,
                &mut next,
                options.sea_ice_albedo_smoothed,
            );
            for (index, item) in &mut pack_budget {
                let i = *index;
                item.record(
                    sea.freezing_c,
                    dt,
                    next[i],
                    scratch.thickness_m[i],
                    scratch.local[i].ocean,
                );
            }
            // Snow and the annual peak use the regional temperature.
            // Sea ice already exchanged latent heat in the energy pass.
            // Publish its volume and update cover for next month's fluxes.
            let ctx = CoverCtx {
                geo,
                land,
                next: &next,
                previous_t: &previous_t,
                base,
                thickness_m: &scratch.thickness_m,
                cover_step: cover_step(dt),
                cover_supply,
            };
            let snow_base = if keep_snow { base } else { 0 };
            let month_change = if n >= FUSED_PARALLEL_CELLS {
                regional
                    .par_iter_mut()
                    .with_min_len((n / FUSED_TASKS).max(1))
                    .zip(temperature[base..base + n].par_iter_mut())
                    .zip(s_land[snow_base..snow_base + n].par_iter_mut())
                    .zip(thickness_m[base..base + n].par_iter_mut())
                    .zip(snow.par_iter_mut())
                    .zip(ice.par_iter_mut())
                    .enumerate()
                    .map(
                        |(cell, (((((peak, t), land_cover), sea_cover), snow), ice))| {
                            ctx.step(cell, peak, t, land_cover, sea_cover, snow, ice)
                        },
                    )
                    .reduce(|| 0.0, f64::max)
            } else {
                let mut max_change = 0.0f64;
                for cell in 0..n {
                    let change = ctx.step(
                        cell,
                        &mut regional[cell],
                        &mut temperature[base + cell],
                        &mut s_land[snow_base + cell],
                        &mut thickness_m[base + cell],
                        &mut snow[cell],
                        &mut ice[cell],
                    );
                    max_change = max_change.max(change);
                }
                max_change
            };
            // Compare like phases only, even with multiple heat steps.
            if (step + 1).is_multiple_of(steps) {
                max_change = max_change.max(month_change);
            }
            std::mem::swap(&mut state, &mut next);
        }
        let mut seeded = false;
        for (i, item) in pack_budget.drain(..) {
            let limit = land[i].max_ice_m;
            let h = &mut scratch.thickness_m[i];
            let seed_m = item.seed(*h, limit);
            if seed_m > *h {
                // The next circulation diagnosis must also see grounded
                // shelves. Retain the predictor's seasonal deviations.
                if year == predictor_years {
                    for month in thickness_m.chunks_exact_mut(n) {
                        month[i] = (f64::from(month[i]) + (seed_m - *h)).min(limit) as f32;
                    }
                }
                seeded = true;
                *h = seed_m;
                ice[i] = sea_ice::cover(*h, limit);
            }
        }
        // Permanent ice depends on a complete summer. Freeze its albedo
        // through the year, then use the warmest month at each land height
        // to set next year's fractional coverage. Snow still varies monthly.
        glacier
            .par_iter_mut()
            .zip(regional.par_iter_mut())
            .with_min_len(512)
            .enumerate()
            .for_each(|(cell, (cover, peak))| {
                let warm = std::mem::replace(peak, f64::NEG_INFINITY);
                if land[cell].land_frac > 0.0 {
                    let target = match relief {
                        Some(surface) => {
                            surface.glacier_fraction(air, grid, cell, &land[cell], warm)
                        }
                        None => glacier_target(warm, land[cell].cooling_k),
                    };
                    *cover += annual_step * (cover_supply * target - *cover);
                }
            });
        // A large local change rules out stopping on its own. Avoid
        // rereading both full years unless the RMS can affect the stop
        // decision, is due for publication or is part of the drift study.
        let can_stop =
            (!(mixed || has_ocean) || year > final_steering) && max_change < options.stop_max_k;
        // If the intermediate circulation has settled already, start the
        // full monthly correction early. Never publish the predictor.
        let can_refresh =
            quarterly && !seeded && year > first_steering && max_change < PUBLISHED_STOP_MAX_K;
        if !cfg!(test) && !can_stop && !can_refresh && year < options.spinup_limit {
            continue;
        }
        let mut sum_sq = 0.0;
        for month in 0..MONTHS {
            let base = month * n;
            for cell in 0..n {
                let change = temperature[base + cell] - previous_t[base + cell];
                sum_sq += band_geo.area_by_cell[cell] * change * change;
            }
        }
        let denom = area_sum * MONTHS as f64;
        let rms_change = (sum_sq / denom).sqrt();
        if can_refresh && rms_change < SPINUP_TOLERANCE_K {
            final_steering = year + 1;
        }
        #[cfg(test)]
        {
            let mut sum_t = 0.0;
            for (month, &weight) in weights.iter().enumerate() {
                let base = month * n;
                for cell in 0..n {
                    sum_t += geo[cell].area * temperature[base + cell] * weight;
                }
            }
            let mut glacier_area = 0.0;
            let mut snow_area = 0.0;
            let mut ice_area = 0.0;
            for cell in 0..n {
                let area = geo[cell].area;
                let land_frac = land[cell].land_frac;
                let mut snow_sum = 0.0;
                let mut ice_sum = 0.0;
                for (month, &weight) in weights.iter().enumerate() {
                    let index = month * n + cell;
                    snow_sum += f64::from(s_land[index]) * weight;
                    ice_sum += sea_ice::cover(f64::from(thickness_m[index]), land[cell].max_ice_m)
                        * weight;
                }
                let snow_mean = snow_sum / MONTHS as f64;
                let ice_mean = ice_sum / MONTHS as f64;
                glacier_area += area * land_frac * glacier[cell];
                snow_area += area * land_frac * snow_mean;
                ice_area += area * (1.0 - land_frac) * ice_mean;
            }
            // 1 million km² = 1e12 m².
            let area_scale = 1.0e-12;
            drift.push([
                max_change,
                rms_change,
                sum_t / denom,
                glacier_area * area_scale,
                snow_area * area_scale,
                ice_area * area_scale,
            ]);
        }
        delta_k = max_change;
        rms_k = rms_change;
        // Compare two complete years with the same steering, even on
        // nearly aseasonal worlds that already settled in the predictor.
        let stop = can_stop && rms_change < options.stop_rms_k;
        if stop || year == options.spinup_limit {
            converged = max_change < SPINUP_TOLERANCE_K;
            break;
        }
    }

    let published = publish_spin(temperature, &previous_t, converged);
    Ok(Spinup {
        circulation,
        temperature: published.temperature,
        s_land,
        thickness_m,
        transport_m3,
        ocean_current_ms,
        ocean_open_faces,
        years,
        delta_k,
        rms_k,
        converged,
        #[cfg(test)]
        pair_t: published.pair_t,
        #[cfg(test)]
        drift,
        #[cfg(test)]
        eq_iters,
    })
}

pub(crate) struct PublishedSpin {
    pub(crate) temperature: Vec<f64>,
    #[cfg(test)]
    pair_t: Vec<f32>,
}

/// A converged year is stored as itself. Otherwise each month is the mean of
/// the last two raw years. Winds are diagnosed from that stored temperature.
pub(crate) fn publish_spin(
    mut temperature: Vec<f64>,
    previous_t: &[f64],
    converged: bool,
) -> PublishedSpin {
    #[cfg(test)]
    let pair_t = if converged {
        Vec::new()
    } else {
        concat_f32(previous_t, &temperature)
    };
    if !converged {
        for (now, old) in temperature.iter_mut().zip(previous_t) {
            *now = 0.5 * (*now + old);
        }
    }
    PublishedSpin {
        temperature,
        #[cfg(test)]
        pair_t,
    }
}

#[cfg(test)]
fn concat_f32(previous: &[f64], current: &[f64]) -> Vec<f32> {
    let mut out = to_f32(previous);
    out.extend(to_f32(current));
    out
}

/// Mean of `cell` and its existing grid neighbours.
fn neighbourhood_mean(neighbors: &[u32; 8], field: &[f64], cell: usize) -> f64 {
    let mut sum = field[cell];
    let mut count = 1.0;
    for nb in neighbors {
        if *nb != NONE {
            sum += field[*nb as usize];
            count += 1.0;
        }
    }
    sum / count
}

/// The centre has water. Dry neighbours contribute to air temperature
/// but cannot reflect sunlight from the sea. Weight mixed coasts by
/// their actual water area, including the variation across a cube face.
fn ocean_ice_mean(neighbors: &[u32; 8], ice: &[f64], ocean_area: &[f64], cell: usize) -> f64 {
    let mut total = ocean_area[cell];
    let mut covered = total * ice[cell];
    for &id in neighbors {
        if id != NONE {
            let i = id as usize;
            total += ocean_area[i];
            covered += ocean_area[i] * ice[i];
        }
    }
    covered / total
}

/// 3×3 neighbourhood mean of sea-ice cover is folded into the temperature
/// fill: it reads `ice`, which that pass never writes.
struct EnergyIn<'a> {
    freezing_c: f64,
    air: crate::Atmosphere,
    has_ocean: bool,
    geo: &'a [Geo],
    land: &'a [CoarseLand],
    maritime: &'a Maritime,
    current: Option<&'a ocean::Heat>,
    temperature: &'a [f64],
    snow: &'a [f64],
    ice: &'a [f64],
    glacier: &'a [f64],
    insolation: &'a [f64],
    dt: f64,
    evolve_ice: bool,
    nearby_ice: Option<&'a [bool]>,
    #[cfg(test)]
    albedo_override: Option<&'a [f64]>,
    a_coeff: f64,
    diffusion: f64,
}

// Fixed chunks keep the arithmetic independent of Rayon scheduling. Each
// chunk needs only one set of band totals, not six terms per grid cell.
const BALANCE_CHUNK: usize = 1024;
type BandSums = [BandTerm; BANDS];

/// Symmetric thermal resistance across each shared edge, K/W. Harmonic mean
/// area gives the smaller cell its share of the interface. Chord length
/// accounts for the physical radius and the spacing on each cube face.
struct HeatEdges {
    neighbors: [u32; 4],
    resistance: [f64; 4],
}

impl HeatEdges {
    fn new(grid: &CubeSphere, geo: &[Geo], cell: usize) -> Self {
        let neighbors = grid.edge_neighbors(cell as u32);
        let a = &geo[cell];
        let resistance = neighbors.map(|id| {
            let b = &geo[id as usize];
            let area = 2.0 * a.area * b.area / (a.area + b.area);
            let distance_sq = 2.0 * (1.0 - dot3(a.pos, b.pos)) * grid.radius_m.powi(2);
            distance_sq / (GAMMA_ZONAL * MIXING_LENGTH_M.powi(2) * area)
        });
        Self {
            neighbors,
            resistance,
        }
    }

    /// Each endpoint responds to a watt by R = 1 / (area * k). Both
    /// endpoints use the same limited conductance, so the powers cancel.
    /// Split each cell into four shares, one per edge. The resistance
    /// floor keeps each pair of shares from passing its joint equilibrium.
    /// Without it, a checkerboard of hot and cold cells on a small planet
    /// can swap places every step while staying within the global range.
    fn mix(&self, cell: usize, temperature: &[f64], response: &[f64]) -> f64 {
        let t = temperature[cell];
        let r = response[cell];
        let mut watts = 0.0;
        for k in 0..4 {
            let j = self.neighbors[k] as usize;
            let other = response[j];
            let resistance = self.resistance[k] + 4.0 * r.max(other);
            watts += (temperature[j] - t) / resistance.max(4.0 * (r + other));
        }
        t + r * watts
    }
}

/// Even a coastal cell has this much inertia per wet square metre.
fn pack_capacity(air: crate::Atmosphere) -> f64 {
    PACK_HEAT + air.heat_capacity_j_m2_k(0.)
}

/// Limit zonal exchange to half the storage under compact ice.
/// Reserve the other half for explicit current advection.
fn ocean_zonal(dt: f64, air: crate::Atmosphere) -> f64 {
    OCEAN_ZONAL.min(0.5 * pack_capacity(air) / dt)
}

/// Buffers reused across months and years of a spin-up.
struct StepScratch {
    // Sums of the current state in fixed chunks, refreshed by the last
    // heat pass as it writes the next state.
    totals: Vec<BandTotals>,
    edges: Vec<HeatEdges>,
    provisional: Vec<f64>,
    thickness_m: Vec<f64>,
    response: Vec<f64>,
    local: Vec<LocalBalance>,
    load: Vec<f64>,
    exchange: Vec<f64>,
    band: Vec<BandSums>,
    solve: BandSolve,
}

impl StepScratch {
    fn new(grid: &CubeSphere, geo: &[Geo], bands: &BandGeo, state: &[f64]) -> Self {
        let n = geo.len();
        Self {
            totals: band_totals(bands, state),
            edges: (0..n)
                .into_par_iter()
                .map(|cell| HeatEdges::new(grid, geo, cell))
                .collect(),
            provisional: vec![0.0; n],
            thickness_m: vec![0.0; n],
            response: vec![0.0; n],
            load: vec![0.0; n],
            exchange: vec![0.0; n],
            local: vec![
                LocalBalance {
                    ocean: 0.0,
                    num: 0.0,
                    k: 1.0
                };
                n
            ],
            band: vec![[BandTerm::default(); BANDS]; n.div_ceil(BALANCE_CHUNK)],
            solve: BandSolve::new(BANDS),
        }
    }
}

fn step_temperature(
    input: &EnergyIn<'_>,
    band_geo: &BandGeo,
    mixing: &mut mixing::Mixing,
    scratch: &mut StepScratch,
    out: &mut [f64],
    smooth_ice: bool,
) {
    // Meridional transport reaches every cell as the same flux per unit area,
    // solved implicitly together with the local balance. A uniform temperature
    // increment would hand each cell energy in proportion to its heat
    // capacity: in a polar band that is mostly land, the few ocean cells took
    // the whole band's convergence and ran away past 200 °C.
    //
    // Each cell is `T = (num + F) / k` for its band's flux `F`, so the band's
    // area mean is `a + g F` with `a = <num / k>` and `g = <1 / k>`. Diffusing
    // that mean implicitly is the tridiagonal solve below with capacity
    // `dt / g`, which gives `F` for every band at once. Zonal mixing reads the
    // incoming band mean. Both are interpolated in sin φ so a cell on a band
    // edge does not take a step.
    let t_bar = band_means_compact(band_geo, &scratch.totals);
    let ocean_exchange = ocean_zonal(input.dt, input.air);
    let (reflecting_ice, nearby) = (input.ice, input.nearby_ice);
    #[cfg(test)]
    let (reflecting_ice, nearby) = input
        .albedo_override
        .map_or((reflecting_ice, nearby), |held| (held, None));
    let fill = |chunk: usize,
                ((local, sums), sea): (
        (&mut [LocalBalance], &mut BandSums),
        &mut mixing::Chunk,
    )| {
        sea.reset();
        sums.fill(BandTerm::default());
        for (offset, slot) in local.iter_mut().enumerate() {
            let cell = chunk * BALANCE_CHUNK + offset;
            let band = band_geo.band_by_cell[cell] as usize;
            let land_frac = input.land[cell].land_frac;
            // The 3×3 cover mean is computed here, from `ice`, which this pass
            // never writes. Fusing it in saves a separate per-month pass.
            let ice_albedo =
                if smooth_ice && land_frac < 1.0 && nearby.is_none_or(|flags| flags[cell]) {
                    ocean_ice_mean(
                        &input.geo[cell].neighbors,
                        reflecting_ice,
                        &band_geo.ocean_by_cell,
                        cell,
                    )
                } else {
                    reflecting_ice[cell]
                };
            let albedo = cover_albedo(land_frac, input.snow[cell], ice_albedo, input.glacier[cell]);
            let band_mean = band_geo.samples[cell].read(&t_bar);
            let mut item = local_balance(
                input.land[cell].air_heat
                    + insulated_capacity(land_frac, input.ice[cell], input.land[cell].ocean_heat),
                input.temperature[cell],
                input.insolation[cell],
                albedo,
                band_mean,
                input.dt,
                input.a_coeff,
            );
            let w = 1.0 - land_frac;
            if w > 0.0 {
                let current = input.current.map_or(0.0, |c| {
                    c.convergence(
                        cell,
                        &scratch.edges[cell],
                        input.temperature,
                        band_geo.ocean_by_cell[cell],
                    )
                });
                // Add seafloor heat once, independently of horizontal
                // heat exchange. The covered share goes to the ice base.
                item.num += w * (current + sea_ice::GEOTHERMAL);
                item.ocean = current;
                sea.add(
                    offset,
                    band_geo.samples[cell].frac,
                    band_geo.ocean_by_cell[cell],
                    w / item.k,
                    liquid_heat(
                        input.temperature[cell] - input.freezing_c,
                        current,
                        w / item.k,
                    ),
                    ocean_exchange,
                );
            }
            *slot = item;
            let term = &mut sums[band];
            let g = band_geo.area_by_cell[cell] / item.k;
            term.a += g * item.num;
            term.g += g;
        }
    };
    if input.geo.len() >= FILL_PARALLEL_CELLS {
        scratch
            .local
            .par_chunks_mut(BALANCE_CHUNK)
            .zip(scratch.band.par_iter_mut())
            .zip(mixing.chunks.par_iter_mut())
            .enumerate()
            .for_each(|(chunk, pair)| fill(chunk, pair));
    } else {
        for (chunk, pair) in scratch
            .local
            .chunks_mut(BALANCE_CHUNK)
            .zip(&mut scratch.band)
            .zip(&mut mixing.chunks)
            .enumerate()
        {
            fill(chunk, pair);
        }
    }
    let flux = band_transport(
        &scratch.band,
        &t_bar,
        input.air,
        input.has_ocean,
        input.diffusion,
        band_geo,
        &mut scratch.solve,
    );
    mixing.solve(ocean_exchange);
    scratch
        .provisional
        .par_iter_mut()
        .zip(scratch.response.par_iter_mut())
        .zip(scratch.load.par_iter_mut())
        .zip(scratch.local.par_iter_mut())
        .with_min_len((input.geo.len() / FUSED_TASKS).max(1024))
        .enumerate()
        .for_each(|(cell, (((slot, response), load), item))| {
            *response = 1.0 / (band_geo.area_by_cell[cell] * item.k);
            let sample = band_geo.samples[cell];
            let sea_share = 1.0 - input.land[cell].land_frac;
            let num = item.num + sample.read(&flux);
            let r = sea_share / item.k;
            let heat = liquid_heat(input.temperature[cell] - input.freezing_c, item.ocean, r);
            let background = mixing.flux(cell, sample.frac, heat, r);
            item.ocean += background;
            *slot = (num + sea_share * background) / item.k;
            *load = input.maritime.load(cell, input.ice) * *response;
        });
    input.maritime.exchange(
        &scratch.response,
        input.ice,
        &scratch.provisional,
        &scratch.load,
        &mut scratch.exchange,
    );
    out.par_chunks_mut(BALANCE_CHUNK)
        .zip(scratch.thickness_m.par_chunks_mut(BALANCE_CHUNK))
        .zip(scratch.totals.par_iter_mut())
        .enumerate()
        .for_each(|(chunk, ((values, thickness), totals))| {
            let start = chunk * BALANCE_CHUNK;
            for (offset, slot) in values.iter_mut().enumerate() {
                let cell = start + offset;
                let air = scratch.edges[cell].mix(cell, &scratch.exchange, &scratch.response);
                *slot = if input.evolve_ice
                    && (thickness[offset] > 0.0 || air < input.freezing_c)
                    && input.land[cell].max_ice_m > 0.0
                {
                    sea_ice::advance(
                        input.freezing_c,
                        &mut thickness[offset],
                        air,
                        1.0 - input.land[cell].land_frac,
                        scratch.local[cell].k,
                        input.dt,
                        scratch.local[cell].ocean,
                        input.land[cell].max_ice_m,
                    )
                } else {
                    air
                };
            }
            *totals = band_chunk(band_geo, start, values);
        });
}

/// A cold atmosphere above an ice pack cannot export a liquid anomaly
/// below freezing. Use the same lower bound as current advection.
fn liquid_heat(above_freezing: f64, current: f64, response: f64) -> f64 {
    above_freezing.max(0.0) + response * current
}

/// Implicit month for one cell, before transport: `T = (num + F) / k`.
#[derive(Clone, Copy)]
struct LocalBalance {
    ocean: f64,
    num: f64,
    k: f64,
}

fn local_balance(
    capacity: f64,
    incoming: f64,
    insolation: f64,
    albedo: f64,
    band_mean: f64,
    dt: f64,
    a_coeff: f64,
) -> LocalBalance {
    let c_dt = capacity / dt;
    LocalBalance {
        ocean: 0.0,
        num: c_dt * incoming + insolation * (1.0 - albedo) - a_coeff + GAMMA_ZONAL * band_mean,
        k: c_dt + B_FEEDBACK + GAMMA_ZONAL,
    }
}

/// Contributions of one chunk to one band.
#[derive(Clone, Copy, Default)]
struct BandTerm {
    a: f64,
    g: f64,
}

/// Per-band geometry fixed for a whole spin-up.
struct BandGeo {
    area: [f64; BANDS],
    occupied: [bool; BANDS],
    /// Packed per-cell geometry for the monthly means and interpolation.
    area_by_cell: Vec<f64>,
    ocean_by_cell: Vec<f64>,
    band_by_cell: Vec<u8>,
    samples: Vec<BandSample>,
}

fn band_geo(geo: &[Geo], land: &[CoarseLand]) -> BandGeo {
    let mut area = [0.0; BANDS];
    for place in geo {
        area[place.band] += place.area;
    }
    BandGeo {
        area,
        occupied: area.map(|a| a > 0.0),
        ocean_by_cell: geo
            .iter()
            .zip(land)
            .map(|(g, l)| g.area * (1.0 - l.land_frac))
            .collect(),
        area_by_cell: geo.iter().map(|place| place.area).collect(),
        band_by_cell: geo.iter().map(|place| place.band as u8).collect(),
        samples: geo
            .iter()
            .map(|place| BandSample::new(place.pos[2]))
            .collect(),
    }
}

/// Atmospheric heat convergence in W/m². Ocean mixing acts on this
/// solution separately so disconnected water never shares a band solve.
fn band_transport(
    terms: &[BandSums],
    t_bar: &[f64; BANDS],
    air: crate::Atmosphere,
    has_ocean: bool,
    diffusion: f64,
    band_geo: &BandGeo,
    solve: &mut BandSolve,
) -> [f64; BANDS] {
    let mut a = [0.0; BANDS];
    let mut g = [0.0; BANDS];
    for chunk in terms {
        for (b, term) in chunk.iter().enumerate() {
            a[b] += term.a;
            g[b] += term.g;
        }
    }
    for b in 0..BANDS {
        if band_geo.area[b] > 0.0 {
            a[b] /= band_geo.area[b];
            g[b] /= band_geo.area[b];
        }
    }
    fill_empty_band(&mut a, &band_geo.occupied);
    fill_empty_band(&mut g, &band_geo.occupied);
    let mut air_conductance = [0.0; BANDS];
    // At fixed stirring speed a thicker column transports proportionally
    // more sensible heat. The moisture fraction below varies inversely
    // with pressure. This solver works in sea-level temperatures.
    let mass_ratio = air.pressure_ratio() / air.gravity_ratio();
    meridional_conductance_into(BANDS, diffusion * mass_ratio, &mut air_conductance);
    let dx = 2.0 / BANDS as f64;
    for i in 0..BANDS - 1 {
        let x = -1.0 + (i + 1) as f64 * dx;
        let t_face = 0.5 * (t_bar[i] + t_bar[i + 1]);
        air_conductance[i] *= moist_scale(t_face, x, air.pressure_pa(0.), has_ocean);
    }
    let mut air_inertia = [0.0; BANDS];
    for b in 0..BANDS {
        air_inertia[b] = 1.0 / g[b].max(1e-12);
    }
    if exchange_bands_into(&air_inertia, &a, &air_conductance[..BANDS - 1], solve) {
        std::array::from_fn(|b| (solve.out[b] - a[b]) * air_inertia[b])
    } else {
        [0.0; BANDS]
    }
}

/// `D (1 − x²) / dx²` at the `n − 1` inner interfaces of `n` equal-area bands.
fn meridional_conductance(n: usize, diffusion: f64) -> Vec<f64> {
    let mut out = vec![0.0; n.saturating_sub(1)];
    meridional_conductance_into(n, diffusion, &mut out);
    out
}

fn meridional_conductance_into(n: usize, diffusion: f64, out: &mut [f64]) {
    let dx = 2.0 / n as f64;
    for (i, slot) in out.iter_mut().enumerate() {
        let x = -1.0 + (i + 1) as f64 * dx;
        *slot = diffusion * (1.0 - x * x) / (dx * dx);
    }
}

/// Tridiagonal buffers reused by every monthly transport solve.
struct BandSolve {
    lower: Vec<f64>,
    diag: Vec<f64>,
    upper: Vec<f64>,
    rhs: Vec<f64>,
    c_prime: Vec<f64>,
    d_prime: Vec<f64>,
    out: Vec<f64>,
}

impl BandSolve {
    fn new(n: usize) -> Self {
        Self {
            lower: vec![0.0; n],
            diag: vec![0.0; n],
            upper: vec![0.0; n],
            rhs: vec![0.0; n],
            c_prime: vec![0.0; n],
            d_prime: vec![0.0; n],
            out: vec![0.0; n],
        }
    }
}

/// Implicit exchange `inertia_b (T_b − base_b) = Σ c (T_neighbour − T_b)` with
/// `conductance[i]` between bands `i` and `i + 1`. Conserves `Σ inertia T`.
/// The result is left in `solve.out`; the buffers are reused across calls.
fn exchange_bands_into(
    inertia: &[f64],
    base: &[f64],
    conductance: &[f64],
    solve: &mut BandSolve,
) -> bool {
    let n = base.len();
    if n == 0 || inertia.len() != n || conductance.len() + 1 != n || solve.lower.len() != n {
        return false;
    }
    for i in 0..n {
        let left = if i == 0 { 0.0 } else { conductance[i - 1] };
        let right = if i + 1 == n { 0.0 } else { conductance[i] };
        solve.lower[i] = -left;
        solve.upper[i] = -right;
        solve.diag[i] = inertia[i] + left + right;
        solve.rhs[i] = inertia[i] * base[i];
    }
    thomas_into(
        &solve.lower,
        &solve.diag,
        &solve.upper,
        &solve.rhs,
        &mut solve.c_prime,
        &mut solve.d_prime,
        &mut solve.out,
    )
}

#[cfg(test)]
fn exchange_bands(inertia: &[f64], base: &[f64], conductance: &[f64]) -> Option<Vec<f64>> {
    let mut solve = BandSolve::new(base.len());
    if exchange_bands_into(inertia, base, conductance, &mut solve) {
        Some(solve.out)
    } else {
        None
    }
}

/// Latent-heat weight of moist transport, `(L / c_p) RH dq_s/dT`, dimensionless.
fn moist_chi(t_c: f64, pressure_pa: f64) -> f64 {
    let t = t_c.clamp(-60.0, 60.0);
    let e_s = 611.2 * (17.27 * t / (t + 237.3)).exp();
    let q_s = (0.622 * e_s / pressure_pa).min(0.1);
    2490.0 * 0.8 * q_s * 17.27 * 237.3 / ((t + 237.3) * (t + 237.3))
}

/// Annual zonal-mean temperature of the Earth-like calibration, °C, at
/// `x = sin φ`. The base diffusivity already carries this climate's moisture.
fn earth_reference_c(x: f64) -> f64 {
    28.0 - 44.0 * x * x
}

/// Moist transport relative to the calibration climate. Warm air carries more
/// latent heat (Clausius–Clapeyron), so warm planets flatten their pole-to-
/// equator contrast and cold planets sharpen it.
fn moist_scale(t_face_c: f64, x: f64, pressure_pa: f64, has_ocean: bool) -> f64 {
    let reference = 1. + moist_chi(earth_reference_c(x), f64::from(crate::DEFAULT_PRESSURE_PA));
    if !has_ocean {
        // With no source for vapour only the sensible term remains.
        return 1. / reference;
    }
    ((1. + moist_chi(t_face_c, pressure_pa)) / reference).clamp(0.4, 3.0)
}

fn cover_albedo(land_frac: f64, snow: f64, ice: f64, glacier: f64) -> f64 {
    let seasonal = BARE_LAND_ALBEDO + (LAND_ALBEDO_COLD - BARE_LAND_ALBEDO) * snow;
    let land = seasonal + (LAND_ICE_ALBEDO - seasonal) * glacier;
    let ocean = OPEN_WATER_ALBEDO + (0.62 - OPEN_WATER_ALBEDO) * ice;
    land_frac * land + (1.0 - land_frac) * ocean
}

/// Linear interpolation of the band increment in `x = sin φ`, clamped to the
/// end-band centres so a cell on a band edge does not take a step. All callers
/// use the fixed band count, so the grid spacing is a constant.
#[derive(Clone, Copy)]
struct BandSample {
    lower: usize,
    frac: f64,
}

impl BandSample {
    fn new(sin_phi: f64) -> Self {
        const DX: f64 = 2.0 / BANDS as f64;
        let pos = ((sin_phi - (-1.0 + 0.5 * DX)) / DX).clamp(0.0, (BANDS - 1) as f64);
        let lower = (pos as usize).min(BANDS - 2);
        Self {
            lower,
            frac: pos - lower as f64,
        }
    }

    fn read(self, delta: &[f64; BANDS]) -> f64 {
        delta[self.lower] * (1.0 - self.frac) + delta[self.lower + 1] * self.frac
    }
}

/// Area-weighted band means in one sequential pass. The sums stay in cell id
/// order, so the bits do not depend on the thread count.
fn band_means(geo: &[Geo], temperature: &[f64]) -> [f64; BANDS] {
    let mut sum_t = [0.0; BANDS];
    let mut sum_a = [0.0; BANDS];
    let mut occupied = [false; BANDS];
    for (cell, place) in geo.iter().enumerate() {
        let band = place.band;
        sum_t[band] += place.area * temperature[cell];
        sum_a[band] += place.area;
        occupied[band] = true;
    }
    let mut t_bar = [0.0; BANDS];
    for band in 0..BANDS {
        if sum_a[band] > 0.0 {
            t_bar[band] = sum_t[band] / sum_a[band];
        }
    }
    // A sinφ band with no cell centre would otherwise have zero heat capacity and
    // couple the tridiagonal solve to an undefined temperature. Copy the nearest
    // occupied band so meridional transport stays well posed. Occupied bands keep
    // their area-weighted means.
    fill_empty_band(&mut t_bar, &occupied);
    t_bar
}

type BandTotals = [f64; BANDS];

fn band_chunk(bands: &BandGeo, start: usize, values: &[f64]) -> BandTotals {
    let mut totals = [0.0; BANDS];
    for (offset, &value) in values.iter().enumerate() {
        let cell = start + offset;
        let b = bands.band_by_cell[cell] as usize;
        totals[b] += bands.area_by_cell[cell] * value;
    }
    totals
}

fn band_totals(bands: &BandGeo, temperature: &[f64]) -> Vec<BandTotals> {
    temperature
        .chunks(BALANCE_CHUNK)
        .enumerate()
        .map(|(chunk, values)| band_chunk(bands, chunk * BALANCE_CHUNK, values))
        .collect()
}

fn band_means_compact(band_geo: &BandGeo, totals: &[BandTotals]) -> [f64; BANDS] {
    let mut air = [0.0; BANDS];
    for chunk in totals {
        for (b, sum) in chunk.iter().enumerate() {
            air[b] += sum;
        }
    }
    for b in 0..BANDS {
        if band_geo.area[b] > 0.0 {
            air[b] /= band_geo.area[b];
        }
    }
    fill_empty_band(&mut air, &band_geo.occupied);
    air
}

fn fill_empty_band(values: &mut [f64; BANDS], occupied: &[bool; BANDS]) {
    if occupied.iter().all(|flag| *flag) {
        return;
    }
    let snapshot = *values;
    for band in 0..BANDS {
        if occupied[band] {
            continue;
        }
        if let Some(source) = nearest_occupied(occupied, band) {
            values[band] = snapshot[source];
        }
    }
}

fn nearest_occupied(occupied: &[bool], band: usize) -> Option<usize> {
    for dist in 1..BANDS {
        let left = band as isize - dist as isize;
        if left >= 0 && occupied[left as usize] {
            return Some(left as usize);
        }
        let right = band + dist;
        if right < BANDS && occupied[right] {
            return Some(right);
        }
    }
    None
}

#[cfg(test)]
/// Implicit diffusion `C (T' − T) / Δt = D d/dx [(1 − x²) dT'/dx]` on equal-area
/// `x = sin φ` bands. No flux through the poles. The stencil conserves `Σ C T`
/// in exact arithmetic: interface fluxes cancel and the polar conductances are zero.
#[cfg(test)]
pub(crate) fn diffuse_meridional(
    capacity: &[f64],
    temperature: &[f64],
    diffusion: f64,
    dt: f64,
) -> Vec<f64> {
    let n = temperature.len();
    if n == 0 || capacity.len() != n || !(dt.is_finite() && dt.abs() > 0.0) {
        return temperature.to_vec();
    }
    let inertia: Vec<f64> = capacity.iter().map(|c| c / dt).collect();
    exchange_bands(&inertia, temperature, &meridional_conductance(n, diffusion))
        .unwrap_or_else(|| temperature.to_vec())
}

fn thomas_into(
    lower: &[f64],
    diag: &[f64],
    upper: &[f64],
    rhs: &[f64],
    c_prime: &mut [f64],
    d_prime: &mut [f64],
    out: &mut [f64],
) -> bool {
    let n = rhs.len();
    if n == 0 || diag[0].abs() < 1e-30 {
        return false;
    }
    c_prime[0] = upper[0] / diag[0];
    d_prime[0] = rhs[0] / diag[0];
    for i in 1..n {
        let pivot = diag[i] - lower[i] * c_prime[i - 1];
        if pivot.abs() < 1e-30 {
            return false;
        }
        c_prime[i] = if i + 1 == n { 0.0 } else { upper[i] / pivot };
        d_prime[i] = (rhs[i] - lower[i] * d_prime[i - 1]) / pivot;
    }
    out[n - 1] = d_prime[n - 1];
    for i in (0..n - 1).rev() {
        out[i] = d_prime[i] - c_prime[i] * out[i + 1];
    }
    !out.iter().any(|value| !value.is_finite())
}

impl<'a> PrecipIn<'a> {
    fn moisture_prep(
        &self,
        month: usize,
        annual: &[f64],
        sea: crate::OceanProperties,
        paths: &mut [Upwind],
        out: &mut [MoistureCell],
    ) {
        let n = self.geo.len();
        let ctx = MoistureCtx {
            sea,
            air: self.planet.atmosphere(self.grid.radius_m),
            grid: self.grid,
            itcz: &self.itcz[month],
            phi_h_deg: self.phi_h_deg,
            phi_f_deg: self.phi_f_deg,
            precip_scale: self.planet.precipitation_scale,
            eddy_scale: self.eddy_scale,
        };
        let temperature = &self.temperature[month * n..(month + 1) * n];
        let insolation = &self.insolation[month * n..(month + 1) * n];
        out.par_iter_mut()
            .zip(paths.par_iter_mut())
            .enumerate()
            .for_each(|(cell, (slot, path))| {
                (*path, *slot) = moisture_cell(
                    &ctx,
                    &self.geo[cell],
                    &self.land[cell],
                    temperature[cell],
                    insolation[cell],
                    annual[cell],
                    self.wind[month][cell],
                    self.current[month * n + cell],
                    f64::from(self.land[cell].ice_cover(self.thickness_m[month * n + cell])),
                );
            });
    }
}

fn itcz_latitudes(
    geo: &[Geo],
    temperature: &[f64],
    window_deg: f64,
    tilt_deg: f64,
) -> [f64; LON_BINS] {
    let mut max_t = [f64::NEG_INFINITY; LON_BINS];
    let mut found = [false; LON_BINS];
    for (cell, place) in geo.iter().enumerate() {
        let lat_deg = place.lat.to_degrees();
        if lat_deg.abs() > window_deg {
            continue;
        }
        let bin = longitude_bin(place.lon);
        found[bin] = true;
        if temperature[cell] > max_t[bin] {
            max_t[bin] = temperature[cell];
        }
    }
    let mut sum_w = [0.0; LON_BINS];
    let mut sum_lat = [0.0; LON_BINS];
    for (cell, place) in geo.iter().enumerate() {
        let lat_deg = place.lat.to_degrees();
        if lat_deg.abs() > window_deg {
            continue;
        }
        let bin = longitude_bin(place.lon);
        // Weight the warm belt by physical area. Cube-face cells at the
        // same longitude span different areas as the belt migrates.
        let weight = place.area * (temperature[cell] - (max_t[bin] - 3.0)).max(0.0);
        sum_w[bin] += weight;
        sum_lat[bin] += weight * lat_deg;
    }
    let mut lat = [0.0; LON_BINS];
    for bin in 0..LON_BINS {
        if sum_w[bin] > 0.0 {
            lat[bin] = sum_lat[bin] / sum_w[bin];
        }
    }
    fill_itcz_gaps(&mut lat, &found);
    smooth_itcz(lat, (tilt_deg + 5.0).min(35.0))
}

fn fill_itcz_gaps(lat: &mut [f64; LON_BINS], found: &[bool; LON_BINS]) {
    let snapshot = *lat;
    for bin in 0..LON_BINS {
        if found[bin] {
            continue;
        }
        for dist in 1..LON_BINS {
            let left = (bin + LON_BINS - dist) % LON_BINS;
            if found[left] {
                lat[bin] = snapshot[left];
                break;
            }
            let right = (bin + dist) % LON_BINS;
            if found[right] {
                lat[bin] = snapshot[right];
                break;
            }
        }
    }
}

fn smooth_itcz(lat: [f64; LON_BINS], cap: f64) -> [f64; LON_BINS] {
    let mut out = [0.0; LON_BINS];
    for (bin, slot) in out.iter_mut().enumerate() {
        let mut sum = 0.0;
        for offset in 0..5 {
            let index = (bin + LON_BINS - 2 + offset) % LON_BINS;
            sum += lat[index];
        }
        *slot = (sum / 5.0).clamp(-cap, cap);
    }
    out
}

fn interpolate_itcz(bins: &[f64; LON_BINS], lon: f64) -> f64 {
    let u = ((lon + std::f64::consts::PI) / std::f64::consts::TAU * LON_BINS as f64 - 0.5)
        .rem_euclid(LON_BINS as f64);
    let i0 = u.floor() as usize;
    let frac = u - i0 as f64;
    let i1 = (i0 + 1) % LON_BINS;
    // A tiny negative bin coordinate can round up to LON_BINS after
    // floating-point rem_euclid. Wrap the integer index as well.
    bins[i0 % LON_BINS] * (1.0 - frac) + bins[i1] * frac
}

enum Circulation {
    // Temporary erosion beds keep V2's cheaper annual wetness estimate.
    Erosion(SeamRings),
    Published {
        filter: atmosphere::ThermalFilter,
        balance: Vec<atmosphere::Balance>,
    },
}

/// Both the heat predictor and published moisture winds use the same
/// seasonal belts, pressure forcing and local surface response.
fn monthly_circulation(
    model: &Circulation,
    wind: &mut [[f64; 3]],
    grid: &CubeSphere,
    geo: &[Geo],
    temperature: &[f64],
    tilt_deg: f64,
    rotation: &Rotation,
) -> [f64; LON_BINS] {
    // The ITCZ represents the tropical overturning cell. On a rapidly
    // rotating or highly tilted planet a hotter extratropical summer
    // maximum can lie in an entirely different circulation cell.
    let window = (tilt_deg + 10.0).min(rotation.phi_h_deg);
    let itcz = itcz_latitudes(geo, temperature, window, tilt_deg);
    let anomaly = zonal_anomaly(geo, temperature);
    let (smooth, balance) = match model {
        Circulation::Erosion(rings) => (rings.smooth(grid, &anomaly), None),
        Circulation::Published { filter, balance } => {
            (filter.smooth(geo, &anomaly), Some(balance.as_slice()))
        }
    };
    wind.par_iter_mut().enumerate().for_each(|(cell, out)| {
        *out = surface_wind(
            grid,
            geo,
            &smooth,
            cell,
            &itcz,
            rotation,
            balance.map(|cells| &cells[cell]),
        )
    });
    itcz
}

// The predictor uses a subset of these buffers for steering. The final
// circulation overwrites every month before the moisture sweeps.
type MonthlyWind = [Vec<[f64; 3]>; MONTHS];

/// Re-diagnose rainfall and published winds from the final temperatures.
fn diagnose_circulation(
    model: &Circulation,
    wind: &mut MonthlyWind,
    grid: &CubeSphere,
    geo: &[Geo],
    temperature: &[f64],
    tilt_deg: f64,
    rotation: &Rotation,
) -> [[f64; LON_BINS]; MONTHS] {
    let n = geo.len();
    let mut itcz = [[0.0; LON_BINS]; MONTHS];
    wind.par_iter_mut()
        .with_min_len(3)
        .zip(itcz.par_iter_mut())
        .zip(temperature.par_chunks(n))
        .for_each(|((out, lat), slice)| {
            out.resize(n, [0.0; 3]);
            *lat = monthly_circulation(model, out, grid, geo, slice, tilt_deg, rotation);
        });
    itcz
}

fn zonal_anomaly(geo: &[Geo], temperature: &[f64]) -> Vec<f64> {
    let mean = band_means(geo, temperature);
    temperature
        .iter()
        .enumerate()
        .map(|(cell, value)| value - BandSample::new(geo[cell].pos[2]).read(&mean))
        .collect()
}

/// At face seams a two-ring neighbourhood is a graph walk. Cache the
/// unique indices once for all monthly winds, in the same summation order.
struct SeamRings {
    slot: Vec<u16>,
    rings: Vec<([u16; 32], usize)>,
}

impl SeamRings {
    fn new(grid: &CubeSphere, geo: &[Geo]) -> Self {
        assert!(grid.n <= 64);
        let mut rings = Vec::new();
        let mut slot = vec![u16::MAX; geo.len()];
        for (cell, index) in slot.iter_mut().enumerate() {
            let (_, x, y) = grid.decode(cell as u32);
            if x >= 2 && y >= 2 && x + 2 < grid.n && y + 2 < grid.n {
                continue;
            }
            // Two rings plus the centre never exceed 32 unique cells. Checked
            // exhaustively on n = 8 and n = 64, every face, including all cube
            // corners: the largest set is 25 cells.
            let mut ids = [u32::MAX; 32];
            ids[0] = cell as u32;
            let mut len = 1usize;
            let mut start = 0usize;
            for _ring in 0..2 {
                let end = len;
                for index in start..end {
                    for neighbour in geo[ids[index] as usize].neighbors {
                        if neighbour != NONE && !ids[..len].contains(&neighbour) {
                            debug_assert!(len < ids.len(), "two-ring set exceeds 32 cells");
                            ids[len] = neighbour;
                            len += 1;
                        }
                    }
                }
                start = end;
            }
            *index = rings.len() as u16;
            rings.push((ids.map(|v| v as u16), len));
        }
        Self { slot, rings }
    }

    fn smooth(&self, grid: &CubeSphere, field: &[f64]) -> Vec<f64> {
        self.slot
            .par_iter()
            .enumerate()
            .map(|(cell, &index)| {
                if index == u16::MAX {
                    let stride = grid.n as usize;
                    let top = cell - 2 * stride - 2;
                    let mut total = 0.0;
                    for row in 0..5 {
                        let start = top + row * stride;
                        total += field[start..start + 5].iter().sum::<f64>();
                    }
                    return total / 25.0;
                }
                let (ids, len) = &self.rings[index as usize];
                ids[..*len]
                    .iter()
                    .map(|&id| field[id as usize])
                    .sum::<f64>()
                    / *len as f64
            })
            .collect()
    }
}

/// Latitude relative to this month's convergence zone. The displacement
/// is full at the thermal equator and fades smoothly to zero at each
/// pole. Normalise the two spans separately so the zero stays at the
/// reported ITCZ, even for large seasonal excursions.
fn circulation_latitude(lat_deg: f64, itcz_deg: f64) -> f64 {
    let span = if lat_deg >= itcz_deg {
        90.0 - itcz_deg
    } else {
        90.0 + itcz_deg
    };
    let t = (lat_deg - itcz_deg).abs() / span;
    lat_deg - itcz_deg * (1.0 - t * t * (3.0 - 2.0 * t))
}

fn surface_wind(
    grid: &CubeSphere,
    geo: &[Geo],
    anomaly: &[f64],
    cell: usize,
    itcz: &[f64; LON_BINS],
    rotation: &Rotation,
    balance: Option<&atmosphere::Balance>,
) -> [f64; 3] {
    let place = &geo[cell];
    let phi_itcz = interpolate_itcz(itcz, place.lon);
    let phi_p = circulation_latitude(place.lat.to_degrees(), phi_itcz);
    let belt = band_wind(phi_p, rotation.phi_h_deg, rotation.phi_f_deg);
    let frame = Frame {
        pos: place.pos,
        east: place.east,
        north: place.north,
    };
    let (gx, gy) = tangent_gradient(grid, anomaly, cell, &frame, |nb| geo[nb as usize].pos);
    let (zonal, meridional) = if let Some(balance) = balance {
        balance.wind(belt, (gx, gy))
    } else {
        let scale = THERMAL_SCALE * place.lat.cos().powi(2);
        let (du, dv) = atmosphere::limit(scale * gx, scale * gy, THERMAL_CAP_MS);
        (belt.0 + du, belt.1 + dv)
    };
    [
        zonal * place.east[0] + meridional * place.north[0],
        zonal * place.east[1] + meridional * place.north[1],
        zonal * place.east[2] + meridional * place.north[2],
    ]
}

/// Fractional position inside the Ferrel band, `0` outside it.
///
/// This is the `s` used by [`band_wind`]: `( |φ'| − φ_H ) / (φ_F − φ_H)`.
/// Poleward eddy moisture speed, m/s: rises from the Hadley edge to the middle
/// of the Ferrel band, then fades to zero at the pole.
fn storm_track_eddy(magnitude: f64, phi_h: f64, phi_f: f64) -> f64 {
    let mid = 0.5 * (phi_h + phi_f);
    if magnitude <= phi_h {
        0.0
    } else if magnitude < mid {
        3.0 * (std::f64::consts::FRAC_PI_2 * (magnitude - phi_h) / (mid - phi_h).max(1e-6)).sin()
    } else {
        3.0 * (std::f64::consts::FRAC_PI_2 * ((magnitude - mid) / (90.0 - mid).max(1e-6)).min(1.0))
            .cos()
    }
}

fn band_wind(phi_p_deg: f64, phi_h: f64, phi_f: f64) -> (f64, f64) {
    let magnitude = phi_p_deg.abs();
    let sign = if phi_p_deg > 0.0 {
        1.0
    } else if phi_p_deg < 0.0 {
        -1.0
    } else {
        0.0
    };
    if magnitude < phi_h {
        let wave = (std::f64::consts::PI * (magnitude / phi_h.max(1e-6)).clamp(0.0, 1.0)).sin();
        (-6.0 * wave, -sign * 2.0 * wave)
    } else if magnitude < phi_f {
        let span = (phi_f - phi_h).max(1e-6);
        let wave = (std::f64::consts::PI * ((magnitude - phi_h) / span).clamp(0.0, 1.0)).sin();
        (8.0 * wave, sign * wave)
    } else {
        let span = (90.0 - phi_f).max(1e-6);
        let wave = (std::f64::consts::PI * ((magnitude - phi_f) / span).clamp(0.0, 1.0)).sin();
        (-4.0 * wave, -sign * wave)
    }
}

#[derive(Clone, Copy)]
struct PrecipIn<'a> {
    planet: &'a PlanetSettings,
    grid: &'a CubeSphere,
    geo: &'a [Geo],
    land: &'a [CoarseLand],
    temperature: &'a [f64],
    thickness_m: &'a [f32],
    insolation: &'a [f64],
    wind: &'a MonthlyWind,
    current: &'a [[f32; 2]],
    itcz: &'a [[f64; LON_BINS]; MONTHS],
    phi_h_deg: f64,
    phi_f_deg: f64,
    warmup_months: usize,
    eddy_scale: f64,
}

/// Minimize the area-weighted squared fractional change to nonzero
/// columns subject to restoring the transported mass. The correction
/// to depth w is proportional to w². If this would empty a column,
/// use a uniform multiplier instead. A missed plume stays in place
/// when no trajectory samples vapour.
fn vapour_correction(mass: f64, partials: &[[f64; 3]]) -> impl Fn(f64, f64) -> f64 {
    let sampled = partials.iter().map(|v| v[0]).sum::<f64>();
    let squared = partials.iter().map(|v| v[1]).sum::<f64>();
    let max = partials.iter().map(|v| v[2]).fold(0., f64::max);
    let slope = if squared > 0. {
        (mass - sampled) / squared
    } else {
        0.
    };
    let (scale, slope) = if slope * max < -1. {
        (mass / sampled, 0.)
    } else {
        (1., slope)
    };
    move |w, previous| {
        if sampled > 0. {
            w * (scale + w * slope)
        } else {
            previous
        }
    }
}

fn precipitate(input: &PrecipIn<'_>, cancelled: &dyn Fn() -> bool) -> Result<Vec<f32>, WorldError> {
    let n = input.geo.len();
    let mean_steps = input.planet.month_seconds() / STEP_SECONDS;
    let weights = input.planet.orbital_month_weights();
    let warmup_months = input.warmup_months;
    let mut monthly = vec![0.0; MONTHS * n];
    // The only external vapour supply in this model is open water. A
    // half-saturated initial column can still be raining over a dry planet
    // after the entire discarded year. Build it up from evaporation instead.
    if !input.land.iter().any(|c| c.max_ice_m > 0.0) {
        return Ok(monthly);
    }
    // The mixed layer stores summer heat through the dark season. Allow
    // evaporation to draw on an equal share per second of the local
    // annual absorbed shortwave budget. Weight eccentric sectors by time.
    let mut annual = vec![0.; n];
    for (sector, weight) in input.insolation.chunks_exact(n).zip(weights) {
        for (mean, q) in annual.iter_mut().zip(sector) {
            *mean += q * (weight / MONTHS as f64);
        }
    }
    let mut column = vec![0.0; n];
    // Soil-water memory per cell. Land evaporation reads the mean of previous
    // steps, then the mean takes in the step that just fell.
    let mut p_mean = vec![0.0; n];
    let mut column_next = vec![0.0; n];
    let mut rain = vec![0.; n];
    let sea = input.planet.ocean_properties();
    // Keep the two sweeps contiguous. Advection only reads the paths,
    // while evaporation and condensation only read the surface terms.
    let mut paths = vec![Upwind::default(); n];
    let mut prep = vec![MoistureCell::default(); n];
    let halo = crate::grid::ChartHalo::new(input.grid);
    let area: Vec<_> = input.geo.iter().map(|place| place.area).collect();
    const TILE: usize = 1024;
    let mut partials = vec![[0.; 3]; n.div_ceil(TILE)];
    let mut mass = 0.;
    for step in 0..warmup_months + MONTHS {
        if cancelled() {
            return Err(WorldError::Cancelled);
        }
        let month = (step as isize - warmup_months as isize).rem_euclid(MONTHS as isize) as usize;
        input.moisture_prep(month, &annual, sea, &mut paths, &mut prep);
        rain.fill(0.);
        for _ in 0..MOISTURE_SWEEPS {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            // Back-tracing samples concentration, so convergent paths can
            // duplicate vapour. Normalize just the transported column before
            // adding surface exchange or charging condensation.
            column_next
                .par_chunks_mut(TILE)
                .zip(partials.par_iter_mut())
                .enumerate()
                .for_each(|(chunk, (sampled, total))| {
                    let mut sum = [0_f64; 3];
                    for (offset, sample) in sampled.iter_mut().enumerate() {
                        let cell = chunk * TILE + offset;
                        *sample = paths[cell].sample(cell, &column, &halo);
                        sum[0] += area[cell] * *sample;
                        sum[1] += area[cell] * *sample * *sample;
                        sum[2] = sum[2].max(*sample);
                    }
                    *total = sum;
                });
            let corrected = vapour_correction(mass, &partials);
            column
                .par_chunks_mut(TILE)
                .zip(rain.par_chunks_mut(TILE))
                .zip(p_mean.par_chunks_mut(TILE))
                .zip(partials.par_iter_mut())
                .enumerate()
                .for_each(|(chunk, (((next, rain), pm), total))| {
                    let mut sum = 0.;
                    for offset in 0..next.len() {
                        let cell = chunk * TILE + offset;
                        let upwind = corrected(column_next[cell], next[offset]);
                        let (w, p, _) = column_step(&prep[cell], upwind, pm[offset]);
                        next[offset] = w;
                        sum += area[cell] * w;
                        rain[offset] += p;
                        pm[offset] = 0.8 * pm[offset] + 0.2 * p;
                    }
                    total[0] = sum;
                });
            mass = partials.iter().map(|v| v[0]).sum();
        }
        if step >= warmup_months {
            let steps = mean_steps * weights[month];
            for cell in 0..n {
                monthly[month * n + cell] = (rain[cell] / MOISTURE_SWEEPS as f64 * steps) as f32;
            }
        }
    }
    Ok(monthly)
}

struct MoistureCtx<'a> {
    sea: crate::OceanProperties,
    air: crate::Atmosphere,
    grid: &'a CubeSphere,
    itcz: &'a [f64; LON_BINS],
    phi_h_deg: f64,
    phi_f_deg: f64,
    precip_scale: f64,
    eddy_scale: f64,
}

/// Bulk evaporation depends on the wind relative to the moving water.
/// Unresolved gusts sustain exchange even at zero monthly mean wind.
fn ventilation(place: &Geo, wind: [f64; 3], current: [f32; 2]) -> f64 {
    const GUST_MS: f64 = 3.0;
    const REFERENCE_MS: f64 = 4.0;
    let u = dot3(wind, place.east) - f64::from(current[0]);
    let v = dot3(wind, place.north) - f64::from(current[1]);
    ((u * u + v * v + GUST_MS * GUST_MS) / (REFERENCE_MS * REFERENCE_MS + GUST_MS * GUST_MS)).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn moisture_cell(
    ctx: &MoistureCtx<'_>,
    place: &Geo,
    land: &CoarseLand,
    temperature: f64,
    insolation: f64,
    annual_insolation: f64,
    wind: [f64; 3],
    current: [f32; 2],
    ice: f64,
) -> (Upwind, MoistureCell) {
    let phi_p = circulation_latitude(
        place.lat.to_degrees(),
        interpolate_itcz(ctx.itcz, place.lon),
    );
    let (convect, rh_crit) = regime(phi_p, ctx.phi_h_deg);
    // The vapour scale height varies inversely with gravity for a fixed
    // temperature profile in pressure coordinates. Scale the exchange
    // fraction inversely so the same surface deficit gives the same flux.
    let ratio = ctx.air.gravity_ratio();
    let open = if land.max_ice_m > 0. {
        (1. - ice) * (1. - land.land_frac)
    } else {
        0.
    };
    // Salinity lowers the vapour pressure over open water only. Reuse
    // the pure-water saturation for condensation over an ice-free sea.
    let barrier = land.elev_barrier;
    let vapour = saturation_mm(ctx.air, temperature - ctx.air.cooling_k(barrier));
    let saturation = vapour.min(0.1 * ctx.air.column_mass_kg_m2(barrier));
    let w_sat = if open <= 0. {
        0.
    } else {
        let liquid = if barrier == 0. && temperature >= ctx.sea.freezing_c {
            vapour
        } else {
            saturation_mm(ctx.air, temperature.max(ctx.sea.freezing_c))
        };
        // Salt changes vapour pressure, not the numerical ceiling on
        // the fraction of the atmospheric column allowed to be vapour.
        (ctx.sea.water_activity * liquid).min(0.1 * ctx.air.column_mass_kg_m2(0.))
    };
    // The 850–700 hPa layer carries vapour faster than the surface wind.
    // Surface winds stored on the field are left unchanged. Storm-track eddies
    // add a poleward flux from the Hadley edge to the pole; stopping it at the
    // Ferrel edge left land above 60° with almost no rain.
    let sign = if phi_p > 0.0 {
        1.0
    } else if phi_p < 0.0 {
        -1.0
    } else {
        0.0
    };
    let eddy = ctx.eddy_scale * sign * storm_track_eddy(phi_p.abs(), ctx.phi_h_deg, ctx.phi_f_deg);
    let steered = [
        wind[0] * STEERING_SPEED_FACTOR + eddy * place.north[0],
        wind[1] * STEERING_SPEED_FACTOR + eddy * place.north[1],
        wind[2] * STEERING_SPEED_FACTOR + eddy * place.north[2],
    ];
    let speed = horizontal_speed(place.pos, steered);
    let upwind = if speed < 1e-8 {
        Upwind::Calm
    } else {
        let point = march_upwind(place.pos, steered, speed * STEP_SECONDS, ctx.grid.radius_m);
        Upwind::new(ctx.grid, point)
    };
    (
        upwind,
        MoistureCell {
            // Never supply more than the local deficit, even at maximum
            // precipitation scaling with a strong opposing current.
            ocean_factor: (EVAP_MM_PER_6H / 50.
                * ratio
                * ventilation(place, wind, current)
                * ctx.precip_scale)
                .min(1.)
                * open,
            ocean_limit: open
                * annual_insolation
                * ((1. - OPEN_WATER_ALBEDO) * STEP_SECONDS / VAPORIZATION_J_KG),
            w_sat,
            land_pet: pet_mm(
                STEP_SECONDS / 86_400.0,
                temperature - land.cooling_k,
                insolation,
            ),
            // The wetness control can increase the ocean supply. On land
            // the only source is recycled rain, bounded by both PET and the
            // stored fraction of previous precipitation.
            land_weight: land.land_frac * ctx.precip_scale.min(1.0),
            convect,
            rain_threshold: rh_crit * saturation,
        },
    )
}

fn column_step(item: &MoistureCell, w_up: f64, p_mean: f64) -> (f64, f64, f64) {
    let deficit = (item.w_sat - w_up).max(0.0);
    let land_evap = item.land_pet.min(0.65 * p_mean.max(0.0));
    let evap = (item.ocean_factor * deficit).min(item.ocean_limit) + land_evap * item.land_weight;
    let w_prime = (w_up + evap).max(0.0);
    let excess = (w_prime - item.rain_threshold).max(0.0);
    let mut rain = excess * (1.0 - (-1.0_f64).exp()) + item.convect * w_prime;
    if rain > w_prime {
        rain = w_prime;
    }
    if rain < 0.0 {
        rain = 0.0;
    }
    (w_prime - rain, rain, evap)
}

fn regime(phi_p_deg: f64, phi_h_deg: f64) -> (f64, f64) {
    let abs_phi = phi_p_deg.abs();
    let mut convect = 0.10 * (-(phi_p_deg / 8.0).powi(2)).exp();
    let storm = (abs_phi - (phi_h_deg + 12.0)) / 12.0;
    convect += 0.03 * (-storm.powi(2)).exp();
    // Wide shoulders. A narrow window left a crisp slanted edge on the
    // subtropical ocean where the dry regime switched on across one cell.
    let s = smoothstep(0.35 * phi_h_deg, 0.60 * phi_h_deg, abs_phi)
        * smoothstep(1.40 * phi_h_deg, 1.10 * phi_h_deg, abs_phi);
    (convect * (1.0 - 0.8 * s), 0.85 + 0.15 * s)
}

struct DownCtx<'a> {
    icy: &'a [bool],
    air: crate::Atmosphere,
    fine: &'a CubeSphere,
    field: &'a ClimateField,
    elevation: &'a [f32],
    ocean: &'a [u8],
    month_days: f64,
    weights: [f64; MONTHS],
}

#[derive(Clone, Copy)]
struct MonthDown {
    t_m: f64,
    p_m: f64,
    pet_mm: f64,
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn downscale_month(
    field: &ClimateField,
    sample: &impl Fn(&[f32]) -> f64,
    n: usize,
    month: usize,
    frame: &Frame,
    gx: f64,
    gy: f64,
    cooling: f64,
    month_days: f64,
) -> MonthDown {
    let start = month * n;
    let t_sl = sample(&field.t_c[start..start + n]);
    let precip = sample(&field.p_mm[start..start + n]);
    let insolation = sample(&field.q_wm2[start..start + n]);
    // On flat ground the upslope term is exactly zero and the factor is 1 at
    // any wind, so the three wind samples are skipped. This is most of the sea.
    let factor = if gx == 0.0 && gy == 0.0 {
        1.0
    } else {
        let plane = month * 3 * n;
        let sampled = [
            sample(&field.wind[plane..plane + n]),
            sample(&field.wind[plane + n..plane + 2 * n]),
            sample(&field.wind[plane + 2 * n..plane + 3 * n]),
        ];
        let wind = tangent_part(frame.pos, sampled);
        let zonal = dot3(wind, frame.east);
        let meridional = dot3(wind, frame.north);
        let speed = (zonal * zonal + meridional * meridional).sqrt();
        orographic_factor(speed, zonal, meridional, gx, gy)
    };
    let t_m = t_sl - cooling;
    let p_m = (precip * factor).max(0.0);
    MonthDown {
        t_m,
        p_m,
        pet_mm: pet_mm(month_days, t_m, insolation),
    }
}

// Only ocean cells replace bed elevation with the surface of the water.
fn surface_height(bed: f32, ocean: u8) -> f64 {
    if ocean == 1 {
        0.
    } else {
        f64::from(bed)
    }
}

fn downscale_cell(ctx: &DownCtx<'_>, cell: usize, stats: Option<&mut [Accum; 6]>) -> Downscaled {
    let fine = ctx.fine;
    let elevation = ctx.elevation;
    let pos = fine.position(cell as u32);
    let (east, north) = east_north(pos);
    let frame = Frame { pos, east, north };
    let (gx, gy) = tangent_gradient_with(
        fine,
        cell,
        &frame,
        |i| surface_height(elevation[i as usize], ctx.ocean[i as usize]),
        |nb| fine.position(nb),
    );
    let stencil = climate_stencil(fine, &ctx.field.grid, cell);
    let ocean = ctx.ocean[cell];
    let cooling = ctx.air.cooling_k(surface_height(elevation[cell], ocean));
    // Erosion requests potential rates across its entire active domain.
    // Published land balances stop at the final shoreline.
    let land = stats.is_none() || ocean == 0;
    let mut row = if let Some(sample) = stencil.positive_quad() {
        downscale_year(ctx, &frame, gx, gy, cooling, sample, land)
    } else {
        downscale_year(
            ctx,
            &frame,
            gx,
            gy,
            cooling,
            |plane| stencil.sample(plane),
            land,
        )
    };
    if let Some(stats) = stats {
        add_stats(
            stats,
            pos[2].abs(),
            fine.area_m2(cell as u32),
            ocean == 0,
            row.t_annual,
            row.p_annual,
        );
        if ocean == 1 {
            let cells: &[u32] = match &stencil {
                ChartStencil::Quad { cells, .. } => cells,
                ChartStencil::Wide { cells, .. } => cells,
            };
            if cells.iter().any(|&i| ctx.icy[i as usize]) {
                row.sea_ice =
                    sea_ice::months(&ctx.field.ocean_fraction, &ctx.field.s_ocean, &stencil);
            }
        }
    }
    row
}

fn downscale_year(
    ctx: &DownCtx<'_>,
    frame: &Frame,
    gx: f64,
    gy: f64,
    cooling: f64,
    sample: impl Fn(&[f32]) -> f64,
    land: bool,
) -> Downscaled {
    let n = ctx.field.grid.cell_count();
    let mut t_sum = 0.0;
    let mut t_warm = f64::MIN;
    let mut t_cold = f64::MAX;
    let mut p_sum = 0.0;
    let mut p_dry = f64::MAX;
    let mut pet_sum = 0.0;
    let mut snow = 0.0;
    let mut degree_days = 0.0;
    for month in 0..MONTHS {
        let sample = downscale_month(
            ctx.field,
            &sample,
            n,
            month,
            frame,
            gx,
            gy,
            cooling,
            ctx.month_days * ctx.weights[month],
        );
        t_sum += sample.t_m * ctx.weights[month];
        t_warm = t_warm.max(sample.t_m);
        t_cold = t_cold.min(sample.t_m);
        p_sum += sample.p_m;
        p_dry = p_dry.min(sample.p_m);
        pet_sum += sample.pet_mm;
        if land {
            snow += sample.p_m * smoothstep(2.0, -2.0, sample.t_m);
            degree_days += positive_degree_days(ctx.month_days * ctx.weights[month], sample.t_m);
        }
    }
    let t_annual = t_sum / MONTHS as f64;
    let pet = pet_sum.max(0.0);
    let rain = p_sum.max(0.0);
    // Positive snow balance stays in the ice budget. Only the portion
    // melted this orbit is available to runoff. Negative balance measures
    // potential ablation, not a supply of untracked old ice.
    let ice = snow - MELT_MM_PER_PDD * degree_days;
    let runoff = if land {
        let liquid = (rain - ice.max(0.0)).max(0.0);
        (liquid - fu_aet(liquid, pet)).max(0.0)
    } else {
        0.
    };
    Downscaled {
        t_annual: t_annual as f32,
        t_warm: t_warm as f32,
        t_cold: t_cold as f32,
        p_annual: rain as f32,
        p_dry: p_dry.max(0.0) as f32,
        pet: pet as f32,
        runoff: runoff as f32,
        ice: ice as f32,
        sea_ice: 0,
    }
}

fn orographic_factor(speed: f64, zonal: f64, meridional: f64, gx: f64, gy: f64) -> f64 {
    if speed < 0.5 {
        1.0
    } else {
        let upslope = (zonal * gx + meridional * gy) / (speed * 0.01);
        (1.0 + 0.6 * upslope).clamp(0.4, 2.5)
    }
}

/// Coldest-month sea-level temperature on land in the westerlies.
///
/// Coastal cells reach ocean within 500 km upwind. Inland cells stay on land
/// for 1500 km upwind. Both limits use the coldest month's wind.
#[cfg(test)]
pub(crate) struct CoastContrast {
    pub coast_c: f64,
    pub inland_c: f64,
    pub coast_n: usize,
    pub inland_n: usize,
}

#[cfg(test)]
pub(crate) fn westerly_coast_contrast(
    grid: &CubeSphere,
    ocean: &[u8],
    monthly_t: &[f32],
    wind: &[f32],
) -> CoastContrast {
    let n = grid.cell_count();
    let mut coast = Accum::default();
    let mut inland = Accum::default();
    let mut coast_n = 0usize;
    let mut inland_n = 0usize;
    if ocean.len() != n || monthly_t.len() != MONTHS * n || wind.len() != MONTHS * 3 * n {
        return CoastContrast {
            coast_c: 0.0,
            inland_c: 0.0,
            coast_n: 0,
            inland_n: 0,
        };
    }
    for cell in 0..n {
        if ocean[cell] != 0 {
            continue;
        }
        let lat = grid.lat_lon(cell as u32).0.to_degrees().abs();
        if !(40.0..=60.0).contains(&lat) {
            continue;
        }
        let month = coldest_month(monthly_t, n, cell);
        let flow = wind_components(wind, n, month, cell);
        let pos = grid.position(cell as u32);
        let (east, _) = east_north(pos);
        let zonal = flow[0] * east[0] + flow[1] * east[1] + flow[2] * east[2];
        if zonal <= 0.0 {
            continue;
        }
        let reached = upwind_ocean_m(grid, ocean, pos, flow);
        let temperature = f64::from(monthly_t[month * n + cell]);
        let area = grid.area_m2(cell as u32);
        if reached <= 500_000.0 {
            coast.add(temperature, area);
            coast_n += 1;
        } else if reached >= 1_500_000.0 {
            inland.add(temperature, area);
            inland_n += 1;
        }
    }
    CoastContrast {
        coast_c: coast.mean(),
        inland_c: inland.mean(),
        coast_n,
        inland_n,
    }
}

#[cfg(test)]
fn coldest_month(monthly_t: &[f32], n: usize, cell: usize) -> usize {
    let mut best = 0usize;
    let mut cold = f32::MAX;
    for month in 0..MONTHS {
        let value = monthly_t[month * n + cell];
        if value < cold {
            cold = value;
            best = month;
        }
    }
    best
}

#[cfg(test)]
fn wind_components(wind: &[f32], n: usize, month: usize, cell: usize) -> [f64; 3] {
    let base = month * 3 * n + cell;
    [
        f64::from(wind[base]),
        f64::from(wind[base + n]),
        f64::from(wind[base + 2 * n]),
    ]
}

#[cfg(test)]
fn upwind_ocean_m(grid: &CubeSphere, ocean: &[u8], pos: [f64; 3], wind: [f64; 3]) -> f64 {
    let step = 50_000.0;
    let mut dist = 0.0;
    while dist < 2_000_000.0 {
        dist += step;
        let point = march_upwind(pos, wind, dist, grid.radius_m);
        if ocean[grid.cell_at(point) as usize] == 1 {
            return dist;
        }
    }
    f64::INFINITY
}

fn add_stats(stats: &mut [Accum; 6], z: f64, area: f64, land: bool, temperature: f32, precip: f32) {
    let [global_t, equator_t, polar_t, global_p, equator_p, subtrop_p] = stats;
    let t = f64::from(temperature);
    let p = f64::from(precip);
    global_t.add(t, area);
    global_p.add(p, area);
    if z < 10.0_f64.to_radians().sin() {
        equator_t.add(t, area);
        equator_p.add(p, area);
    }
    if z > 70.0_f64.to_radians().sin() {
        polar_t.add(t, area);
    }
    if land && (15.0_f64.to_radians().sin()..=35.0_f64.to_radians().sin()).contains(&z) {
        subtrop_p.add(p, area);
    }
}

fn area_stats(totals: [Accum; 6], field: &ClimateField) -> ClimateStats {
    let [global_t, equator_t, polar_t, global_p, equator_p, subtrop_p] = totals;
    ClimateStats {
        t_global_c: global_t.mean(),
        t_equator_c: equator_t.mean(),
        t_polar_c: polar_t.mean(),
        p_global_mm: global_p.mean(),
        p_equator_mm: equator_p.mean(),
        p_subtropical_land_mm: subtrop_p.mean(),
        spinup_years: field.spinup_years,
        spinup_converged: field.converged,
        spinup_residual_k: field.spinup_residual_k,
        phi_h_deg: field.phi_h_deg,
    }
}

#[derive(Clone, Copy, Default)]
struct Accum {
    sum: f64,
    area: f64,
}

impl Accum {
    fn add(&mut self, value: f64, area: f64) {
        self.sum += value * area;
        self.area += area;
    }

    fn mean(self) -> f64 {
        if self.area > 0.0 {
            self.sum / self.area
        } else {
            0.0
        }
    }
}

/// Daily-mean top-of-atmosphere insolation, W/m².
///
/// `h0 = acos(clamp(−tan φ · tan δ, −1, 1))`. Latitudes or declinations at
/// `±90°` skip the tangent: polar day when `φ` and `δ` share a sign, polar night otherwise.
pub(crate) fn daily_insolation(solar: f64, lat: f64, decl: f64) -> f64 {
    let phi = lat.clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
    let delta = decl.clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
    let h0 = hour_angle(phi, delta);
    let q = (solar / std::f64::consts::PI)
        * (h0 * phi.sin() * delta.sin() + phi.cos() * delta.cos() * h0.sin());
    if q.is_finite() {
        q.max(0.0)
    } else {
        0.0
    }
}

pub(crate) fn declination(tilt: f64, lambda: f64) -> f64 {
    (tilt.sin() * lambda.sin()).asin()
}

fn hour_angle(phi: f64, delta: f64) -> f64 {
    let cos_phi = phi.cos();
    let cos_delta = delta.cos();
    if cos_phi.abs() < 1e-10 || cos_delta.abs() < 1e-10 {
        return if phi.sin() * delta.sin() >= 0.0 {
            std::f64::consts::PI
        } else {
            0.0
        };
    }
    let argument = (-(phi.sin() / cos_phi) * (delta.sin() / cos_delta)).clamp(-1.0, 1.0);
    argument.acos()
}

fn saturation_mm(air: crate::Atmosphere, temperature: f64) -> f64 {
    // One kg/m² of vapour gives one mm of liquid. The caller caps
    // the column after applying the appropriate water activity.
    let vapour = (50.0 * (0.068 * (temperature - 25.0)).exp()).max(1.0e-6);
    vapour / air.gravity_ratio()
}

fn pet_mm(days: f64, temperature: f64, insolation: f64) -> f64 {
    if temperature > 0.0 {
        let fraction = (0.0135 * (temperature + 17.8) * 0.6).min(1. - BARE_LAND_ALBEDO);
        days * (86_400. / VAPORIZATION_J_KG) * fraction * insolation.max(0.)
    } else {
        0.0
    }
}

fn fu_aet(precip: f64, pet: f64) -> f64 {
    if precip <= 0.0 || pet <= 0.0 {
        return 0.0;
    }
    let phi = (pet / precip).min(1.0e6);
    let aet = precip * (1.0 + phi - (1.0 + phi.powf(FU_W)).powf(1.0 / FU_W));
    aet.clamp(0.0, precip)
}

fn positive_degree_days(days: f64, temperature: f64) -> f64 {
    // The density and cumulative probability share the same Gaussian
    // factor. Evaluate it once per fine cell and month.
    let x = (temperature / PDD_SIGMA_K) / std::f64::consts::SQRT_2;
    let gaussian = (-x * x).exp();
    let density = (PDD_SIGMA_K / std::f64::consts::TAU.sqrt()) * gaussian;
    // Abramowitz and Stegun 7.1.26 for erf(x).
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let poly = ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t;
    let cdf = 0.5 * (1.0 + sign * (1.0 - poly * gaussian));
    (days * (density + temperature * cdf)).max(0.0)
}

/// Hermite step. `a > b` is the "cold" direction: `0` at `a`, `1` at `b`.
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    if (b - a).abs() < 1e-15 {
        return if x >= b { 1.0 } else { 0.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tangent_gradient(
    grid: &CubeSphere,
    field: &[f64],
    cell: usize,
    frame: &Frame,
    position: impl Fn(u32) -> [f64; 3],
) -> (f64, f64) {
    tangent_gradient_with(grid, cell, frame, |index| field[index as usize], position)
}

fn tangent_gradient_with(
    grid: &CubeSphere,
    cell: usize,
    frame: &Frame,
    height: impl Fn(u32) -> f64,
    position: impl Fn(u32) -> [f64; 3],
) -> (f64, f64) {
    let mut a00 = 0.0;
    let mut a01 = 0.0;
    let mut a11 = 0.0;
    let mut b0 = 0.0;
    let mut b1 = 0.0;
    let centre = height(cell as u32);
    let neighbors = grid.neighbors(cell as u32);
    // Over open ocean the surface is uniformly at sea level. The right
    // hand side of the fit vanishes, so no projections are needed. Check
    // every neighbour to retain the coastal upslope correction.
    if neighbors
        .iter()
        .all(|&nb| nb == NONE || height(nb) == centre)
    {
        return (0.0, 0.0);
    }
    for (k, &nb) in neighbors.iter().enumerate() {
        if nb == NONE {
            continue;
        }
        let dist = f64::from(grid.neighbor_distance(cell as u32, k));
        if dist <= 0.0 {
            continue;
        }
        let pk = position(nb);
        let proj = dot3(pk, frame.pos);
        let along = [
            pk[0] - frame.pos[0] * proj,
            pk[1] - frame.pos[1] * proj,
            pk[2] - frame.pos[2] * proj,
        ];
        let dx = dot3(along, frame.east);
        let dy = dot3(along, frame.north);
        let horiz = (dx * dx + dy * dy).sqrt();
        if horiz < 1e-12 {
            continue;
        }
        let xm = dx / horiz * dist;
        let ym = dy / horiz * dist;
        let dh = height(nb) - centre;
        a00 += xm * xm;
        a01 += xm * ym;
        a11 += ym * ym;
        b0 += xm * dh;
        b1 += ym * dh;
    }
    let det = a00 * a11 - a01 * a01;
    if det.abs() < 1e-6 {
        (0.0, 0.0)
    } else {
        ((b0 * a11 - a01 * b1) / det, (a00 * b1 - a01 * b0) / det)
    }
}

fn march_upwind(pos: [f64; 3], wind: [f64; 3], dist: f64, radius: f64) -> [f64; 3] {
    if radius <= 0.0 {
        return pos;
    }
    let theta = dist / radius;
    advance_upwind(pos, wind, theta.cos(), theta.sin())
}

fn advance_upwind(pos: [f64; 3], wind: [f64; 3], cosine: f64, sine: f64) -> [f64; 3] {
    let tangent = tangent_part(pos, wind);
    let speed = norm(tangent);
    if speed < 1e-12 {
        return pos;
    }
    let inv = 1.0 / speed;
    let dir = [-tangent[0] * inv, -tangent[1] * inv, -tangent[2] * inv];
    normalize([
        pos[0] * cosine + dir[0] * sine,
        pos[1] * cosine + dir[1] * sine,
        pos[2] * cosine + dir[2] * sine,
    ])
}

fn horizontal_speed(pos: [f64; 3], wind: [f64; 3]) -> f64 {
    norm(tangent_part(pos, wind))
}

fn tangent_part(up: [f64; 3], value: [f64; 3]) -> [f64; 3] {
    let radial = dot3(value, up);
    [
        value[0] - up[0] * radial,
        value[1] - up[1] * radial,
        value[2] - up[2] * radial,
    ]
}

pub(crate) fn point_east_north(up: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    east_north(up)
}

pub(crate) fn point_tangent(up: [f64; 3], value: [f64; 3]) -> [f64; 3] {
    tangent_part(up, value)
}

fn east_north(up: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let mut east = cross([0.0, 0.0, 1.0], up);
    let mut len = norm(east);
    if len < 1e-8 {
        east = cross([0.0, 1.0, 0.0], up);
        len = norm(east);
    }
    if len < 1e-12 {
        return ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    }
    east = [east[0] / len, east[1] / len, east[2] / len];
    (east, cross(up, east))
}

fn norm(value: [f64; 3]) -> f64 {
    (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt()
}

fn band_index(z: f64) -> usize {
    let x = z.clamp(-1.0, 1.0);
    let band = ((x + 1.0) * 0.5 * BANDS as f64).floor() as isize;
    band.clamp(0, BANDS as isize - 1) as usize
}

fn longitude_bin(lon: f64) -> usize {
    let scaled = ((lon + std::f64::consts::PI) / std::f64::consts::TAU * LON_BINS as f64).floor();
    let bin = scaled as isize;
    bin.clamp(0, LON_BINS as isize - 1) as usize
}

fn to_f32(values: &[f64]) -> Vec<f32> {
    values.iter().map(|value| *value as f32).collect()
}

fn planar_wind(months: MonthlyWind, n: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(MONTHS * 3 * n);
    for month in months {
        for comp in 0..3 {
            out.extend(month.iter().map(|wind| wind[comp] as f32));
        }
    }
    out
}

fn itcz_to_f32(itcz: &[[f64; LON_BINS]; MONTHS]) -> Vec<f32> {
    let mut out = Vec::with_capacity(MONTHS * LON_BINS);
    for month in itcz {
        for value in month {
            out.push(*value as f32);
        }
    }
    out
}

/// Ground and water only. Ice insulates the mixed layer, never the air.
/// This also gives a conservative bound for explicit ocean transport
/// without assuming a minimum atmospheric column.
fn insulated_capacity(land_frac: f64, ice: f64, ocean_heat: f64) -> f64 {
    land_frac * LAND_HEAT + (1.0 - land_frac) * (ocean_heat - (ocean_heat - PACK_HEAT) * ice)
}

#[cfg(test)]
mod heat_exchange_tests {
    use super::*;

    #[test]
    fn one_hot_cell_cannot_exchange_past_pairwise_equilibrium() {
        let grid = CubeSphere::new(64, 1_000_000.0).unwrap();
        let geo = build_geo(&grid);
        let i = grid.id(0, 32, 32) as usize;
        let edge = HeatEdges::new(&grid, &geo, i);
        let mut temperature = vec![0.0; geo.len()];
        temperature[i] = 20.0;
        let response: Vec<_> = geo.iter().map(|g| 1.0 / (g.area * B_FEEDBACK)).collect();
        let mixed = edge.mix(i, &temperature, &response);
        // On a small planet and long step the four equal shares saturate.
        // A hot cell and its cold neighbours should meet near the midpoint.
        assert!((mixed - 10.0).abs() < 0.01, "{mixed}");
    }

    #[test]
    fn covers_follow_elapsed_time_even_on_eccentric_orbits() {
        let month = PlanetSettings::default().month_seconds();
        assert_eq!(cover_step(month), 0.5);
        for orbit_au in [0.25, 1.0, 4.0] {
            let planet = PlanetSettings {
                orbit_au,
                star_luminosity: orbit_au * orbit_au,
                eccentricity: 0.6,
                ..PlanetSettings::default()
            };
            planet.validate().unwrap();
            let mut cover = 0.0;
            for weight in planet.orbital_month_weights() {
                let step = cover_step(planet.month_seconds() * weight);
                assert!((0.0..=1.0).contains(&step));
                cover += step * (1.0 - cover);
            }
            assert!((cover - cover_step(planet.year_seconds())).abs() < 1e-12);
        }
    }

    #[test]
    fn only_submerged_ocean_volume_limits_coastal_ice() {
        let grid = CubeSphere::new(8, 6_371_000.0).unwrap();
        let fine = CubeSphere::new(16, grid.radius_m).unwrap();
        let mut ocean = vec![0; fine.cell_count()];
        let mut elevation = vec![-1000.0; fine.cell_count()];
        let cell = grid.id(0, 2, 1);
        let [a, b, _, _] = grid.child_ids(cell);
        let air = PlanetSettings::default().atmosphere(grid.radius_m);
        let aggregate = |z: &[f32], wet: &[u8]| {
            coarse_land(
                &fine,
                z,
                wet,
                &grid,
                2,
                cell,
                air,
                PlanetSettings::default().ocean_properties(),
            )
        };
        // Land depressions below sea level contribute no ocean inventory.
        assert_eq!(aggregate(&elevation, &ocean).max_ice_m, 0.0);
        ocean[a as usize] = 1;
        ocean[b as usize] = 1;
        elevation[a as usize] = -0.25;
        elevation[b as usize] = -1.0;
        let water = fine.area_m2(a) + fine.area_m2(b);
        let volume = fine.area_m2(a) * 0.25 + fine.area_m2(b);
        let coast = aggregate(&elevation, &ocean);
        assert_eq!(coast.ocean_heat, PACK_HEAT);
        // A deep channel and a shelf in one coastal cell must store
        // the wet-area mean of the independently capped columns.
        elevation[a as usize] = -10.;
        elevation[b as usize] = -3000.;
        let mixed_depth = (fine.area_m2(a) * 10. + fine.area_m2(b) * ocean::LAYER_M) / water;
        for salt in [0, 7_625, 35_000, 42_000] {
            let sea = PlanetSettings {
                ocean_salinity_mg_kg: salt,
                ..Default::default()
            }
            .ocean_properties();
            let mixed = coarse_land(&fine, &elevation, &ocean, &grid, 2, cell, air, sea);
            assert!((mixed.ocean_heat / sea.volumetric_heat_j_m3_k() - mixed_depth).abs() < 1e-12);
        }
        assert!(
            (coast.max_ice_m
                - sea_ice::limit_m(volume / water, PlanetSettings::default().ocean_properties()))
            .abs()
                < 1e-12
        );
    }

    #[test]
    fn coastal_ice_uses_water_area_and_glaciers_follow_land_heights() {
        let neighbors = [1, 2, NONE, NONE, NONE, NONE, NONE, NONE];
        for dry in [0.0, 1.0] {
            assert_eq!(
                ocean_ice_mean(&neighbors, &[0.0, dry, 1.0], &[3.0, 0.0, 1.0], 0),
                0.25
            );
        }
        let grid = CubeSphere::new(8, 6_371_000.0).unwrap();
        let fine = CubeSphere::new(16, grid.radius_m).unwrap();
        let mut ocean = vec![1; fine.cell_count()];
        let mut elevation = vec![0.0; fine.cell_count()];
        let cell = grid.id(0, 3, 3);
        let [low, high, _, _] = grid.child_ids(cell);
        ocean[low as usize] = 0;
        ocean[high as usize] = 0;
        elevation[high as usize] = 3000.0;
        let air = PlanetSettings::default().atmosphere(grid.radius_m);
        let land = coarse_land(
            &fine,
            &elevation,
            &ocean,
            &grid,
            2,
            cell,
            air,
            PlanetSettings::default().ocean_properties(),
        );
        let fraction = fine.area_m2(high) / (fine.area_m2(low) + fine.area_m2(high));
        assert!((land.cooling_k - air.cooling_k(3000.) * fraction).abs() < 1e-9);
        let high_share = land.land_frac * fraction;
        let expected = high_share * air.heat_capacity_j_m2_k(3000.)
            + (1. - high_share) * air.heat_capacity_j_m2_k(0.);
        assert!((land.air_heat / expected - 1.).abs() < 1e-12);
        let relief = Relief {
            fine: &fine,
            elevation: &elevation,
            ocean: &ocean,
        };
        let ice = |t| relief.glacier_fraction(air, &grid, cell as usize, &land, t);
        assert_eq!(ice(-5.0), 1.0);
        assert!((ice(10.0) - fraction).abs() < 1e-12);
        assert_eq!(ice(25.0), 0.0);
    }

    #[test]
    fn dry_worlds_do_not_transport_latent_heat() {
        let dry = moist_scale(-30., 0.25, 300_000., false);
        assert_eq!(dry, moist_scale(35., 0.25, 20_000., false));
        assert!(moist_scale(20., 0.25, 101_325., true) > dry);
    }

    #[test]
    fn local_mixing_is_reciprocal_bounded_and_conservative() {
        for (resolution, radius) in [(8, 20_000_000.0), (64, 1_000_000.0)] {
            let grid = CubeSphere::new(resolution, radius).unwrap();
            let geo = build_geo(&grid);
            let n = geo.len();
            let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(&grid, &geo, i)).collect();
            let temperature: Vec<_> = (0..n)
                .map(|i| if i % 3 == 0 { -40.0 } else { 20.0 })
                .collect();
            for dt in [100_000.0, EQUILIBRIUM_DT_S] {
                let response: Vec<_> = geo
                    .iter()
                    .enumerate()
                    .map(|(i, place)| {
                        let capacity =
                            insulated_capacity((i % 3) as f64 / 2.0, (i % 2) as f64, 2.1e8);
                        1.0 / (place.area * (capacity / dt + B_FEEDBACK + GAMMA_ZONAL))
                    })
                    .collect();
                let mut net = 0.0;
                let mut gross = 0.0;
                for (i, edge) in edges.iter().enumerate() {
                    for (k, &j) in edge.neighbors.iter().enumerate() {
                        assert_ne!(j as usize, i);
                        assert!(!edge.neighbors[..k].contains(&j));
                        let back = &edges[j as usize];
                        let axis = back
                            .neighbors
                            .iter()
                            .position(|&id| id as usize == i)
                            .unwrap();
                        assert_eq!(edge.resistance[k], back.resistance[axis]);
                    }
                    let mixed = edge.mix(i, &temperature, &response);
                    assert!((-40.0..=20.0).contains(&mixed));
                    let power = (mixed - temperature[i]) / response[i];
                    net += power;
                    gross += power.abs();
                }
                assert!(gross > 0.0 && net.abs() < 1e-10 * gross, "{net} / {gross}");
            }
        }
    }
}

#[cfg(test)]
mod circulation_tests {
    use super::*;

    #[test]
    fn wind_belts_track_the_convergence_zone_without_moving_the_poles() {
        for itcz in [-35.0, -15.0, 0.0, 15.0, 35.0] {
            assert_eq!(circulation_latitude(itcz, itcz), 0.0);
            assert_eq!(circulation_latitude(-90.0, itcz), -90.0);
            assert_eq!(circulation_latitude(90.0, itcz), 90.0);
            let mut previous = -90.0;
            for degree in -89..=90 {
                let lat = f64::from(degree);
                let mapped = circulation_latitude(lat, itcz);
                assert!(mapped > previous);
                assert_eq!(mapped, -circulation_latitude(-lat, -itcz));
                previous = mapped;
            }
            for hours in [2.0, 24.0, 2400.0] {
                let r = rotation_of(hours);
                let northward =
                    |lat| band_wind(circulation_latitude(lat, itcz), r.phi_h_deg, r.phi_f_deg).1;
                assert!(northward(itcz - 1.0) > 0.0 && northward(itcz + 1.0) < 0.0);
            }
        }
    }

    #[test]
    fn eccentric_seasons_conserve_time_and_annual_insolation() {
        let grid = CubeSphere::new(8, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let circular = PlanetSettings {
            eccentricity: 0.0,
            axial_tilt_deg: 60.0,
            ..PlanetSettings::default()
        };
        assert_eq!(circular.orbital_month_weights(), [1.0; MONTHS]);
        let reference = monthly_insolation(&geo, &circular);
        for perihelion_deg in [0.0, 90.0, 180.0, 283.0] {
            let planet = PlanetSettings {
                eccentricity: 0.6,
                perihelion_deg,
                ..circular
            };
            let weights = planet.orbital_month_weights();
            assert!(weights.iter().all(|&w| w > 0.0));
            assert!((weights.iter().sum::<f64>() - 12.0).abs() < 1e-12);
            if perihelion_deg == 90.0 {
                assert!(weights[NH_SUMMER_SOLSTICE] < weights[NH_WINTER_SOLSTICE]);
            }
            let flux = monthly_insolation(&geo, &planet);
            for cell in 0..n {
                let year = (0..MONTHS)
                    .map(|m| flux[m * n + cell] * weights[m])
                    .sum::<f64>();
                // At e = 0.6 the annual factor 1/sqrt(1-e²) is 1.25.
                let expected = (0..MONTHS).map(|m| reference[m * n + cell]).sum::<f64>() * 1.25;
                assert!((year - expected).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn remapped_vapour_is_nonnegative_and_conserves_area_weighted_water() {
        // Two regions of different area, with sampled depths 1 and 4.
        let sums = [[2., 2., 1.], [4., 16., 4.]];
        for mass in [0., 0.1, 5., 6., 10.] {
            let adjust = vapour_correction(mass, &sums);
            let (a, b) = (adjust(1., 0.), adjust(4., 0.));
            assert!(a >= 0. && b >= 0.);
            assert!((2. * a + b - mass).abs() < 1e-12);
            assert_eq!(adjust(0., 1.), 0.);
        }
        assert_eq!(vapour_correction(2., &[[0.; 3]])(0., 2.), 2.);
    }

    #[test]
    fn monthly_moisture_stencils_preserve_chart_samples() {
        let grid = CubeSphere::new(32, 1_000_000.0).unwrap();
        let halo = crate::grid::ChartHalo::new(&grid);
        let column: Vec<_> = (0..grid.cell_count())
            .map(|i| ((i * 73) % 137) as f64)
            .collect();
        for cell in 0..grid.cell_count() {
            let p = grid.position(cell as u32);
            let (east, _) = east_north(p);
            let sample = march_upwind(p, east, 0.7 * grid.cell_size_m(), grid.radius_m);
            let upwind = Upwind::new(&grid, sample);
            assert_eq!(
                upwind.sample(cell, &column, &halo),
                grid.sample_f64(&column, sample)
            );
            assert_eq!(Upwind::Calm.sample(cell, &column, &halo), column[cell]);
        }
    }
}
