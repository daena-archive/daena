//! Measure an actual orbit with the full solver before considering
//! a second active layer or changing the published coupling schedule.
use super::*;
use crate::climate::{self, feedback, ocean::Basin, HeatEdges};
use crate::{generate, NoProgress, Preset, WorldSettings};
use std::time::{Duration, Instant};

#[test]
#[ignore = "release comparison of steady and evolving transport under identical stresses"]
fn upper_ocean_orbit() {
    let settings = WorldSettings {
        resolution: 256,
        seed: 7,
        ..Preset::Shattered.settings()
    };
    let planet = &settings.planet;
    let world = generate(&settings, &mut NoProgress).unwrap();
    let grid = CubeSphere::new(64, settings.radius_m).unwrap();
    let n = grid.cell_count();
    let geo = climate::build_geo(&grid);
    let relief = Relief {
        fine: &world.grid,
        elevation: &world.elevation_m,
        ocean: &world.ocean,
    };
    let land =
        climate::aggregate(relief.fine, relief.elevation, relief.ocean, &grid, planet).unwrap();
    let (pred, wind) = feedback::ocean_forcing(&grid, &geo, &land, &relief, planet);
    let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(&grid, &geo, i)).collect();
    let coast = Coast::new(&grid, Some(&relief), &land, &edges, planet);
    let basin = Basin::new(&coast, &grid, &geo, &land, &edges, planet.rotation_hours);
    let start = Instant::now();
    let mut layer = Layer::new(&grid, &coast, &geo, &relief, planet.rotation_hours);
    // Passive heat above freezing. No atmospheric reset or artificial
    // heat correction at the sector boundaries.
    for (s, &t) in layer.state.iter_mut().zip(&pred.temperature) {
        s.temperature = (t - coast.sea.freezing_c).max(0.);
    }
    let mut elapsed = start.elapsed();
    let mut steady = Duration::ZERO;
    let (initial, _) = layer.totals();
    let mut a2 = 0.;
    let mut c2 = 0.;
    let mut difference = 0.;
    let mut checks = 0;
    for (month, weight) in planet.orbital_month_weights().into_iter().enumerate() {
        let duration = weight * planet.month_seconds();
        let ice: Vec<_> = land
            .iter()
            .enumerate()
            .map(|(i, l)| l.ice_cover(pred.ice[month * n + i]))
            .collect();
        let start = Instant::now();
        let (rhs, inverse) = basin.forcing(&coast, &geo, &wind[month], &ice);
        let psi = basin.solve(&rhs, &inverse, &|| false).unwrap();
        steady += start.elapsed();
        let start = Instant::now();
        layer
            .advance(&wind[month], &ice, duration, 1, &|| false)
            .unwrap();
        elapsed += start.elapsed();
        for ((face, flux), edge) in basin.faces.iter().zip(&layer.through).zip(&coast.links) {
            let a = psi[face.end as usize] - psi[face.start as usize];
            let c = flux.volume / duration;
            a2 += weight * a * a;
            c2 += weight * c * c;
            difference += weight * (a - c).powi(2);
            if ice[edge.a as usize] >= 1. || ice[edge.b as usize] >= 1. {
                assert_eq!(flux.volume, 0.);
                assert_eq!(flux.heat, 0.);
                checks += 1;
            }
        }
        let (end, energy) = layer.totals();
        assert!((end.volume / initial.volume - 1.).abs() < 1e-10);
        assert!((end.heat / initial.heat - 1.).abs() < 1e-10);
        assert!(energy.is_finite() && energy > 0.);
    }
    let (end, energy) = layer.totals();
    let budget = &layer.budget;
    let loss = budget.wind_work - budget.friction - budget.grounding - energy;
    eprintln!("Shattered 7, n=64, {} steps, {checks} grounded face checks, serial A solves {steady:?}, one C orbit {elapsed:?}",budget.steps);
    eprintln!("volume drift {:.2e}, heat drift {:.2e}, RMS transport C/A {:.4}, relative difference {:.4}",end.volume/initial.volume-1.,end.heat/initial.heat-1.,(c2/a2).sqrt(),(difference/a2).sqrt());
    eprintln!("energy per unit density: input {:.3e}, friction {:.3e}, grounding {:.3e}, transport loss {loss:.3e}, stored {energy:.3e}",budget.wind_work,budget.friction,budget.grounding);
    assert!(a2 > 0. && c2 > 0. && budget.friction > 0. && loss >= 0.);
}

// Idealized wind-driven basin. The stress is steady, with no imposed
// vortices or perturbations. Run the identical geometry across a face
// seam and translate the cape independently of the wind maximum.
#[derive(Clone, Copy)]
struct Channel {
    centre: f64,
    cape: Option<f64>,
    shear: f64,
    spin_days: u32,
    sharp: bool,
    tracer: Tracer,
}

struct Sample {
    mean: Vec<[f64; 3]>,
    correction: f64,
    variance_loss: f64,
    wake: Wake,
}

#[derive(Clone, Copy)]
struct Wake {
    first_km: Option<f64>,
    west_m_s: f64,
}

const JET: Channel = Channel {
    centre: 0.,
    cape: Some(0.),
    shear: 1.,
    spin_days: 0,
    sharp: false,
    tracer: Tracer::Limited,
};

fn channel(n: u32, case: Channel, refinement: u32) -> Sample {
    let Channel {
        centre,
        cape,
        shear,
        spin_days,
        sharp,
        tracer,
    } = case;
    let grid = CubeSphere::new(n, 6_371_000.).unwrap();
    let depth: Vec<_> = (0..grid.cell_count())
        .map(|i| {
            let (lat, lon) = grid.lat_lon(i as u32);
            let x = lon.to_degrees() - centre;
            let y = lat.to_degrees();
            let blocked = cape.is_some_and(|tip| (x - tip).abs() < 4. && y < 13.);
            if x.abs() < 30. && (3. ..27.).contains(&y) && !blocked {
                200.
            } else {
                0.
            }
        })
        .collect();
    super::tests::fixture(&grid, &grid, &depth, |mut layer| {
        let wind: Vec<_> = layer
            .geo
            .iter()
            .map(|g| {
                let y = (g.lat.to_degrees() - 13.) / 5.;
                let speed = 10. * (1. - shear + shear * (-0.5 * y * y).exp());
                g.east.map(|x| x * speed)
            })
            .collect();
        let ice = vec![0.; depth.len()];
        const DAY: f64 = 86400.;
        // Allow the mechanically forced ocean to adjust first. Release
        // the same tracer for exactly 30 days in every comparison.
        if spin_days > 0 {
            layer
                .advance(&wind, &ice, f64::from(spin_days) * DAY, refinement, &|| {
                    false
                })
                .unwrap();
        }
        layer.tracer = tracer;
        for (g, s) in layer.geo.iter().zip(&mut layer.state) {
            // A discontinuity on the sampling line can hide the effect
            // of resolution. Compare it to a fixed-width thermal front.
            let y = (g.lat.to_degrees() - 13.) / 5.;
            s.temperature = 6. - 4. * if sharp { y.signum() } else { y.tanh() };
        }
        let initial = layer.totals().0;
        // Pure advection preserves the volume-weighted distribution of
        // a passive tracer. Loss of contrast here measures numerical
        // mixing even when errors in the signed section flux cancel.
        let mean_t = initial.heat / initial.volume;
        let variance = |layer: &Layer<'_>| {
            layer
                .cells
                .iter()
                .zip(&layer.state)
                .map(|(c, s)| c.area * s.h * (s.temperature - mean_t).powi(2))
                .sum::<f64>()
                / initial.volume
        };
        let start_variance = variance(&layer);
        // Sample the last ten days after twenty days of forcing.
        layer
            .advance(&wind, &ice, 20. * DAY, refinement, &|| false)
            .unwrap();
        let mut mean = vec![[0.; 3]; depth.len()];
        let mut speed2 = 0.;
        layer
            .moments
            .resize(layer.through.len(), Moments::default());
        let mut section: Vec<_> = layer
            .coast
            .links
            .iter()
            .enumerate()
            .filter_map(|(k, e)| {
                let north = |i: u32| f64::from(layer.geo[i as usize].lat.to_degrees() >= 13.);
                let sign = north(e.b) - north(e.a);
                (sign != 0.).then_some((k, sign, Exchange::default(), Moments::default()))
            })
            .collect();
        for _ in 0..10 {
            layer
                .advance(&wind, &ice, DAY, refinement, &|| false)
                .unwrap();
            for (i, s) in layer.state.iter().enumerate() {
                speed2 += 0.1 * layer.cells[i].area * dot3(s.velocity, s.velocity);
                for k in 0..3 {
                    mean[i][k] += 0.1 * s.velocity[k];
                }
            }
            for (k, _, sum, moments) in &mut section {
                let day = layer.through[*k];
                sum.volume += day.volume;
                sum.heat += day.heat;
                moments.centred_heat += layer.moments[*k].centred_heat;
                moments.temperature_seconds += layer.moments[*k].temperature_seconds;
            }
        }
        // Northward heat relative to the cold side. Subtract <Q><T>
        // from <QT> separately on each face. This retains transients,
        // including spin-up, and excludes the upwind tracer correction.
        let mut heat = 0.;
        let mut volume = 0.;
        let mut covariance = 0.;
        let mut correction = 0.;
        for (_, sign, sum, moments) in section {
            volume += sign * sum.volume;
            heat += sign * (sum.heat - 2. * sum.volume);
            let mean_t = moments.temperature_seconds / (10. * DAY);
            covariance += sign * (moments.centred_heat - sum.volume * mean_t);
            correction += sign * (sum.heat - moments.centred_heat);
        }
        let mut area = 0.;
        let mut mean2 = 0.;
        let mut cross2 = 0.;
        let mut curl2 = 0.;
        let mut interior = 0.;
        let mut lee = 0.;
        let mut reversed = 0.;
        let mut first_reverse = f64::INFINITY;
        let mut fastest_reverse = 0_f64;
        for (i, g) in layer.geo.iter().enumerate() {
            let a = layer.cells[i].area;
            if a == 0. {
                continue;
            }
            area += a;
            cross2 += a * dot3(g.north, mean[i]).powi(2);
            mean2 += a * dot3(mean[i], mean[i]);
            // Reversed mean flow in the wake is one test for detachment.
            // It does not by itself establish that eddies are being shed.
            // The no-cape control samples the same box as the central cape.
            let downstream = grid.lat_lon(i as u32).1.to_degrees() - centre - cape.unwrap_or(0.);
            if (4. ..14.).contains(&downstream) && g.lat.to_degrees() < 13. {
                lee += a;
                let east = dot3(mean[i], g.east);
                if east < 0. {
                    reversed += a;
                    // Distance along the parallel from the lee edge
                    // to the first reversed cell centre in this wake.
                    let km = (downstream - 4.).to_radians() * g.lat.cos() * grid.radius_m / 1000.;
                    first_reverse = first_reverse.min(km);
                    fastest_reverse = fastest_reverse.max(-east);
                }
            }
            // Exclude the velocity discontinuity at dry cells. Project
            // all samples into the local tangent frame before differencing.
            if g.neighbors
                .iter()
                .any(|&j| j == climate::NONE || depth[j as usize] == 0.)
            {
                continue;
            }
            let frame = climate::Frame {
                pos: g.pos,
                east: g.east,
                north: g.north,
            };
            let grad = |axis| {
                climate::tangent_gradient_with(
                    &grid,
                    i,
                    &frame,
                    |j| dot3(mean[j as usize], axis),
                    |j| layer.geo[j as usize].pos,
                )
            };
            let curl = grad(g.north).0 - grad(g.east).1;
            curl2 += a * curl * curl;
            interior += a;
        }
        let (water, energy) = layer.totals();
        let variance_loss = 1. - variance(&layer) / start_variance;
        assert!(layer
            .connected
            .iter()
            .all(|&i| (2. - 1e-12..=10. + 1e-12).contains(&layer.state[i].temperature)));
        assert!((water.volume / initial.volume - 1.).abs() < 1e-11);
        assert!((water.heat / initial.heat - 1.).abs() < 1e-11);
        layer
            .advance(
                &vec![[0.; 3]; depth.len()],
                &ice,
                10. * DAY,
                refinement,
                &|| false,
            )
            .unwrap();
        let decay = layer.totals().1 / energy;
        assert!(decay < 1. && interior > 0. && cross2 > 0. && curl2 > 0.);
        let variability = 0.5 * (speed2 - mean2) / area;
        let watts = |q| q * layer.coast.sea.volumetric_heat_j_m3_k() / (10. * DAY);
        let flow = volume / (10. * DAY);
        assert!(lee > 0.);
        let reverse = reversed / lee;
        let first_km = first_reverse.is_finite().then_some(first_reverse);
        eprintln!("grid {n} centre {centre} cape {cape:?} shear {shear} refinement {refinement} sharp {sharp} spin {spin_days} tracer {tracer:?}, \
            cross m/s {:.5}, curl /s {:.4e}, variability m2/s2 {variability:.4e}, reversed fraction {reverse:.5}, \
            first reversed km {first_km:?}, west m/s {fastest_reverse:.5}, \
            net m3/s {flow:.4e}, heat W {:.4e}, covariance W {:.4e}, correction W {:.4e}, variance loss {variance_loss:.5e}, energy retained {decay:.4}",
            (cross2/area).sqrt(),(curl2/interior).sqrt(),watts(heat),watts(covariance),watts(correction));
        Sample {
            mean,
            correction: watts(correction),
            variance_loss,
            wake: Wake {
                first_km,
                west_m_s: fastest_reverse,
            },
        }
    })
}

#[test]
#[ignore = "release comparison of shear, coastal geometry and timestep sensitivity"]
fn upper_ocean_channel() {
    let jet = JET;
    for n in [32, 64] {
        let grid = CubeSphere::new(n, 6_371_000.).unwrap();
        channel(
            n,
            Channel {
                cape: None,
                shear: 0.,
                ..jet
            },
            1,
        );
        channel(n, Channel { cape: None, ..jet }, 1);
        channel(n, Channel { shear: 0.5, ..jet }, 1);
        channel(
            n,
            Channel {
                cape: Some(10.),
                ..jet
            },
            1,
        );
        channel(n, Channel { centre: 45., ..jet }, 1);
        let sharp = channel(n, Channel { sharp: true, ..jet }, 1).mean;
        let donor = channel(
            n,
            Channel {
                tracer: Tracer::Donor,
                ..jet
            },
            1,
        );
        let limited = channel(n, jet, 1);
        assert!(limited.correction.abs() < donor.correction.abs());
        assert!((0. ..donor.variance_loss).contains(&limited.variance_loss));
        let base = limited.mean;
        assert_eq!(base, donor.mean);
        let [half, quarter] = [2, 4].map(|r| channel(n, jet, r).mean);
        assert_eq!(base, sharp, "passive heat cannot drive the current");
        let error = |v: &[[f64; 3]]| {
            let mut total = 0.;
            let mut diff = 0.;
            for (i, (&a, &b)) in v.iter().zip(&quarter).enumerate() {
                let d = std::array::from_fn(|k| a[k] - b[k]);
                let area = grid.area_m2(i as u32);
                diff += area * dot3(d, d);
                total += area * dot3(b, b);
            }
            (diff / total).sqrt()
        };
        eprintln!(
            "grid {n} relative error vs quarter step, base {:.5}, half {:.5}",
            error(&base),
            error(&half)
        );
        assert!(error(&half) < error(&base));
    }
}

#[test]
#[ignore = "compare equal-duration tracer releases after different adjustment times"]
fn upper_ocean_adjustment() {
    // The regional mask keeps the link count bounded even on the finer
    // grid. Do not build a 128-edge water world with 16-bit link slots.
    for n in [32, 64, 128] {
        for spin_days in [180, 360] {
            let jet = Channel { spin_days, ..JET };
            let base = channel(n, jet, 1);
            let control = channel(
                n,
                Channel {
                    tracer: Tracer::Donor,
                    ..jet
                },
                1,
            );
            assert_eq!(base.mean, control.mean);
            assert!((0. ..control.variance_loss).contains(&base.variance_loss));
            let half = channel(n, jet, 2).wake;
            let plain = channel(n, Channel { cape: None, ..jet }, 1).wake;
            let seam = channel(n, Channel { centre: 45., ..jet }, 1).wake;
            let moved = channel(
                n,
                Channel {
                    cape: Some(10.),
                    ..jet
                },
                1,
            )
            .wake;
            let weak = channel(n, Channel { shear: 0.5, ..jet }, 1).wake;
            if spin_days == 360 {
                let quarter = channel(n, jet, 4).wake;
                assert!(base.correction.abs() < control.correction.abs());
                // The coarser controls have no reproducible reversal.
                // At the finest spacing the return flow should follow
                // the cape within a cell and exceed both controls.
                if n == 128 {
                    let spacing_km = CubeSphere::new(n, 6_371_000.).unwrap().cell_size_m() / 1000.;
                    let reference = quarter.first_km.expect("return flow at quarter step");
                    for wake in [base.wake, half, quarter, seam, moved] {
                        assert!(wake.west_m_s > plain.west_m_s.max(weak.west_m_s));
                        let first = wake.first_km.expect("return flow behind the cape");
                        assert!((first - reference).abs() < spacing_km);
                    }
                }
            }
        }
    }
}
