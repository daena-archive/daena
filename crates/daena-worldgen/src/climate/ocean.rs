//! Wind-driven upper-ocean circulation and the coast shared with ice drift.

use super::{cross, dot3, norm, normalize, sea_ice, CoarseLand, Geo, HeatEdges, Relief};
use crate::grid::{CubeSphere, FACE_BASIS};
use crate::WorldError;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

#[cfg(test)]
mod dynamics;
mod solver;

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

// Visit wet fine-cell pairs across the actual shared side, including
// rotated cube seams. A coastal cell with water elsewhere is insufficient.
fn wet_pairs<'a>(
    grid: &CubeSphere,
    relief: &'a Relief<'_>,
    cell: u32,
    side: usize,
) -> impl Iterator<Item = (u32, u32)> + 'a {
    let fine = relief.fine;
    let s = fine.n / grid.n;
    let (face, i, j) = grid.decode(cell);
    (0..s).filter_map(move |t| {
        let (x, y) = match side {
            0 => (s - 1, t),
            1 => (t, s - 1),
            2 => (0, t),
            _ => (t, 0),
        };
        let a = fine.id(face, i * s + x, j * s + y);
        if !wet(relief, a) {
            return None;
        }
        let b = fine.edge_neighbors(a)[side];
        wet(relief, b).then_some((a, b))
    })
}

fn opening(grid: &CubeSphere, relief: &Relief<'_>, cell: u32, side: usize) -> f64 {
    let count = wet_pairs(grid, relief, cell, side).count();
    f64::from(count as u32) / f64::from(relief.fine.n / grid.n)
}

pub(super) struct Edge {
    pub(super) a: u32,
    pub(super) b: u32,
    pub(super) outward_m: [f64; 3],
}

pub(super) struct Coast {
    pub(super) air: crate::Atmosphere,
    pub(super) sea: crate::OceanProperties,
    pub(super) links: Vec<Edge>,
    pub(super) sides: Arc<[[u16; 4]]>,
    pub(super) cell_size_m: f64,
}

impl Coast {
    // Multiply the tangent wind by this factor to get stress divided
    // by seawater density, before dividing by the moving layer depth.
    fn stress_scale(&self, wind: [f64; 3], cover: f32) -> f64 {
        let drag = WIND_STRESS * self.air.pressure_ratio() / self.sea.density_kg_m3;
        drag * norm(wind) * (1. - f64::from(cover))
    }

    pub(super) fn new(
        grid: &CubeSphere,
        relief: Option<&Relief<'_>>,
        land: &[CoarseLand],
        edges: &[HeatEdges],
        planet: &crate::PlanetSettings,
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
            air: planet.atmosphere(grid.radius_m),
            sea: planet.ocean_properties(),
            links,
            sides: sides.into(),
            cell_size_m: grid.cell_size_m(),
        }
    }
}

// Reference mixed-layer depth for heat storage and transport. Limit the
// moving column to the shallower side of each sill.
pub(super) const LAYER_M: f64 = 50.0;
/// Effective linear momentum loss (s⁻¹) over three days.
const DRAG: f64 = 1.0 / (3.0 * 86400.0);
/// Reference air density times surface drag coefficient.
const WIND_STRESS: f64 = 1.2 * 0.0013;

// A streamfunction lives at the ends of the shared edges. Identify
// corners on adjacent faces in reverse order, and both ends of a
// blocked side with each other (constant streamfunction along shore).
// Never identify corners *across* a blocked side.
struct Groups(Vec<u32>);

impl Groups {
    fn new(n: usize) -> Self {
        Self((0..n as u32).collect())
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] as usize != i {
            self.0[i] = self.0[self.0[i] as usize];
            i = self.0[i] as usize;
        }
        i
    }

    fn join(&mut self, i: usize, j: usize) {
        let a = self.root(i);
        let b = self.root(j);
        self.0[a.max(b)] = a.min(b) as u32;
    }
}

struct Face {
    limit: f32,
    start: u16,
    end: u16,
    depth: f64,
    width: f64,
}

struct Neighbor {
    vertex: u16,
    weight: f64,
    limit: f32,
}

pub(super) enum Transport {
    Erosion,
    Published,
}

pub(super) struct Basin {
    faces: Vec<Face>,
    rows: Vec<solver::Row>,
    neighbors: Vec<Neighbor>,
    inverse: Vec<f64>,
    groups: usize,
    relaxation: f64,
    resolution: u32,
    radius_m: f64,
    velocity_axes: Vec<[[f32; 2]; 2]>,
    corners: Arc<[[u16; 4]]>,
    vertex_basin: Vec<u16>,
}

// Opposite face normals interpolate to the normal at the cell centre.
// On a cube sphere the two coordinate normals are not orthogonal. Invert
// their projections instead of adding them as if they were a unit basis.
fn velocity_axes([face, u, v]: [[f64; 3]; 3], g: &Geo) -> [[f32; 2]; 2] {
    let normal = |axis: [f64; 3]| {
        let x = dot3(g.pos, axis) / dot3(g.pos, face);
        normalize(std::array::from_fn(|k| axis[k] - x * face[k]))
    };
    let (a, b) = (normal(u), normal(v));
    let (ae, an) = (dot3(a, g.east), dot3(a, g.north));
    let (be, bn) = (dot3(b, g.east), dot3(b, g.north));
    let det = ae * bn - an * be;
    [
        [(bn / det) as f32, (-an / det) as f32],
        [(-be / det) as f32, (ae / det) as f32],
    ]
}

fn ends(i: usize, k: usize) -> (usize, usize) {
    (4 * i + k, 4 * i + (k + 1) % 4)
}

impl Basin {
    /// Background mixing follows the same open faces as the current.
    /// A single isolated wet cell has no neighbour to exchange with.
    pub(super) fn component(&self, coast: &Coast, i: usize) -> u32 {
        if coast.sides[i] == [0; 4] {
            super::NONE
        } else {
            u32::from(self.vertex_basin[self.corners[i][0] as usize])
        }
    }

    pub(super) fn new(
        coast: &Coast,
        grid: &CubeSphere,
        geo: &[Geo],
        land: &[CoarseLand],
        edges: &[HeatEdges],
        rotation_hours: f64,
    ) -> Self {
        let n = geo.len();
        // Every vertex touches at least two open edge ends, counting a
        // collapsed edge twice. Thus at most 2 * 6 * 64² fit in u16.
        assert!(grid.n <= 64);
        let mut corners = Groups::new(4 * n);
        let mut basins = Groups::new(n);
        let mut slots = vec![(0u32, 0u32); coast.links.len()];
        for (i, edge) in edges.iter().enumerate() {
            for (k, &id) in edge.neighbors.iter().enumerate() {
                let j = id as usize;
                let slot = coast.sides[i][k] as usize;
                let (p, q) = ends(i, k);
                if slot == 0 {
                    corners.join(p, q);
                } else if i < j {
                    let back = coast.sides[j]
                        .iter()
                        .position(|&s| s as usize == slot)
                        .unwrap();
                    let (r, s) = ends(j, back);
                    corners.join(p, s);
                    corners.join(q, r);
                    basins.join(i, j);
                    slots[slot - 1] = (p as u32, q as u32);
                }
            }
        }
        let mut ids = vec![u16::MAX; 4 * n];
        let mut count = 0;
        let mut vertex = |c| {
            let node = &mut ids[corners.root(c)];
            if *node == u16::MAX {
                *node = count;
                count += 1;
            }
            *node
        };
        let mut faces: Vec<_> = coast
            .links
            .iter()
            .zip(slots)
            .map(|(e, (p, q))| {
                let (a, b) = (e.a as usize, e.b as usize);

                let depth = (land[a].max_ice_m.min(land[b].max_ice_m)
                    / sea_ice::limit_m(1.0, coast.sea))
                .min(LAYER_M);
                // Limit jets to 1 m/s, including the available wet
                // cross-section on narrow slivers. Round towards zero.
                let wet = |i: usize| geo[i].area * (1.0 - land[i].land_frac);
                let width = norm(e.outward_m);
                let limit = depth * width.min(wet(a).min(wet(b)) / coast.cell_size_m);
                Face {
                    limit: (limit as f32).next_down().max(0.),
                    start: vertex(p as usize),
                    end: vertex(q as usize),
                    depth,
                    width,
                }
            })
            .collect();
        // Reuse the corner numbering for all twelve heat plans. A cell
        // without an open side maps to four identical values (zero flow).
        let count = count as usize;
        let mut group_ids = vec![u16::MAX; n];
        let mut groups = 0;
        let mut vertex_basin = vec![0; count];
        let mut cell_corners = vec![[0; 4]; n];
        for (i, row) in cell_corners.iter_mut().enumerate() {
            for (k, slot) in row.iter_mut().enumerate() {
                let v = ids[corners.root(4 * i + k)];
                if v != u16::MAX {
                    let id = &mut group_ids[basins.root(i)];
                    if *id == u16::MAX {
                        *id = groups;
                        groups += 1;
                    }
                    vertex_basin[v as usize] = *id;
                    *slot = v;
                }
            }
        }
        drop((group_ids, ids, corners, basins));
        // Stommel balance integrated round each corner. Friction opposes
        // circulation. Upwind the beta term toward the west using the
        // actual difference in Coriolis parameter across each cell pair.
        let mut offsets = vec![0; count + 1];
        for f in &faces {
            if f.start != f.end {
                offsets[f.start as usize + 1] += 1;
                offsets[f.end as usize + 1] += 1;
            }
        }
        for i in 0..count {
            offsets[i + 1] += offsets[i];
        }
        let mut next = offsets[..count].to_vec();
        let mut neighbors: Vec<_> = (0..offsets[count])
            .map(|_| Neighbor {
                vertex: 0,
                weight: 0.0,
                limit: 0.0,
            })
            .collect();
        let mut inverse = vec![0.0; count];
        let twice_omega = 2.0 * TAU / (rotation_hours * 3600.0);
        for (f, e) in faces.iter().zip(&coast.links) {
            if f.start == f.end {
                continue;
            }
            let (a, b) = (e.a as usize, e.b as usize);
            let step_m = std::array::from_fn(|k| grid.radius_m * (geo[b].pos[k] - geo[a].pos[k]));
            let friction = DRAG * norm(step_m) / f.width * LAYER_M / f.depth;
            let df = twice_omega * (geo[b].pos[2] - geo[a].pos[2]);
            for (i, j, rate) in [(f.start, f.end, -df), (f.end, f.start, df)] {
                let i = i as usize;
                let weight = friction + rate.max(0.0);
                neighbors[next[i]] = Neighbor {
                    vertex: j,
                    weight,
                    limit: f.limit,
                };
                next[i] += 1;
                inverse[i] += weight;
            }
        }
        for v in &mut inverse {
            if *v > 0.0 {
                *v = 1.0 / *v;
            }
        }
        let (rows, neighbors) = solver::schedule(
            &mut faces,
            &offsets,
            &neighbors,
            &mut inverse,
            &mut vertex_basin,
            &mut cell_corners,
        );
        // High rotation or wide cells strengthen the asymmetric upwind
        // term relative to drag. Reduce over-relaxation on those grids.
        let ratio = twice_omega.abs() * FRAC_PI_2 / f64::from(grid.n) / DRAG;
        Self {
            faces,
            rows,
            neighbors,
            inverse,
            groups: groups as usize,
            resolution: grid.n,
            relaxation: 1.0 + 0.73 / ratio.max(1.0).sqrt(),
            radius_m: grid.radius_m,
            velocity_axes: geo
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let (face, _, _) = grid.decode(i as u32);
                    velocity_axes(FACE_BASIS[face as usize], g)
                })
                .collect(),
            corners: cell_corners.into(),
            vertex_basin,
        }
    }

    // Q = psi(end) - psi(start) in m³/s. Differences telescope around
    // every cell, even before relaxation has fully converged.
    fn forcing<'a>(
        &'a self,
        coast: &Coast,
        geo: &[Geo],
        wind: &[[f64; 3]],
        ice: &[f32],
    ) -> (Vec<f64>, std::borrow::Cow<'a, [f64]>) {
        let stress: Vec<_> = wind
            .iter()
            .zip(ice)
            .map(|(&w, &cover)| coast.stress_scale(w, cover))
            .collect();
        let mut rhs = vec![0.0; self.inverse.len()];
        for (e, f) in coast.links.iter().zip(&self.faces) {
            if f.start == f.end {
                continue;
            }
            let (a, b) = (e.a as usize, e.b as usize);
            let sum = std::array::from_fn(|k| wind[a][k] * stress[a] + wind[b][k] * stress[b]);
            let step = std::array::from_fn(|k| {
                self.radius_m * (geo[e.b as usize].pos[k] - geo[e.a as usize].pos[k])
            });
            let forcing = 0.5 * dot3(sum, step);
            rhs[f.start as usize] -= forcing;
            rhs[f.end as usize] += forcing;
        }
        // Each concurrent month can release its pressure-scaled stresses
        // before allocating the streamfunction and any grounded-ice mask.
        drop(stress);
        // Full cover in this thickness law means that the whole water
        // column has frozen. Hold all four corners at the same value,
        // even when neighboring water is strongly forced.
        let mut inverse = std::borrow::Cow::Borrowed(self.inverse.as_slice());
        if !rhs.is_empty() {
            for (i, &fraction) in ice.iter().enumerate() {
                if fraction >= 1.0 && coast.sides[i] != [0; 4] {
                    for &c in &self.corners[i] {
                        inverse.to_mut()[c as usize] = 0.0;
                    }
                }
            }
        }
        (rhs, inverse)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn month(
        &self,
        coast: &Coast,
        geo: &[Geo],
        wind: &[[f64; 3]],
        ice: &[f32],
        area: &[f64],
        dt: f64,
        velocity: &mut [[f32; 2]],
        transport: Transport,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<(Heat, Vec<f64>), WorldError> {
        let (rhs, inverse) = self.forcing(coast, geo, wind, ice);
        let mut psi = match transport {
            Transport::Erosion => self.erosion_estimate(&rhs, &inverse, cancelled)?,
            Transport::Published => self.solve(&rhs, &inverse, cancelled)?,
        };
        drop((rhs, inverse));

        let capacity = coast.sea.volumetric_heat_j_m3_k();
        let mut contours: Vec<_> = (0..self.groups).map(|_| Contours::new(capacity)).collect();
        for (&x, &group) in psi.iter().zip(&self.vertex_basin) {
            let c = &mut contours[group as usize];
            c.low = c.low.min(x);
            c.high = c.high.max(x);
        }
        // Even under a fully insulated pack, the current and zonal exchange
        // together cannot use more than the incoming heat storage.
        let budget = super::pack_capacity(coast.air) / dt - super::ocean_zonal(dt, coast.air);
        for (i, sides) in coast.sides.iter().enumerate() {
            let mut total = 0.0;
            let mut normal = [0.0; 4];
            for (speed, &slot) in normal.iter_mut().zip(sides) {
                if slot == 0 {
                    continue;
                }
                let l = slot as usize - 1;
                let f = &self.faces[l];
                let e = &coast.links[l];
                let q = psi[f.end as usize] - psi[f.start as usize];
                let inflow = if e.a as usize == i { -q } else { q };
                *speed = -inflow / (f.depth * f.width);
                if inflow > 0.0 {
                    total += inflow;
                }
            }
            let a = 0.5 * (normal[0] - normal[2]);
            let b = 0.5 * (normal[1] - normal[3]);
            velocity[i] =
                self.velocity_axes[i].map(|[x, y]| (a * f64::from(x) + b * f64::from(y)) as f32);
            if total * capacity > budget * area[i] {
                let corners = self.corners[i];
                let group = self.vertex_basin[corners[0] as usize] as usize;
                let values = corners.map(|v| psi[v as usize]);
                let low = values.into_iter().fold(f64::INFINITY, f64::min);
                let high = values.into_iter().fold(f64::NEG_INFINITY, f64::max);
                contours[group].limit(low, high, budget * area[i] / total);
            }
        }
        for c in &mut contours {
            c.integrate();
        }
        let flux = self
            .faces
            .iter()
            .map(|f| (psi[f.end as usize] - psi[f.start as usize]) / f.depth)
            .collect();
        for (x, &group) in psi.iter_mut().zip(&self.vertex_basin) {
            *x = contours[group as usize].at(*x);
        }

        Ok((
            Heat {
                freezing_c: coast.sea.freezing_c,
                corners: self.corners.clone(),
                psi,
            },
            flux,
        ))
    }
}

// Equal streamfunction intervals carry equal amounts of water. Limit
// the heat carried by the streamlines crossing a fast cell, leaving
// other ranges in the same basin free to transport at the full rate.
// Use a monotone piecewise-linear transform so every edge keeps its
// direction and the corner differences still telescope. Disconnected
// loops sharing a contour range can share a bound within one basin.
struct Contours {
    capacity: f64,
    low: f64,
    high: f64,
    // Allocate only for basins with constrained flow. Tiny isolated
    // patches and still water require no contour table.
    slope: Vec<f64>,
}

impl Contours {
    fn new(capacity: f64) -> Self {
        Self {
            capacity,
            low: f64::INFINITY,
            high: f64::NEG_INFINITY,
            slope: Vec::new(),
        }
    }

    fn coordinate(&self, x: f64) -> f64 {
        if self.low == self.high {
            return 0.0;
        }
        (x - self.low) * self.slope.len() as f64 / (self.high - self.low)
    }

    fn limit(&mut self, low: f64, high: f64, cap: f64) {
        if self.slope.is_empty() {
            self.slope.resize(64, self.capacity);
        }
        let start = (self.coordinate(low) as usize).min(self.slope.len() - 1);
        let end = (self.coordinate(high).ceil() as usize).clamp(start + 1, self.slope.len());
        for slope in &mut self.slope[start..end] {
            *slope = slope.min(cap);
        }
    }

    // Replace slopes with cumulative heat transport at bin ends.
    fn integrate(&mut self) {
        if self.slope.is_empty() {
            return;
        }
        let width = (self.high - self.low) / self.slope.len() as f64;
        let mut sum = 0.0;
        for v in &mut self.slope {
            sum += *v * width;
            *v = sum;
        }
    }

    fn at(&self, x: f64) -> f64 {
        if self.slope.is_empty() {
            return x * self.capacity;
        }
        let pos = self.coordinate(x);
        let i = (pos as usize).min(self.slope.len() - 1);
        let left = if i == 0 { 0.0 } else { self.slope[i - 1] };
        left + (pos - i as f64) * (self.slope[i] - left)
    }
}

pub(super) struct Heat {
    freezing_c: f64,
    corners: Arc<[[u16; 4]]>,
    // Thermal transport streamfunction in W/K. Use shared f64 values
    // rather than rounding the incoming weights independently per cell.
    psi: Vec<f64>,
}

impl Heat {
    // Upwind tracer convergence per wet m². The air can fall below
    // freezing, but cannot advect supercooled liquid. Closed circuits
    // conserve heat because the incoming and outgoing rates sum equally.
    #[inline]
    pub(super) fn convergence(&self, i: usize, edge: &HeatEdges, t: &[f64], area: f64) -> f64 {
        let corners = self.corners[i];
        if area <= 0.0 || corners == [corners[0]; 4] {
            return 0.0;
        }
        let psi = corners.map(|v| self.psi[v as usize]);
        let here = t[i].max(self.freezing_c);
        let mut watts = 0.0;
        for (k, &j) in edge.neighbors.iter().enumerate() {
            let gain = (psi[k] - psi[(k + 1) % 4]).max(0.0);
            watts += gain * (t[j as usize].max(self.freezing_c) - here);
        }
        watts / area
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{band_geo, build_geo, ice_drift, StepScratch};

    fn water(depth: f64) -> CoarseLand {
        CoarseLand {
            land_frac: if depth > 0.0 { 0.0 } else { 1.0 },
            elev_min: 0.,
            cooling_k: 0.,
            ocean_heat: 0.,
            air_heat: 0.,
            elev_barrier: 0.0,
            max_ice_m: sea_ice::limit_m(depth, crate::PlanetSettings::default().ocean_properties()),
        }
    }

    #[test]
    fn overloaded_streamlines_do_not_throttle_the_whole_basin() {
        let full = 4_100_000.;
        let mut contours = Contours {
            low: -32.0,
            high: 32.0,
            ..Contours::new(full)
        };
        contours.limit(-2.0, 1.0, full * 0.25);
        contours.limit(-1.0, 0.5, full * 0.125);
        contours.integrate();
        for (x, fraction) in [(-3.0, 1.0), (-2.0, 0.25), (-1.0, 0.125), (1.0, 1.0)] {
            assert_eq!(contours.at(x + 1.0) - contours.at(x), full * fraction);
        }
    }

    #[test]
    fn face_normal_speeds_recover_the_tangent_velocity_near_each_cube_corner() {
        let grid = CubeSphere::new(16, 6e6).unwrap();
        let geo = build_geo(&grid);
        for (face, &[_, u, v]) in FACE_BASIS.iter().enumerate() {
            for (x, y) in [(0, 0), (0, 15), (15, 0), (15, 15)] {
                let g = &geo[grid.id(face as u32, x, y) as usize];
                let target: [f64; 3] = std::array::from_fn(|k| 0.4 * g.east[k] - 0.3 * g.north[k]);
                let component = |axis| dot3(target, normalize(cross(axis, g.pos)));
                let (a, b) = (component(v), -component(u));
                let [e, n] = velocity_axes(FACE_BASIS[face], g)
                    .map(|[i, j]| f64::from(i) * a + f64::from(j) * b);
                assert!((e - 0.4).abs() < 1e-7 && (n + 0.3).abs() < 1e-7);
            }
        }
    }

    #[test]
    fn wind_curl_drives_a_reversible_gyre_with_western_intensification() {
        let grid = CubeSphere::new(32, 6_371_000.0).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let mut land = vec![water(0.0); n];
        for i in 4..28 {
            for j in 6..26 {
                land[grid.id(0, i, j) as usize] = water(500.0);
            }
        }
        let bands = band_geo(&geo, &land);
        let scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let run = |hours, scale, density| {
            let coast = Coast::new(
                &grid,
                None,
                &land,
                &scratch.edges,
                &crate::PlanetSettings {
                    surface_pressure_pa: (density * f64::from(crate::DEFAULT_PRESSURE_PA)) as u32,
                    ..Default::default()
                },
            );
            let basin = Basin::new(&coast, &grid, &geo, &land, &scratch.edges, hours);
            let wind: Vec<_> = geo
                .iter()
                .map(|g| g.east.map(|v| v * scale * g.lat))
                .collect();
            let mut velocity = vec![[0.0; 2]; n];
            basin
                .month(
                    &coast,
                    &geo,
                    &wind,
                    &vec![0.0; n],
                    &bands.ocean_by_cell,
                    2.6e6,
                    &mut velocity,
                    Transport::Published,
                    &|| false,
                )
                .unwrap();
            velocity
        };
        let normal = run(24.0, 12.0, 1.);
        let reverse = run(24.0, -12.0, 1.);
        let slow = run(2400.0, 12.0, 1.);
        assert!(run(24.0, 0.0, 1.).iter().all(|&v| v == [0.0; 2]));
        for (v, dense) in normal.iter().zip(run(24., 12., 2.)) {
            assert_eq!(v.map(|x| 2. * x), dense);
        }
        for (a, b) in normal.iter().zip(&reverse) {
            assert_eq!(*a, [-b[0], -b[1]]);
        }
        let flow = |currents: &[[f32; 2]], i, j| currents[grid.id(0, i, j) as usize];
        let west = flow(&normal, 4, 16)[1];
        let east = flow(&normal, 27, 16)[1];
        assert!(west > 0.0 && east < 0.0 && west > -east, "{west} {east}");
        assert!(flow(&normal, 16, 25)[0] > 0.0 && flow(&normal, 16, 6)[0] < 0.0);
        let slow_contrast = flow(&slow, 4, 16)[1] + flow(&slow, 27, 16)[1];
        assert!(west + east > slow_contrast);
    }

    #[test]
    fn water_and_heat_balance_across_cube_seams_and_shallow_mixed_cells() {
        for (radius, hours, dt) in [(1e6, 2.0, 1e5), (2e7, 2400.0, 1e9)] {
            let grid = CubeSphere::new(16, radius).unwrap();
            let geo = build_geo(&grid);
            let n = geo.len();
            let mut land = vec![water(500.0); n];
            for l in land.iter_mut().step_by(11) {
                *l = water(0.5);
                l.land_frac = 0.8;
            }
            let bands = band_geo(&geo, &land);
            let area = &bands.ocean_by_cell;
            let wind: Vec<_> = geo.iter().map(|g| g.east.map(|v| v * 6.0)).collect();
            let t: Vec<_> = geo.iter().map(|g| 30.0 - 50.0 * g.pos[2].abs()).collect();
            let mut scratch = StepScratch::new(&grid, &geo, &bands, &t);
            let coast = Coast::new(
                &grid,
                None,
                &land,
                &scratch.edges,
                &crate::PlanetSettings::default(),
            );
            let basin = Basin::new(&coast, &grid, &geo, &land, &scratch.edges, hours);
            let mut velocity = vec![[0.0; 2]; n];
            let mut ice = vec![0.0; n];
            ice[0] = 1.0;
            let (heat, flow) = basin
                .month(
                    &coast,
                    &geo,
                    &wind,
                    &ice,
                    area,
                    dt,
                    &mut velocity,
                    Transport::Published,
                    &|| false,
                )
                .unwrap();
            assert_eq!(velocity[0], [0.0; 2]);
            let mut balance = vec![0.0_f64; n];
            let mut incoming = vec![0.0; n];
            let mut seams = 0.0;
            let mut total = 0.0_f64;
            for ((e, f), &q) in coast.links.iter().zip(&basin.faces).zip(&flow) {
                assert!(q.abs() <= f.width * (1.0 + 1e-10));
                let volume = q * f.depth;
                let watts_per_k = heat.psi[f.end as usize] - heat.psi[f.start as usize];
                assert!(watts_per_k * volume >= 0.0);
                assert!(
                    watts_per_k.abs()
                        <= volume.abs() * coast.sea.volumetric_heat_j_m3_k() * (1.0 + 1e-8) + 1e-2
                );
                incoming[e.a as usize] += (-watts_per_k).max(0.0);
                incoming[e.b as usize] += watts_per_k.max(0.0);
                balance[e.a as usize] -= volume;
                balance[e.b as usize] += volume;
                if grid.decode(e.a).0 != grid.decode(e.b).0 {
                    seams += volume.abs();
                }
                total = total.max(volume.abs());
            }
            for (i, gain) in incoming.into_iter().enumerate() {
                let storage = super::super::pack_capacity(coast.air) / dt;
                let exchange = gain / area[i] + super::super::ocean_zonal(dt, coast.air);
                assert!(exchange <= storage * (1.0 + 1e-10));
            }
            assert!(seams > 0.0);
            assert!(balance.iter().all(|x| x.abs() < total * 1e-12));
            let mut net = 0.0;
            let mut gross = 0.0;
            let uniform = vec![5.0; n];
            for (i, edge) in scratch.edges.iter().enumerate() {
                assert_eq!(heat.convergence(i, edge, &uniform, area[i]), 0.0);
                let w = area[i] * heat.convergence(i, edge, &t, area[i]);
                net += w;
                gross += w.abs();
            }
            assert!(gross > 0.0 && net.abs() < gross * 1e-12, "{net} / {gross}");

            // Remove direct wind drift. Water motion alone must carry
            // floating ice, while conserving its global volume.
            let plan = coast.seasonal_drift(&geo, hours, &mut vec![[0.0; 3]; n], &flow);
            let mut cover = vec![0.0; n];
            for (i, c) in cover.iter_mut().enumerate() {
                scratch.thickness_m[i] = 0.1;
                *c = sea_ice::cover(0.1, land[i].max_ice_m);
            }
            let moved = ice_drift::Transport::default().advance(
                &plan,
                dt,
                area,
                &vec![-10.0; n],
                &land,
                &mut cover,
                &mut scratch,
            );
            let expected = area.iter().sum::<f64>() * 0.1;
            let after = area
                .iter()
                .zip(&scratch.thickness_m)
                .map(|(a, h)| a * h)
                .sum::<f64>();
            assert!(moved > 0.0 && (after / expected - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn isolated_basins_and_dead_ends_exchange_no_water_or_heat() {
        let grid = CubeSphere::new(16, 6e6).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        let mut land = vec![water(0.0); n];
        let mut wind = vec![[0.0; 3]; n];
        for i in 1..15 {
            for j in 3..12 {
                let k = grid.id(0, i, j) as usize;
                if i != 8 {
                    land[k] = water(200.0);
                }
                if i < 8 {
                    wind[k] = geo[k].east.map(|x| x * 10.0 * geo[k].lat);
                }
            }
        }
        let inlet = grid.id(0, 4, 12) as usize;
        land[inlet] = water(200.0);
        let bands = band_geo(&geo, &land);
        let scratch = StepScratch::new(&grid, &geo, &bands, &vec![0.0; n]);
        let coast = Coast::new(
            &grid,
            None,
            &land,
            &scratch.edges,
            &crate::PlanetSettings::default(),
        );
        let basin = Basin::new(&coast, &grid, &geo, &land, &scratch.edges, 24.0);
        let mut velocity = vec![[0.0; 2]; n];
        let (heat, _) = basin
            .month(
                &coast,
                &geo,
                &wind,
                &vec![0.0; n],
                &bands.ocean_by_cell,
                2e6,
                &mut velocity,
                Transport::Published,
                &|| false,
            )
            .unwrap();
        let t: Vec<_> = (0..n).map(|i| (i % 19) as f64).collect();
        assert!(velocity.iter().any(|v| v[0].abs() > 1e-4));
        for (i, v) in velocity.iter().enumerate() {
            if grid.decode(i as u32).1 >= 8 || i == inlet || land[i].land_frac == 1.0 {
                assert_eq!(*v, [0.0; 2]);
                assert_eq!(
                    heat.convergence(i, &scratch.edges[i], &t, bands.ocean_by_cell[i]),
                    0.0
                );
            }
        }
    }
}
