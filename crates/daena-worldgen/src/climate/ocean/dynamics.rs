//! Single active layer over a resting interior. This is the reference
//! experiment for deciding whether transient currents can replace the
//! stationary solution. No prognostic fields enter accepted world data.
use super::{
    cross, dot3, norm, wet, wet_pairs, Coast, CubeSphere, Geo, Relief, WorldError, DRAG, LAYER_M,
};
use std::f64::consts::TAU;

mod study;
mod tests;

// Trial fractional density jump at the base of the moving layer.
// Salinity is uniform. The transported temperature is a passive tracer.
const DENSITY_CONTRAST: f64 = 0.002;

#[derive(Clone, Copy, Default)]
struct Column {
    h: f64,
    velocity: [f64; 3],
    temperature: f64,
}

#[derive(Clone, Copy, Default)]
struct Exchange {
    volume: f64,
    // m³ K relative to the tracer datum. Multiply by the volumetric
    // heat capacity for joules. Accumulate Q*T at each substep.
    heat: f64,
}

// Keep the centred tracer flux separate from the reconstruction correction.
// Time integrals allow the study to remove steady transport face by face.
#[derive(Clone, Copy, Default)]
struct Moments {
    centred_heat: f64,
    temperature_seconds: f64,
}

#[derive(Clone, Copy, Default)]
struct Increment {
    water: Exchange,
    momentum: [f64; 3],
}

struct Cell {
    area: f64,
    rest: f64,
    f: f64,
}

struct Passage {
    sill: f64,
    width: f64,
    normal: [f64; 3],
    // Neighbour behind each possible donor in its own cube face frame.
    upstream: [u32; 2],
}

#[derive(Clone, Copy, Debug)]
enum Tracer {
    Donor,
    Limited,
}

// Minmod reconstruction. The face value stays between the two cell
// values. At most half the upstream difference is exported in addition
// to the donor value. Since total outflow is below half a column per
// step, the remainder also stays within the old neighbourhood bounds.
fn limited_face(upstream: f64, donor: f64, receiver: f64) -> f64 {
    let back = donor - upstream;
    let ahead = receiver - donor;
    // Use only the part of the slope shared by both differences.
    let slope = back.min(ahead).max(0.) + back.max(ahead).min(0.);
    donor + 0.5 * slope
}

#[derive(Default)]
struct Budget {
    // Mechanical energy per unit density, integrated over the basin.
    wind_work: f64,
    friction: f64,
    grounding: f64,
    steps: usize,
}

struct Layer<'a> {
    coast: &'a Coast,
    geo: &'a [Geo],
    cells: Vec<Cell>,
    connected: Vec<usize>,
    tracer: Tracer,
    passages: Vec<Passage>,
    state: Vec<Column>,
    change: Vec<Increment>,
    // Indexed like Coast::links. Positive from a to b.
    through: Vec<Exchange>,
    // Only the channel diagnostic needs the covariance of flow and
    // temperature. The orbit replay needs just the conserved fluxes.
    moments: Vec<Moments>,
    stress: Vec<[f64; 3]>,
    gravity: f64,
    length: f64,
    rotation_limit: f64,
    budget: Budget,
}

impl<'a> Layer<'a> {
    fn new(
        grid: &CubeSphere,
        coast: &'a Coast,
        geo: &'a [Geo],
        relief: &Relief<'_>,
        hours: f64,
    ) -> Self {
        let twice_omega = 2. * TAU / (hours * 3600.);
        let scale = relief.fine.n / grid.n;
        let cells: Vec<_> = geo
            .iter()
            .enumerate()
            .map(|(i, g)| {
                // Clip before averaging. A deep trench cannot make up
                // for the missing mixed layer above a shallow shelf.
                let (face, x, y) = grid.decode(i as u32);
                let mut volume = 0.;
                let mut area = 0.;
                for row in y * scale..(y + 1) * scale {
                    for col in x * scale..(x + 1) * scale {
                        let id = relief.fine.id(face, col, row);
                        if wet(relief, id) {
                            let patch = relief.fine.area_m2(id);
                            let h = -f64::from(relief.elevation[id as usize]);
                            area += patch;
                            volume += patch * h.min(LAYER_M);
                        }
                    }
                }
                Cell {
                    area,
                    rest: if area > 0. { volume / area } else { 0. },
                    f: twice_omega * g.pos[2],
                }
            })
            .collect();
        let mut perimeter = vec![0.; geo.len()];
        let passages = coast
            .links
            .iter()
            .enumerate()
            .map(|(k, e)| {
                let (a, b) = (e.a as usize, e.b as usize);
                let span = norm(e.outward_m);
                // As in A, a thin coastal sliver cannot draw on the entire
                // cell's water. This also bounds the explicit crossing time.
                let width = span.min(cells[a].area.min(cells[b].area) / coast.cell_size_m);
                perimeter[a] += width;
                perimeter[b] += width;
                let side_of = |cell: usize| {
                    coast.sides[cell]
                        .iter()
                        .position(|&id| id as usize == k + 1)
                        .unwrap()
                };
                let behind = |cell: usize, side: usize| {
                    let slot = coast.sides[cell][(side + 2) % 4];
                    if slot == 0 {
                        return cell as u32;
                    }
                    let other = &coast.links[usize::from(slot) - 1];
                    if other.a as usize == cell {
                        other.b
                    } else {
                        other.a
                    }
                };
                let side = side_of(a);
                let mut total = 0.;
                let mut count = 0;
                for (i, j) in wet_pairs(grid, relief, e.a, side) {
                    let depth = -relief.elevation[i as usize].max(relief.elevation[j as usize]);
                    total += f64::from(depth).min(LAYER_M);
                    count += 1;
                }
                assert!(count > 0);
                let sill = total / f64::from(count);
                Passage {
                    sill,
                    width,
                    normal: e.outward_m.map(|x| x / span),
                    upstream: [behind(a, side), behind(b, side_of(b))],
                }
            })
            .collect();
        let connected: Vec<_> = (0..cells.len()).filter(|&i| perimeter[i] > 0.).collect();
        let length = connected
            .iter()
            .map(|&i| cells[i].area / perimeter[i])
            .fold(f64::INFINITY, f64::min);
        let state = cells
            .iter()
            .map(|c| Column {
                h: c.rest,
                ..Column::default()
            })
            .collect();
        Self {
            coast,
            geo,
            cells,
            connected,
            tracer: Tracer::Limited,
            passages,
            state,
            change: vec![Increment::default(); geo.len()],
            through: vec![Exchange::default(); coast.links.len()],
            moments: Vec::new(),
            stress: vec![[0.; 3]; geo.len()],
            gravity: coast.air.gravity_m_s2() * DENSITY_CONTRAST,
            length,
            rotation_limit: 1. / twice_omega.abs(),
            budget: Budget::default(),
        }
    }

    fn totals(&self) -> (Exchange, f64) {
        let mut water = Exchange::default();
        let mut energy = 0.;
        for (c, s) in self.cells.iter().zip(&self.state) {
            water.volume += c.area * s.h;
            water.heat += c.area * s.h * s.temperature;
            energy += 0.5
                * c.area
                * (s.h * dot3(s.velocity, s.velocity) + self.gravity * (s.h - c.rest).powi(2));
        }
        (water, energy)
    }

    // Hold the ice mask fixed during a sector. Grounding locks the
    // column in place without discarding its volume or tracer inventory.
    fn advance(
        &mut self,
        wind: &[[f64; 3]],
        ice: &[f32],
        duration: f64,
        refinement: u32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), WorldError> {
        assert!(refinement > 0 && duration.is_finite() && duration > 0.);
        if cancelled() {
            return Err(WorldError::Cancelled);
        }
        self.through.fill(Exchange::default());
        self.moments.fill(Moments::default());
        let mut speed = 0_f64;
        for &i in &self.connected {
            let s = &mut self.state[i];
            if ice[i] >= 1. {
                self.budget.grounding +=
                    0.5 * self.cells[i].area * s.h * dot3(s.velocity, s.velocity);
                s.velocity = [0.; 3];
            }
            let scale = self.coast.stress_scale(wind[i], ice[i]);
            self.stress[i] = wind[i].map(|v| v * scale);
            speed = speed.max(norm(s.velocity));
        }
        let wave = (self.gravity * LAYER_M).sqrt();
        let mut left = duration;
        while left > 0. {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            // Bound all outgoing faces together. Face depth never exceeds
            // donor thickness and the diffusive speed is at most wave/2.
            let dt = (0.45 * self.length / (speed + wave)).min(self.rotation_limit)
                / f64::from(refinement);
            let dt = dt.min(left);
            if left - dt >= left {
                return Err(WorldError::Internal(
                    "ocean timestep did not advance".into(),
                ));
            }
            speed = self.step(ice, dt)?;
            self.budget.steps += 1;
            left -= dt;
        }
        Ok(())
    }

    fn step(&mut self, ice: &[f32], dt: f64) -> Result<f64, WorldError> {
        for (k, ((e, face), flux)) in self
            .coast
            .links
            .iter()
            .zip(&self.passages)
            .zip(&mut self.through)
            .enumerate()
        {
            let (a, b) = (e.a as usize, e.b as usize);
            if ice[a] >= 1. || ice[b] >= 1. {
                continue;
            }
            let (l, r) = (self.state[a], self.state[b]);
            let h = face.sill.min(l.h).min(r.h);
            let sum = std::array::from_fn(|d| l.velocity[d] + r.velocity[d]);
            let un = 0.5 * dot3(sum, face.normal);
            // Pressure is set by displacement from the local resting
            // interface. A shelf break in still water must not launch a wave.
            let head = (l.h - self.cells[a].rest) - (r.h - self.cells[b].rest);
            let half_wave = 0.5 * (self.gravity * h).sqrt();
            let section = dt * face.width * h;
            let volume = un * section + dt * face.width * half_wave * head.clamp(-h, h);
            let (donor, receiver, behind) = if volume >= 0. {
                (l, r, face.upstream[0] as usize)
            } else {
                (r, l, face.upstream[1] as usize)
            };
            let temperature = match self.tracer {
                Tracer::Limited if ice[behind] < 1. => limited_face(
                    self.state[behind].temperature,
                    donor.temperature,
                    receiver.temperature,
                ),
                _ => donor.temperature,
            };
            let heat = volume * temperature;
            flux.volume += volume;
            flux.heat += heat;
            if let Some(record) = self.moments.get_mut(k) {
                let centre = 0.5 * (l.temperature + r.temperature);
                record.centred_heat += volume * centre;
                record.temperature_seconds += dt * centre;
            }
            self.change[a].water.volume -= volume;
            self.change[b].water.volume += volume;
            self.change[a].water.heat -= heat;
            self.change[b].water.heat += heat;
            // Centred interface pressure is the negative adjoint of
            // volume divergence. Its work cancels the potential energy
            // change to first order. Upwind transport and wave mixing
            // dissipate velocity jumps at the grid scale.
            let impulse = 0.5 * self.gravity * head * section;
            let mixing = section * half_wave;
            for d in 0..3 {
                let flux = volume * donor.velocity[d] + mixing * (l.velocity[d] - r.velocity[d]);
                let pressure = impulse * face.normal[d];
                self.change[a].momentum[d] += pressure - flux;
                self.change[b].momentum[d] += pressure + flux;
            }
        }

        let mut fastest2 = 0_f64;
        for &i in &self.connected {
            if ice[i] >= 1. {
                continue;
            }
            let c = &self.cells[i];
            let s = &mut self.state[i];
            let delta = std::mem::take(&mut self.change[i]);
            let old = c.area * s.h;
            let volume = old + delta.water.volume;
            if !(volume > 0. && volume.is_finite()) {
                return Err(WorldError::Internal("invalid upper-ocean volume".into()));
            }
            // Apply increments relative to the local values so constant
            // tracers and a resting ocean survive even at partial cells.
            let inverse = 1. / volume;
            s.temperature += (delta.water.heat - delta.water.volume * s.temperature) * inverse;
            s.h += delta.water.volume / c.area;
            let v = std::array::from_fn(|d| {
                s.velocity[d] + (delta.momentum[d] - delta.water.volume * s.velocity[d]) * inverse
            });
            let p = self.geo[i].pos;
            let radial = dot3(p, v);
            let v: [f64; 3] = std::array::from_fn(|d| v[d] - radial * p[d]);
            // Implicit midpoint for the local sources. Coriolis turns
            // the current without doing work, including across seams.
            let stress = self.stress[i];
            let drag = DRAG * LAYER_M;
            let rhs = std::array::from_fn(|d| s.h * v[d] + 0.5 * dt * stress[d]);
            let turn = cross(p, rhs);
            let x = s.h + 0.5 * dt * drag;
            let y = 0.5 * dt * c.f * s.h;
            let scale = 1. / (x * x + y * y);
            let mid = std::array::from_fn(|d| (x * rhs[d] - y * turn[d]) * scale);
            self.budget.wind_work += dt * c.area * dot3(mid, stress);
            self.budget.friction += dt * c.area * drag * dot3(mid, mid);
            s.velocity = std::array::from_fn(|d| 2. * mid[d] - v[d]);
            let speed2 = dot3(s.velocity, s.velocity);
            if !speed2.is_finite() || !s.temperature.is_finite() {
                return Err(WorldError::Internal("non-finite upper-ocean state".into()));
            }
            fastest2 = fastest2.max(speed2);
        }
        Ok(fastest2.sqrt())
    }
}
