use super::*;
use crate::climate::{self, feedback, ocean::Coast, HeatEdges, Relief};
use crate::{generate, CubeSphere, NoProgress, Preset, WorldSettings};
use rayon::prelude::*;

// Relative L2 error in Q per connected basin, independent of arbitrary
// offsets in psi. A large ocean cannot dilute an error in an inland sea.
fn transport_error(b: &Basin, a: &[f64], reference: &[f64]) -> f64 {
    let mut sums = vec![(0., 0.); b.groups];
    for f in &b.faces {
        let (i, j) = (f.start as usize, f.end as usize);
        let q = reference[i] - reference[j];
        let s = &mut sums[b.vertex_basin[i] as usize];
        s.0 += (a[i] - a[j] - q).powi(2);
        s.1 += q * q;
    }
    sums.into_iter()
        .map(|(err, energy)| err.sqrt() / energy.sqrt().max(1e-6))
        .fold(0., f64::max)
}

#[test]
fn broad_ocean_converges_with_damped_relaxation_or_a_cold_retry() {
    for seed in [7, 831_429] {
        let mut settings = WorldSettings {
            seed,
            resolution: 128,
            ..Preset::WaterWorld.settings()
        };
        settings.planet.eccentricity = 0.01671;
        let world = generate(&settings, &mut NoProgress).unwrap();
        assert!(world
            .climate_field
            .ocean_current_ms
            .iter()
            .flatten()
            .all(|v| v.is_finite()));
    }
}

#[test]
#[ignore = "release study of all twelve fixed steering sectors"]
fn ocean_transport_refinement() {
    for (preset, seed, resolution) in [
        (Preset::Earthlike, 5, 256),
        (Preset::Earthlike, 7, 256),
        (Preset::Shattered, 7, 256),
        (Preset::Frozen, 7, 256),
        // A narrow channel changes direction long after the basin's
        // average transport appears to have settled.
        (Preset::Shattered, 831_429, 128),
        // Broad seas can amplify an aggressive relaxation step.
        (Preset::WaterWorld, 831_429, 512),
        (Preset::Archipelago, 831_429, 512),
        // The Atlas odd-world and high-tilt solstice fixtures. Both
        // have slow transport modes even on the native climate grid.
        (Preset::WaterWorld, 7, 64),
        (Preset::WaterWorld, 831_429, 32),
        // The warm end of the temperature-offset regression has an
        // almost constant transport drift before a face reaches its limit.
        (Preset::Earthlike, 1, 64),
    ] {
        let mut settings = WorldSettings {
            seed,
            resolution,
            ..preset.settings()
        };
        let slow_ocean = resolution <= 64;
        if preset == Preset::Earthlike && seed == 1 {
            settings.planet.temperature_offset_c = 10.;
        } else if slow_ocean && resolution == 32 {
            settings.planet.star_mass = 0.5;
            settings.planet.rotation_hours = 12.;
            settings.planet.axial_tilt_deg = 85.;
            settings.planet.eccentricity = 0.;
            settings.planet.ocean_salinity_mg_kg = 0;
        } else if seed == 831_429 || slow_ocean {
            // Match the physical product's Earth-like orbit.
            settings.planet.eccentricity = 0.01671;
        }
        let planet = &settings.planet;
        let world = generate(&settings, &mut NoProgress).unwrap();
        let grid = CubeSphere::new(resolution.min(64), settings.radius_m).unwrap();
        let n = grid.cell_count();
        let geo = climate::build_geo(&grid);
        let land = climate::aggregate(&world.grid, &world.elevation_m, &world.ocean, &grid, planet)
            .unwrap();
        let relief = Relief {
            fine: &world.grid,
            elevation: &world.elevation_m,
            ocean: &world.ocean,
        };
        let (pred, wind) = feedback::ocean_forcing(&grid, &geo, &land, &relief, planet);
        let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(&grid, &geo, i)).collect();
        let coast = Coast::new(&grid, Some(&relief), &land, &edges, planet);
        let b = Basin::new(&coast, &grid, &geo, &land, &edges, planet.rotation_hours);
        let forcing = |m: usize| {
            let pack: Vec<_> = land
                .iter()
                .enumerate()
                .map(|(i, l)| l.ice_cover(pred.ice[m * n + i]))
                .collect();
            b.forcing(&coast, &geo, &wind[m], &pack)
        };
        // Solve each sector once from rest. Reuse it as the next sector's
        // warm-start control, with that sector's own forcing and ice mask.
        let solutions: Vec<_> = (0..wind.len())
            .into_par_iter()
            .map(|m| {
                let (rhs, inverse) = forcing(m);
                b.solve(&rhs, &inverse, &|| false).unwrap()
            })
            .collect();
        solutions.par_iter().enumerate().for_each(|(m, candidate)| {
            let (rhs, inverse) = forcing(m);
            let previous = (m + wind.len() - 1) % wind.len();
            let mut warm = solutions[previous].clone();
            let mut cold = vec![0.; rhs.len()];
            let mut refined = candidate.clone();
            let mut stages = Vec::new();
            let reference_sweeps = if slow_ocean {
                65_536
            } else if seed == 831_429 {
                16_384
            } else {
                8192
            };
            for pass in 0..reference_sweeps {
                b.sweep(&rhs, &inverse, &mut cold, 1., pass % 2 != 0);
                if [32, 128, 512, 1024, 2048, 4096, 8192, 16_384, 32_768].contains(&(pass + 1))
                    && pass + 1 < reference_sweeps
                {
                    stages.push(cold.clone());
                }
                if pass < 2048 {
                    b.sweep(&rhs, &inverse, &mut refined, 1., pass % 2 != 0);
                    b.sweep(&rhs, &inverse, &mut warm, 1., pass % 2 != 0);
                }
            }
            let errors: Vec<_> = stages
                .iter()
                .map(|x| transport_error(&b, x, &cold))
                .collect();
            let change = transport_error(&b, candidate, &refined);
            let error = transport_error(&b, candidate, &cold);
            // Inspect signed errors at the same locations. Two displaced
            // jets could otherwise have identical peak magnitudes.
            let mut peak = (0.0_f64, 0.0);
            let mut channel_ms = 0.0_f64;
            for f in &b.faces {
                let q = |psi: &[f64]| psi[f.start as usize] - psi[f.end as usize];
                let reference = q(&cold);
                let difference = (q(candidate) - reference).abs();
                if reference.abs() > peak.0 {
                    peak = (reference.abs(), difference);
                }
                if f.depth < climate::ocean::LAYER_M || f.width < 0.5 * coast.cell_size_m {
                    channel_ms = channel_ms.max(difference / (f.depth * f.width));
                }
                assert!(q(candidate).abs() <= f64::from(f.limit) * (1.0 + 1e-10));
            }
            let peak_error = peak.1 / peak.0.max(1e-6);
            println!(
                "{preset:?} {seed} month {} vs {reference_sweeps} {errors:.5?}, accelerated {error:.6}, \
                 further relaxation {change:.6}, peak {peak_error:.6}, \
                 channel m/s {channel_ms:.6}, warm {:.6}",
                m + 1, transport_error(&b, &warm, &cold)
            );
            assert!(
                *errors.last().unwrap() < 0.005,
                "refine the reference further: {errors:?}"
            );
            assert!(
                error < 0.01 && change < 0.01 && peak_error < 0.01,
                "{preset:?} {seed} {m} {error} {change} {peak_error}"
            );
        });
    }
}

#[test]
fn stiff_open_channels_delay_acceleration() {
    assert_eq!(warmup_blocks(64, &[0., 1., 100.]), 12);
    assert_eq!(warmup_blocks(64, &[0., 1., 6400.]), 20);
    assert_eq!(warmup_blocks(64, &[64., 0.01, 0.]), 20);
    assert_eq!(warmup_blocks(32, &[0., 1., 6400.]), 3);
}

#[test]
fn slow_retry_rejects_small_but_persistent_transport_drift() {
    let drift = Change {
        flow: 1.,
        delta: 0.0004_f64.powi(2),
        ..Change::default()
    };
    assert!(drift.residual_stable(true));
    assert!(drift.transport_stable(false));
    assert!(!drift.transport_stable(true));
    assert!(Change::default().transport_stable(true));
}

#[test]
fn tail_requires_aligned_decaying_updates() {
    let factor = |old, norm, dot| {
        Change {
            old,
            norm,
            dot,
            ..Change::default()
        }
        .tail_factor(false)
    };
    assert_eq!(factor(16., 9., 12.), 3.);
    assert_eq!(factor(16., 9., -12.), 0.);
    assert_eq!(factor(16., 9., 11.99), 0.);
    assert_eq!(factor(9., 16., 12.), 0.);
    assert_eq!(factor(1., 0.9999_f64.powi(2), 0.9999), 0.);
    assert_eq!(factor(0., 0., 0.), 0.);
}

#[test]
fn late_drift_step_is_bounded_and_requires_decay() {
    let drift = |ratio: f64| Change {
        old: 1.,
        norm: ratio.powi(2),
        dot: ratio,
        ..Change::default()
    };
    let slow = drift(0.999997);
    assert_eq!(slow.tail_factor(false), 0.);
    assert_eq!(slow.tail_factor(true), 4.);
    assert_eq!(drift(1.).tail_factor(true), 0.);
    assert_eq!(drift(1.000001).tail_factor(true), 0.);
    assert_eq!(drift(-0.999997).tail_factor(true), 0.);
}

// Each isolated 2×2 pool has one free interior corner and a single
// shoreline value. The first pool has one shallow cell.
fn two_pools() -> (CubeSphere, Basin) {
    let grid = CubeSphere::new(16, 6_371_000.).unwrap();
    let n = grid.cell_count();
    let geo = climate::build_geo(&grid);
    let planet = crate::PlanetSettings::default();
    let mut ocean = vec![0; n];
    let mut bed = vec![100.; n];
    for i in [2, 10] {
        for x in i..i + 2 {
            for y in 6..8 {
                let cell = grid.id(0, x, y) as usize;
                ocean[cell] = 1;
                bed[cell] = if x == 2 && y == 6 { -0.5 } else { -500. };
            }
        }
    }
    let land = climate::aggregate(&grid, &bed, &ocean, &grid, &planet).unwrap();
    let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(&grid, &geo, i)).collect();
    let coast = Coast::new(&grid, None, &land, &edges, &planet);
    let b = Basin::new(&coast, &grid, &geo, &land, &edges, planet.rotation_hours);
    assert_eq!(b.groups, 2);
    assert_eq!(b.rows.len(), 4);
    (grid, b)
}

fn face_limit(b: &Basin, centre: usize) -> f64 {
    b.faces
        .iter()
        .filter(|f| f.start as usize == centre || f.end as usize == centre)
        .map(|f| f64::from(f.limit))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn tail_respects_independent_basin_limits_in_both_directions() {
    let (grid, b) = two_pools();
    for sign in [-1., 1.] {
        let mut psi = [0.; 4];
        let mut dx = [0.; 4];
        let mut expected = [0.; 4];
        let mut stats = [Change::default(); 2];
        for (x, fraction) in [(2, 0.5), (10, 0.125)] {
            let centre = b.corners[grid.id(0, x, 6) as usize][1] as usize;
            let cap = face_limit(&b, centre);
            psi[centre] = sign * cap * 0.25;
            dx[centre] = sign * cap * fraction;
            expected[centre] = sign * cap * (0.25 + 3. * fraction).min(1.);
            stats[b.vertex_basin[centre] as usize] = Change {
                old: 16.,
                norm: 9.,
                dot: 12.,
                ..Change::default()
            };
        }
        b.advance_tail(&mut psi, &dx, &mut stats, false);
        assert_eq!(psi, expected);
    }
}

// With the shore at zero, Q is exactly forcing / total weight, clipped
// by the narrowest face. The second pool is almost still.
#[test]
fn two_pools_match_the_constrained_scalar_solution() {
    let (grid, b) = two_pools();
    let mut rhs = vec![0.; 4];
    let mut inverse = b.inverse.clone();
    let mut exact = vec![0.; 4];
    for (x, load) in [(2, 1e12), (10, -1e-4)] {
        let corners = b.corners[grid.id(0, x, 6) as usize];
        let shore = corners[3] as usize;
        let centre = corners[1] as usize;
        assert_ne!(shore, centre);
        inverse[shore] = 0.;
        rhs[centre] = load;
        let limit = face_limit(&b, centre);
        exact[centre] = (load * inverse[centre]).clamp(-limit, limit);
    }
    let result = b.solve(&rhs, &inverse, &|| false).unwrap();
    assert!(transport_error(&b, &result, &exact) < 1e-8);
    assert_eq!(b.solve(&rhs, &[0.; 4], &|| false).unwrap(), [0.; 4]);
    assert_eq!(
        b.solve(&rhs, &[0.; 4], &|| true),
        Err(WorldError::Cancelled)
    );

    let polls = std::cell::Cell::new(0);
    assert_eq!(
        b.solve(&rhs, &inverse, &|| {
            polls.set(polls.get() + 1);
            polls.get() == 2
        }),
        Err(WorldError::Cancelled)
    );
    assert_eq!(
        b.relax(&rhs, &inverse, &|| false, BLOCK),
        Err(WorldError::OceanNonConvergent)
    );
}
