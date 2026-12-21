//! Monthly sea ice. Thickness is volume divided by ocean area (including leads).
//! A positive thickness increment releases heat into the local energy balance.

pub(super) const ICE_KG_M3: f64 = 910.0;
const FUSION_J_M3: f64 = ICE_KG_M3 * 334_000.0;

const CONDUCTIVITY: f64 = 2.1; // W/(m K)
/// Prescribed heat from the seafloor per wet square metre. The planet
/// settings do not yet distinguish interior heat production.
pub(super) const GEOTHERMAL: f64 = 0.08;
/// Air-to-surface transfer coefficient, W/(m² K). The climate variable is
/// air temperature, so it can fall below the freezing point of seawater.
const SURFACE_TRANSFER: f64 = 20.0;
/// Effective thickness for half cover. New ice initially spreads over
/// open leads, then more of each increment goes into thickening the pack.
pub(super) const HALF_COVER_M: f64 = 0.5;

/// Estimate the initial inventory of perennial ice from a complete
/// predictor orbit. This is an initial condition, not a phase change.
#[derive(Default)]
pub(super) struct PackBalance {
    initial_m: f64,
    cold_j_m: f64,
    phase_m: f64,
    melt_j_m2: f64,
}

impl PackBalance {
    pub(super) fn new(initial_m: f64) -> Self {
        Self {
            initial_m,
            ..Self::default()
        }
    }

    // Bracket the energy step. Transport changes the local inventory
    // but adds no freezing capacity. Losing all ice ends continuity.
    pub(super) fn before_heat(&mut self, h: f64) {
        if h == 0. {
            self.initial_m = 0.;
        }
        self.phase_m -= h;
    }

    pub(super) fn record(&mut self, freezing_c: f64, dt: f64, t: f64, h: f64, ocean: f64) {
        // A single ice-free month rules out a perennial reservoir.
        if h == 0. {
            self.initial_m = 0.;
        }
        if self.initial_m == 0. {
            return;
        }
        // Using the corrected air temperature removes the local thermal
        // response from the implicit growth law in advance().
        let cold = dt * CONDUCTIVITY * (freezing_c - t).max(0.);
        self.cold_j_m += cold;
        self.phase_m += h;
        // Estimate melt for a compact pack. Do not extrapolate the lower
        // heat uptake of a thin, partly open predictor into thick ice.
        self.melt_j_m2 += dt * (basal_heat(ocean) + SURFACE_TRANSFER * (t - freezing_c).max(0.));
    }

    pub(super) fn seed(self, h: f64, limit: f64) -> f64 {
        if self.initial_m == 0. || self.phase_m <= 0. || h <= self.initial_m || h >= limit {
            return h;
        }
        // Subtract the observed net export from the ice available to
        // thicken. Imports cannot offset basal or surface melting.
        let exported_m = (self.phase_m - (h - self.initial_m)).max(0.);
        let loss = self.melt_j_m2 + exported_m * FUSION_J_M3;
        let equilibrium = self.cold_j_m / loss - CONDUCTIVITY / SURFACE_TRANSFER;
        // Leave the portion that can turn over within a normal spin-up to
        // the coupled solver. Keep the same seed for extended diagnostics.
        let turnover = loss * f64::from(super::PUBLISHED_SPINUP_LIMIT) / FUSION_J_M3;
        (equilibrium - turnover).clamp(h, limit)
    }
}

fn basal_heat(ocean: f64) -> f64 {
    GEOTHERMAL + ocean.max(0.0) * super::SEA_ICE_INSULATION
}

/// Only the water fraction can freeze. Salt stays in the ocean reservoir.
pub(super) fn limit_m(depth_m: f64, sea: crate::OceanProperties) -> f64 {
    depth_m * (sea.water_kg_m3 / ICE_KG_M3)
}

#[inline]
pub(super) fn cover(h: f64, limit: f64) -> f64 {
    // On shallow shelves the pack can ground before typical floes form.
    // Close the last leads as the available water column freezes through.
    if h <= 0.0 {
        return 0.0;
    }
    h / (h + HALF_COVER_M).min(limit.max(h))
}

/// Upper estimate of surface melt in metres during a drift substep.
/// Hold the incoming air temperature fixed for this estimate. The
/// energy solve alone decides how much actually melts.
#[inline]
pub(super) fn potential_melt(above_freezing: f64, fraction: f64, dt: f64) -> f64 {
    above_freezing.max(0.0) * fraction * (SURFACE_TRANSFER / FUSION_J_M3) * dt
}

/// Apply after heat transport. With ocean share w and local response 1/k,
/// k (T - T*) = w rho L (h' - h) / dt, even on a mixed coast.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn advance(
    freezing_c: f64,
    h: &mut f64,
    air: f64,
    water: f64,
    k: f64,
    dt: f64,
    sea: f64,
    limit: f64,
) -> f64 {
    if limit == 0.0 || water == 0.0 || (*h == 0.0 && air >= freezing_c) {
        return air;
    }
    let response = water / k;
    // Geothermal heat and the insulated share of ocean convergence heat the base
    // of the pack. This energy was already included in the provisional
    // temperature. Remove it before solving for conduction from the top.
    let fraction = cover(*h, limit);
    let basal = basal_heat(sea) * fraction;
    let forcing = freezing_c - air + response * basal;
    let resistance = 1.0 / SURFACE_TRANSFER + response;
    let metres = dt / FUSION_J_M3;
    let change = if forcing > 0.0 {
        // Backward Euler through the final effective thickness, including
        // the surface resistance. With increment x, solve
        // (x + basal * metres) (depth + x) = conductivity * forcing * metres.
        // Rationalize the small root near thermal balance.
        let depth = *h + CONDUCTIVITY * resistance;
        let b = depth + basal * metres;
        let a = (CONDUCTIVITY * forcing - basal * depth) * metres;
        let gap = depth - basal * metres;
        let discriminant = gap * gap + 4.0 * CONDUCTIVITY * forcing * metres;
        2.0 * a / (b + discriminant.sqrt())
    } else {
        // Surface melt need not conduct through the pack. Once exhausted,
        // leave the remaining heat in the air/mixed layer.
        let surface = SURFACE_TRANSFER * fraction;
        (forcing * surface / (1.0 + response * surface) - basal) * metres
    }
    .clamp(-*h, limit - *h);
    *h += change;
    air + response * change / metres
}

/// Count months of sea ice extent. Weight the positive interpolation
/// footprint by ocean fraction so dry neighbours cannot dilute coastal ice.
pub(super) fn months(ocean_fraction: &[f32], cover: &[f32], stencil: &super::ChartStencil) -> u8 {
    use super::{ChartStencil, MONTHS};
    let (cells, weights): (&[u32], &[f64]) = match stencil {
        ChartStencil::Quad { cells, weights } => (cells, weights),
        ChartStencil::Wide { cells, weights } => (cells, weights),
    };
    let n = ocean_fraction.len();
    let mut wet = 0.0;
    let mut covered = [0.0; MONTHS];
    for (&cell, &weight) in cells.iter().zip(weights) {
        let i = cell as usize;
        let w = weight.max(0.0) * f64::from(ocean_fraction[i]);
        if w > 0.0 {
            wet += w;
            for (month, total) in covered.iter_mut().enumerate() {
                *total += w * f64::from(cover[month * n + i]);
            }
        }
    }
    if wet == 0.0 {
        return 0;
    }
    covered
        .iter()
        .filter(|&&area| area >= super::SEA_ICE_EXTENT * wet)
        .count() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{insulated_capacity, B_FEEDBACK, GAMMA_ZONAL};

    // Synthetic transition for the isolated heat-balance fixtures.
    const FREEZE_C: f64 = -1.8;
    const MONTH: f64 = 31_557_600.0 / 12.0;

    #[test]
    fn salinity_shifts_freezing_and_thaw_without_changing_latent_heat() {
        let mut last_freezing = 1.;
        let mut last_storage = f64::INFINITY;
        for salt in [0, 10_000, 35_000, 42_000] {
            let sea = crate::PlanetSettings {
                ocean_salinity_mg_kg: salt,
                ..Default::default()
            }
            .ocean_properties();
            let freeze = sea.freezing_c;
            let storage = sea.volumetric_heat_j_m3_k() * crate::climate::ocean::LAYER_M;
            assert!(freeze < last_freezing && storage < last_storage);
            last_freezing = freeze;
            last_storage = storage;
            let limit = limit_m(0.01, sea);
            let available = 0.01 * sea.density_kg_m3 * (1. - f64::from(salt) / 1e6);
            assert!((limit * ICE_KG_M3 - available).abs() < 1e-12);
            let wet = 0.35;
            let mut h = 0.;
            let k = insulated_capacity(1. - wet, 0., storage) / MONTH + B_FEEDBACK;
            for t in [freeze + 0.1, freeze] {
                assert_eq!(advance(freeze, &mut h, t, wet, k, MONTH, 0., limit), t);
                assert_eq!(h, 0.);
            }
            let cold = freeze - 0.5;
            let after = advance(freeze, &mut h, cold, wet, k, MONTH, 0., limit);
            assert_eq!(h, limit);
            assert_eq!(cover(h, limit), 1.);
            let joules = wet * available * 334_000.;
            assert!(((after - cold) * k * MONTH - joules).abs() < 1e-6);
            let warm = freeze + 2.;
            let after = advance(freeze, &mut h, warm, wet, k, MONTH, 0., limit);
            assert_eq!(h, 0.);
            assert!(((warm - after) * k * MONTH - joules).abs() < 1e-6);
        }
    }

    #[test]
    fn geothermal_heat_balances_conduction_and_is_charged_once() {
        for h in [10., 500.] {
            let limit = limit_m(2000., crate::PlanetSettings::default().ocean_properties());
            let basal = GEOTHERMAL * cover(h, limit);
            let balanced = FREEZE_C - basal * (h / CONDUCTIVITY + 1. / SURFACE_TRANSFER);
            for dt in [MONTH / 10., MONTH * 10.] {
                let water = 0.4;
                let k = 8.;
                // Provisional air already includes the entire seafloor flux.
                let background = balanced - water * GEOTHERMAL / k;
                for offset in [-1., 0., 1.] {
                    let mut ice = h;
                    let result = advance(
                        FREEZE_C,
                        &mut ice,
                        balanced + offset,
                        water,
                        k,
                        dt,
                        0.,
                        limit,
                    );
                    let total = GEOTHERMAL + FUSION_J_M3 * (ice - h) / dt;
                    assert!((k * (result - background - offset) - water * total).abs() < 1e-9);
                    if offset == 0. {
                        assert_eq!(ice, h);
                    } else {
                        assert!((ice - h) * offset < 0.);
                    }
                }
            }
        }
    }

    #[test]
    fn only_slow_growing_perennial_storage_is_seeded() {
        let seed = |summer, summer_months, heat, end, limit| {
            let mut pack = PackBalance::new(2.);
            pack.before_heat(2.);
            pack.record(
                FREEZE_C,
                (12. - summer_months) * MONTH,
                FREEZE_C - 20.,
                5.,
                heat,
            );
            pack.before_heat(end);
            pack.record(FREEZE_C, summer_months * MONTH, summer, end, heat);
            pack.seed(end, limit)
        };
        let cold = FREEZE_C - 20.;
        let deep = seed(cold, 1., 0., 5., 2000.);
        assert!((deep - CONDUCTIVITY * 20. / GEOTHERMAL).abs() < 1.);
        assert_eq!(seed(cold, 1., 0., 5., 10.), 10.);
        assert_eq!(seed(cold, 1., 0., 1., 2000.), 1.);
        assert!(seed(cold, 1., 0., 2.1, 2000.) < deep); // export
        assert!(seed(cold, 1., 1., 5., 2000.) < deep);
        let thaw = FREEZE_C + 0.5;
        assert!(seed(thaw, 1., 0., 5., 2000.) > seed(thaw, 4., 0., 5., 2000.));
        let mut seasonal = PackBalance::new(1.);
        seasonal.before_heat(1.);
        seasonal.record(FREEZE_C, MONTH, 2., 0., 0.);
        seasonal.before_heat(0.);
        seasonal.record(FREEZE_C, 11. * MONTH, cold, 3., 0.);
        assert_eq!(seasonal.seed(3., 2000.), 3.);
    }

    #[test]
    fn drift_cannot_create_a_perennial_seed() {
        // Import one metre, then lose some or all of it. Even if the
        // year ends thicker, there was no local net freezing.
        for after in [2.5, 3.] {
            let mut pack = PackBalance::new(2.);
            pack.before_heat(3.);
            pack.record(FREEZE_C, MONTH * 11., -20., 4., 0.);
            pack.before_heat(4.);
            pack.record(FREEZE_C, MONTH, 0., after, 0.);
            assert_eq!(pack.seed(after, 1000.), after);
        }
        // Export can empty the cell even if ice grows back in the
        // same energy step, before the monthly snapshot is taken.
        let mut broken = PackBalance::new(1.);
        broken.before_heat(0.);
        broken.record(FREEZE_C, 12. * MONTH, -20., 2., 0.);
        assert_eq!(broken.seed(2., 1000.), 2.);
    }

    #[test]
    fn coastal_extent_excludes_land_and_weights_partial_water() {
        let stencil = crate::grid::ChartStencil::Quad {
            cells: [0, 1, 2, 3],
            weights: [0.25, 0.25, 0.55, -0.05],
        };
        let mut ice = [0.0; 4 * 12];
        for month in 0..6 {
            ice[month * 4] = 0.2;
        }
        // Half a year above the threshold if only cell zero holds water.
        assert_eq!(months(&[0.5, 0.0, 0.0, 0.0], &ice, &stencil), 6);
        assert_eq!(months(&[0.5, 0.1, 0.0, 0.0], &ice, &stencil), 6);
        assert_eq!(months(&[0.5, 0.5, 0.0, 0.0], &ice, &stencil), 0);
        assert_eq!(months(&[0.0; 4], &ice, &stencil), 0);
    }

    #[test]
    fn latent_heat_balances_storage_and_feedback_on_mixed_coasts() {
        for dt in [0.02 * MONTH, MONTH, 25.0 * MONTH] {
            for water in [0.01, 0.5, 1.0] {
                for (initial, air, sea) in [
                    (0.0, -18.0, 0.0),
                    (2.0, -5.0, 80.0),
                    (1.0, 0.5, 0.0),
                    (0.001, 12.0, 12.0),
                ] {
                    let mut h = initial;
                    let k = insulated_capacity(1.0 - water, cover(h, 100.0), 2.1e8) / dt
                        + B_FEEDBACK
                        + GAMMA_ZONAL;
                    let result = advance(FREEZE_C, &mut h, air, water, k, dt, sea, 100.0);
                    assert!(h >= 0.0 && h.is_finite());
                    let heat = water * (h - initial) * FUSION_J_M3 / dt;
                    assert!((k * (result - air) - heat).abs() < 1e-9);
                    if sea == 0.0 {
                        assert!((air.min(FREEZE_C)..=air.max(FREEZE_C)).contains(&result));
                    }
                }
            }
        }
    }

    #[test]
    fn shallow_water_cannot_release_heat_after_it_freezes_through() {
        let sea = crate::PlanetSettings::default().ocean_properties();
        let limit = limit_m(0.02, sea);
        let mut h = 0.0;
        let air = -30.0;
        let water = 0.4;
        let k = 10.0;
        let first = advance(FREEZE_C, &mut h, air, water, k, MONTH, 0.0, limit);
        assert_eq!(h, limit);
        assert_eq!(cover(h, limit), 1.0);
        let joules = water * 0.02 * sea.water_kg_m3 * 334_000.0;
        assert!(((first - air) * k * MONTH - joules).abs() < 1e-6);
        assert_eq!(
            advance(FREEZE_C, &mut h, air, water, k, MONTH, 0.0, limit),
            air
        );
        assert_eq!(h, limit);
        let warm = advance(FREEZE_C, &mut h, 20.0, water, k, MONTH, 0.0, limit);
        assert_eq!(h, 0.0);
        assert!(((20.0 - warm) - (first - air)).abs() < 1e-10);
    }

    #[test]
    fn only_the_covered_share_receives_surface_and_basal_melt() {
        let mut sparse = 0.05;
        let mut pack = 2.0;
        // Keep both reservoirs intact so the area effect is observable.
        let dt = MONTH / 100.0;
        let air = 1.0;
        let a = advance(FREEZE_C, &mut sparse, air, 1.0, 50.0, dt, 0.0, 100.0);
        let b = advance(FREEZE_C, &mut pack, air, 1.0, 50.0, dt, 0.0, 100.0);
        assert!(sparse > 0.0 && pack > 0.0 && b < a && a < air);
        assert!(0.05 - sparse < 2.0 - pack);
        let mut bare = 0.0;
        assert_eq!(
            advance(FREEZE_C, &mut bare, air, 1.0, 50.0, dt, 500.0, 100.0),
            air
        );
        assert_eq!(bare, 0.0);
    }

    #[test]
    fn thin_ice_grows_faster_and_thick_ice_survives_a_thaw() {
        let mut thin = 0.0;
        let mut thick = 2.0;
        let cold = -10.0;
        let released = advance(FREEZE_C, &mut thin, cold, 1.0, 50.0, MONTH, 0.0, 100.0);
        advance(FREEZE_C, &mut thick, cold, 1.0, 50.0, MONTH, 0.0, 100.0);
        assert!(released > cold && thin > thick - 2.0 && thick > 2.0);
        let warm = 8.0;
        let partial = advance(FREEZE_C, &mut thick, warm, 1.0, 50.0, MONTH, 0.0, 100.0);
        let exhausted = advance(FREEZE_C, &mut thin, warm, 1.0, 50.0, MONTH, 0.0, 100.0);
        assert_eq!(thin, 0.0);
        assert!(thick > 0.0 && thick < 2.0);
        assert!(partial < exhausted && exhausted < warm);
        assert_eq!(
            advance(FREEZE_C, &mut thin, warm, 1.0, 50.0, MONTH, 0.0, 100.0),
            warm
        );
    }

    #[test]
    fn longer_winters_grow_more_ice_and_ocean_heat_can_melt_from_below() {
        let mut land = 0.0;
        assert_eq!(
            advance(FREEZE_C, &mut land, -40.0, 0.0, 10.0, MONTH, 0.0, 100.0),
            -40.0
        );
        assert_eq!(land, 0.0);
        let mut short = 1.0;
        let mut long = short;
        let mut basal = short;
        advance(
            FREEZE_C,
            &mut short,
            -5.0,
            1.0,
            50.0,
            MONTH / 4.0,
            0.0,
            100.0,
        );
        advance(
            FREEZE_C,
            &mut long,
            -5.0,
            1.0,
            50.0,
            MONTH * 4.0,
            0.0,
            100.0,
        );
        advance(FREEZE_C, &mut basal, -5.0, 1.0, 50.0, MONTH, 60.0, 100.0);
        assert!(long > short && short > 1.0 && basal < 1.0);
        assert!(
            cover(long, 100.0) > cover(short, 100.0) && cover(short, 100.0) > cover(basal, 100.0)
        );
    }
}
