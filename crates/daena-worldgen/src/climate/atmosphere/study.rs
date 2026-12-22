//! Release experiment only. Compare a reduced-gravity active layer with
//! seasonal force balance under identical forcing, including the cost of
//! resolving waves and momentum transport over a full orbit.
use super::*;
use crate::climate::{
    aggregate, band_wind, build_geo, dot3, norm, ocean, rotation_of, HeatEdges, MONTHS,
};

#[derive(Clone, Copy, Default)]
struct Column {
    // Mass per area relative to p0/g. Unit mass has wave speed c.
    mass: f64,
    velocity: [f64; 3],
}

#[derive(Default)]
struct Budget {
    work: f64,
    drag: f64,
    implicit_loss: f64,
    transport: f64,
}

struct Layer {
    geo: Vec<Geo>,
    balance: Vec<Balance>,
    faces: Vec<ocean::Edge>,
    wave_sq: f64,
    length_m: f64,
    omega2: f64,
}

impl Layer {
    fn new(grid: &CubeSphere, planet: &PlanetSettings, relief: &[f32]) -> Self {
        let geo = build_geo(grid);
        let n = geo.len();
        let land = aggregate(
            grid,
            relief,
            &relief
                .iter()
                .map(|&z| u8::from(z <= 0.))
                .collect::<Vec<_>>(),
            grid,
            planet,
        )
        .unwrap();
        let balance = coefficients(grid, &geo, &land, planet);
        // Reuse the exact spherical face geometry with every edge open.
        // Air crosses land as well as water. Relief enters the drag tensor.
        let open = aggregate(grid, &vec![-1000.; n], &vec![1; n], grid, planet).unwrap();
        let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(grid, &geo, i)).collect();
        let faces = ocean::Coast::new(grid, None, &open, &edges, planet).links;
        assert_eq!(faces.len(), 2 * n);
        let mut perimeter = vec![0.; n];
        for face in &faces {
            for i in [face.a, face.b] {
                perimeter[i as usize] += norm(face.outward_m);
            }
        }
        let length_m = geo
            .iter()
            .zip(perimeter)
            .map(|(g, p)| g.area / p)
            .fold(f64::INFINITY, f64::min);
        Self {
            geo,
            balance,
            faces,
            length_m,
            // 100 m equivalent depth for the slow internal mode.
            wave_sq: planet.atmosphere(grid.radius_m).gravity_m_s2() * 100.,
            omega2: 2. * std::f64::consts::TAU / (planet.rotation_hours * 3600.),
        }
    }

    fn timestep(&self, state: &[Column]) -> f64 {
        let signal = state
            .iter()
            .map(|s| norm(s.velocity) + (self.wave_sq * s.mass).sqrt())
            .fold(0., f64::max);
        (0.8 * self.length_m / signal).min(0.5 / self.omega2.abs())
    }

    fn totals(&self, state: &[Column]) -> (f64, f64) {
        let mut mass = 0.;
        let mut energy = 0.;
        for (g, s) in self.geo.iter().zip(state) {
            mass += g.area * s.mass;
            energy += 0.5
                * g.area
                * (s.mass * dot3(s.velocity, s.velocity) + self.wave_sq * (s.mass - 1.).powi(2));
        }
        (mass, energy)
    }

    fn step(
        &self,
        state: &mut [Column],
        scratch: &mut [Column],
        force: &[(f64, f64)],
        dt: f64,
        budget: &mut Budget,
    ) {
        // Scratch stores extensive mass and Cartesian momentum. A shared
        // Rusanov flux transfers both across each edge once, including seams.
        for ((q, s), g) in scratch.iter_mut().zip(state.iter()).zip(&self.geo) {
            q.mass = s.mass * g.area;
            q.velocity = s.velocity.map(|v| v * q.mass);
        }
        for e in &self.faces {
            let (i, j) = (e.a as usize, e.b as usize);
            let (a, b) = (state[i], state[j]);
            let (u, v) = (dot3(a.velocity, e.outward_m), dot3(b.velocity, e.outward_m));
            let signal = u.abs().max(v.abs())
                + (self.wave_sq * a.mass.max(b.mass) * dot3(e.outward_m, e.outward_m)).sqrt();
            let out = 0.5 * dt * (u + signal) * a.mass;
            let incoming = 0.5 * dt * (signal - v) * b.mass;
            scratch[i].mass += incoming - out;
            scratch[j].mass += out - incoming;
            // Subtract the local constant pressure at each endpoint.
            // A resting uniform layer is then an exact discrete solution.
            let pressure = 0.25 * dt * self.wave_sq * (b.mass * b.mass - a.mass * a.mass);
            for k in 0..3 {
                let momentum = out * a.velocity[k] - incoming * b.velocity[k];
                let impulse = pressure * e.outward_m[k];
                scratch[i].velocity[k] -= momentum + impulse;
                scratch[j].velocity[k] += momentum - impulse;
            }
        }
        for (i, (s, q)) in state.iter_mut().zip(scratch).enumerate() {
            let g = &self.geo[i];
            let b = &self.balance[i];
            assert!(q.mass > 0.);
            let m = q.mass / g.area;
            let u = dot3(g.east, q.velocity) / q.mass;
            let v = dot3(g.north, q.velocity) / q.mass;
            // Signed energy change from transport, pressure exchange,
            // numerical mixing and projection back into the tangent plane.
            budget.transport += 0.5
                * g.area
                * (m * (u * u + v * v) - s.mass * dot3(s.velocity, s.velocity)
                    + self.wave_sq * ((m - 1.).powi(2) - (s.mass - 1.).powi(2)));
            let (x, y) = force[i];
            let (a, c) = b.solve((x + u / dt, y + v / dt), 1. / dt);
            budget.work += q.mass * dt * (a * x + c * y);
            budget.drag += q.mass * dt * (b.xx * a * a + 2. * b.xy * a * c + b.yy * c * c);
            budget.implicit_loss += 0.5 * q.mass * ((a - u).powi(2) + (c - v).powi(2));
            s.mass = m;
            s.velocity = std::array::from_fn(|k| a * g.east[k] + c * g.north[k]);
        }
    }
}

#[test]
fn uniform_layer_rests_and_pressure_anomaly_spreads_across_a_seam() {
    let grid = CubeSphere::new(8, 6.371e6).unwrap();
    let n = grid.cell_count();
    let layer = Layer::new(&grid, &PlanetSettings::default(), &vec![0.; n]);
    let mut s = vec![
        Column {
            mass: 1.,
            velocity: [0.; 3]
        };
        n
    ];
    let mut scratch = s.clone();
    let mut budget = Budget::default();
    let force = vec![(0., 0.); n];
    let dt = layer.timestep(&s) * 0.5;
    for _ in 0..32 {
        layer.step(&mut s, &mut scratch, &force, dt, &mut budget);
    }
    assert!(s.iter().all(|c| c.velocity == [0.; 3] && c.mass == 1.));
    let face = layer
        .faces
        .iter()
        .find(|e| grid.decode(e.a).0 != grid.decode(e.b).0)
        .unwrap();
    s[face.a as usize].mass += 0.01;
    let (mass, energy) = layer.totals(&s);
    layer.step(&mut s, &mut scratch, &force, dt, &mut budget);
    let other = s[face.b as usize];
    assert!(other.mass > 1. && dot3(other.velocity, face.outward_m) > 0.);
    for _ in 0..100 {
        layer.step(&mut s, &mut scratch, &force, dt, &mut budget);
    }
    let (end_mass, end_energy) = layer.totals(&s);
    assert!((end_mass / mass - 1.).abs() < 1e-12);
    assert!(end_energy < energy && budget.drag > 0.);
    let net = budget.transport + budget.work - budget.drag - budget.implicit_loss;
    assert!((end_energy - energy - net).abs() < 1e-10 * energy);
}

// Seasonal experiment on a fixed island. The warm anomaly reverses sign
// in winter. Its tangent gradient is analytic on every cube face.
fn seasonal(g: &Geo, b: &Balance, phase: f64, planet: &PlanetSettings) -> ((f64, f64), (f64, f64)) {
    let rotation = rotation_of(planet.rotation_hours);
    let belt = band_wind(g.lat.to_degrees(), rotation.phi_h_deg, rotation.phi_f_deg);
    let heating = phase.sin() * planet.axial_tilt_deg.to_radians().sin();
    let scale = 20. * heating * ((g.pos[0] - 1.) / 0.1).exp() / (0.1 * 6.371e6);
    let grad = (scale * g.east[0], scale * g.north[0]);
    (belt, b.forcing(belt, grad))
}

fn orbit(
    layer: &Layer,
    planet: &PlanetSettings,
    from_belts: bool,
    refinement: f64,
) -> Vec<[f64; 3]> {
    let n = layer.geo.len();
    let mut state: Vec<_> = layer
        .geo
        .iter()
        .zip(&layer.balance)
        .map(|(g, b)| {
            let ((u, v), _) = seasonal(g, b, 0., planet);
            Column {
                mass: 1.,
                velocity: if from_belts {
                    std::array::from_fn(|k| u * g.east[k] + v * g.north[k])
                } else {
                    [0.; 3]
                },
            }
        })
        .collect();
    let mut scratch = state.clone();
    let mut budget = Budget::default();
    let (mass, energy) = layer.totals(&state);
    let mut means = vec![[0.; 3]; MONTHS * n];
    let mut mismatch = 0.;
    let mut mean_stress = 0.;
    let mut diagnosed = 0.;
    let mut resolved = 0.;
    let mut steps = 0;
    for year in 0..2 {
        for (month, weight) in planet.orbital_month_weights().into_iter().enumerate() {
            let duration = weight * planet.month_seconds();
            let phase = std::f64::consts::TAU * month as f64 / MONTHS as f64;
            let force: Vec<_> = layer
                .geo
                .iter()
                .zip(&layer.balance)
                .map(|(g, b)| seasonal(g, b, phase, planet).1)
                .collect();
            let mut remaining = duration;
            let mut stress = vec![[0.; 3]; n];
            let mean = &mut means[month * n..(month + 1) * n];
            mean.fill([0.; 3]);
            while remaining > 0. {
                let dt = remaining.min(layer.timestep(&state) / refinement);
                layer.step(&mut state, &mut scratch, &force, dt, &mut budget);
                steps += 1;
                remaining -= dt;
                if year == 1 {
                    for (i, s) in state.iter().enumerate() {
                        let speed = norm(s.velocity);
                        for k in 0..3 {
                            let value = s.velocity[k] * (dt / duration);
                            mean[i][k] += value;
                            stress[i][k] += speed * value;
                        }
                    }
                }
            }
            if year == 1 {
                for (i, g) in layer.geo.iter().enumerate() {
                    let weight = g.area * duration;
                    let speed = norm(mean[i]);
                    let (u, v) = layer.balance[i].solve(force[i], 0.);
                    diagnosed += weight * (u * u + v * v);
                    resolved += weight * speed * speed;
                    mean_stress += weight * norm(stress[i]);
                    mismatch +=
                        weight * norm(std::array::from_fn(|k| stress[i][k] - speed * mean[i][k]));
                }
            }
        }
    }
    let (end_mass, end_energy) = layer.totals(&state);
    let drift = (end_mass / mass - 1.).abs();
    let residual =
        end_energy - energy - budget.transport - budget.work + budget.drag + budget.implicit_loss;
    eprintln!("steps {steps}, mass drift {drift:.2e}, energy residual {:.2e}, stress difference {:.3e}, RMS speed relative to balance {:.3}",residual/budget.work,mismatch/mean_stress,(resolved/diagnosed).sqrt());
    assert!(drift < 1e-10 && residual.abs() < 1e-9 * budget.work);
    assert!(budget.drag > 0. && budget.implicit_loss > 0.);
    means
}

#[test]
#[ignore = "release comparison of seasonal statistics and cost per orbit"]
fn atmospheric_orbit_study() {
    let planet = PlanetSettings {
        eccentricity: 0.2,
        ..PlanetSettings::default()
    };
    let make = |n| {
        let grid = CubeSphere::new(n, 6.371e6).unwrap();
        let relief: Vec<_> = (0..grid.cell_count())
            .map(|i| {
                let p = grid.position(i as u32);
                if p[0] > 0.85 {
                    3000. * (-100. * p[1] * p[1]).exp() as f32
                } else {
                    -1000.
                }
            })
            .collect();
        Layer::new(&grid, &planet, &relief)
    };
    let small = make(8);
    let rest = orbit(&small, &planet, false, 1.);
    let belt = orbit(&small, &planet, true, 1.);
    let refined = orbit(&small, &planet, true, 2.);
    let weights = planet.orbital_month_weights();
    let error = |v: &[[f64; 3]]| {
        let mut diff = 0.;
        let mut total = 0.;
        for (i, (a, b)) in v.iter().zip(&belt).enumerate() {
            let area = small.geo[i % small.geo.len()].area * weights[i / small.geo.len()];
            for k in 0..3 {
                diff += area * (a[k] - b[k]).powi(2);
                total += area * b[k] * b[k];
            }
        }
        (diff / total).sqrt()
    };
    eprintln!(
        "second orbit relative RMS from rest {:.3e}, half step {:.3e}",
        error(&rest),
        error(&refined)
    );
    assert!(error(&rest) < 0.01 && error(&refined) < 0.1);
    // Keep stellar flux, terrain and day length fixed. Changing stellar
    // mass changes the duration of every sector. Removing the tilt also
    // removes the island's prescribed seasonal heating.
    let shorter = PlanetSettings {
        star_mass: 2.,
        ..planet
    };
    let untilted = PlanetSettings {
        axial_tilt_deg: 0.,
        ..planet
    };
    let short = orbit(&small, &shorter, true, 1.);
    let steady = orbit(&small, &untilted, true, 1.);
    let seasonal_change = |means: &[[f64; 3]]| {
        let n = small.geo.len();
        let mut change = 0.;
        let mut area = 0.;
        for (i, g) in small.geo.iter().enumerate() {
            let diff = std::array::from_fn(|k| means[3 * n + i][k] - means[9 * n + i][k]);
            change += g.area * dot3(diff, diff);
            area += g.area;
        }
        (change / area).sqrt()
    };
    eprintln!(
        "solstice RMS change in m/s, tilted {:.5}, untilted {:.5}, shorter year {:.5}",
        seasonal_change(&belt),
        seasonal_change(&steady),
        seasonal_change(&short)
    );
    assert!(seasonal_change(&belt) > 0.01 && seasonal_change(&steady) < 1e-5);
    assert!(error(&short) > error(&rest));
    let large = make(64);
    let n = large.geo.len();
    let mut state = vec![
        Column {
            mass: 1.,
            velocity: [0.; 3]
        };
        n
    ];
    let mut scratch = state.clone();
    let mut budget = Budget::default();
    let force: Vec<_> = large
        .geo
        .iter()
        .zip(&large.balance)
        .map(|(g, b)| seasonal(g, b, 1., &planet).1)
        .collect();
    let mut elapsed = 0.;
    let start = std::time::Instant::now();
    for _ in 0..64 {
        let dt = large.timestep(&state);
        large.step(&mut state, &mut scratch, &force, dt, &mut budget);
        elapsed += dt;
    }
    eprintln!(
        "64-grid projected seconds for one orbit {:.3}, based on {:.0} simulated seconds",
        start.elapsed().as_secs_f64() * planet.year_seconds() / elapsed,
        elapsed
    );
}
