//! Published monthly climate at the captured epoch. Only the native
//! climate grid is retained, independent of terrain resolution.
use super::{CubePoint, ToolSurface};
use daena_worldgen as worldgen;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct OrbitalMonth(u8);

impl TryFrom<u8> for OrbitalMonth {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if (1..=12).contains(&value) {
            Ok(Self(value))
        } else {
            Err("orbital month must be 1 through 12")
        }
    }
}

impl From<OrbitalMonth> for u8 {
    fn from(month: OrbitalMonth) -> u8 {
        month.0
    }
}

impl OrbitalMonth {
    /// Month 1 is centred on the northern spring equinox.
    pub fn index(self) -> usize {
        usize::from(self.0 - 1)
    }
}

#[derive(Debug)]
pub(super) struct SeasonalFields {
    grid: worldgen::CubeSphere,
    ocean: Vec<f32>,
    open_faces: Vec<u8>,
    snow: Vec<u16>,
    // Every cell with no sea ice throughout the year shares slot zero.
    // Preserve both fields at engine precision, including shallow shelves.
    // A climate grid has at most 6 * 64² cells. Two u16 indices fit
    // in the space formerly used for one ice index.
    pack_index: Vec<u16>,
    current_index: Vec<u16>,
    pack: Box<[[[f32; 2]; 12]]>,
    freezing_c: f64,
    // East and north, in tenths of a millimetre per second.
    currents: Box<[[[i16; 2]; 12]]>,
    wind_mm_s: Vec<i16>,
    precipitation: Vec<f32>,
    // Annual storm passages relative to this world's maximum, and
    // potential intensity. Keep both on the solver grid.
    storms: Vec<[f32; 2]>,
}

impl SeasonalFields {
    pub(super) fn new(
        field: worldgen::ClimateField,
        freezing_c: f64,
        tracks: Vec<f32>,
        intensity: Vec<f32>,
    ) -> Self {
        let peak = tracks.iter().copied().fold(0f32, f32::max);
        let storms = tracks
            .into_iter()
            .zip(intensity)
            .map(|(t, i)| [if peak > 0. { t / peak } else { 0. }, i])
            .collect();
        let n = field.grid.cell_count();
        assert!(n <= u16::MAX as usize);
        let mut pack = vec![[[0.; 2]; 12]];
        let mut pack_index = vec![0; n];
        for (month, thickness) in field.sea_ice_thickness_m.chunks_exact(n).enumerate() {
            for (i, &h) in thickness.iter().enumerate() {
                if h <= 0. {
                    continue;
                }
                if pack_index[i] == 0 {
                    pack_index[i] = pack.len() as u16;
                    pack.push([[0.; 2]; 12]);
                }
                pack[pack_index[i] as usize][month] = [field.s_ocean[month * n + i], h];
            }
        }
        drop(field.s_ocean);
        drop(field.sea_ice_thickness_m);
        // Inland, closed and stationary cells share the same zero year.
        // Keep all months of a moving cell together for annual sampling.
        let mut current_index = vec![0; n];
        let mut currents = vec![[[0; 2]; 12]];
        for (month, plane) in field.ocean_current_ms.chunks_exact(n).enumerate() {
            for (i, v) in plane.iter().enumerate() {
                let packed = v.map(|c| (c * 10_000.).round() as i16);
                if packed == [0; 2] {
                    continue;
                }
                if current_index[i] == 0 {
                    current_index[i] = currents.len() as u16;
                    currents.push([[0; 2]; 12]);
                }
                currents[usize::from(current_index[i])][month] = packed;
            }
        }
        drop(field.ocean_current_ms);
        Self {
            grid: field.grid,
            ocean: field.ocean_fraction,
            open_faces: field.ocean_open_faces,
            freezing_c,
            currents: currents.into_boxed_slice(),
            current_index,
            snow: field
                .s_land
                .iter()
                .map(|s| (s * 65535.).round() as u16)
                .collect(),
            pack_index,
            pack: pack.into_boxed_slice(),
            // The solver bounds the band wind at 8.1 m/s and its thermal
            // correction at 5 m/s. Keep millimetre-per-second precision.
            wind_mm_s: field
                .wind
                .iter()
                .map(|v| (v * 1000.).round() as i16)
                .collect(),
            precipitation: field.p_mm,
            storms,
        }
    }

    pub(super) fn heap_bytes(&self) -> usize {
        (self.ocean.capacity() + self.precipitation.capacity()) * std::mem::size_of::<f32>()
            + self.storms.capacity() * std::mem::size_of::<[f32; 2]>()
            + self.open_faces.capacity()
            + (self.pack_index.capacity() + self.current_index.capacity())
                * std::mem::size_of::<u16>()
            + std::mem::size_of_val(&*self.pack)
            + self.snow.capacity() * std::mem::size_of::<u16>()
            + std::mem::size_of_val(&*self.currents)
            + self.wind_mm_s.capacity() * std::mem::size_of::<i16>()
    }

    #[cfg(test)]
    pub(super) fn empty(grid: worldgen::CubeSphere) -> Self {
        let n = grid.cell_count();
        Self {
            grid,
            ocean: vec![1.; n],
            open_faces: vec![15; n],
            snow: vec![0; 12 * n],
            pack_index: vec![0; n],
            pack: Box::new([[[0.; 2]; 12]]),
            freezing_c: 0.,
            current_index: vec![0; n],
            currents: Box::new([[[0; 2]; 12]]),
            wind_mm_s: vec![0; 36 * n],
            precipitation: vec![0.; 12 * n],
            storms: vec![[0.; 2]; n],
        }
    }

    // Restrict current interpolation to the local patch connected through
    // the solver's wet faces. A diagonal needs a wet route inside the
    // stencil. Going round a distant headland cannot connect two taps.
    fn current_stencil(&self, p: CubePoint) -> ([u32; 4], [f64; 4]) {
        let (cells, mut weights) = self.grid.bilinear_stencil(p);
        if cells.iter().any(|&id| self.open_faces[id as usize] != 15) {
            let mut centre = 0;
            for k in 1..4 {
                if weights[k] > weights[centre] {
                    centre = k;
                }
            }
            // No velocity was solved here. A mixed footprint can be split
            // by an isthmus even though part of it is open water.
            if self.open_faces[cells[centre] as usize] == 0 {
                return (cells, [0.; 4]);
            }
            let mut connected = [false; 4];
            connected[centre] = true;
            let mut pending = 1u8 << centre;
            while pending != 0 {
                let k = pending.trailing_zeros() as usize;
                pending &= pending - 1;
                let open = self.open_faces[cells[k] as usize];
                if open == 0 {
                    continue;
                }
                let neighbours = self.grid.edge_neighbors(cells[k]);
                for j in 0..4 {
                    if !connected[j]
                        && weights[j] > 0.
                        && neighbours
                            .iter()
                            .enumerate()
                            .any(|(side, &id)| id == cells[j] && open & (1 << side) != 0)
                    {
                        connected[j] = true;
                        pending |= 1 << j;
                    }
                }
            }
            for k in 0..4 {
                if !connected[k] {
                    weights[k] = 0.;
                }
            }
        }
        for k in 0..4 {
            weights[k] *= f64::from(self.ocean[cells[k] as usize]);
        }
        (cells, weights)
    }

    // Sea ice is relative to ocean area, including in mixed cells.
    #[inline]
    fn sea_ice(&self, point: CubePoint, m: usize) -> [f64; 2] {
        let (ids, weights) = self.grid.bilinear_stencil(point);
        let mut area = 0.;
        let mut cover = 0.;
        let mut thickness = 0.;
        for (id, w) in ids.into_iter().zip(weights) {
            let i = id as usize;
            let wet = w * f64::from(self.ocean[i]);
            let [c, h] = self.pack[self.pack_index[i] as usize][m];
            area += wet;
            cover += wet * f64::from(c);
            thickness += wet * f64::from(h);
        }
        // A round trip through longitude and latitude can leave tiny
        // weights on neighbours at an otherwise coincident cell centre.
        if area > 1e-12 {
            [cover / area, thickness / area]
        } else {
            [0.; 2]
        }
    }

    #[inline]
    fn land_season(&self, point: CubePoint, m: usize) -> [f64; 2] {
        let (ids, weights) = self.grid.bilinear_stencil(point);
        let base = m * self.grid.cell_count();
        let mut area = 0.;
        let mut snow = 0.;
        let mut rain = 0.;
        for (id, w) in ids.into_iter().zip(weights) {
            let i = id as usize;
            let land = w * (1. - f64::from(self.ocean[i]));
            area += land;
            snow += land * f64::from(self.snow[base + i]);
            // Precipitation is atmospheric. Ocean taps also carry rain
            // into the regional climate sampled over a coast or island.
            rain += w * f64::from(self.precipitation[base + i]);
        }
        [
            if area > 1e-12 {
                snow / (area * 65535.)
            } else {
                0.
            },
            rain,
        ]
    }
}

impl ToolSurface {
    /// Relative annual passage density and potential intensity, both 0..1.
    pub fn storm_activity(&self, point: impl Into<CubePoint>) -> [f64; 2] {
        let (cells, weights) = self.seasons.grid.bilinear_stencil(point.into());
        let mut result = [0.; 2];
        for (c, w) in cells.into_iter().zip(weights) {
            let [track, intensity] = self.seasons.storms[c as usize];
            result[0] += w * f64::from(track);
            result[1] += w * f64::from(intensity);
        }
        result
    }

    pub fn month_days(&self, month: OrbitalMonth) -> f64 {
        self.orbital_days * self.orbital_month_weights[month.index()] / 12.
    }

    /// End-of-month sea ice fraction and volume per ocean area in metres.
    pub fn sea_ice(&self, point: impl Into<CubePoint>, month: OrbitalMonth) -> [f64; 2] {
        self.seasons.sea_ice(point.into(), month.index())
    }

    /// End-of-month land snow fraction and regional precipitation in mm.
    pub fn land_season(&self, point: impl Into<CubePoint>, month: OrbitalMonth) -> [f64; 2] {
        self.seasons.land_season(point.into(), month.index())
    }

    /// The same liquid temperature proxy as upper-ocean heat advection.
    /// Clamp before spatial and orbital averaging, never after. Ignore dry
    /// taps and leave unresolved water without a marine reading.
    pub fn marine_temperature_c(
        &self,
        p: impl Into<CubePoint>,
        month: Option<OrbitalMonth>,
    ) -> Option<f64> {
        let s = &self.seasons;
        // The climate signal spans the entire wet footprint. The current
        // solver can close a mixed cell containing several pieces of sea.
        // Applying that flow barrier to the regional temperature estimate
        // would draw a false thermal front at the edge of the cell.
        let (cells, weights) = s.grid.bilinear_stencil(p);
        let mut total = 0.;
        let mut area = 0.;
        for (cell, w) in cells.into_iter().zip(weights) {
            let wet = w * f64::from(s.ocean[cell as usize]);
            if wet == 0. {
                continue;
            }
            let t = self.monthly_sea_level_c.cell_year(cell);
            let liquid = |m: usize| t[m].max(s.freezing_c);
            let value = match month {
                Some(month) => liquid(month.index()),
                None => {
                    self.orbital_month_weights
                        .iter()
                        .enumerate()
                        .map(|(m, w)| w * liquid(m))
                        .sum::<f64>()
                        / 12.
                }
            };
            area += wet;
            total += wet * value;
        }
        if area > 1e-12 {
            Some(total / area)
        } else {
            None
        }
    }

    /// Ocean-area weighted upper-ocean flow towards east and north in m/s.
    /// Rotate each native vector into a common frame before blending near
    /// the poles or across cube faces. Annual flow is a vector mean.
    pub fn ocean_current_ms(&self, p: [f64; 3], month: Option<OrbitalMonth>) -> Option<[f64; 2]> {
        let s = &self.seasons;
        let (cells, weights) = s.current_stencil(p.into());
        let mut area = 0.;
        let mut flow = [0.; 3];
        for (cell, wet) in cells.into_iter().zip(weights) {
            if wet == 0. {
                continue;
            }
            let year = &s.currents[usize::from(s.current_index[cell as usize])];
            let at = |m: usize| year[m].map(f64::from);
            let [east, north] = match month {
                Some(month) => at(month.index()),
                None => {
                    let mut mean = [0.; 2];
                    for (m, w) in self.orbital_month_weights.iter().enumerate() {
                        let v = at(m);
                        mean[0] += w * v[0] / 12.;
                        mean[1] += w * v[1] / 12.;
                    }
                    mean
                }
            };
            let [x, y, z] = s.grid.position(cell);
            let r = x.hypot(y);
            flow[0] += wet * (-east * y - north * z * x) / r;
            flow[1] += wet * (east * x - north * z * y) / r;
            flow[2] += wet * north * r;
            area += wet;
        }
        (area > 1e-12).then(|| project_flow(p, flow.map(|v| v / (area * 10_000.))))
    }

    /// Flow towards geographic east and north in m/s. Interpolate the
    /// Cartesian vector before projecting, including across the dateline.
    pub fn wind_ms(&self, p: [f64; 3], month: Option<OrbitalMonth>) -> [f64; 2] {
        let s = &self.seasons;
        let (cells, weights) = s.grid.bilinear_stencil(p);
        let n = s.grid.cell_count();
        let component = |axis| {
            let at = |m: usize| {
                let start = (m * 3 + axis) * n;
                cells
                    .into_iter()
                    .zip(weights)
                    .map(|(i, w)| w * f64::from(s.wind_mm_s[start + i as usize]))
                    .sum::<f64>()
                    / 1000.
            };
            match month {
                Some(month) => at(month.index()),
                None => {
                    self.orbital_month_weights
                        .iter()
                        .enumerate()
                        .map(|(m, w)| w * at(m))
                        .sum::<f64>()
                        / 12.
                }
            }
        };
        project_flow(p, std::array::from_fn(component))
    }
}

fn project_flow(p: [f64; 3], [x, y, z]: [f64; 3]) -> [f64; 2] {
    let r = p[0].hypot(p[1]);
    if r < 1e-12 {
        return [0.; 2];
    }
    [
        (p[0] * y - p[1] * x) / r,
        r * z - p[2] * (p[0] * x + p[1] * y) / r,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_readings_distinguish_still_water_from_closed_cells_and_rotate_at_seams() {
        let mut s = ToolSurface::synthetic(8);
        let p = [-1., 0., 0.];
        assert_eq!(s.ocean_current_ms(p, None), Some([0.; 2]));
        let (ids, _) = s.seasons.grid.bilinear_stencil(p);
        s.seasons.currents = Box::new([[[0; 2]; 12], [[1000, 0]; 12]]);
        for id in ids {
            s.seasons.current_index[id as usize] = 1;
        }
        // The local east axis is continuous on either side of ±180°.
        for y in [-1e-9, 1e-9] {
            let [east, north] = s.ocean_current_ms([-1., y, 0.], None).unwrap();
            assert!((0.099..=0.1).contains(&east) && north.abs() < 1e-7);
        }
        for id in ids {
            s.seasons.open_faces[id as usize] = 0;
        }
        assert_eq!(s.ocean_current_ms(p, None), None);
    }

    #[test]
    fn current_samples_do_not_cross_a_closed_strait_or_a_dry_diagonal() {
        let grid = worldgen::CubeSphere::new(8, 6_371_000.).unwrap();
        let p = CubePoint::from([1., -0.01, -0.01]);
        let (ids, w) = grid.bilinear_stencil(p);
        assert!(w[0] > w[1] && w[0] > w[2]);
        let mut fields = SeasonalFields::empty(grid);
        assert_eq!(fields.current_stencil(p).1, w);
        // Two wet columns with both horizontal connections closed.
        for i in ids {
            fields.open_faces[i as usize] = 0b1010;
        }
        assert_eq!(fields.current_stencil(p).1, [w[0], 0., w[2], 0.]);
        fields.open_faces[ids[0] as usize] = 0;
        assert_eq!(fields.current_stencil(p).1, [0.; 4]);
        fields.ocean[ids[0] as usize] = 0.;
        assert_eq!(fields.current_stencil(p).1, [0.; 4]);
    }

    #[test]
    fn temperature_uses_wet_area_across_a_flow_barrier_and_clamps_before_averaging() {
        let mut s = ToolSurface::synthetic(8);
        let grid = &s.seasons.grid;
        let (ids, _) = grid.bilinear_stencil([1., 0., 0.]);
        let n = grid.cell_count();
        let mut t = vec![0.; 12 * n];
        s.seasons.freezing_c = -2.;
        for (k, id) in ids.into_iter().enumerate() {
            let i = id as usize;
            s.seasons.open_faces[i] = 0;
            s.seasons.ocean[i] = [1., 0.5, 0., 0.][k];
            for m in 0..12 {
                t[i + m * n] = [-20., 10., 50., 50.][k];
            }
        }
        s.monthly_sea_level_c = worldgen::MonthlyGrid::new(grid, &t);
        // Water on either side of the boundary sees the same local climate.
        for y in [-1e-9, 0., 1e-9] {
            let c = s.marine_temperature_c([1., y, 0.], None).unwrap();
            assert!((c - 2.).abs() < 1e-6);
        }
        assert_eq!(s.marine_temperature_c(grid.position(ids[2]), None), None);
    }

    #[test]
    fn coastal_cover_uses_each_surface_area_and_rain_uses_the_whole_cell() {
        let grid = worldgen::CubeSphere::new(8, 6_371_000.).unwrap();
        let point = CubePoint::from([1., 0., 0.]);
        let (ids, weights) = grid.bilinear_stencil(point);
        assert_eq!(weights, [0.25; 4]);
        let mut fields = SeasonalFields::empty(grid);
        fields.pack = Box::new([[[0.; 2]; 12], [[1., 2.]; 12]]);
        for (k, id) in ids.into_iter().enumerate() {
            let i = id as usize;
            fields.ocean[i] = [0., 0.5, 1., 1.][k];
            fields.snow[i] = if k == 0 { u16::MAX } else { 0 };
            fields.pack_index[i] = u16::from(k == 1);
            fields.precipitation[i] = 10. * (k + 1) as f32;
        }
        assert_eq!(fields.land_season(point, 0), [2. / 3., 25.]);
        assert_eq!(fields.sea_ice(point, 0), [0.2, 0.4]);
        assert_eq!(
            fields.sea_ice(fields.grid.position(ids[0]).into(), 0),
            [0., 0.]
        );
        assert_eq!(
            fields.land_season(fields.grid.position(ids[2]).into(), 0)[0],
            0.
        );
    }
}
