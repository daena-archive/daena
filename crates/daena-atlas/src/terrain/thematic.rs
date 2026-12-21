//! One set of colour keys and point samples for Studio and regional PNGs.
//! Continuous keys clamp only the paint. Inspect retains the measured value.
use super::{render, AtlasTerrain, RowDetail, TerrainCover, TerrainSample};
use crate::{control, style::*};
use daena_physical::engine::{OrbitalMonth, ToolSurface};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

type Rgb = [u8; 3];
type Class = (&'static str, Rgb);
type Ramp = &'static [(f64, Rgb)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Biome,
    Geology,
    Hydrology,
    Bathymetry,
    Temperature,
    SummerTemperature,
    WinterTemperature,
    Precipitation,
    SummerPrecipitation,
    WinterPrecipitation,
    Aridity,
    Freeze,
    Genesis,
    Tracks,
    Earthquake,
    Volcanic,
}
use Theme::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeLegend {
    pub title: String,
    pub unit: String,
    pub stops: Vec<(String, Rgb)>,
    pub classes: Vec<(String, Rgb)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeReading {
    pub title: String,
    pub value: String,
    pub color: Rgb,
}

const OCEAN: Class = ("Ocean", [43, 83, 112]);
const LAKE: Class = ("Lake", [77, 158, 187]);
const LAND: Class = ("Land", [205, 197, 172]);
const MISSING: Class = ("Unavailable", [140, 146, 150]);
const HYDRO: [Class; 4] = [
    OCEAN,
    ("Overflowing lake", [24, 148, 166]),
    ("Closed lake", [92, 83, 156]),
    ("Salt flat", [255, 248, 232]),
];
const ROCK: [Class; 5] = [
    ("Crystalline basement", [170, 103, 116]),
    ("Volcanic rock", [94, 79, 108]),
    ("Sandstone", [218, 150, 77]),
    ("Shale", [100, 142, 134]),
    ("Loose sediment", [239, 213, 154]),
];
const FREEZE: [Class; 3] = [
    ("No month", [218, 181, 125]),
    ("Some months", [124, 185, 209]),
    ("All months", [229, 245, 255]),
];
// Indices match control::biome_group. Legend swatches omit the subtle relief tint.
const GROUPS: [Rgb; 10] = [
    [43, 83, 112],
    [237, 248, 251],
    [160, 166, 143],
    [147, 126, 134],
    [181, 182, 115],
    [163, 190, 83],
    [232, 192, 125],
    [196, 149, 85],
    [83, 140, 89],
    [23, 95, 75],
];
// Loaded once, independently of terrain resolution and session count.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Ramps {
    temperature: [(f64, Rgb); 6],
    annual_precipitation: [(f64, Rgb); 6],
    monthly_precipitation: [(f64, Rgb); 6],
    aridity: [(f64, Rgb); 5],
    runoff: [(f64, Rgb); 6],
    depth: [(f64, Rgb); 6],
    storm: [(f64, Rgb); 6],
    hazard: [(f64, Rgb); 5],
}
static RAMPS: std::sync::LazyLock<Ramps> = std::sync::LazyLock::new(|| {
    serde_json::from_str(TERRAIN_RAMPS_JSON).expect("bundled terrain ramps")
});

struct Key {
    title: &'static str,
    unit: &'static str,
    ramp: Ramp,
    classes: &'static [Class],
}

impl Theme {
    pub fn for_id(id: &str) -> Option<Self> {
        Some(match id {
            BIOME_STYLE_ID => Biome,
            GEOLOGY_STYLE_ID => Geology,
            HYDROLOGY_STYLE_ID => Hydrology,
            BATHYMETRY_STYLE_ID => Bathymetry,
            TEMPERATURE_STYLE_ID => Temperature,
            TEMPERATURE_NH_SUMMER_STYLE_ID => SummerTemperature,
            TEMPERATURE_NH_WINTER_STYLE_ID => WinterTemperature,
            PRECIPITATION_STYLE_ID => Precipitation,
            PRECIPITATION_NH_SUMMER_STYLE_ID => SummerPrecipitation,
            PRECIPITATION_NH_WINTER_STYLE_ID => WinterPrecipitation,
            ARIDITY_STYLE_ID => Aridity,
            FREEZE_STYLE_ID => Freeze,
            STORMS_STYLE_ID => Genesis,
            STORM_TRACKS_STYLE_ID => Tracks,
            EARTHQUAKE_STYLE_ID => Earthquake,
            VOLCANIC_STYLE_ID => Volcanic,
            _ => return None,
        })
    }
    pub fn terrain_only(self) -> bool {
        matches!(self, Geology | Earthquake | Volcanic)
    }
    pub fn fixed_month(self) -> Option<OrbitalMonth> {
        match self {
            SummerTemperature | SummerPrecipitation => 4.try_into().ok(),
            WinterTemperature | WinterPrecipitation => 10.try_into().ok(),
            _ => None,
        }
    }
    fn key(self, monthly: bool) -> Key {
        let (title, unit, ramp, classes): (_, _, Ramp, &'static [Class]) = match self {
            Biome => ("Biome group", "", &[], &[OCEAN, LAKE, MISSING]),
            Geology => ("Exposed material", "", &[], &ROCK),
            Hydrology => ("Mean runoff", "mm/day", &RAMPS.runoff, &HYDRO),
            Bathymetry => ("Ocean depth", "m", &RAMPS.depth, &[LAND, LAKE]),
            Temperature | SummerTemperature | WinterTemperature => {
                if monthly {
                    ("Monthly air temperature", "°C", &RAMPS.temperature, &[])
                } else {
                    ("Mean air temperature", "°C", &RAMPS.temperature, &[])
                }
            }
            Precipitation | SummerPrecipitation | WinterPrecipitation => {
                if monthly {
                    (
                        "Regional precipitation",
                        "mm/month",
                        &RAMPS.monthly_precipitation,
                        &[OCEAN, LAKE],
                    )
                } else {
                    (
                        "Precipitation",
                        "mm/orbit",
                        &RAMPS.annual_precipitation,
                        &[OCEAN, LAKE],
                    )
                }
            }
            Aridity => (
                "Annual moisture deficit",
                "%",
                &RAMPS.aridity,
                &[OCEAN, LAKE],
            ),
            Freeze => ("Monthly air below 0 °C", "", &[], &FREEZE),
            Genesis => ("Storm genesis · annual", "% of peak", &RAMPS.storm, &[]),
            Tracks => ("Storm passages · annual", "% of peak", &RAMPS.storm, &[]),
            Earthquake => ("Earthquake hazard", "% of scale", &RAMPS.hazard, &[]),
            Volcanic => ("Volcanic hazard", "% of scale", &RAMPS.hazard, &[]),
        };
        Key {
            title,
            unit,
            ramp,
            classes,
        }
    }
    pub fn legend(self, monthly: bool) -> ThemeLegend {
        let key = self.key(monthly || self.fixed_month().is_some());
        let mut classes: Vec<_> = key
            .classes
            .iter()
            .map(|&(name, c)| (name.to_owned(), c))
            .collect();
        match self {
            Biome => classes.extend(
                GROUPS
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, &c)| (control::biome_group_name(i as i32).to_owned(), c)),
            ),
            Geology => classes.extend([OCEAN, LAKE, MISSING].map(|(s, c)| (s.into(), c))),
            Hydrology | Aridity => classes.push((MISSING.0.into(), MISSING.1)),
            _ => {}
        }
        ThemeLegend {
            title: key.title.into(),
            unit: key.unit.into(),
            stops: key.ramp.iter().map(|(v, c)| (v.to_string(), *c)).collect(),
            classes,
        }
    }
}

#[derive(Clone, Copy)]
enum Reading {
    Number(f64),
    Category(Class),
}
use Reading::*;

impl Reading {
    fn color(self, key: &Key) -> Rgb {
        match self {
            Category((_, color)) => color,
            Number(value) => {
                let mut prev = key.ramp[0];
                for &(v, c) in &key.ramp[1..] {
                    if value <= v {
                        let t = ((value - prev.0) / (v - prev.0)).max(0.);
                        return std::array::from_fn(|i| {
                            (f64::from(prev.1[i]) * (1. - t) + f64::from(c[i]) * t).round() as u8
                        });
                    }
                    prev = (v, c);
                }
                prev.1
            }
        }
    }
    fn inspect(self, key: &Key) -> ThemeReading {
        let value = match self {
            Category((name, _)) => name.to_owned(),
            Number(x) => {
                let text = match key.unit {
                    "mm/day" if x >= 65.025 => "≥ 65".into(),
                    "mm/day" if x == 0. => "Below 0.001".into(),
                    "mm/day" => format!("{x:.3}"),
                    "mm/month" | "mm/orbit" => format!("{:.0}", x.round()),
                    "°C" if x == 0. => "0.00".into(),
                    _ if x > 0. && x < 0.005 => "< 0.005".into(),
                    _ => format!("{x:.2}"),
                };
                format!("{text} {}", key.unit)
            }
        };
        ThemeReading {
            title: key.title.into(),
            value,
            color: self.color(key),
        }
    }
}

pub(super) fn drainage_cell(
    surface: &ToolSurface,
    sample: TerrainSample,
    cell: u32,
    cells: [u32; 4],
    weights: [f64; 4],
) -> Option<u32> {
    match sample.cover {
        TerrainCover::Ocean => None,
        TerrainCover::Lake => sample.lake.map(|lake| lake.cell as u32),
        TerrainCover::Land if !surface.ocean(cell) && !surface.wet_lake(cell) => Some(cell),
        TerrainCover::Land => cells
            .into_iter()
            .zip(weights)
            .filter(|&(c, w)| w > super::WEIGHT_EPS && !surface.ocean(c) && !surface.wet_lake(c))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c),
    }
}

fn interpolate<T: Copy + Into<f64>>(values: &[T], cells: [u32; 4], weights: [f64; 4]) -> f64 {
    cells
        .into_iter()
        .zip(weights)
        .map(|(c, w)| values[c as usize].into() * w)
        .sum()
}

pub(super) fn hazards(s: &ToolSurface, cells: [u32; 4], weights: [f64; 4]) -> [u32; 2] {
    [&s.earthquake_hazard, &s.volcanic_hazard]
        .map(|values| (interpolate(values, cells, weights) * 1e6 / 255.).round() as u32)
}

pub(super) fn genesis(s: &ToolSurface, cells: [u32; 4], weights: [f64; 4]) -> u32 {
    interpolate(&s.storm_genesis_ppm, cells, weights).round() as u32
}

impl Theme {
    fn sample(
        self,
        t: &AtlasTerrain,
        p: [f64; 3],
        ground: f64,
        fields: impl FnOnce() -> TerrainSample,
    ) -> Reading {
        let s = t.surface();
        if self == Tracks {
            return Number((s.storm_activity(p)[0] * 1e6).round() / 10000.);
        }
        let (cells, weights) = s.bilinear_stencil(p);
        // These layers span both land and ocean. Avoid the entire elevation
        // and river pass for fields that do not depend on the displayed bed.
        match self {
            Earthquake | Volcanic => {
                return Number(
                    hazards(s, cells, weights)[usize::from(self == Volcanic)] as f64 / 10000.,
                )
            }
            Genesis => return Number(genesis(s, cells, weights) as f64 / 10000.),
            _ => {}
        }
        let f = fields();
        let air = || match f.cover {
            TerrainCover::Land => f.height,
            TerrainCover::Ocean => t.sea_m,
            TerrainCover::Lake => f
                .lake
                .map_or(t.sea_m, |l| f64::from(t.lake_level_mm(l.cell)) / 1000.),
        };
        let local = || t.local_climate(p, cells, weights, air());
        match self {
            Bathymetry => {
                return match f.cover {
                    TerrainCover::Ocean => Number((t.sea_m - f.height).max(0.)),
                    TerrainCover::Lake => Category(LAKE),
                    TerrainCover::Land => Category(LAND),
                }
            }
            Temperature | SummerTemperature | WinterTemperature => {
                let climate = local();
                return Number(
                    (100. * climate.season.map_or(climate.annual_c, |m| m.temperature_c)).round()
                        / 100.,
                );
            }
            Freeze => {
                let c = local();
                let index = if (c.warm_c * 100.).round() < 0. {
                    2
                } else if (c.cold_c * 100.).round() < 0. {
                    1
                } else {
                    0
                };
                return Category(FREEZE[index]);
            }
            _ => {}
        }
        match f.cover {
            TerrainCover::Ocean => return Category(OCEAN),
            TerrainCover::Lake => {
                return Category(if self == Hydrology {
                    if f.lake.is_some_and(|l| s.overflowing_lake(l.cell as u32)) {
                        HYDRO[1]
                    } else {
                        HYDRO[2]
                    }
                } else {
                    LAKE
                })
            }
            TerrainCover::Land => {}
        }
        match self {
            Biome => {
                // Displace only land boundaries. Native centres and the
                // detailed water mask take precedence over the warp.
                let centre_weight = weights.into_iter().fold(0., f64::max);
                let amount = super::smoothstep(0.9, 0.5, centre_weight);
                let displaced = super::imagery::warp_direction(t, p, ground);
                let warped = s.cell_at_direction(super::unit(std::array::from_fn(|i| {
                    p[i] + amount * (displaced[i] - p[i])
                })));
                let Some(c) = drainage_cell(s, f, warped, cells, weights) else {
                    return Category(MISSING);
                };
                let group = control::biome_group(i32::from(s.biome_class[c as usize]));
                // Tint relative to the local terrain, independent of planet radius.
                let base = interpolate(&t.elevation_m, cells, weights);
                let relief = interpolate(&t.relief_m, cells, weights);
                let gain = 1. + 0.08 * ((f.height - base) / relief.max(10.)).clamp(-1., 1.);
                let color =
                    GROUPS[group as usize].map(|channel| (f64::from(channel) * gain).round() as u8);
                Category((control::biome_group_name(group), color))
            }
            Geology => Category(if f.ice.extent >= 0.5 {
                MISSING
            } else {
                ROCK[s.geology_at(p).material as usize]
            }),
            Hydrology => {
                let Some(c) = drainage_cell(s, f, s.cell_at_direction(p), cells, weights) else {
                    return Category(MISSING);
                };
                if s.is_lake(c) {
                    Category(HYDRO[3])
                } else {
                    Number(f64::from(s.runoff_um_day(c)) / 1000.)
                }
            }
            Aridity => {
                let pet = interpolate(&s.pet_mm, cells, weights);
                if pet.round() <= 0. {
                    Category(MISSING)
                } else {
                    let precipitation = interpolate(&s.precipitation_mm, cells, weights);
                    Number(100. * (1. - precipitation / pet).max(0.))
                }
            }
            Precipitation | SummerPrecipitation | WinterPrecipitation => Number(match t.month {
                Some(month) => s.land_season(p, month)[1],
                None => interpolate(&s.precipitation_mm, cells, weights),
            }),
            _ => unreachable!("global themes sampled before land"),
        }
    }

    pub(super) fn reading(
        self,
        t: &AtlasTerrain,
        p: [f64; 3],
        ground: f64,
        sample: TerrainSample,
    ) -> ThemeReading {
        self.sample(t, p, ground, || sample)
            .inspect(&self.key(t.month.is_some()))
    }
}

pub(super) fn render_window(
    terrain: &AtlasTerrain,
    theme: Theme,
    z: u32,
    origin: [i32; 2],
    side: u32,
    scale: u32,
) -> Vec<u8> {
    let width = (side * scale) as usize;
    let mut pixels = vec![0; 4 * width * width];
    paint(
        terrain,
        theme,
        z,
        origin.map(f64::from),
        [f64::from(scale); 2],
        width,
        &mut pixels,
    );
    pixels
}

pub(super) fn paint(
    terrain: &AtlasTerrain,
    theme: Theme,
    z: u32,
    origin: [f64; 2],
    scale: [f64; 2],
    width: usize,
    pixels: &mut [u8],
) {
    let t = &terrain.for_month(theme.fixed_month().or(terrain.month));
    let key = theme.key(t.month.is_some());
    let world = render::mercator_world_px(z);
    let columns: Vec<_> = (0..width)
        .map(|i| {
            let x = origin[0] + (i as f64 + 0.5) / scale[0];
            let (sin, cos) = render::mercator_longitude(x, world).sin_cos();
            [cos, sin]
        })
        .collect();
    pixels
        .par_chunks_mut(4 * width)
        .enumerate()
        .for_each(|(j, line)| {
            let lat = t
                .projection
                .latitude(origin[1] + (j as f64 + 0.5) / scale[1], world);
            let (sin, cos) = lat.sin_cos();
            let ground = render::ground_metres_per_pixel(z, lat, t.radius_m());
            let mut row = RowDetail::default();
            for (pixel, &[x, y]) in line.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                let p = [cos * x, cos * y, sin];
                let color = theme
                    .sample(t, p, ground, || t.row_fields(p, ground, &mut row))
                    .color(&key);
                pixel[..3].copy_from_slice(&color);
                pixel[3] = 255;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::super::tests::fixture;
    use super::*;

    #[test]
    fn native_sources_and_interval_endpoints_match_the_keys() {
        let t = fixture();
        let s = t.surface();
        let mut covered = [false; 5];
        for cell in (0..s.cell_count() as u32).step_by(11) {
            let i = cell as usize;
            let p = s.direction_of(cell);
            let read = |theme: Theme| theme.sample(t, p, 100., || t.sample_fields(p, 100.));
            let number = |theme| match read(theme) {
                Number(v) => v,
                Category((c, _)) => panic!("{theme:?} {cell} {c}"),
            };
            let class = |theme| match read(theme) {
                Category((c, _)) => c,
                Number(v) => panic!("{theme:?} {cell} {v}"),
            };
            assert!((number(Genesis) - s.storm_genesis_ppm[i] as f64 / 1e4).abs() <= 0.0001);
            assert!((number(Tracks) - s.storm_activity(p)[0] * 100.).abs() < 0.0001);
            assert!(
                (number(Earthquake) - f64::from(s.earthquake_hazard[i]) * 100. / 255.).abs()
                    < 0.0001
            );
            assert!(
                (number(Volcanic) - f64::from(s.volcanic_hazard[i]) * 100. / 255.).abs() < 0.0001
            );
            let f = t.sample_fields(p, 100.);
            if s.ocean(cell) {
                assert_eq!(class(Biome), OCEAN.0);
                assert!((number(Bathymetry) - (t.sea_m - f.height)).abs() < 0.001);
                covered[0] = true;
            } else if s.wet_lake(cell) {
                assert_eq!(
                    class(Hydrology),
                    if s.overflowing_lake(cell) {
                        HYDRO[1].0
                    } else {
                        HYDRO[2].0
                    }
                );
                covered[1] = true;
            } else {
                assert_eq!(
                    class(Biome),
                    control::biome_group_name(control::biome_group(i32::from(s.biome_class[i])))
                );
                if f.ice.extent >= 0.5 {
                    assert_eq!(class(Geology), MISSING.0);
                    covered[2] = true;
                } else {
                    assert_eq!(class(Geology), ROCK[s.geology_at(p).material as usize].0);
                    covered[3] = true;
                }
                if s.is_lake(cell) {
                    assert_eq!(class(Hydrology), HYDRO[3].0);
                } else {
                    assert_eq!(number(Hydrology), f64::from(s.runoff_um_day(cell)) / 1000.);
                }
                assert!((number(Precipitation) - f64::from(s.precipitation_mm[i])).abs() < 0.001);
                if s.pet_mm[i] == 0 {
                    assert_eq!(class(Aridity), MISSING.0);
                } else {
                    covered[4] = true;
                    assert!(
                        (number(Aridity)
                            - 100.
                                * (1. - f64::from(s.precipitation_mm[i]) / f64::from(s.pet_mm[i]))
                                    .max(0.))
                        .abs()
                            < 0.001
                    );
                }
            }
        }
        assert!(covered.into_iter().all(|b| b), "{covered:?}");
        for theme in bundled_style_ids().into_iter().filter_map(Theme::for_id) {
            for monthly in [true, false] {
                let key = theme.key(monthly);
                assert!(key.ramp.windows(2).all(|w| w[0].0 < w[1].0));
                for &(x, color) in key.ramp {
                    assert_eq!(Number(x).color(&key), color);
                }
            }
        }
    }
    #[test]
    fn thematic_windows_meet_at_the_dateline_at_both_scales() {
        let t = fixture();
        for theme in bundled_style_ids().into_iter().filter_map(Theme::for_id) {
            for scale in [1, 2] {
                let a = render_window(t, theme, 5, [-4, 3110], 8, scale);
                let b = render_window(t, theme, 5, [8192 - 4, 3110], 8, scale);
                assert_eq!(a, b, "{theme:?} {scale}");
            }
        }
    }
}
