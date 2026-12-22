//! Projected relaxation of the wind-driven transport balance.
use super::{Basin, Face, Neighbor, WorldError};
use std::ops::Range;

const BLOCK: usize = 16;
const MAX_SWEEPS: usize = 24_576;
const FAST_SWEEPS: usize = 640;
const DAMPED_SWEEPS: usize = 2560;
// A persistent slow mode can move very little in 16 sweeps even when
// substantial transport is still developing across a broad ocean.
const SLOW_RETRY_SWEEPS: usize = 768;
const TAIL_INTERVAL: usize = 4;

// Most corners have exactly four neighbours. Store these rows inline so
// the monthly sweeps need no indirect lookup for their coefficients.
pub(super) enum Row {
    Interior {
        nodes: [u16; 4],
        weights: [f64; 4],
        limits: [f32; 4],
    },
    Coast(Range<usize>),
}

// Corners at the same depth never share an edge. Grouping them breaks
// long chains of dependent loads without changing which neighbour values
// each Gauss-Seidel update reads, in either traversal direction.
pub(super) fn schedule(
    faces: &mut [Face],
    offsets: &[usize],
    neighbors: &[Neighbor],
    inverse: &mut Vec<f64>,
    groups: &mut Vec<u16>,
    corners: &mut [[u16; 4]],
) -> (Vec<Row>, Vec<Neighbor>) {
    let n = inverse.len();
    let row = |i: usize| &neighbors[offsets[i]..offsets[i + 1]];
    let mut depth = vec![0; n];
    for i in 0..n {
        for nb in row(i) {
            let j = nb.vertex as usize;
            if j < i {
                depth[i] = depth[i].max(depth[j] + 1);
            }
        }
    }
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by_key(|&i| depth[i]);
    let mut ids = vec![0; n.max(1)];
    for (j, &i) in order.iter().enumerate() {
        ids[i] = j as u16;
    }
    let id = |v: u16| ids[v as usize];
    *inverse = order.iter().map(|&i| inverse[i]).collect();
    *groups = order.iter().map(|&i| groups[i]).collect();
    for f in faces {
        f.start = id(f.start);
        f.end = id(f.end);
    }
    for c in corners {
        *c = c.map(id);
    }
    let mut coast = Vec::new();
    let rows = order
        .iter()
        .map(|&i| {
            let r = row(i);
            if r.len() == 4 {
                Row::Interior {
                    nodes: std::array::from_fn(|k| id(r[k].vertex)),
                    weights: std::array::from_fn(|k| r[k].weight),
                    limits: std::array::from_fn(|k| r[k].limit),
                }
            } else {
                let start = coast.len();
                coast.extend(r.iter().map(|nb| Neighbor {
                    vertex: id(nb.vertex),
                    weight: nb.weight,
                    limit: nb.limit,
                }));
                Row::Coast(start..coast.len())
            }
        })
        .collect();
    (rows, coast)
}

#[derive(Clone, Copy, Default)]
struct Change {
    flow: f64,
    delta: f64,
    residual: f64,
    dot: f64,
    factor: f64,
    norm: f64,
    old: f64,
}

impl Change {
    // Both relative L2 tests use an absolute floor of 1e-8 m³/s in
    // a still basin. On slow retries a small block change can hide
    // hundreds of blocks of further drift. Require 1e-5 there.
    fn transport_stable(&self, slow: bool) -> bool {
        let tolerance_sq = if slow { 1e-10 } else { 1e-6 };
        self.delta <= self.flow * tolerance_sq + 1e-16
    }

    fn residual_stable(&self, strict: bool) -> bool {
        // Demand twice the accuracy when extrapolating. Changes can
        // briefly stall as channel limits become active.
        let tolerance_sq = if strict { 2.5e-9 } else { 1e-8 };
        self.residual <= self.flow * tolerance_sq + 1e-16
    }

    fn extrapolation(&self) -> f64 {
        // Vector Aitken step. For successive changes a,b, minimize
        // |b + factor * (b-a)|. On a nearly geometric tail this removes
        // the slow mode. Refuse turns and bound overshoot on open oceans.
        if self.dot <= 0.90 * (self.norm * self.old).sqrt()
            || (self.transport_stable(false) && self.residual_stable(true))
        {
            return 0.;
        }
        let curvature = self.norm + self.old - 2. * self.dot;
        if curvature <= 0. {
            return 0.;
        }
        ((self.dot - self.norm) / curvature).clamp(0., 12.)
    }

    fn tail_factor(&self, late: bool) -> f64 {
        // Only sum the geometric tail if successive ordinary updates
        // are almost parallel and decay measurably. For b ≈ r a the
        // remaining displacement is b r/(1-r), r = (a·b)/(a·a).
        // Near-unit decay makes the infinite sum ill-conditioned. If
        // the direction is steady, advance only as far as the four
        // ordinary blocks between attempts. Reject growth and turns.
        if self.dot <= 0.999_999_999 * (self.old * self.norm).sqrt() || self.norm >= self.old {
            0.
        } else if self.dot < 0.999 * self.old {
            self.dot / (self.old - self.dot)
        } else if late {
            TAIL_INTERVAL as f64
        } else {
            0.
        }
    }
}

// Very shallow channels can put the diagonal weights several orders
// of magnitude apart. Accelerating too early can then lock a jet on the
// wrong side of a constraint. Calibrate against ordinary sweeps, ignoring
// grounded corners whose inverse is zero.
fn warmup_blocks(resolution: u32, inverse: &[f64]) -> usize {
    if resolution != 64 {
        return 3;
    }
    let mut smallest = f64::INFINITY;
    let mut largest = 0_f64;
    for &v in inverse {
        if v > 0. {
            smallest = smallest.min(v);
            largest = largest.max(v);
        }
    }
    if largest > 4096. * smallest {
        FAST_SWEEPS / (2 * BLOCK)
    } else {
        12
    }
}

impl Basin {
    // Advance all corners in a basin together, stopping at the first
    // face to reach its limit. Clipping individual corners on this long
    // step can lock a strait onto the wrong branch of the solution.
    fn advance_tail(&self, psi: &mut [f64], dx: &[f64], stats: &mut [Change], late: bool) {
        for s in &mut *stats {
            s.factor = s.tail_factor(late);
        }
        if stats.iter().all(|s| s.factor == 0.) {
            return;
        }
        for f in &self.faces {
            let (i, j) = (f.start as usize, f.end as usize);
            let d = dx[i] - dx[j];
            if d != 0. {
                let s = &mut stats[self.vertex_basin[i] as usize];
                let room = f64::from(f.limit) - (psi[i] - psi[j]) * d.signum();
                s.factor = s.factor.min((room / d.abs()).max(0.));
            }
        }
        // Grounded corners have zero change throughout the cold retry.
        for (i, &g) in self.vertex_basin.iter().enumerate() {
            psi[i] += stats[g as usize].factor * dx[i];
        }
    }

    #[inline(always)]
    fn target(&self, i: usize, rhs: f64, inv: f64, psi: &[f64], omega: f64) -> f64 {
        if inv == 0. {
            return 0.;
        }
        self.project(i, psi, rhs, |sum| {
            let z = sum * inv;
            if omega == 1. {
                z
            } else {
                z + (omega - 1.) * (z - psi[i])
            }
        })
    }

    // Apply one corner update against the current (feasible) neighbours.
    // Clipping the extrapolation here is essential near grounded ice:
    // extrapolating all vertices at once can leave an empty interval on
    // the next sweep even when both input fields respected every limit.
    #[inline(always)]
    fn project(
        &self,
        i: usize,
        psi: &[f64],
        mut sum: f64,
        propose: impl FnOnce(f64) -> f64,
    ) -> f64 {
        let mut lo = f64::NEG_INFINITY;
        let mut hi = f64::INFINITY;
        let mut add = |node: u16, weight: f64, limit: f32| {
            let x = psi[node as usize];
            sum += weight * x;
            lo = lo.max(x - f64::from(limit));
            hi = hi.min(x + f64::from(limit));
        };
        match &self.rows[i] {
            Row::Interior {
                nodes,
                weights,
                limits,
            } => {
                for k in 0..4 {
                    add(nodes[k], weights[k], limits[k]);
                }
            }
            Row::Coast(range) => {
                for nb in &self.neighbors[range.clone()] {
                    add(nb.vertex, nb.weight, nb.limit);
                }
            }
        }
        propose(sum).max(lo).min(hi)
    }

    fn sweep(&self, rhs: &[f64], inverse: &[f64], psi: &mut [f64], omega: f64, reverse: bool) {
        let mut update = |i: usize| psi[i] = self.target(i, rhs[i], inverse[i], psi, omega);
        if reverse {
            (0..rhs.len()).rev().for_each(&mut update);
        } else {
            (0..rhs.len()).for_each(&mut update);
        }
    }

    // Erosion consumes only the annual water balance on temporary beds.
    // Preserve V2's original 32 alternating sweeps for terrain generation.
    // These estimates are discarded before the published climate solve.
    pub(super) fn erosion_estimate(
        &self,
        rhs: &[f64],
        inverse: &[f64],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<f64>, WorldError> {
        let mut psi = vec![0.; rhs.len()];
        for pass in 0..32 {
            if pass % BLOCK == 0 && cancelled() {
                return Err(WorldError::Cancelled);
            }
            self.sweep(rhs, inverse, &mut psi, 1., pass % 2 != 0);
        }
        Ok(psi)
    }

    pub(super) fn solve(
        &self,
        rhs: &[f64],
        inverse: &[f64],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<f64>, WorldError> {
        self.relax(rhs, inverse, cancelled, MAX_SWEEPS)
    }

    fn relax(
        &self,
        rhs: &[f64],
        inverse: &[f64],
        cancelled: &dyn Fn() -> bool,
        max_sweeps: usize,
    ) -> Result<Vec<f64>, WorldError> {
        let mut psi = vec![0.; rhs.len()];
        if rhs.iter().zip(inverse).all(|(&f, &v)| f == 0. || v == 0.) {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            return Ok(psi);
        }
        let mut last = psi.clone();
        let mut dx = psi.clone();
        let mut stats = vec![Change::default(); self.groups];
        // Limit-active edges can lock at different offsets if accelerated
        // immediately. First let the jets develop from rest with the
        // original alternating update. Calibrated against cold refinement
        // at the two climate resolutions used during generation.
        let warmup = warmup_blocks(self.resolution, inverse);
        let mut warm_residual = 0.;
        let mut accelerated = self.relaxation;
        let mut restart_at = FAST_SWEEPS / BLOCK;
        for block in 1..=max_sweeps / BLOCK {
            if cancelled() {
                return Err(WorldError::Cancelled);
            }
            // Very slow channels can lock different edges at their limits
            // during acceleration. Discard that history and use the cold
            // reference iteration within the remaining work budget.
            if block == restart_at + 1 {
                psi.fill(0.);
                last.fill(0.);
                dx.fill(0.);
            }
            let omega = if block > warmup && block <= restart_at {
                accelerated
            } else {
                1.
            };
            for pass in 0..BLOCK {
                self.sweep(rhs, inverse, &mut psi, omega, pass % 2 != 0);
            }
            if block + 1 < warmup {
                continue;
            }
            let slow = block >= restart_at + SLOW_RETRY_SWEEPS / BLOCK;
            let boost =
                block >= warmup + 4 && (block - warmup).is_multiple_of(2) && block < restart_at;
            let tail = slow && block.is_multiple_of(TAIL_INTERVAL);
            stats.fill(Change::default());
            // Retain the last displacement every block. Only a block
            // that can extrapolate needs the two-vector comparison.
            for (i, &g) in self.vertex_basin.iter().enumerate() {
                let d = psi[i] - last[i];
                if boost || tail {
                    let s = &mut stats[g as usize];
                    s.dot += d * dx[i];
                    s.norm += d * d;
                    s.old += dx[i] * dx[i];
                }
                dx[i] = d;
            }
            for face in &self.faces {
                let (i, j) = (face.start as usize, face.end as usize);
                let q = psi[j] - psi[i];
                let delta = dx[j] - dx[i];
                let s = &mut stats[self.vertex_basin[i] as usize];
                s.flow += q * q;
                s.delta += delta * delta;
            }
            // A retry cannot finish while transport is still changing.
            // The first attempt also uses residuals to control acceleration.
            let stable = stats.iter().all(|s| s.transport_stable(slow));
            if stable || boost || block == warmup || block == warmup + 2 {
                for (i, &g) in self.vertex_basin.iter().enumerate() {
                    let r = self.target(i, rhs[i], inverse[i], &psi, 1.) - psi[i];
                    stats[g as usize].residual += r * r;
                }
            }
            // In broad oceans a full boost can amplify the residual.
            // Compare L2 norms before any extrapolation. If it triples,
            // back off the boost instead of losing the developed flow.
            if block == warmup {
                warm_residual = stats.iter().map(|s| s.residual).sum();
            } else if block == warmup + 2
                && stats.iter().map(|s| s.residual).sum::<f64>() > warm_residual * 9.
            {
                // A small reduction controls the oscillation without
                // slowing the broad basin's long-wavelength response.
                accelerated = 1. + 0.95 * (self.relaxation - 1.);
                restart_at = DAMPED_SWEEPS / BLOCK;
            }
            // A reversing strait can contribute very little to a basin
            // norm. Check each face against its own wet cross-section.
            if stable
                && stats
                    .iter()
                    .all(|s| s.residual_stable(block <= restart_at || slow))
                && self.faces.iter().all(|f| {
                    let (i, j) = (f.start as usize, f.end as usize);
                    let limit = f64::from(f.limit);
                    (psi[i] - psi[j]).abs() <= limit * (1. + 1e-10)
                        && (dx[i] - dx[j]).abs() <= 0.005 * limit
                })
            {
                return Ok(psi);
            }
            // Compare two ordinary blocks between extrapolations. Only
            // extrapolate an unsettled basin from its own history.
            if boost {
                for s in &mut stats {
                    s.factor = s.extrapolation();
                }
                for (i, &g) in self.vertex_basin.iter().enumerate() {
                    let factor = stats[g as usize].factor;
                    if factor > 0. && inverse[i] != 0. {
                        let trial = psi[i] + dx[i] * factor;
                        psi[i] = self.project(i, &psi, 0., |_| trial);
                    }
                }
            } else if tail {
                // Leave four ordinary blocks between attempts. Only an
                // ordinary block can pass the convergence checks above.
                // Keep nearly constant drift on the ordinary trajectory
                // until only a quarter of the sweep budget remains.
                let late = block >= 3 * (max_sweeps / BLOCK) / 4;
                self.advance_tail(&mut psi, &dx, &mut stats, late);
            }
            last.copy_from_slice(&psi);
        }
        Err(WorldError::OceanNonConvergent)
    }
}

#[cfg(test)]
mod tests;
