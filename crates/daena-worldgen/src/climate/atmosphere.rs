//! Seasonal boundary-layer momentum balance in local east/north coordinates.
use super::{
    dot3, tangent_gradient_with, CoarseLand, CubeSphere, Frame, Geo, PlanetSettings,
    MIXING_LENGTH_M, NONE, THERMAL_CAP_MS,
};
use rayon::prelude::*;

// Effective marine adjustment time. With a 1.5 km layer this gives
// about 1.8 m/s for a tropical contrast of 10 K per 1,000 km on Earth.
const DRAG: f64 = 1. / (2. * 3600.);
const STABILITY_PER_S: f64 = 0.01;

// Temperatures have already undergone atmospheric mixing. Suppress
// cell-scale jumps before differentiating without averaging across a
// whole continent. Cache one ring of area-weighted Gaussian coefficients
// using the same physical length as horizontal heat exchange.
pub(super) struct ThermalFilter(Vec<[f64; 8]>);

impl ThermalFilter {
    pub(super) fn new(grid: &CubeSphere, geo: &[Geo]) -> Self {
        let scale = (grid.radius_m / MIXING_LENGTH_M).powi(2);
        let weights = geo
            .par_iter()
            .map(|g| {
                let mut area = g.area;
                let weights = g.neighbors.map(|j| {
                    if j == NONE {
                        return 0.;
                    }
                    let other = &geo[j as usize];
                    // -distance² / (2 L²) using the chord across the sphere.
                    let weight = other.area * ((dot3(g.pos, other.pos) - 1.) * scale).exp();
                    area += weight;
                    weight
                });
                weights.map(|w| w / area)
            })
            .collect();
        Self(weights)
    }

    pub(super) fn smooth(&self, geo: &[Geo], anomaly: &[f64]) -> Vec<f64> {
        self.0
            .par_iter()
            .enumerate()
            .map(|(i, weights)| {
                // Differences preserve a constant anomaly exactly even
                // at cube corners where one diagonal is absent.
                let centre = anomaly[i];
                let mut value = centre;
                for (&j, &w) in geo[i].neighbors.iter().zip(weights) {
                    if j != NONE {
                        value += w * (anomaly[j as usize] - centre);
                    }
                }
                value
            })
            .collect()
    }
}

pub(super) struct Balance {
    f: f64,
    thermal: f64,
    // Symmetric drag tensor, including the normal resistance of relief.
    xx: f64,
    xy: f64,
    yy: f64,
}

pub(super) fn coefficients(
    grid: &CubeSphere,
    geo: &[Geo],
    land: &[CoarseLand],
    planet: &PlanetSettings,
) -> Vec<Balance> {
    let twice_omega = 2. * std::f64::consts::TAU / (planet.rotation_hours * 3600.);
    let gravity = planet.atmosphere(grid.radius_m).gravity_m_s2();
    geo.par_iter()
        .enumerate()
        .map(|(i, g)| {
            let slope = tangent_gradient_with(
                grid,
                i,
                &Frame {
                    pos: g.pos,
                    east: g.east,
                    north: g.north,
                },
                |j| land[j as usize].elev_barrier,
                |j| geo[j as usize].pos,
            );
            // Approximate a shallower heated layer toward the poles.
            // Keep one cosine of latitude. Rotation already attenuates
            // the response by 1 / sqrt(drag² + f²) over flat water.
            // Use the true latitude in f, even when the ITCZ migrates.
            Balance::new(
                twice_omega * g.pos[2],
                gravity,
                (1. - g.pos[2] * g.pos[2]).sqrt(),
                slope,
            )
        })
        .collect()
}

pub(super) fn limit(x: f64, y: f64, cap: f64) -> (f64, f64) {
    let speed = (x * x + y * y).sqrt();
    if speed > cap {
        let scale = cap / speed;
        (x * scale, y * scale)
    } else {
        (x, y)
    }
}

impl Balance {
    fn new(f: f64, gravity: f64, taper: f64, (x, y): (f64, f64)) -> Self {
        // Form drag rate N |grad h| acts only across the ridge. Both
        // surface and form drag remove energy for either wind direction.
        let slope = (x * x + y * y).sqrt();
        let k = if slope > 0. {
            STABILITY_PER_S / slope
        } else {
            0.
        };

        Self {
            f,
            // Hydrostatic pressure anomaly at the base of a 1.5 km layer,
            // with the temperature contrast fading linearly to zero aloft.
            // -grad p / rho = g H / (2 T) grad T'. Density cancels.
            thermal: gravity * taper * 750. / 288.15,
            xx: DRAG + k * x * x,
            xy: k * x * y,
            yy: DRAG + k * y * y,
        }
    }

    fn forcing(&self, (u, v): (f64, f64), (gx, gy): (f64, f64)) -> (f64, f64) {
        // Infer large-scale forcing from the open-water belt equilibrium.
        // Only departures from zonal temperature enter the regional low.
        let f = self.f;
        let (x, y) = limit(
            self.thermal * gx,
            self.thermal * gy,
            THERMAL_CAP_MS * (DRAG * DRAG + f * f).sqrt(),
        );
        (DRAG * u - f * v + x, DRAG * v + f * u + y)
    }

    pub(super) fn wind(&self, belt: (f64, f64), gradient: (f64, f64)) -> (f64, f64) {
        // (D + f k cross) v = a. Drag keeps the inverse finite at the
        // equator. Coriolis turns the flow without doing work.
        self.solve(self.forcing(belt, gradient), 0.)
    }

    fn solve(&self, (x, y): (f64, f64), inverse_dt: f64) -> (f64, f64) {
        let xx = self.xx + inverse_dt;
        let yy = self.yy + inverse_dt;
        let det = xx * yy - self.xy * self.xy + self.f * self.f;
        (
            (yy * x - (self.xy - self.f) * y) / det,
            (xx * y - (self.xy + self.f) * x) / det,
        )
    }
}

#[cfg(test)]
mod study;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{aggregate, build_geo, tangent_gradient};

    #[test]
    fn pressure_filter_preserves_uniform_air_and_resolves_regional_heating_at_seams() {
        let grid = CubeSphere::new(64, 6.371e6).unwrap();
        let geo = build_geo(&grid);
        let filter = ThermalFilter::new(&grid, &geo);
        let uniform = vec![7.3; geo.len()];
        assert_eq!(filter.smooth(&geo, &uniform), uniform);

        // A 300 km wide (one sigma) thermal low. Infinite Gaussian
        // smoothing at 100 km would retain 300² / (300² + 100²) of its
        // peak. Allow for the discrete one-ring cutoff and missing corners.
        for (x, y) in [(32, 32), (0, 32), (0, 0)] {
            let i = grid.id(0, x, y) as usize;
            let heat: Vec<_> = geo
                .iter()
                .map(|g| {
                    ((dot3(g.pos, geo[i].pos) - 1.) * (grid.radius_m / 300_000.).powi(2)).exp()
                })
                .collect();
            let filtered = filter.smooth(&geo, &heat);
            assert!(
                (0.85..0.96).contains(&filtered[i]),
                "{x} {y} {}",
                filtered[i]
            );
            let mut spike = vec![0.; geo.len()];
            spike[i] = 1.;
            let spread = filter.smooth(&geo, &spike);
            assert!(spread[i] < 0.6);
            for j in grid.edge_neighbors(i as u32) {
                assert!(spread[j as usize] > 0.);
            }
        }
    }

    #[test]
    fn pressure_turns_with_latitude_and_drag_accounts_for_the_work() {
        for f in [-1e-4, 0., 1e-4] {
            let flat = Balance::new(f, 9.81, 1., (0., 0.));
            let calm = (0., 0.);
            assert_eq!(flat.wind(calm, calm), calm);
            let (east, north) = flat.wind(calm, (1e-5, 0.));
            assert!(east > 0.);
            if f == 0. {
                assert_eq!(north, 0.);
            } else {
                assert!(north * f < 0.);
            }
            assert_eq!(flat.wind(calm, (-1e-5, 0.)), (-east, -north));
            let ridge = Balance::new(f, 9.81, 1., (0.02, 0.003));
            let belt = (6., 1.);
            let gradient = (3e-6, -2e-6);
            let (u, v) = ridge.wind(belt, gradient);
            let (x, y) = ridge.forcing(belt, gradient);
            let loss = ridge.xx * u * u + 2. * ridge.xy * u * v + ridge.yy * v * v;
            assert!(loss > 0. && (u * x + v * y - loss).abs() < 1e-14);
        }
    }

    #[test]
    fn flat_ocean_preserves_belts_and_allows_cross_equatorial_flow() {
        let grid = CubeSphere::new(16, 6.371e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let planet = PlanetSettings::default();
        let sea = aggregate(&grid, &vec![-500.; n], &vec![1; n], &grid, &planet).unwrap();
        let response = |density, pressure| {
            coefficients(
                &grid,
                &geo,
                &sea,
                &PlanetSettings {
                    mean_density_kg_m3: density,
                    surface_pressure_pa: pressure,
                    ..planet
                },
            )
        };
        let base = response(5000, 100_000);
        let light = response(2500, 100_000);
        let thin = response(5000, 50_000);
        for (i, g) in geo.iter().enumerate() {
            let belt = (4., -1.);
            let (u, v) = base[i].wind(belt, (0., 0.));
            assert!((u - belt.0).abs() < 1e-12 && (v - belt.1).abs() < 1e-12);
            // Under a fixed contrast the pressure anomaly and density
            // scale together. Gravity still changes the acceleration.
            let toward_north = |b: &Balance| b.wind((0., 0.), (0., 1e-6));
            let (u, v) = toward_north(&base[i]);
            assert_eq!((u, v), toward_north(&thin[i]));
            assert_eq!((u * 0.5, v * 0.5), toward_north(&light[i]));
            assert!(v > 0. && u * g.pos[2] >= 0.);
        }
    }

    #[test]
    fn planetary_scale_and_rotation_set_the_response_to_a_fixed_temperature_pattern() {
        // The same angular contrast spans twice the distance on a larger
        // world. Halve bulk density to hold surface gravity constant.
        let response = |radius, density, hours| {
            let grid = CubeSphere::new(16, radius).unwrap();
            let geo = build_geo(&grid);
            let planet = PlanetSettings {
                rotation_hours: hours,
                mean_density_kg_m3: density,
                ..PlanetSettings::default()
            };
            let n = geo.len();
            let sea = aggregate(&grid, &vec![-500.; n], &vec![1; n], &grid, &planet).unwrap();
            let i = grid.cell_at(crate::direction_from_lat_lon(45., 0.)) as usize;
            let g = &geo[i];
            let frame = Frame {
                pos: g.pos,
                east: g.east,
                north: g.north,
            };
            let grad = tangent_gradient_with(
                &grid,
                i,
                &frame,
                |j| 10. * geo[j as usize].pos[1],
                |j| geo[j as usize].pos,
            );
            coefficients(&grid, &geo, &sea, &planet)[i].wind((0., 0.), grad)
        };
        let (u, v) = response(4e6, 6000, 24.);
        let (x, y) = response(8e6, 3000, 24.);
        assert!(u > 0. && v < 0.);
        assert!((2. * x - u).hypot(2. * y - v) < 1e-9);
        let (a, b) = response(4e6, 6000, 12.);
        assert!(a > 0. && a < u && -b / a > -v / u);
    }

    #[test]
    fn cross_ridge_flow_preserves_windward_uplift_and_lee_shelter() {
        for slope in [-0.01, 0.01] {
            let ridge = Balance::new(1e-4, 9.81, 1., (slope, 0.));
            let (u, v) = ridge.wind((6., 0.), (0., 0.));
            assert!(u > 0. && u < 6.);
            let rain = crate::climate::orographic_factor(u.hypot(v), u, v, slope, 0.);
            assert!((rain - 1.) * slope > 0.);
            let (x, y) = ridge.wind((0., 6.), (0., 0.));
            assert!(x.abs() < 1e-12 && (y - 6.).abs() < 1e-12);
        }
    }

    #[test]
    fn heated_region_and_mountain_follow_the_surface_across_faces() {
        let grid = CubeSphere::new(32, 6.371e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let planet = PlanetSettings::default();
        let filter = ThermalFilter::new(&grid, &geo);
        for lon in [0., 45., 120., -179.] {
            let centre = crate::direction_from_lat_lon(30., lon);
            let shape: Vec<_> = geo
                .iter()
                .map(|g| ((crate::grid::dot3(g.pos, centre) - 1.) / 0.012).exp())
                .collect();
            let terrain: Vec<_> = shape.iter().map(|&v| (4000. * v) as f32).collect();
            let land = aggregate(&grid, &terrain, &vec![0; n], &grid, &planet).unwrap();
            let mountain = coefficients(&grid, &geo, &land, &planet);
            let heat = filter.smooth(&geo, &shape.iter().map(|v| v * 12.).collect::<Vec<_>>());
            let mut blocked = 0;
            let mut turning = 0;
            for (i, g) in geo.iter().enumerate() {
                let frame = Frame {
                    pos: g.pos,
                    east: g.east,
                    north: g.north,
                };
                let (x, y) = tangent_gradient(&grid, &heat, i, &frame, |j| geo[j as usize].pos);
                let flat = Balance::new(mountain[i].f, 9.81, 1., (0., 0.));
                let (u, v) = flat.wind((0., 0.), (x, y));
                if shape[i] > 0.3 && shape[i] < 0.8 {
                    // On either side of a northern thermal low, flow
                    // converges and turns counterclockwise around it.
                    let a = crate::grid::dot3(centre, g.east);
                    let b = crate::grid::dot3(centre, g.north);
                    if a * u + b * v > 0. && a * v - b * u < 0. {
                        turning += 1;
                    }
                    let cross = (a, b);
                    let baseline = flat.wind(cross, (0., 0.));
                    let actual = mountain[i].wind(cross, (0., 0.));
                    if actual.0 * a + actual.1 * b < baseline.0 * a + baseline.1 * b {
                        blocked += 1;
                    }
                }
                if shape[i] < 1e-12 {
                    assert!(u.hypot(v) < 1e-5);
                }
            }
            assert!(blocked > 8 && turning > 8, "{lon} {blocked} {turning}");
        }
    }
}
