//! Exchange heat between the land and the water upwind of it. Trace
//! prevailing winds once per surface. The thermal winds diagnosed from
//! the finished climate must not feed back into the spin-up.

use super::{band_wind, march_upwind, CoarseLand, Geo, LocalBalance, Rotation};
use crate::CubeSphere;
use rayon::prelude::*;

// Effective heat capacity of a roughly 1 km layer of air (J/m²/K), spread
// over a characteristic inland mixing distance. Multiplying by wind speed
// gives a conductance per land area in W/m²/K.
const AIR_COLUMN: f64 = 1.2e6;
const MIXING_LENGTH_M: f64 = 600_000.0;
const BARRIER_SCALE_M: f64 = 1_500.0;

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

pub(super) struct Maritime {
    /// Upwind ocean fraction, independent of sea ice and temperature.
    pub index: Vec<f64>,
    links: Vec<Link>,
    // Only cells that take part in an exchange need monthly scratch work.
    active: Vec<usize>,
}

impl Maritime {
    pub fn new(grid: &CubeSphere, geo: &[Geo], land: &[CoarseLand], rotation: &Rotation) -> Self {
        let mut index = vec![0.0; geo.len()];
        // Keep cell order independent of worker count without allocating a
        // separate vector for every shoreline cell.
        const CHUNK: usize = 256;
        let paths: Vec<_> = index
            .par_chunks_mut(CHUNK)
            .enumerate()
            .map(|(chunk, indices)| {
                let mut links = Vec::new();
                for (offset, exposure) in indices.iter_mut().enumerate() {
                    let cell = chunk * CHUNK + offset;
                    *exposure = upwind_links(grid, land, rotation, &geo[cell], cell, &mut links);
                }
                links
            })
            .collect();
        let mut links = Vec::with_capacity(paths.iter().map(Vec::len).sum());
        let mut connected = vec![false; geo.len()];
        for path in paths {
            for link in &path {
                connected[link.land as usize] = true;
                connected[link.sea as usize] = true;
            }
            links.extend(path);
        }
        let active = connected
            .into_iter()
            .enumerate()
            .filter_map(|(i, yes)| yes.then_some(i))
            .collect();
        Self {
            index,
            links,
            active,
        }
    }

    /// Apply equal and opposite heat fluxes to the provisional balance.
    /// R = 1/(area * k) is the cell's temperature response per watt.
    /// A single link of conductance G has implicit flux
    /// G (T_sea - T_land) / (1 + G R_land + G R_sea).
    /// For shared endpoints use their total incident conductance in the
    /// denominator. The sum of each cell's mixing weights stays below one,
    /// even for a tiny sea surrounded by land or a very long model month.
    pub fn exchange(
        &self,
        areas: &[f64],
        local: &[LocalBalance],
        ice: &[f64],
        temperature: &mut [f64],
        work: &mut [Exchange],
    ) {
        for &i in &self.active {
            work[i] = Exchange {
                response: 1.0 / (areas[i] * local[i].k),
                ..Exchange::default()
            };
        }
        // Ice insulates the source. A frozen link must not dilute the
        // exchange with another, open source at the same shore.
        for link in &self.links {
            let i = link.land as usize;
            let j = link.sea as usize;
            let conductance = link.watts_per_k * (1.0 - ice[j]);
            work[i].load += conductance;
            work[j].load += conductance;
        }
        // Fixed cell and fetch order. All links read the same temperatures.
        for link in &self.links {
            let i = link.land as usize;
            let j = link.sea as usize;
            let power = link.watts_per_k * (1.0 - ice[j]) * (temperature[j] - temperature[i])
                / (1.0 + work[i].load * work[i].response + work[j].load * work[j].response);
            work[i].watts += power;
            work[j].watts -= power;
        }
        for &i in &self.active {
            temperature[i] += work[i].response * work[i].watts;
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Exchange {
    response: f64,
    load: f64,
    watts: f64,
}

fn upwind_links(
    grid: &CubeSphere,
    land: &[CoarseLand],
    rotation: &Rotation,
    place: &Geo,
    cell: usize,
    links: &mut Vec<Link>,
) -> f64 {
    let (u, v) = band_wind(
        place.lat.to_degrees(),
        rotation.phi_h_deg,
        rotation.phi_f_deg,
    );
    let flow = std::array::from_fn(|i| u * place.east[i] + v * place.north[i]);
    let speed = u.hypot(v);
    let available =
        place.area * land[cell].land_frac * speed * super::STEERING_SPEED_FACTOR * AIR_COLUMN
            / MIXING_LENGTH_M;
    let mut exposure = 0.0;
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
        let p = march_upwind(place.pos, flow, distance, grid.radius_m);
        // Keep the published geographic index on the original continuous
        // chart, including its slope-limited extrapolation at face edges.
        let (face, x, y) = grid.face_coords(p);
        exposure += weight
            * grid
                .sample_chart(face, x, y, &|id| Some(1.0 - land[id as usize].land_frac))
                .unwrap_or(0.0);
        if available == 0.0 || distance >= reach_m {
            continue;
        }
        // Include intervening relief between taps, excluding the receiving
        // cell itself. On large planets several taps can lie inside it.
        while travelled + step < distance {
            travelled += step;
            ridge = ridge.max(barrier(along_wind(travelled)));
        }
        travelled = distance;
        let p = along_wind(distance);
        // Power exchange needs nonnegative weights for each source cell.
        let (cells, weights) = grid.bilinear_stencil(p);
        let shelter = (-ridge / BARRIER_SCALE_M).exp();
        for (id, w) in cells.into_iter().zip(weights) {
            if w <= 0.0 {
                continue;
            }
            let sea = id as usize;
            let share = weight * w * (1.0 - land[sea].land_frac);
            if sea != cell && share > 0.0 {
                // Multiple taps can interpolate from the same sea.
                if let Some(link) = links[first..].iter_mut().find(|link| link.sea == id) {
                    link.watts_per_k += available * share * shelter;
                    continue;
                }
                links.push(Link {
                    land: cell as u32,
                    sea: id,
                    watts_per_k: available * share * shelter,
                });
            }
        }
        ridge = ridge.max(barrier(p));
    }
    exposure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{build_geo, rotation_of};

    const PLAIN: CoarseLand = CoarseLand {
        land_frac: 1.0,
        elev_mean: 0.0,
        elev_barrier: 0.0,
    };

    #[test]
    fn exchange_needs_both_land_and_sea() {
        let grid = CubeSphere::new(32, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        for land_frac in [0.0, 1.0] {
            let land = vec![CoarseLand { land_frac, ..PLAIN }; geo.len()];
            let maritime = Maritime::new(&grid, &geo, &land, &rotation_of(24.0));
            assert!(maritime.links.is_empty());
            assert!(maritime
                .index
                .iter()
                .all(|m| (m - (1.0 - land_frac)).abs() < 1e-12));
        }
    }

    #[test]
    fn frozen_source_does_not_dilute_open_water_exchange() {
        let maritime = Maritime {
            index: vec![0.0; 3],
            active: vec![0, 1, 2],
            links: vec![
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
            ],
        };
        let mut work = [Exchange::default(); 3];
        for fraction in [0.0, 0.75, 1.0] {
            let mut t = [0.0, 20.0, -20.0];
            maritime.exchange(
                &[2.0, 5.0, 3.0],
                &[LocalBalance { num: 0.0, k: 2.0 }; 3],
                &[0.0, fraction, 1.0],
                &mut t,
                &mut work,
            );
            let g = 8.0 * (1.0 - fraction);
            let watts = g * 20.0 / (1.0 + g / 4.0 + g / 10.0);
            assert!((t[0] - watts / 4.0).abs() < 1e-12);
            assert!((t[1] - (20.0 - watts / 10.0)).abs() < 1e-12);
            assert_eq!(t[2], -20.0);
        }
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
            let exposure = upwind_links(
                &grid,
                &land,
                &rotation_of(24.0),
                &geo[cell],
                cell,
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
                &mut links,
            );
            links.iter().map(|link| link.watts_per_k).sum::<f64>()
        });
        assert!(conductance[0] > 0.0);
        assert_eq!(conductance[0], conductance[1]);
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
        let maritime = Maritime::new(&grid, &geo, &land, &rotation_of(24.0));
        assert!(maritime.links.iter().all(|link| link.sea as usize == sea));
        assert!(maritime
            .links
            .iter()
            .any(|link| grid.decode(link.land).0 != 0));
        assert!(maritime.active.len() > 2);
        let mut local = vec![LocalBalance { num: 0.0, k: 6.0 }; n];
        local[sea].k = 30.0;
        let areas: Vec<_> = geo.iter().map(|g| g.area).collect();
        let mut work = vec![Exchange::default(); n];
        let mut ice = vec![0.0; n];
        for (water, plain) in [(20.0, -5.0), (-5.0, 20.0), (5.0, 5.0)] {
            let mut before = vec![plain; n];
            before[sea] = water;
            let mut previous = 0.0;
            for cover in [1.0, 0.5, 0.0] {
                ice[sea] = cover;
                let mut after = before.clone();
                maritime.exchange(&areas, &local, &ice, &mut after, &mut work);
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
                    total += (after[cell] - before[cell]) * local[cell].k * geo[cell].area;
                }
                assert!(total.abs() < moved * local[sea].k * geo[sea].area * 1e-12);
            }
        }
    }
}
