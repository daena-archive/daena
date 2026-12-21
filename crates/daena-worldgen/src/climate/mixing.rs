//! Background ocean heat exchange. A basin gets its own contiguous run of
//! latitude bands. Zero conductance separates runs in the tridiagonal solve.
use super::{
    exchange_bands_into, meridional_conductance,
    ocean::{Basin, Coast},
    BandGeo, BandSolve, BALANCE_CHUNK, BANDS, NONE, OCEAN_DIFFUSION,
};

// Each chunk stores only the pairs of adjacent basin bands that it touches.
#[derive(Default)]
struct Pair {
    lower: usize,
    a: [f64; 2],
    g: [f64; 2],
    available: [f64; 2],
}

pub(super) struct Chunk {
    slot: Vec<u16>,
    pairs: Vec<Pair>,
}

impl Chunk {
    fn new(lower: &[u32], index: &mut [u16]) -> Self {
        let mut pairs = Vec::new();
        let mut slot = Vec::with_capacity(lower.len());
        for &b in lower {
            if b == NONE {
                slot.push(u16::MAX);
                continue;
            }
            let id = &mut index[b as usize];
            if *id == u16::MAX {
                *id = pairs.len() as u16;
                pairs.push(Pair {
                    lower: b as usize,
                    ..Default::default()
                });
            }
            slot.push(*id);
        }
        for p in &pairs {
            index[p.lower] = u16::MAX;
        }
        Self { slot, pairs }
    }

    pub(super) fn reset(&mut self) {
        for pair in &mut self.pairs {
            pair.a = [0.; 2];
            pair.g = [0.; 2];
            pair.available = [0.; 2];
        }
    }

    pub(super) fn add(
        &mut self,
        offset: usize,
        f: f64,
        area: f64,
        response: f64,
        heat: f64,
        z: f64,
    ) {
        let id = self.slot[offset];
        if id == u16::MAX {
            return;
        }
        let pair = &mut self.pairs[id as usize];
        let r = area / (1. + response * z);
        let l = r * (1. - f);
        let h = r * f;
        pair.a[0] += l * heat;
        pair.a[1] += h * heat;
        pair.g[0] += l * response;
        pair.g[1] += h * response;
        let available = heat / response;
        pair.available[0] += l * available;
        pair.available[1] += h * available;
    }
}

pub(super) struct Mixing {
    pub(super) chunks: Vec<Chunk>,
    lower: Vec<u32>,
    area: Vec<f64>,
    conductance: Vec<f64>,
    base: Vec<f64>,
    inertia: Vec<f64>,
    available: Vec<f64>,
    solve: BandSolve,
    zonal: f64,
}

impl Mixing {
    pub(super) fn new(ocean: Option<(&Coast, &Basin)>, bands: &BandGeo) -> Self {
        let mut lower: Vec<_> = (0..bands.samples.len())
            .map(|i| ocean.map_or(NONE, |(coast, basin)| basin.component(coast, i)))
            .collect();
        // Pack only the span each connected component occupies.
        let mut spans = vec![(BANDS, 0); lower.len()];
        for (&id, sample) in lower.iter().zip(&bands.samples) {
            if id != NONE {
                let (lo, hi) = &mut spans[id as usize];
                *lo = (*lo).min(sample.lower);
                *hi = (*hi).max(sample.lower + 1);
            }
        }
        let coefficient = meridional_conductance(BANDS, OCEAN_DIFFUSION);
        let mut conductance = Vec::new();
        for (lo, hi) in &mut spans {
            if *lo <= *hi {
                let start = conductance.len();
                conductance.extend_from_slice(&coefficient[*lo..*hi]);
                conductance.push(0.0); // no link to the next basin
                *hi = start;
            }
        }
        let n = conductance.len();
        conductance.pop();
        let mut area = vec![0.0; n];
        for (i, id) in lower.iter_mut().enumerate() {
            if *id == NONE {
                continue;
            }
            let (lo, start) = spans[*id as usize];
            let sample = bands.samples[i];
            let b = start + (sample.lower - lo);
            *id = b as u32;
            let wet = bands.ocean_by_cell[i];
            area[b] += wet * (1.0 - sample.frac);
            area[b + 1] += wet * sample.frac;
        }
        for (b, c) in conductance.iter_mut().enumerate() {
            *c *= area[b].min(area[b + 1]);
        }
        let mut index = vec![u16::MAX; n];
        let chunks = lower
            .chunks(BALANCE_CHUNK)
            .map(|ids| Chunk::new(ids, &mut index))
            .collect();
        Self {
            chunks,
            lower,
            area,
            conductance,
            base: vec![0.; n],
            inertia: vec![0.; n],
            available: vec![0.; n],
            solve: BandSolve::new(n),
            zonal: 0.0,
        }
    }

    /// Mix the incoming liquid temperature anomaly H above freezing,
    /// after current advection. For local response r = wet/k, zonal rate
    /// z, band anomaly T and meridional convergence F per wet m², each
    /// cell contributes (H + r(zT + F))/(1 + rz) to the new band mean.
    /// Identical wet-area weights on deposit and return conserve power
    /// within each basin, including fractional coasts.
    pub(super) fn solve(&mut self, z: f64) {
        if self.area.is_empty() {
            return;
        }
        self.base.fill(0.);
        self.inertia.fill(0.);
        self.available.fill(0.);
        for p in self.chunks.iter().flat_map(|chunk| &chunk.pairs) {
            let b = p.lower;
            self.base[b] += p.a[0];
            self.base[b + 1] += p.a[1];
            self.inertia[b] += p.g[0];
            self.inertia[b + 1] += p.g[1];
            self.available[b] += p.available[0];
            self.available[b + 1] += p.available[1];
        }
        for b in 0..self.area.len() {
            let area = self.area[b];
            let a = &mut self.base[b];
            let g = &mut self.inertia[b];
            if area == 0.0 {
                *g = 1.;
                continue;
            }
            let s = area - z * *g;
            // Positive source is shared by wet area. A negative source
            // must come from water above freezing. After zonal export,
            // the remaining power per wet m² is H / (r(1 + rz)).
            // Bound inertia so cooling to T=0 cannot take more than that.
            let mut k = s / *g;
            if *a > 0. {
                k = k.min(self.available[b] / *a);
            }
            *a /= s;
            *g = area * k;
            self.available[b] /= s;
        }
        // Solve for T with AF in watts. Reuse base for zT + F.
        if !exchange_bands_into(
            &self.inertia,
            &self.base,
            &self.conductance,
            &mut self.solve,
        ) {
            self.base.fill(0.);
            self.zonal = 0.;
            return;
        }
        self.zonal = z;
        for (b, source) in self.base.iter_mut().enumerate() {
            if self.area[b] > 0. {
                let t = self.solve.out[b];
                *source = z * t + (t - *source) * self.inertia[b] / self.area[b];
                if *source < 0. {
                    // Encode the withdrawal as a fraction of available
                    // power. Each bin withdraws at most its own supply.
                    *source = (*source / self.available[b]).max(-1.);
                }
            }
        }
    }

    pub(super) fn flux(&self, i: usize, f: f64, heat: f64, response: f64) -> f64 {
        let b = self.lower[i];
        if b == NONE {
            return 0.0;
        }
        let b = b as usize;
        let value = |source: f64| {
            if source < 0. {
                source * (heat / response)
            } else {
                source
            }
        };
        let source = value(self.base[b]) * (1. - f) + value(self.base[b + 1]) * f;
        (source - self.zonal * heat) / (1. + response * self.zonal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{
        band_geo, build_geo, ocean_zonal, CoarseLand, CubeSphere, HeatEdges, EQUILIBRIUM_DT_S,
    };

    #[test]
    fn disconnected_seas_conserve_heat_separately_across_latitudes() {
        let grid = CubeSphere::new(16, 6.371e6).unwrap();
        let geo = build_geo(&grid);
        // Two seas with identical latitude spans on opposite equatorial
        // faces. Both have fractional coasts. Add one isolated wet cell.
        let mut land = vec![
            CoarseLand {
                land_frac: 1.,
                elev_min: 0.,
                cooling_k: 0.,
                ocean_heat: 0.,
                air_heat: 0.,
                elev_barrier: 0.,
                max_ice_m: 0.
            };
            geo.len()
        ];
        for y in 2..14 {
            for x in 3..13 {
                for cell in [grid.id(0, x, y), grid.id(1, y, x)] {
                    let l = &mut land[cell as usize];
                    l.land_frac = if x == 3 { 0.75 } else { 0. };
                    l.max_ice_m = 100.;
                }
            }
        }
        let isolated = grid.id(2, 8, 8) as usize;
        land[isolated] = land[grid.id(0, 6, 6) as usize];
        let bands = band_geo(&geo, &land);
        let edges: Vec<_> = (0..geo.len())
            .map(|i| HeatEdges::new(&grid, &geo, i))
            .collect();
        let coast = Coast::new(
            &grid,
            None,
            &land,
            &edges,
            &crate::PlanetSettings::default(),
        );
        let basin = Basin::new(&coast, &grid, &geo, &land, &edges, 24.);
        let mut mixing = Mixing::new(Some((&coast, &basin)), &bands);
        for (dt, gradient) in [
            (2_592_000., false),
            (100_000., true),
            (2_592_000., true),
            (EQUILIBRIUM_DT_S, true),
        ] {
            let z = ocean_zonal(dt, coast.air);
            assert!(z > 0. && z * dt <= 0.5 * super::super::pack_capacity(coast.air));
            let mut initial = vec![0.; geo.len()];
            for (i, g) in geo.iter().enumerate() {
                let face = grid.decode(i as u32).0;
                let t = match face {
                    0 if gradient && dt == EQUILIBRIUM_DT_S => {
                        if i % 3 == 0 && g.lat.abs() < 0.13 {
                            30.
                        } else {
                            0.
                        }
                    }
                    0 if gradient => 20. + g.lat.sin() * 10.,
                    0 => 20.,
                    _ => 10.,
                };
                initial[i] = t;
                let k = 8. + (i % 7) as f64;
                mixing.chunks[i / BALANCE_CHUNK].add(
                    i % BALANCE_CHUNK,
                    bands.samples[i].frac,
                    bands.ocean_by_cell[i],
                    (1. - land[i].land_frac) / k,
                    t,
                    z,
                );
            }
            mixing.solve(z);
            let mut net = 0.;
            let mut gross = 0.;
            for (i, &t) in initial.iter().enumerate() {
                let f = bands.samples[i].frac;
                let k = 8. + (i % 7) as f64;
                let wet = 1. - land[i].land_frac;
                let flux = mixing.flux(i, f, t, wet / k);
                let out = t + flux * wet / k;
                assert!(
                    out >= -1e-10,
                    "water lost heat below freezing at {i}: {out}"
                );
                if t == 0. {
                    assert!(flux >= 0.);
                }
                if !gradient || wet == 0. || grid.decode(i as u32).0 != 0 {
                    assert!(flux.abs() < 1e-10, "unexpected heat {flux} in cell {i}");
                } else {
                    net += flux * bands.ocean_by_cell[i];
                    gross += flux.abs() * bands.ocean_by_cell[i];
                }
            }
            if gradient {
                assert!(gross > 0. && net.abs() < gross * 1e-10, "{net} / {gross}");
            }
            for chunk in &mut mixing.chunks {
                chunk.reset();
            }
        }
    }
}
