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
    snow: Vec<u16>,
    // Every cell with no sea ice throughout the year shares slot zero.
    // Preserve both fields at engine precision, including shallow shelves.
    pack_index: Vec<u32>,
    pack: Box<[[[f32; 2]; 12]]>,
    wind_mm_s: Vec<i16>,
    precipitation: Vec<f32>,
}

impl SeasonalFields {
    pub(super) fn new(field: worldgen::ClimateField) -> Self {
        let n = field.grid.cell_count();
        let mut pack = vec![[[0.; 2]; 12]];
        let mut pack_index = vec![0; n];
        for (month, thickness) in field.sea_ice_thickness_m.chunks_exact(n).enumerate() {
            for (i, &h) in thickness.iter().enumerate() {
                if h <= 0. {
                    continue;
                }
                if pack_index[i] == 0 {
                    pack_index[i] = pack.len() as u32;
                    pack.push([[0.; 2]; 12]);
                }
                pack[pack_index[i] as usize][month] = [field.s_ocean[month * n + i], h];
            }
        }
        drop(field.s_ocean);
        drop(field.sea_ice_thickness_m);
        Self {
            grid: field.grid,
            ocean: field.ocean_fraction,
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
        }
    }

    pub(super) fn heap_bytes(&self) -> usize {
        (self.ocean.capacity() + self.precipitation.capacity()) * std::mem::size_of::<f32>()
            + self.pack_index.capacity() * std::mem::size_of::<u32>()
            + std::mem::size_of_val(&*self.pack)
            + self.snow.capacity() * std::mem::size_of::<u16>()
            + self.wind_mm_s.capacity() * std::mem::size_of::<i16>()
    }

    #[cfg(test)]
    pub(super) fn empty(grid: worldgen::CubeSphere) -> Self {
        let n = grid.cell_count();
        Self {
            grid,
            ocean: vec![1.; n],
            snow: vec![0; 12 * n],
            pack_index: vec![0; n],
            pack: Box::new([[[0.; 2]; 12]]),
            wind_mm_s: vec![0; 36 * n],
            precipitation: vec![0.; 12 * n],
        }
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
        let [x, y, z] = std::array::from_fn(component);
        let r = p[0].hypot(p[1]);
        if r < 1e-12 {
            return [0.; 2];
        }
        [
            (p[0] * y - p[1] * x) / r,
            r * z - p[2] * (p[0] * x + p[1] * y) / r,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            fields.pack_index[i] = u32::from(k == 1);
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
