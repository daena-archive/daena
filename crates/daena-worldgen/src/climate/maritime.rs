//! Exchange heat between land and upwind ocean. Annual winds initialise
//! the solver. Seasonal paths follow the predicted monthly circulation.

use super::{band_wind, dot3, march_upwind, norm, CoarseLand, Geo, Rotation};
use crate::CubeSphere;
use rayon::prelude::*;

const MIXING_LENGTH_M: f64 = 600_000.0;

#[derive(Clone, Copy)]
struct MarineLayer {
    heat: f64,
    barrier_scale_m: f64,
}

impl MarineLayer {
    fn new(air: crate::Atmosphere) -> Self {
        // The moving layer is the lowest kilometre over the source ocean.
        // Use its pressure difference, not the mass of the entire atmosphere.
        // Keep the reference ridge attenuation at the same potential g Δz.
        Self {
            heat: air.heat_capacity_j_m2_k(0.) - air.heat_capacity_j_m2_k(1000.),
            barrier_scale_m: 1500. / air.gravity_ratio(),
        }
    }
}

// Quadrature used by the geographic maritime index, distances in metres.
const FETCH: [(f64, f64); 4] = [
    (250_000.0, 0.4),
    (500_000.0, 0.3),
    (1_000_000.0, 0.2),
    (1_500_000.0, 0.1),
];

struct Link {
    land: u32,
    sea: u32,
    watts_per_k: f64,
}

const LAND_END: u16 = 1 << 15;
pub(super) struct Maritime {
    offsets: Vec<u32>,
    neighbor: Vec<u16>,
    watts: Vec<f32>,
}

const CHUNK: usize = 256;

impl Maritime {
    /// Return annual paths and the purely geographic exposure index.
    pub fn annual(
        grid: &CubeSphere,
        geo: &[Geo],
        land: &[CoarseLand],
        rotation: &Rotation,
        air: crate::Atmosphere,
        publish_index: bool,
    ) -> (Self, Vec<f64>) {
        let layer = MarineLayer::new(air);
        let mut index = if publish_index {
            vec![0.; geo.len()]
        } else {
            Vec::new()
        };
        // Keep cell order independent of worker count without allocating a
        // separate vector for every shoreline cell.
        let paths: Vec<_> = geo
            .par_chunks(CHUNK)
            .enumerate()
            .map(|(chunk, places)| {
                let mut links = Vec::new();
                for (offset, place) in places.iter().enumerate() {
                    let cell = chunk * CHUNK + offset;
                    if land[cell].land_frac > 0. {
                        upwind_links(grid, land, rotation, place, cell, layer, &mut links);
                    }
                }
                links
            })
            .collect();
        index.par_iter_mut().enumerate().for_each(|(cell, value)| {
            *value = exposure(grid, land, rotation, &geo[cell]);
        });
        (Self::from_paths(paths, geo.len()), index)
    }

    pub fn seasonal(
        grid: &CubeSphere,
        geo: &[Geo],
        land: &[CoarseLand],
        wind: &[[f64; 3]],
        month_s: f64,
        air: crate::Atmosphere,
    ) -> Self {
        let fetch = Fetch::new(grid, month_s, air);
        let paths = geo
            .par_chunks(CHUNK)
            .enumerate()
            .map(|(chunk, places)| {
                let mut links = Vec::new();
                for offset in 0..places.len() {
                    let cell = chunk * CHUNK + offset;
                    if land[cell].land_frac > 0.0 {
                        trace_month(grid, land, wind, geo, cell, &fetch, &mut links);
                    }
                }
                links
            })
            .collect();
        Self::from_paths(paths, geo.len())
    }

    fn from_paths(paths: Vec<Vec<Link>>, n: usize) -> Self {
        // The climate grid has at most 6 * 64² cells. The high bit
        // distinguishes the land end when a mixed coast plays both roles.
        assert!(n <= usize::from(LAND_END));
        let mut offsets = vec![0_u32; n + 1];
        for link in paths.iter().flatten() {
            offsets[link.land as usize + 1] += 1;
            offsets[link.sea as usize + 1] += 1;
        }
        for i in 0..n {
            offsets[i + 1] += offsets[i];
        }
        let count = offsets[n] as usize;
        // Advance row starts as write cursors. They finish at row ends,
        // so a one-slot shift recovers the starts without another table.
        let mut neighbor = vec![0; count];
        let mut watts = vec![0.0; count];
        // Preserve the original fetch order at both endpoints, so that
        // the two sums are independent of parallel chunk boundaries.
        for link in paths.into_iter().flatten() {
            for (cell, other) in [
                (link.land, link.sea as u16 | LAND_END),
                (link.sea, link.land as u16),
            ] {
                let slot = &mut offsets[cell as usize];
                neighbor[*slot as usize] = other;
                // Both ends use the same rounded coefficient. Exchange
                // and reductions still run in double precision.
                watts[*slot as usize] = link.watts_per_k as f32;
                *slot += 1;
            }
        }
        offsets.copy_within(..n, 1);
        offsets[0] = 0;
        Self {
            offsets,
            neighbor,
            watts,
        }
    }

    #[inline]
    fn row(&self, i: usize) -> std::ops::Range<usize> {
        self.offsets[i] as usize..self.offsets[i + 1] as usize
    }

    /// Only the sea end is insulated. Its cover can change every month
    /// as ice moves. Sum all incident conductances for the implicit bound.
    #[inline]
    pub(super) fn load(&self, i: usize, ice: &[f64]) -> f64 {
        let mut g = 0.0;
        for k in self.row(i) {
            let id = self.neighbor[k];
            let sea = if id & LAND_END != 0 {
                (id & !LAND_END) as usize
            } else {
                i
            };
            g += f64::from(self.watts[k]) * (1.0 - ice[sea]);
        }
        g
    }

    /// Evaluate each endpoint from the same provisional temperatures.
    /// Use land then sea in both denominators for exactly opposite powers.
    pub(super) fn exchange(
        &self,
        response: &[f64],
        ice: &[f64],
        t: &[f64],
        load: &[f64],
        result: &mut [f64],
    ) {
        result
            .par_iter_mut()
            .with_min_len(1024)
            .enumerate()
            .for_each(|(i, out)| {
                let mut power = 0.0;
                for k in self.row(i) {
                    let id = self.neighbor[k];
                    let j = (id & !LAND_END) as usize;
                    let (land, sea) = if id & LAND_END != 0 { (i, j) } else { (j, i) };
                    power += f64::from(self.watts[k]) * (1.0 - ice[sea]) * (t[j] - t[i])
                        / (1.0 + load[land] + load[sea]);
                }
                *out = t[i] + response[i] * power;
            });
    }
}

// The published geographic exposure is independent of pressure and relief.
// Erosion needs only the actual heat links and can skip all chart samples.
fn exposure(grid: &CubeSphere, land: &[CoarseLand], rotation: &Rotation, place: &Geo) -> f64 {
    let (u, v) = band_wind(
        place.lat.to_degrees(),
        rotation.phi_h_deg,
        rotation.phi_f_deg,
    );
    let flow = std::array::from_fn(|i| u * place.east[i] + v * place.north[i]);
    let mut exposure = 0.;
    for (distance, weight) in FETCH {
        let p = march_upwind(place.pos, flow, distance, grid.radius_m);
        let (face, x, y) = grid.face_coords(p);
        exposure += weight
            * grid
                .sample_chart(face, x, y, &|id| Some(1.0 - land[id as usize].land_frac))
                .unwrap_or(0.0);
    }
    exposure
}

fn upwind_links(
    grid: &CubeSphere,
    land: &[CoarseLand],
    rotation: &Rotation,
    place: &Geo,
    cell: usize,
    layer: MarineLayer,
    links: &mut Vec<Link>,
) {
    let (u, v) = band_wind(
        place.lat.to_degrees(),
        rotation.phi_h_deg,
        rotation.phi_f_deg,
    );
    let speed = u.hypot(v);
    let available =
        place.area * land[cell].land_frac * speed * super::STEERING_SPEED_FACTOR * layer.heat
            / MIXING_LENGTH_M;
    let first = links.len();
    let mut ridge = 0.0_f64;
    let mut travelled = 0.0;
    let step = 0.5 * grid.cell_size_m();
    // Within each belt, band_wind has constant bearing. Integrate
    // dφ/ds = -v/(R speed), dλ/dφ = (u/v) sec φ along that bearing.
    // Upstream flow stalls at the edge of the belt. A great circle could
    // cross that boundary or turn equatorward under a polar easterly.
    let limit = if place.lat.abs() < rotation.phi_f_deg.to_radians() {
        rotation.phi_h_deg.to_radians()
    } else {
        std::f64::consts::FRAC_PI_2
    };
    let reach_m = if v == 0.0 {
        0.0
    } else {
        (place.lat.abs() - limit).abs() * grid.radius_m * speed / v.abs()
    };
    let origin = place.lat.tan().asinh();
    let along_wind = |distance: f64| {
        let lat = place.lat - (v / speed) * (distance / grid.radius_m);
        let lon = place.lon + (u / v) * (lat.tan().asinh() - origin);
        let (sin_lat, cos_lat) = lat.sin_cos();
        let (sin_lon, cos_lon) = lon.sin_cos();
        [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat]
    };
    let barrier = |point| {
        let id = grid.cell_at(point) as usize;
        if id == cell {
            0.0
        } else {
            land[id].elev_barrier
        }
    };
    for (distance, weight) in FETCH {
        if available == 0.0 || distance >= reach_m {
            break;
        }
        // Include intervening relief between taps, excluding the receiving
        // cell itself. On large planets several taps can lie inside it.
        while travelled + step < distance {
            travelled += step;
            ridge = ridge.max(barrier(along_wind(travelled)));
        }
        travelled = distance;
        let p = along_wind(distance);
        let conductance = available * weight * (-ridge / layer.barrier_scale_m).exp();
        add_sources(grid, land, cell, p, |_| conductance, first, links);
        ridge = ridge.max(barrier(p));
    }
}

struct FetchStep {
    length: f64,
    cosine: f64,
    sine: f64,
    tap: Option<(f64, f64)>,
}

/// Each trajectory visits many cells between weighted samples. Classify
/// the two chart slopes with a short table instead of taking two inverse
/// tangents at every half step. A slope interval of width 1/n contains
/// at most one cell boundary because d(tan θ)/dθ ≥ 1.
struct Locator(Vec<(u32, f64)>);

impl Locator {
    fn new(n: u32) -> Self {
        let nf = f64::from(n);
        let entries = (0..2 * n)
            .map(|k| {
                let s = f64::from(k) / nf - 1.;
                let i = ((s.atan() / std::f64::consts::FRAC_PI_2 + 0.5) * nf) as u32;
                let next = ((f64::from(i + 1) / nf - 0.5) * std::f64::consts::FRAC_PI_2).tan();
                (i, next)
            })
            .collect();
        Self(entries)
    }

    fn cell(&self, grid: &CubeSphere, p: [f64; 3]) -> u32 {
        let face = crate::grid::face_of(p);
        let [normal, u, v] = crate::grid::FACE_BASIS[face as usize];
        let inv = 1. / dot3(normal, p);
        let coordinate = |axis| {
            let s = dot3(axis, p) * inv;
            let n = f64::from(grid.n);
            let (i, cut) = self.0[(((s + 1.) * n) as usize).min(self.0.len() - 1)];
            // Match the chart convention at floating-point ties.
            if (s - cut).abs() < 1e-13 || s.abs() < 1e-13 {
                (((s.atan() / std::f64::consts::FRAC_PI_2 + 0.5) * n) as u32).min(grid.n - 1)
            } else {
                i + u32::from(s > cut)
            }
        };
        grid.id(face, coordinate(u), coordinate(v))
    }
}

struct Fetch {
    layer: MarineLayer,
    locator: Locator,
    steps: Vec<FetchStep>,
    budget_s: f64,
}

impl Fetch {
    // Every trajectory on the same sphere has the same angular step sizes.
    // Split exactly at each fetch distance before resuming half-cell steps.
    fn new(grid: &CubeSphere, month_s: f64, air: crate::Atmosphere) -> Self {
        let mut steps = Vec::new();
        let mut travelled = 0.0;
        let step = 0.5 * grid.cell_size_m();
        for (distance, weight) in FETCH {
            while travelled < distance {
                let length = step.min(distance - travelled);
                let theta = length / grid.radius_m;
                travelled += length;
                steps.push(FetchStep {
                    length,
                    cosine: theta.cos(),
                    sine: theta.sin(),
                    tap: (travelled >= distance).then_some((distance, weight)),
                });
            }
        }
        // Travel time is integrated at surface speed. Scale the available
        // time to account for faster winds in the steering layer.
        Self {
            layer: MarineLayer::new(air),
            locator: Locator::new(grid.n),
            steps,
            budget_s: month_s * super::STEERING_SPEED_FACTOR,
        }
    }
}

/// Backtrack through the local tangent wind, including changes of bearing
/// between the coast and the source. A reversal or stagnation point cuts
/// the path. Integrating travel time gives a distance-weighted harmonic
/// speed, so a brief weak patch and an entire calm belt act differently.
fn trace_month(
    grid: &CubeSphere,
    land: &[CoarseLand],
    wind: &[[f64; 3]],
    geo: &[Geo],
    cell: usize,
    fetch: &Fetch,
    links: &mut Vec<Link>,
) {
    let first = links.len();
    let place = &geo[cell];
    let mut p = place.pos;
    let mut flow = wind[cell];
    let mut speed = norm(flow);
    let mut travel_s = 0.0;
    if speed < 1e-8 {
        return;
    }
    let column =
        place.area * land[cell].land_frac * super::STEERING_SPEED_FACTOR * fetch.layer.heat
            / MIXING_LENGTH_M;
    let mut ridge = 0.0_f64;
    for step in &fetch.steps {
        p = super::advance_upwind(p, flow, step.cosine, step.sine);
        let id = fetch.locator.cell(grid, p) as usize;
        let upstream = wind[id];
        if dot3(flow, upstream) <= 0.0 {
            return;
        }
        let upstream_speed = norm(upstream);
        if upstream_speed < 1e-8 {
            return;
        }
        travel_s += 0.5 * step.length * (1.0 / speed + 1.0 / upstream_speed);
        // A monthly mean cannot carry heat along a trajectory that
        // needs the same wind to persist into another month.
        if travel_s > fetch.budget_s {
            return;
        }
        flow = upstream;
        speed = upstream_speed;
        if let Some((distance, weight)) = step.tap {
            let scale = column * weight * (-ridge / fetch.layer.barrier_scale_m).exp();
            // A tap can straddle a front. Count only the component
            // of each source wind feeding the arriving flow.
            let mean_speed = distance / travel_s;
            let conductance = |sea: usize| {
                let along = dot3(flow, wind[sea]) / speed;
                scale * mean_speed * (along / speed).clamp(0.0, 1.0)
            };
            // A bilinear tap can reach at most the adjacent cells.
            if land[id].land_frac < 1.
                || geo[id]
                    .neighbors
                    .iter()
                    .any(|&j| j == crate::grid::NONE || land[j as usize].land_frac < 1.)
            {
                add_sources(grid, land, cell, p, conductance, first, links);
            }
        }
        if id != cell {
            ridge = ridge.max(land[id].elev_barrier);
        }
    }
}

fn add_sources(
    grid: &CubeSphere,
    land: &[CoarseLand],
    cell: usize,
    p: [f64; 3],
    conductance: impl Fn(usize) -> f64,
    first: usize,
    links: &mut Vec<Link>,
) {
    // Power exchange needs nonnegative weights for each source cell.
    let (cells, weights) = grid.bilinear_stencil(p);
    for (id, w) in cells.into_iter().zip(weights) {
        if w <= 0.0 {
            continue;
        }
        let sea = id as usize;
        let share = w * (1.0 - land[sea].land_frac);
        if sea != cell && share > 0.0 {
            let watts_per_k = conductance(sea) * share;
            if watts_per_k == 0.0 {
                continue;
            }
            // Multiple taps can interpolate from the same sea.
            if let Some(link) = links[first..].iter_mut().find(|link| link.sea == id) {
                link.watts_per_k += watts_per_k;
                continue;
            }
            links.push(Link {
                land: cell as u32,
                sea: id,
                watts_per_k,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{build_geo, rotation_of};

    fn air(grid: &CubeSphere) -> crate::Atmosphere {
        crate::PlanetSettings::default().atmosphere(grid.radius_m)
    }

    const PLAIN: CoarseLand = CoarseLand {
        land_frac: 1.0,
        elev_min: 0.,
        cooling_k: 0.,
        ocean_heat: 0.,
        air_heat: 0.,
        elev_barrier: 0.0,
        max_ice_m: 0.0,
    };

    #[test]
    fn atmospheric_layer_tracks_pressure_and_the_work_of_crossing_a_ridge() {
        let mut planet = crate::PlanetSettings::default();
        let layer = |p: crate::PlanetSettings| MarineLayer::new(p.atmosphere(6_371_000.));
        let base = layer(planet);
        assert!((1.1e6..1.25e6).contains(&base.heat));
        planet.surface_pressure_pa *= 2;
        let dense = layer(planet);
        assert_eq!(dense.heat, 2. * base.heat);
        assert_eq!(dense.barrier_scale_m, base.barrier_scale_m);
        planet.mean_density_kg_m3 *= 2;
        let heavy = layer(planet);
        assert_eq!(heavy.barrier_scale_m, 0.5 * dense.barrier_scale_m);
        assert!(heavy.heat < dense.heat && heavy.heat > 0.8 * dense.heat);
    }

    #[test]
    fn trajectory_lookup_matches_grid_across_faces_and_boundary_ties() {
        for n in [8, 16, 32, 64] {
            let grid = CubeSphere::new(n, 6.371e6).unwrap();
            let locator = Locator::new(n);
            for [normal, u, v] in crate::grid::FACE_BASIS {
                for j in 0..=n {
                    let slope =
                        ((f64::from(j) / f64::from(n) - 0.5) * std::f64::consts::FRAC_PI_2).tan();
                    for dx in [-0.1, -1e-14, 0., 1e-14, 0.1] {
                        for b in [-1., -0.3, 0., 0.4, 1.] {
                            let p =
                                std::array::from_fn(|i| normal[i] + (slope + dx) * u[i] + b * v[i]);
                            assert_eq!(locator.cell(&grid, p), grid.cell_at(p), "n={n}, p={p:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn exchange_needs_both_land_and_sea() {
        let grid = CubeSphere::new(32, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        for land_frac in [0.0, 1.0] {
            let land = vec![CoarseLand { land_frac, ..PLAIN }; geo.len()];
            let (maritime, index) =
                Maritime::annual(&grid, &geo, &land, &rotation_of(24.0), air(&grid), true);
            assert!(maritime.watts.is_empty());
            assert!(index.iter().all(|m| (m - (1.0 - land_frac)).abs() < 1e-12));
        }
    }

    #[test]
    fn frozen_source_does_not_dilute_open_water_exchange() {
        let maritime = Maritime::from_paths(
            vec![vec![
                Link {
                    land: 0,
                    sea: 1,
                    watts_per_k: 8.0,
                },
                Link {
                    land: 0,
                    sea: 2,
                    watts_per_k: 100.0,
                },
            ]],
            3,
        );
        for fraction in [0.0, 0.75, 1.0] {
            let ice = [0.0, fraction, 1.0];
            let response = [1.0 / 4.0, 1.0 / 10.0, 1.0 / 6.0];
            let load: [f64; 3] = std::array::from_fn(|i| maritime.load(i, &ice) * response[i]);
            let mut t = [0.0; 3];
            maritime.exchange(&response, &ice, &[0.0, 20.0, -20.0], &load, &mut t);
            let g = 8.0 * (1.0 - fraction);
            let watts = g * 20.0 / (1.0 + g / 4.0 + g / 10.0);
            assert!((t[0] - watts / 4.0).abs() < 1e-12);
            assert!((t[1] - (20.0 - watts / 10.0)).abs() < 1e-12);
            assert_eq!(t[2], -20.0);
        }
    }

    #[test]
    fn mixed_coast_matches_pairwise_heat_exchange_in_fetch_order() {
        // Cell 1 receives heat over land and supplies it from ice-covered
        // water. Reversing a link changes which cover insulates it.
        let links = [
            (0, 1, 8.0),
            (0, 2, 2.0),
            (1, 0, 5.0),
            (1, 2, 3.0),
            (2, 1, 7.0),
        ];
        let paths = links.map(|(i, j, g)| {
            vec![Link {
                land: i as u32,
                sea: j as u32,
                watts_per_k: g,
            }]
        });
        let maritime = Maritime::from_paths(paths.into(), 3);
        let ice = [0.25, 0.90, 0.0];
        let response = [0.01, 0.03, 0.05];
        let before = [4.0, -5.0, 7.0];
        let mut load = [0.0; 3];
        for (i, j, g) in links {
            load[i] += g * (1.0 - ice[j]);
            load[j] += g * (1.0 - ice[j]);
        }
        let mut watts = [0.0; 3];
        for (i, j, g) in links {
            let power = g * (1.0 - ice[j]) * (before[j] - before[i])
                / (1.0 + load[i] * response[i] + load[j] * response[j]);
            watts[i] += power;
            watts[j] -= power;
        }
        let scaled: [f64; 3] = std::array::from_fn(|i| maritime.load(i, &ice) * response[i]);
        let mut after = [0.0; 3];
        maritime.exchange(&response, &ice, &before, &scaled, &mut after);
        assert_eq!(
            after,
            std::array::from_fn(|i| before[i] + response[i] * watts[i])
        );
    }

    #[test]
    fn short_radius_fetch_stops_at_opposing_winds_in_both_hemispheres() {
        // A 250 km tap spans 14 degrees here. In the trades that moves
        // about 4.5 degrees poleward, beyond the calm at 30 degrees.
        let grid = CubeSphere::new(32, 1_000_000.0).unwrap();
        let geo = build_geo(&grid);
        let mut land = vec![
            CoarseLand {
                land_frac: 0.0,
                ..PLAIN
            };
            geo.len()
        ];
        for lat in [28.0_f64, -28.0, 15.0, -15.0] {
            let phi = lat.to_radians();
            let cell = grid.cell_at([phi.cos(), 0.0, phi.sin()]) as usize;
            land[cell] = PLAIN;
            let mut links = Vec::new();
            let exposure = exposure(&grid, &land, &rotation_of(24.), &geo[cell]);
            upwind_links(
                &grid,
                &land,
                &rotation_of(24.0),
                &geo[cell],
                cell,
                MarineLayer::new(air(&grid)),
                &mut links,
            );
            assert!(exposure > 0.9);
            assert_eq!(links.is_empty(), lat.abs() > 25.0);
            for link in links {
                let source_lat = geo[link.sea as usize].lat.to_degrees();
                assert_eq!(source_lat.signum(), lat.signum());
                assert!((15.0..30.0).contains(&source_lat.abs()));
            }
            land[cell].land_frac = 0.0;
        }
    }

    #[test]
    fn large_planet_receiver_cannot_shelter_itself() {
        let grid = CubeSphere::new(32, 20_000_000.0).unwrap();
        let geo = build_geo(&grid);
        let mut land = vec![
            CoarseLand {
                land_frac: 0.0,
                ..PLAIN
            };
            geo.len()
        ];
        let cell = grid.id(0, 15, 21) as usize;
        let conductance = [0.0, 4000.0].map(|height| {
            land[cell] = CoarseLand {
                elev_barrier: height,
                ..PLAIN
            };
            let mut links = Vec::new();
            upwind_links(
                &grid,
                &land,
                &rotation_of(2.0),
                &geo[cell],
                cell,
                MarineLayer::new(air(&grid)),
                &mut links,
            );
            links.iter().map(|link| link.watts_per_k).sum::<f64>()
        });
        assert!(conductance[0] > 0.0);
        assert_eq!(conductance[0], conductance[1]);
    }

    #[test]
    fn seasonal_fetch_obeys_calm_and_opposing_winds_across_face_edges() {
        let grid = CubeSphere::new(32, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        let cell = grid.id(0, 0, 16) as usize;
        // Ocean west of a single shore cell. Flow toward the east must
        // reach the next face. Flow out to sea has no source inland.
        let mut land = vec![PLAIN; geo.len()];
        for (place, surface) in geo.iter().zip(&mut land) {
            if place.lon.to_degrees() < -45.0 {
                surface.land_frac = 0.0;
            }
        }
        let fetch = |coast: f64, offshore: f64, month_s: f64| {
            let wind: Vec<_> = geo
                .iter()
                .zip(&land)
                .map(|(place, surface)| {
                    let speed = if surface.land_frac == 0.0 {
                        offshore
                    } else {
                        coast
                    };
                    place.east.map(|v| v * speed)
                })
                .collect();
            let mut links = Vec::new();
            trace_month(
                &grid,
                &land,
                &wind,
                &geo,
                cell,
                &Fetch::new(&grid, month_s, air(&grid)),
                &mut links,
            );
            links.iter().map(|link| link.watts_per_k).sum::<f64>()
        };
        let month = 30.0 * 86400.0;
        let incoming = fetch(5.0, 5.0, month);
        let weak = fetch(5.0, 1.0, month);
        assert!(weak > 0.0 && weak < incoming);
        assert_eq!(fetch(0.0, 5.0, month), 0.0);
        assert_eq!(fetch(5.0, 0.0, month), 0.0);
        assert_eq!(fetch(5.0, -5.0, month), 0.0);
        assert_eq!(fetch(-5.0, -5.0, month), 0.0);
        // At 8 m/s steering speed the first 250 km takes 31,250 s.
        assert_eq!(fetch(5.0, 5.0, 30_000.0), 0.0);
        let first_tap = fetch(5.0, 5.0, 32_000.0);
        assert!(first_tap > 0.0 && first_tap < incoming);
    }

    #[test]
    fn many_shores_share_one_sea_without_creating_heat_or_overshooting() {
        let grid = CubeSphere::new(32, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        // Ocean on the edge of a cube face. Land on the next face
        // must exchange heat with this same ocean cell.
        let sea = grid.id(0, 31, 30) as usize;
        let mut land = vec![PLAIN; n];
        land[sea].land_frac = 0.0;
        let (maritime, _) =
            Maritime::annual(&grid, &geo, &land, &rotation_of(24.0), air(&grid), false);
        assert!(maritime.row(sea).len() > 1);
        assert_eq!(maritime.row(sea).len() * 2, maritime.watts.len());
        assert!(maritime
            .row(sea)
            .any(|k| grid.decode(u32::from(maritime.neighbor[k])).0 != 0));
        let mut response: Vec<_> = geo.iter().map(|g| 1.0 / (6.0 * g.area)).collect();
        response[sea] = 1.0 / (30.0 * geo[sea].area);
        let mut ice = vec![0.0; n];
        for (water, plain) in [(20.0, -5.0), (-5.0, 20.0), (5.0, 5.0)] {
            let mut before = vec![plain; n];
            before[sea] = water;
            let mut previous = 0.0;
            for cover in [1.0, 0.5, 0.0] {
                ice[sea] = cover;
                let mut after = before.clone();
                let load: Vec<_> = (0..n)
                    .map(|i| maritime.load(i, &ice) * response[i])
                    .collect();
                maritime.exchange(&response, &ice, &before, &load, &mut after);
                if cover == 1.0 || water == plain {
                    assert_eq!(after, before);
                    continue;
                }
                let moved = (water - after[sea]).abs();
                assert!(moved > previous);
                previous = moved;
                let mut total = 0.0;
                for cell in 0..n {
                    assert!((-5.0..=20.0).contains(&after[cell]));
                    total += (after[cell] - before[cell]) / response[cell];
                }
                assert!(total.abs() < moved / response[sea] * 1e-12);
            }
        }
    }
}
