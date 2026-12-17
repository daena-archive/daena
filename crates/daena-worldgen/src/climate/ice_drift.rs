//! Wind-driven transport of floating ice on the climate grid.
//! Each edge carries solid volume. Only the subsequent thermodynamic
//! step exchanges latent heat with the air and ocean.

use super::{
    cross, dot3, norm, normalize, sea_ice, CoarseLand, Geo, HeatEdges, Relief, StepScratch,
};
use crate::grid::{CubeSphere, FACE_BASIS};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// Linear drag balance in a stationary ocean. The free-drift estimate
/// (2% of wind speed) is reduced and turned by Coriolis. An effective
/// one-hour drag time gives ~25 degrees of turning at 65° on a 24 h day.
fn velocity(pos: [f64; 3], wind: [f64; 3], rotation_hours: f64) -> [f64; 3] {
    let turn = 2.0 * TAU * pos[2] / rotation_hours;
    let right = cross(wind, pos);
    let scale = 0.02 / (1.0 + turn * turn);
    std::array::from_fn(|k| scale * (wind[k] + turn * right[k]))
}

fn wet(relief: &Relief<'_>, id: u32) -> bool {
    relief.ocean[id as usize] != 0 && relief.elevation[id as usize] < 0.0
}

// A climate cell has one ice reservoir. If a fine isthmus splits it,
// close the cell to drift instead of linking two separate water bodies.
#[derive(Clone, Copy, PartialEq)]
enum Water {
    Closed,
    Partial,
    Open,
}

fn footprint(grid: &CubeSphere, r: &Relief<'_>, cell: u32) -> Water {
    let s = r.fine.n / grid.n;
    let (face, i, j) = grid.decode(cell);
    let at = |x, y| wet(r, r.fine.id(face, i * s + x, j * s + y));
    if (0..s).all(|y| (0..s).all(|x| at(x, y))) {
        return Water::Open;
    }
    let mut water: Vec<_> = (0..s * s).map(|k| at(k % s, k / s)).collect();
    let Some(first) = water.iter().position(|&w| w) else {
        return Water::Closed;
    };
    let mut stack = vec![first];
    water[first] = false;
    let width = s as usize;
    while let Some(k) = stack.pop() {
        let mut visit = |q: usize| {
            if water[q] {
                water[q] = false;
                stack.push(q);
            }
        };
        if k % width > 0 {
            visit(k - 1);
        }
        if k % width + 1 < width {
            visit(k + 1);
        }
        if k >= width {
            visit(k - width);
        }
        if k + width < width * width {
            visit(k + width);
        }
    }
    if water.contains(&true) {
        Water::Closed
    } else {
        Water::Partial
    }
}

// Count wet fine-cell pairs across the actual shared side, including
// rotated cube seams. A coastal cell with water elsewhere is insufficient.
fn opening(grid: &CubeSphere, relief: &Relief<'_>, cell: u32, side: usize) -> f64 {
    let fine = relief.fine;
    let s = fine.n / grid.n;
    let (face, i, j) = grid.decode(cell);
    let open = (0..s)
        .filter(|&t| {
            let (x, y) = match side {
                0 => (s - 1, t),
                1 => (t, s - 1),
                2 => (0, t),
                _ => (t, 0),
            };
            let a = fine.id(face, i * s + x, j * s + y);
            wet(relief, a) && wet(relief, fine.edge_neighbors(a)[side])
        })
        .count();
    f64::from(open as u32) / f64::from(s)
}

struct Edge {
    a: u32,
    b: u32,
    outward_m: [f64; 3],
}

pub(super) struct Coast {
    links: Vec<Edge>,
    sides: Arc<[[u16; 4]]>,
    cell_size_m: f64,
}

impl Coast {
    pub(super) fn new(
        grid: &CubeSphere,
        relief: Option<&Relief<'_>>,
        land: &[CoarseLand],
        edges: &[HeatEdges],
    ) -> Self {
        let water: Vec<_> = land
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.land_frac >= 1.0 || c.max_ice_m <= 0.0 {
                    Water::Closed
                } else {
                    relief.map_or(Water::Open, |r| footprint(grid, r, i as u32))
                }
            })
            .collect();
        let mut links =
            Vec::with_capacity(2 * water.iter().filter(|&&w| w != Water::Closed).count());
        let mut sides = vec![[0; 4]; land.len()];
        let boundary: Vec<_> = (0..=grid.n)
            .map(|x| ((f64::from(x) / f64::from(grid.n) - 0.5) * FRAC_PI_2).tan())
            .collect();
        for (a, e) in edges.iter().enumerate() {
            if water[a] == Water::Closed {
                continue;
            }
            let (face, i, j) = grid.decode(a as u32);
            let [normal, u, v] = FACE_BASIS[face as usize];
            let corner = |x: usize, y: usize| {
                normalize(std::array::from_fn(|k| {
                    normal[k] + u[k] * boundary[i as usize + x] + v[k] * boundary[j as usize + y]
                }))
            };
            // Counterclockwise, starting at SE. The centre-to-centre
            // direction is generally *not* normal to a cubed-sphere edge.
            let corners = [corner(1, 0), corner(1, 1), corner(0, 1), corner(0, 0)];
            for (side_a, &id) in e.neighbors.iter().enumerate() {
                let b = id as usize;
                if a >= b || water[b] == Water::Closed {
                    continue;
                }
                let wet = match relief {
                    Some(r) if water[a] == Water::Partial || water[b] == Water::Partial => {
                        opening(grid, r, a as u32, side_a)
                    }
                    _ => 1.0,
                };
                if wet == 0.0 {
                    continue;
                }
                let n = cross(corners[(side_a + 1) % 4], corners[side_a]);
                let sine = norm(n);
                let width = grid.radius_m * sine.asin() * wet;
                let side_b = edges[b]
                    .neighbors
                    .iter()
                    .position(|&c| c as usize == a)
                    .unwrap();
                // Slot zero is the closed boundary. Both endpoints read
                // the same signed flow, positive from the lower ID.
                // At most 2 * 6 * 64² = 49,152 undirected edges.
                let slot = u16::try_from(links.len() + 1).expect("climate grid edge count");
                sides[a][side_a] = slot;
                sides[b][side_b] = slot;
                links.push(Edge {
                    a: a as u32,
                    b: id,
                    outward_m: n.map(|x| x * (width / sine)),
                });
            }
        }
        Self {
            links,
            sides: sides.into(),
            cell_size_m: grid.cell_size_m(),
        }
    }

    /// One signed swept area (m²/s) per connected edge and month.
    pub(super) fn plan(
        &self,
        geo: &[Geo],
        rotation_hours: f64,
        wind: impl Fn(usize) -> [f64; 3],
    ) -> Plan {
        let speed: Vec<_> = geo
            .iter()
            .enumerate()
            .map(|(i, g)| velocity(g.pos, wind(i), rotation_hours))
            .collect();
        let mut flow = Vec::with_capacity(1 + self.links.len());
        flow.push(0.0);
        for e in &self.links {
            let (a, b) = (e.a as usize, e.b as usize);
            let sum = std::array::from_fn(|k| speed[a][k] + speed[b][k]);
            flow.push((0.5 * dot3(e.outward_m, sum)) as f32);
        }
        Plan {
            flow,
            sides: self.sides.clone(),
            cell_size_m: self.cell_size_m,
        }
    }
}

pub(super) struct Plan {
    sides: Arc<[[u16; 4]]>,
    flow: Vec<f32>,
    cell_size_m: f64,
}

impl Plan {
    #[inline]
    fn rates(&self, i: usize, neighbors: &[u32; 4]) -> [f64; 4] {
        let slots = self.sides[i];
        std::array::from_fn(|k| {
            let signed = self.flow[slots[k] as usize];
            f64::from(if i < neighbors[k] as usize {
                signed
            } else {
                -signed
            })
            .max(0.0)
        })
    }
}

#[derive(Default)]
pub(super) struct Transport {
    active: Vec<usize>,
}

// Only floating ice is available even if a long step sweeps the
// entire cell. Reserve likely melt for the energy solve, so an import
// cannot immediately cross a warm sea without a chance to melt.
#[inline]
fn mobile(h: f64, cover: f64, air: f64, dt: f64) -> f64 {
    (h - sea_ice::potential_melt(air, cover, dt)).max(0.0) * (1.0 - cover)
}

impl Transport {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance(
        &mut self,
        plan: &Plan,
        duration: f64,
        area: &[f64],
        temperature: &[f64],
        land: &[CoarseLand],
        cover: &mut [f64],
        scratch: &mut StepScratch,
    ) -> f64 {
        // Resolve 4 m/s free drift at the nominal cell width. On long
        // orbits the swept-area bound still applies at the work limit.
        let steps = (duration * 0.08 / plan.cell_size_m).ceil().clamp(1.0, 8.0) as u32;
        let dt = duration / f64::from(steps);
        let h = &mut scratch.thickness_m;
        self.active.clear();
        for (block, chunk) in h.chunks(32).enumerate() {
            if chunk.iter().any(|&v| v > 0.0) {
                self.active.extend(
                    chunk
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &v)| (v > 0.0).then_some(32 * block + i)),
                );
            }
        }
        if self.active.is_empty() {
            return 0.0;
        }

        // Both heat buffers are dead until step_temperature. Accumulate
        // a pair of totals per cell instead of retaining every transfer.
        let incoming = &mut scratch.response;
        let outgoing = &mut scratch.provisional;
        incoming.fill(0.0);
        let mut gross = 0.0;
        for _ in 0..steps {
            let donors = self.active.len();
            let mut constrained = false;
            for index in 0..donors {
                let i = self.active[index];
                outgoing[i] = 0.0;
                let depth = mobile(h[i], cover[i], temperature[i], dt);
                if depth <= 0.0 {
                    continue;
                }
                let neighbors = &scratch.edges[i].neighbors;
                let rates = plan.rates(i, neighbors);
                let sum = rates.iter().sum::<f64>();
                if sum <= 0.0 {
                    continue;
                }
                let factor = depth * dt.min(area[i] / sum);
                let mut export = 0.0;
                for (&rate, &id) in rates.iter().zip(neighbors) {
                    if rate <= 0.0 {
                        continue;
                    }
                    let j = id as usize;
                    let volume = factor * rate * (1.0 - cover[j]);
                    if volume <= 0.0 {
                        continue;
                    }
                    if incoming[j] == 0.0 && h[j] == 0.0 {
                        self.active.push(j);
                        outgoing[j] = 0.0;
                    }
                    export += volume;
                    incoming[j] += volume;
                    constrained |= incoming[j] > (land[j].max_ice_m - h[j]) * area[j];
                }
                outgoing[i] = export;
            }

            // Usually all volumes fit. For a shallow receiver apportion
            // the room by offer, leaving the excess with each donor.
            if constrained {
                for &j in &self.active {
                    let room = (land[j].max_ice_m - h[j]).max(0.0) * area[j];
                    if incoming[j] <= room {
                        continue;
                    }
                    let rejected = 1.0 - room / incoming[j];
                    for &id in &scratch.edges[j].neighbors {
                        let i = id as usize;
                        if h[i] <= 0.0 || outgoing[i] <= 0.0 {
                            continue;
                        }
                        let neighbors = &scratch.edges[i].neighbors;
                        let rates = plan.rates(i, neighbors);
                        let k = neighbors.iter().position(|&n| n as usize == j).unwrap();
                        if rates[k] <= 0.0 {
                            continue;
                        }
                        let depth = mobile(h[i], cover[i], temperature[i], dt);
                        let factor = depth * dt.min(area[i] / rates.iter().sum::<f64>());
                        outgoing[i] -= rejected * (factor * rates[k] * (1.0 - cover[j]));
                    }
                    incoming[j] = room;
                }
            }
            // Apply simultaneously. Only a later substep can export new ice.
            self.active.retain(|&i| {
                gross += incoming[i];
                h[i] = (h[i] + (incoming[i] - outgoing[i]) / area[i]).clamp(0.0, land[i].max_ice_m);
                incoming[i] = 0.0;
                cover[i] = sea_ice::cover(h[i], land[i].max_ice_m);
                h[i] > 0.0
            });
        }
        gross
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{aggregate, band_geo, build_geo};

    #[test]
    fn drag_turns_with_hemisphere_and_rotation() {
        let wind = [0.0, 5.0, 0.0];
        let equator = [1.0, 0.0, 0.0];
        assert_eq!(velocity(equator, wind, 2.0), [0.0, 0.1, 0.0]);
        for sign in [-1.0, 1.0] {
            let pos = normalize([1.0, 0.0, sign]);
            let slow = velocity(pos, wind, 2400.0);
            let fast = velocity(pos, wind, 2.0);
            assert!(dot3(pos, fast).abs() < 1e-14);
            assert!(fast[2] * sign < 0.0 && fast[1] > 0.0);
            assert!(norm(fast) < norm(slow) && slow[1] > 0.099);
            assert_eq!(velocity(pos, [0.0; 3], 24.0), [0.0; 3]);
        }
    }

    #[test]
    fn a_channel_must_be_wet_on_both_sides_and_connected_inside_the_cell() {
        let grid = CubeSphere::new(8, 6e6).unwrap();
        let fine = CubeSphere::new(32, 6e6).unwrap();
        let mut ocean = vec![0; fine.cell_count()];
        let elevation = vec![-10.0; fine.cell_count()];
        let a = grid.id(0, 7, 7);
        let b = grid.edge_neighbors(a)[1];
        let p = fine.id(0, 29, 31);
        let q = fine.edge_neighbors(p)[1];
        let other = fine.edge_neighbors(fine.id(0, 30, 31))[1];
        let width = |ocean: &[u8]| {
            let r = Relief {
                fine: &fine,
                elevation: &elevation,
                ocean,
            };
            let land = aggregate(&fine, &elevation, ocean, &grid).unwrap();
            let geo = build_geo(&grid);
            let edges: Vec<_> = (0..geo.len())
                .map(|i| HeatEdges::new(&grid, &geo, i))
                .collect();
            let coast = Coast::new(&grid, Some(&r), &land, &edges);
            coast
                .links
                .iter()
                .find(|e| e.a == a && e.b == b)
                .map_or(0.0, |e| norm(e.outward_m))
        };
        ocean[p as usize] = 1;
        ocean[other as usize] = 1;
        assert_eq!(width(&ocean), 0.0);
        ocean[q as usize] = 1;
        let channel = width(&ocean);
        assert!(channel > 0.0);
        ocean[fine.id(0, 29, 28) as usize] = 1;
        assert_eq!(width(&ocean), 0.0);
        ocean.fill(1);
        assert!((width(&ocean) / channel - 4.0).abs() < 1e-12);
    }

    fn water() -> CoarseLand {
        CoarseLand {
            land_frac: 0.0,
            elev_mean: 0.0,
            elev_barrier: 0.0,
            max_ice_m: 100.0,
        }
    }

    #[test]
    fn seam_export_reverses_with_wind_and_charges_only_local_melt() {
        let grid = CubeSphere::new(8, 6e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let i = grid.id(0, 7, 4) as usize;
        let j = grid.edge_neighbors(i as u32)[0] as usize;
        let mut land = vec![
            CoarseLand {
                land_frac: 1.0,
                max_ice_m: 0.0,
                ..water()
            };
            n
        ];
        // Even a stale depth on a dry cell must not open a route
        // with zero receiving area.
        let dry = grid.edge_neighbors(i as u32)[2] as usize;
        land[dry].max_ice_m = 100.0;
        land[i] = water();
        land[j] = CoarseLand {
            land_frac: 0.75,
            ..water()
        };
        let bands = band_geo(&geo, &land);
        let area = &bands.ocean_by_cell;
        let mut scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let coast = Coast::new(&grid, None, &land, &scratch.edges);
        assert_eq!(coast.links.len(), 1);
        let mut ice = vec![0.0; n];
        let mut transport = Transport::default();
        for u in [-4.0, 0.0, 4.0] {
            let plan = coast.plan(&geo, 24.0, |k| geo[k].east.map(|x| x * u));
            scratch.thickness_m[i] = 0.25;
            ice[i] = sea_ice::cover(0.25, 100.0);
            let dt = 1e6;
            let moved = transport.advance(
                &plan,
                dt,
                area,
                &vec![-5.0; n],
                &land,
                &mut ice,
                &mut scratch,
            );
            assert_eq!(moved > 0.0, u > 0.0);
            let h = &mut scratch.thickness_m;
            assert!(((0.25 - h[i]) * area[i] - moved).abs() < 1e-4);
            assert!((h[j] * area[j] - moved).abs() < 1e-4);
            assert_eq!(ice[j], sea_ice::cover(h[j], 100.0));
            if moved > 0.0 {
                let before = h[j];
                let air = sea_ice::advance(&mut h[j], 5.0, 0.25, 25.0, dt, 0.0, 100.0);
                assert!(air < 5.0 && h[j] < before);
                let cooling = (5.0 - air) * 25.0 * dt;
                let latent = 0.25 * (before - h[j]) * 910.0 * 334_000.0;
                assert!((cooling - latent).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn converging_flows_share_shelf_capacity_and_grounded_ice_stays_put() {
        let grid = CubeSphere::new(8, 1e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let j = grid.id(0, 4, 4) as usize;
        let mut land = vec![water(); n];
        land[j].max_ice_m = 0.01;
        let bands = band_geo(&geo, &land);
        let area = &bands.ocean_by_cell;
        let mut scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let mut ice = vec![0.0; n];
        let coast = Coast::new(&grid, None, &land, &scratch.edges);
        let mut plan = coast.plan(&geo, 24.0, |_| [0.0; 3]);
        let donors = scratch.edges[j].neighbors.map(|id| id as usize);
        for &i in &donors {
            let side = scratch.edges[i]
                .neighbors
                .iter()
                .position(|&id| id as usize == j)
                .unwrap();
            plan.flow[plan.sides[i][side] as usize] = if i < j { 1e5 } else { -1e5 };
            scratch.thickness_m[i] = 0.5;
            ice[i] = 0.5;
        }
        let mut transport = Transport::default();
        let moved = transport.advance(
            &plan,
            1e9,
            area,
            &vec![-5.0; n],
            &land,
            &mut ice,
            &mut scratch,
        );
        let capacity = area[j] * 0.01;
        assert!((moved / capacity - 1.0).abs() < 1e-12);
        // Every donor reached the swept-area limit. Equal depths
        // therefore offer volumes proportional to wet area.
        let source_area = donors.iter().map(|&i| area[i]).sum::<f64>();
        for i in donors {
            let lost = area[i] * (0.5 - scratch.thickness_m[i]);
            assert!((lost / capacity - area[i] / source_area).abs() < 1e-12);
        }
        assert_eq!(ice[j], 1.0);
        for flow in &mut plan.flow {
            *flow = -*flow;
        }
        assert_eq!(
            transport.advance(
                &plan,
                1e9,
                area,
                &vec![-5.0; n],
                &land,
                &mut ice,
                &mut scratch
            ),
            0.0
        );
    }

    #[test]
    fn warm_water_holds_imports_for_melt_before_the_next_crossing() {
        let grid = CubeSphere::new(8, 1e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let i = grid.id(0, 2, 3) as usize;
        let j = i + 1;
        let k = j + 1;
        let mut land = vec![
            CoarseLand {
                land_frac: 1.0,
                max_ice_m: 0.0,
                ..water()
            };
            n
        ];
        land[i..=k].fill(water());
        let bands = band_geo(&geo, &land);
        let area = &bands.ocean_by_cell;
        let mut scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let coast = Coast::new(&grid, None, &land, &scratch.edges);
        let plan = coast.plan(&geo, 24.0, |c| geo[c].east.map(|v| 6.0 * v));
        let mut transport = Transport::default();
        let mut t = vec![-10.0; n];
        let initial = 0.1 * area[i];
        for warm in [false, true] {
            scratch.thickness_m.fill(0.0);
            scratch.thickness_m[i] = 0.1;
            let mut ice = vec![0.0; n];
            ice[i] = sea_ice::cover(0.1, 100.0);
            if warm {
                t[j] = 15.0;
            }
            transport.advance(&plan, 1e8, area, &t, &land, &mut ice, &mut scratch);
            let h = &scratch.thickness_m;
            assert!(h[j] > 0.0);
            assert_eq!(h[k] == 0.0, warm);
            let total = (i..=k).map(|c| h[c] * area[c]).sum::<f64>();
            assert!((total / initial - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn sweep_limit_preserves_pack_resistance_and_scales_with_radius() {
        // Only one open edge. At fixed speed an unsaturated step covers
        // half the fraction on a planet twice the radius.
        let export = |radius, dt, depth| {
            let grid = CubeSphere::new(8, radius).unwrap();
            let geo = build_geo(&grid);
            let n = geo.len();
            let i = grid.id(0, 3, 4) as usize;
            let mut land = vec![
                CoarseLand {
                    land_frac: 1.0,
                    max_ice_m: 0.0,
                    ..water()
                };
                n
            ];
            land[i] = CoarseLand {
                max_ice_m: 1.0,
                ..water()
            };
            land[i + 1] = water();
            let bands = band_geo(&geo, &land);
            let area = &bands.ocean_by_cell;
            let t = vec![-5.0; n];
            let mut scratch = StepScratch::new(&grid, &geo, &bands, &t);
            let coast = Coast::new(&grid, None, &land, &scratch.edges);
            let plan = coast.plan(&geo, 24.0, |c| geo[c].east.map(|v| 8.0 * v));
            scratch.thickness_m[i] = depth;
            let mut cover = vec![0.0; n];
            cover[i] = sea_ice::cover(depth, 1.0);
            let moved =
                Transport::default().advance(&plan, dt, area, &t, &land, &mut cover, &mut scratch);
            moved / (depth * area[i])
        };
        let small = export(1e6, 1e5, 0.1);
        assert!(small > 0.0);
        assert!((small - 2.0 * export(2e6, 1e5, 0.1)).abs() < 1e-12);
        assert!((small * 2.0 - export(1e6, 2e5, 0.1)).abs() < 1e-12);
        // A single saturated sweep can only export the mobile fraction.
        assert!((export(1e6, 2e6, 0.99) - 0.01).abs() < 1e-12);
        assert_eq!(export(1e6, 2e6, 1.0), 0.0);
    }

    #[test]
    fn long_steps_conserve_solid_volume_across_multiple_cells() {
        let grid = CubeSphere::new(8, 1e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let land = vec![water(); n];
        let bands = band_geo(&geo, &land);
        let area = &bands.ocean_by_cell;
        let mut scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let coast = Coast::new(&grid, None, &land, &scratch.edges);
        let plan = coast.plan(&geo, 2400.0, |k| geo[k].east.map(|x| 8.0 * x));
        let i = grid.id(0, 7, 4) as usize;
        scratch.thickness_m[i] = 0.25;
        let mut ice = vec![0.0; n];
        ice[i] = sea_ice::cover(0.25, 100.0);
        let initial = 0.25 * area[i];
        let mut transport = Transport::default();
        let moved = transport.advance(
            &plan,
            1e9,
            area,
            &vec![-5.0; n],
            &land,
            &mut ice,
            &mut scratch,
        );
        assert!(moved > initial && moved <= 8.0 * initial);
        let mut total = 0.0;
        for (k, &h) in scratch.thickness_m.iter().enumerate() {
            assert!((0.0..=100.0).contains(&h));
            assert_eq!(ice[k], sea_ice::cover(h, 100.0));
            total += h * area[k];
        }
        assert!((total / initial - 1.0).abs() < 1e-12);
    }
}
