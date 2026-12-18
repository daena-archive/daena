//! Representative open-channel hydraulics at the routed orbital mean.
//! One section per directed edge. The receiving cell can be shared by
//! several segments, but its outgoing flow belongs to only one edge.

use crate::{Material, World, NONE};

/// Equivalent rectangular section. Preserve the routed discharge exactly
/// and recover mean speed from continuity, including after a cache reload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiverSection {
    discharge_m3s: f64,
    width_m: f64,
    mean_depth_m: f64,
}

// All fields are private and construction excludes non-finite values.
impl Eq for RiverSection {}

impl RiverSection {
    /// Reconstruct a wet section from its SI measurements.
    pub fn from_dimensions(discharge_m3s: f64, width_m: f64, mean_depth_m: f64) -> Option<Self> {
        let section = Self {
            discharge_m3s,
            width_m,
            mean_depth_m,
        };
        [discharge_m3s, width_m, mean_depth_m, section.velocity_m_s()]
            .iter()
            .all(|&v| v.is_finite() && v > 0.)
            .then_some(section)
    }

    pub fn discharge_m3s(self) -> f64 {
        self.discharge_m3s
    }
    pub fn width_m(self) -> f64 {
        self.width_m
    }
    pub fn mean_depth_m(self) -> f64 {
        self.mean_depth_m
    }
    pub fn velocity_m_s(self) -> f64 {
        self.discharge_m3s / (self.width_m * self.mean_depth_m)
    }
}

impl World {
    /// Section leaving a canonical river cell. A lake, sea, sink or cell
    /// below the tracing threshold has no outgoing channel.
    pub fn river_section(&self, cell: u32) -> Option<RiverSection> {
        let i = cell as usize;
        let hydro = &self.hydrology;
        let q = *hydro.discharge_m3s.get(i)?;
        let next = hydro.receiver[i];
        if !self.settings.is_river_flow(q)
            || next == cell
            || self.ocean[i] != 0
            || hydro.lake_id[i] != NONE
        {
            return None;
        }
        let neighbors = self.grid.neighbors(cell);
        let k = neighbors.iter().position(|&nb| nb == next && nb != NONE)?;
        let j = next as usize;
        // The receiving water surface, never offshore bathymetry or the
        // bottom of a lake. Use the settled stage even for closed lakes.
        let downstream = if self.ocean[j] != 0 {
            0.
        } else if hydro.lake_id[j] != NONE {
            hydro.lakes[hydro.lake_id[j] as usize].level_m
        } else {
            f64::from(self.elevation_m[j])
        };
        let bed = f64::from(self.elevation_m[i]);
        let distance = f64::from(self.grid.neighbor_distance(cell, k));
        let slope = ((bed - downstream) / distance).max(0.);
        // Opposed transverse rises indicate confinement. One high bank
        // alone leaves room to widen on the other side of the valley.
        let rise = |side: usize| {
            let nb = neighbors[side];
            if nb == NONE || self.ocean[nb as usize] != 0 || hydro.lake_id[nb as usize] != NONE {
                return 0.;
            }
            let relief = f64::from(self.elevation_m[nb as usize]) - bed;
            relief.max(0.) / f64::from(self.grid.neighbor_distance(cell, side))
        };
        let flank = rise((k + 2) % 8).min(rise((k + 6) % 8));
        // Effective Darcy friction and relative bank mobility. Both are
        // proxies from exposed lithology until mobile sediment is tracked.
        let (friction, mobility) = match self.material[i] {
            Material::Crystalline => (0.10, 0.75),
            Material::Volcanic => (0.12, 0.85),
            Material::Sandstone => (0.08, 0.90),
            Material::Shale => (0.07, 1.00),
            Material::Sediment => (0.05, 1.15),
        };
        let g = self
            .settings
            .planet
            .atmosphere(self.grid.radius_m)
            .gravity_m_s2();
        solve(q, g, slope, flank, friction, mobility)
    }
}

fn solve(
    q: f64,
    gravity: f64,
    slope: f64,
    flank: f64,
    friction: f64,
    mobility: f64,
) -> Option<RiverSection> {
    // Downstream width tends to grow slightly faster than depth.
    // A 3% transverse grade gives half the maximum narrowing response.
    let confinement = flank / (0.03 + flank);
    let aspect = (25. * (q / 100.).powf(0.10) * mobility * (1. - 0.65 * confinement)).max(2.);
    // Positive routed flows on flats need an unresolved water-surface
    // gradient. Add form losses on steep drops to approach critical flow.
    let s = slope.max(1e-5);
    let f = friction + 8. * s;
    // With width = aspect * d, hydraulic radius R = d * aspect/(aspect+2).
    // Darcy-Weisbach v² = 8gRS/f and Q = width * d * v give d directly.
    let velocity_scale = (8. * gravity * s / f * aspect / (aspect + 2.)).sqrt();
    let mut depth = (q / (aspect * velocity_scale)).powf(0.4);
    // Zero threshold also traces very small melt and runoff streams.
    // Use the more resistive of turbulent and laminar flow. For a
    // rectangular channel f_lam <= 24 / Re_R, Re_R = Q / (ν (W + 2D)).
    const NU: f64 = 1e-6; // nominal freshwater kinematic viscosity, m²/s
    if f * q < 24. * NU * (aspect + 2.) * depth {
        // Rectangular open-channel viscous solution, doi:10.3390/w15101877
        // eq. 9. For W/D >= 2 the odd terms after the first have tanh
        // within 0.00017 of unity. Sum their reciprocal fifth powers.
        use std::f64::consts::PI;
        let walls = 384. / PI.powi(5) * ((PI * aspect / 4.).tanh() + 0.004523763);
        let laminar = (3. * NU * q / (gravity * s * (aspect - walls)))
            .sqrt()
            .sqrt();
        depth = depth.max(laminar);
    }
    RiverSection::from_dimensions(q, aspect * depth, depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Lake, LakeKind, MaterialMap, NoProgress, WorldSettings};

    #[test]
    fn continuity_resistance_and_planetary_sensitivity() {
        let check = |q: f64, g: f64, slope: f64, flank, friction| {
            let r = solve(q, g, slope, flank, friction, 1.).unwrap();
            let (w, d, v) = (r.width_m(), r.mean_depth_m(), r.velocity_m_s());
            assert!((w * d * v - q).abs() <= f64::EPSILON * q);
            let radius = w * d / (w + 2. * d);
            let s = slope.max(1e-5);
            assert!((v * v * (friction + 8. * s) / (8. * g * radius * s) - 1.).abs() < 1e-12);
            assert!(v * v < g * d);
            r
        };
        let plain = check(100., 9.81, 0.001, 0., 0.07);
        let valley = check(100., 9.81, 0.001, 0.06, 0.07);
        assert!(valley.width_m() < plain.width_m() && valley.mean_depth_m() > plain.mean_depth_m());
        for slower in [
            check(100., 4.905, 0.001, 0., 0.07),
            check(100., 9.81, 0.0001, 0., 0.07),
            check(100., 9.81, 0.001, 0., 0.14),
        ] {
            assert!(slower.velocity_m_s() < plain.velocity_m_s());
            assert!(slower.mean_depth_m() > plain.mean_depth_m());
        }
        let large = check(1000., 9.81, 0.001, 0., 0.07);
        assert!(large.width_m() > plain.width_m() && large.mean_depth_m() > plain.mean_depth_m());
        assert!(large.velocity_m_s() > plain.velocity_m_s());
        check(1., 2., 0., 0., 0.12);
        check(1e6, 30., 1., 1., 0.05);
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(RiverSection::from_dimensions(invalid, 1., 1.).is_none());
            assert!(RiverSection::from_dimensions(1., invalid, 1.).is_none());
            assert!(RiverSection::from_dimensions(1., 1., invalid).is_none());
        }
    }

    #[test]
    fn trickles_obey_viscous_resistance_without_a_discharge_jump() {
        // At W/D = 2 the mirrored rectangular duct is square, so the
        // laminar Darcy factor times Re_R is approximately 14.23.
        let r = solve(1e-10, 2., 0., 0., 0.12, 0.75).unwrap();
        let d = r.mean_depth_m();
        let v = r.velocity_m_s();
        assert_eq!(r.width_m(), 2. * d);
        let radius = d / 2.;
        let f = 8. * 2. * radius * 1e-5 / (v * v);
        assert!((f * v * radius / 1e-6 - 14.23).abs() < 0.01);
        let mut prev = r;
        for step in 1..=1000 {
            let q = 1e-10 * 10_f64.powf(f64::from(step) / 100.);
            let r = solve(q, 2., 0., 0., 0.12, 0.75).unwrap();
            assert!(r.mean_depth_m() > prev.mean_depth_m());
            assert!(r.velocity_m_s() > prev.velocity_m_s());
            assert!(r.velocity_m_s() / prev.velocity_m_s() < q / prev.discharge_m3s());
            prev = r;
        }
    }

    fn fixture(n: u32) -> World {
        generate(
            &WorldSettings {
                resolution: n,
                seed: 7,
                river_min_m3s: 0.,
                ..Default::default()
            },
            &mut NoProgress,
        )
        .unwrap()
    }

    #[test]
    fn grades_use_ground_distance_and_receiving_water_stage() {
        let controlled = |n| {
            let mut w = fixture(n);
            w.material = MaterialMap::new(vec![Material::Shale; w.grid.cell_count()].into(), n, n);
            let cell = w.grid.id(0, n / 2, n / 2);
            let neighbors = w.grid.neighbors(cell);
            let i = cell as usize;
            let j = neighbors[0] as usize;
            for c in [i, j, neighbors[2] as usize, neighbors[6] as usize] {
                w.ocean[c] = 0;
                w.hydrology.lake_id[c] = NONE;
                w.elevation_m[c] = 0.;
            }
            w.hydrology.receiver[i] = j as u32;
            w.hydrology.discharge_m3s[i] = 100.;
            w.hydrology.discharge_m3s[j] = 500.;
            w.elevation_m[i] = 0.001 * w.grid.neighbor_distance(cell, 0);
            let plain = w.river_section(cell).unwrap();
            // Near a junction two different discharges must not be
            // blended into a third, fictitious one by point sampling.
            let (lat, lon) = w.cell_lat_lon(cell);
            let (_, next_lon) = w.cell_lat_lon(j as u32);
            let sample = w.sample_point(lat, lon + 0.4 * (next_lon - lon));
            assert_eq!(sample.cell, cell);
            assert_eq!(sample.hydrology.discharge_m3s, 100.);
            assert_eq!(sample.hydrology.river_section, Some(plain));
            let density = w.settings.planet.mean_density_kg_m3;
            w.settings.planet.mean_density_kg_m3 = density / 2;
            let lighter = w.river_section(cell).unwrap();
            assert!(
                (lighter.velocity_m_s() / plain.velocity_m_s() - 0.5_f64.powf(0.4)).abs() < 1e-12
            );
            w.settings.planet.mean_density_kg_m3 = density;
            let shale = w.material;
            w.material = MaterialMap::new(
                vec![Material::Crystalline; w.grid.cell_count()].into(),
                n,
                n,
            );
            let rock = w.river_section(cell).unwrap();
            assert!(rock.width_m() < plain.width_m() && rock.mean_depth_m() > plain.mean_depth_m());
            w.material = shale;
            w.elevation_m[neighbors[2] as usize] = 4000.;
            assert_eq!(w.river_section(cell), Some(plain));
            w.elevation_m[neighbors[6] as usize] = 4000.;
            assert!(w.river_section(cell).unwrap().width_m() < plain.width_m());
            w.elevation_m[neighbors[6] as usize] = 0.;
            w.ocean[j] = 1;
            w.elevation_m[j] = -5000.;
            assert_eq!(w.river_section(cell), Some(plain));
            w.ocean[j] = 0;
            let id = w.hydrology.lakes.len() as u32;
            w.hydrology.lakes.push(Lake {
                id,
                kind: LakeKind::Fresh,
                minimum_cell: j as u32,
                spill_cell: j as u32,
                level_m: 0.,
                area_m2: 1.,
                volume_m3: 5000.,
                evaporated_m3: 0.,
                outflow_m3: 0.,
                inflow_m3: 0.,
            });
            w.hydrology.lake_id[j] = id;
            assert_eq!(w.river_section(cell), Some(plain));
            w.hydrology.lakes[id as usize].level_m = f64::from(w.elevation_m[i]);
            assert!(w.river_section(cell).unwrap().velocity_m_s() < plain.velocity_m_s());
            w.hydrology.lake_id[i] = id;
            assert!(w.river_section(cell).is_none());
            w.hydrology.lake_id[i] = NONE;
            w.ocean[i] = 1;
            assert!(w.river_section(cell).is_none());
            w.ocean[i] = 0;
            w.hydrology.discharge_m3s[i] = 0.;
            assert!(w.river_section(cell).is_none());
            w.settings.river_min_m3s = 100.;
            w.hydrology.discharge_m3s[i] = 99.;
            assert!(w.river_section(cell).is_none());
            w.hydrology.discharge_m3s[i] = 100.;
            w.hydrology.receiver[i] = cell;
            assert!(w.river_section(cell).is_none());
            plain
        };
        let a = controlled(32);
        let b = controlled(64);
        assert!((a.width_m() / b.width_m() - 1.).abs() < 1e-7);
        assert!((a.velocity_m_s() / b.velocity_m_s() - 1.).abs() < 1e-7);
    }

    #[test]
    fn confluences_have_exactly_one_outgoing_section() {
        let world = fixture(64);
        let mut incoming = vec![(0, 0.); world.grid.cell_count()];
        let mut traced = vec![false; world.grid.cell_count()];
        for path in &world.hydrology.rivers {
            for edge in path.cells.windows(2) {
                let i = edge[0] as usize;
                assert!(!traced[i]);
                traced[i] = true;
                let section = world.river_section(edge[0]).unwrap();
                assert_eq!(world.hydrology.receiver[i], edge[1]);
                assert_eq!(section.discharge_m3s(), world.hydrology.discharge_m3s[i]);
                let (count, sum) = &mut incoming[edge[1] as usize];
                *count += 1;
                *sum += section.discharge_m3s();
            }
        }
        let mut joins = 0;
        for (i, (count, sum)) in incoming.into_iter().enumerate() {
            let section = world.river_section(i as u32);
            assert_eq!(traced[i], section.is_some());
            if count >= 2 && traced[i] {
                let section = section.unwrap();
                let (lat, lon) = world.cell_lat_lon(i as u32);
                assert_eq!(
                    world.sample_point(lat, lon).hydrology.river_section,
                    Some(section)
                );
                assert!(section.discharge_m3s() >= sum * (1. - 1e-12));
                joins += 1;
            }
        }
        assert!(joins > 0);
    }
}
