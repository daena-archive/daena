//! Monthly sea ice. Thickness is volume divided by ocean area (including leads).
//! A positive thickness increment releases heat into the local energy balance.

pub(super) const FREEZE_C: f64 = -1.8;
const ICE_KG_M3: f64 = 910.0;
const FUSION_J_M3: f64 = ICE_KG_M3 * 334_000.0;

const CONDUCTIVITY: f64 = 2.1; // W/(m K)
/// Air-to-surface transfer coefficient, W/(m² K). The climate variable is
/// air temperature, so it can fall below the freezing point of seawater.
const SURFACE_TRANSFER: f64 = 20.0;
/// Effective thickness for half cover. New ice initially spreads over
/// open leads, then more of each increment goes into thickening the pack.
pub(super) const HALF_COVER_M: f64 = 0.5;

/// Mean ocean depth converted to the thickness of the same mass of ice.
pub(super) fn limit_m(depth_m: f64) -> f64 {
    depth_m * (1025.0 / ICE_KG_M3)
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
pub(super) fn potential_melt(air: f64, fraction: f64, dt: f64) -> f64 {
    (air - FREEZE_C).max(0.0) * fraction * (SURFACE_TRANSFER / FUSION_J_M3) * dt
}

/// Apply after heat transport. With ocean share w and local response 1/k,
/// k (T - T*) = w rho L (h' - h) / dt, even on a mixed coast.
#[inline]
pub(super) fn advance(
    h: &mut f64,
    air: f64,
    water: f64,
    k: f64,
    dt: f64,
    sea: f64,
    limit: f64,
) -> f64 {
    if limit == 0.0 || water == 0.0 || (*h == 0.0 && air >= FREEZE_C) {
        return air;
    }
    let response = water / k;
    // The insulated share of positive ocean convergence heats the base
    // of the pack. This energy was already included in the provisional
    // temperature. Remove it before solving for conduction from the top.
    let fraction = cover(*h, limit);
    let basal = sea.max(0.0) * super::SEA_ICE_INSULATION * fraction;
    let forcing = FREEZE_C - air + response * basal;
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

    const MONTH: f64 = 31_557_600.0 / 12.0;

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
                    let k = insulated_capacity(1.0 - water, cover(h, 100.0)) / dt
                        + B_FEEDBACK
                        + GAMMA_ZONAL;
                    let result = advance(&mut h, air, water, k, dt, sea, 100.0);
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
        let limit = limit_m(0.02);
        let mut h = 0.0;
        let air = -30.0;
        let water = 0.4;
        let k = 10.0;
        let first = advance(&mut h, air, water, k, MONTH, 0.0, limit);
        assert_eq!(h, limit);
        assert_eq!(cover(h, limit), 1.0);
        let joules = water * 0.02 * 1025.0 * 334_000.0;
        assert!(((first - air) * k * MONTH - joules).abs() < 1e-6);
        assert_eq!(advance(&mut h, air, water, k, MONTH, 0.0, limit), air);
        assert_eq!(h, limit);
        let warm = advance(&mut h, 20.0, water, k, MONTH, 0.0, limit);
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
        let a = advance(&mut sparse, air, 1.0, 50.0, dt, 0.0, 100.0);
        let b = advance(&mut pack, air, 1.0, 50.0, dt, 0.0, 100.0);
        assert!(sparse > 0.0 && pack > 0.0 && b < a && a < air);
        assert!(0.05 - sparse < 2.0 - pack);
        let mut bare = 0.0;
        assert_eq!(advance(&mut bare, air, 1.0, 50.0, dt, 500.0, 100.0), air);
        assert_eq!(bare, 0.0);
    }

    #[test]
    fn thin_ice_grows_faster_and_thick_ice_survives_a_thaw() {
        let mut thin = 0.0;
        let mut thick = 2.0;
        let cold = -10.0;
        let released = advance(&mut thin, cold, 1.0, 50.0, MONTH, 0.0, 100.0);
        advance(&mut thick, cold, 1.0, 50.0, MONTH, 0.0, 100.0);
        assert!(released > cold && thin > thick - 2.0 && thick > 2.0);
        let warm = 8.0;
        let partial = advance(&mut thick, warm, 1.0, 50.0, MONTH, 0.0, 100.0);
        let exhausted = advance(&mut thin, warm, 1.0, 50.0, MONTH, 0.0, 100.0);
        assert_eq!(thin, 0.0);
        assert!(thick > 0.0 && thick < 2.0);
        assert!(partial < exhausted && exhausted < warm);
        assert_eq!(advance(&mut thin, warm, 1.0, 50.0, MONTH, 0.0, 100.0), warm);
    }

    #[test]
    fn longer_winters_grow_more_ice_and_ocean_heat_can_melt_from_below() {
        let mut land = 0.0;
        assert_eq!(
            advance(&mut land, -40.0, 0.0, 10.0, MONTH, 0.0, 100.0),
            -40.0
        );
        assert_eq!(land, 0.0);
        let mut short = 1.0;
        let mut long = short;
        let mut basal = short;
        advance(&mut short, -5.0, 1.0, 50.0, MONTH / 4.0, 0.0, 100.0);
        advance(&mut long, -5.0, 1.0, 50.0, MONTH * 4.0, 0.0, 100.0);
        advance(&mut basal, -5.0, 1.0, 50.0, MONTH, 60.0, 100.0);
        assert!(long > short && short > 1.0 && basal < 1.0);
        assert!(
            cover(long, 100.0) > cover(short, 100.0) && cover(short, 100.0) > cover(basal, 100.0)
        );
    }
}
