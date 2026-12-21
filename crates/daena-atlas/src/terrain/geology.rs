//! Appearance only. Keep heights, gradients for climate, and drainage unmodified.

use super::{palette, smoothstep};
use daena_physical::engine::{Material, SurfaceGeology, ToolSurface};
use std::sync::LazyLock;

/// The relief gain varies over kilometres. Interpolate along a scanline
/// at quarter-cell intervals where resolved. Anchor samples in
/// world pixels so tile edges and arbitrary crops agree at either scale.
pub(super) fn relief_row(
    surface: &ToolSurface,
    world: f64,
    lat: f64,
) -> impl FnMut(f64) -> f64 + '_ {
    use super::render::{direction_from_lon_lat, mercator_longitude};
    let step = (world / (16. * f64::from(surface.geology_resolution()))).clamp(1., 16.);
    // Align the coarsest samples with pixel centres. At overview scales
    // sampling the two edges can skip the rock directly under the pixel.
    let offset = if step == 1. { 0.5 } else { 0. };
    let sample = move |x| {
        let p = direction_from_lon_lat(mercator_longitude(x, world), lat);
        Rock::sample(surface, p).relief
    };
    let mut left = f64::NEG_INFINITY;
    let (mut a, mut b) = (1., 1.);
    move |x| {
        if x >= left + step {
            let start = ((x - offset) / step).floor() * step + offset;
            a = if start == left + step {
                b
            } else {
                sample(start)
            };
            b = sample(start + step);
            left = start;
        }
        a + (b - a) * ((x - left) / step)
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Rock {
    colour: [f64; 3],
    grain: f64,
    bedding: f64,
    pub(super) relief: f64,
}

impl Rock {
    fn material(material: Material) -> Self {
        use Material::*;
        // Representative dry albedos. The engine resolves rock families,
        // not mineral composition. Soft cover damps fine relief.
        static ROCKS: LazyLock<[Rock; 5]> = LazyLock::new(|| {
            [Crystalline, Volcanic, Sandstone, Shale, Sediment].map(|kind| {
                let (rgb, grain, bedding, relief) = match kind {
                    Crystalline => ([146, 143, 139], 0.21, 0., 1.18),
                    Volcanic => ([91, 86, 83], 0.25, 0., 1.10),
                    Sandstone => ([196, 146, 101], 0.14, 0.13, 1.04),
                    Shale => ([129, 124, 116], 0.10, 0.08, 0.88),
                    Sediment => (palette::SAND_BARE_SRGB, 0.06, 0., 0.72),
                };
                Rock {
                    colour: palette::srgb_to_linear(rgb),
                    grain,
                    bedding,
                    relief,
                }
            })
        });
        ROCKS[material as usize]
    }

    fn profile(cell: SurfaceGeology) -> Self {
        let mut rock = Self::material(cell.material);
        // Broken rock in deforming belts. Loose fill masks the substrate.
        if cell.material != Material::Sediment {
            let deformation = f64::from(cell.emphasis) / 255.;
            rock.relief += 0.28 * deformation;
            rock.grain += 0.10 * deformation;
            rock.bedding *= 1. - 0.6 * deformation;
        }
        rock
    }

    pub(super) fn sample(
        surface: &ToolSurface,
        p: impl Into<daena_physical::engine::CubePoint>,
    ) -> Self {
        let (cells, weights) = surface.geology_stencil(p);
        if cells[1..].iter().all(|&c| c == cells[0]) {
            return Self::profile(cells[0]);
        }
        let mut mix = Self::default();
        for (cell, w) in cells.into_iter().zip(weights) {
            let rock = Self::profile(cell);
            for (channel, value) in mix.colour.iter_mut().zip(rock.colour) {
                *channel += w * value;
            }
            mix.relief += w * rock.relief;
            mix.grain += w * rock.grain;
            mix.bedding += w * rock.bedding;
        }
        mix
    }

    pub(super) fn bare(
        self,
        height: f64,
        slope: f64,
        vertical_span: f64,
        moisture: f64,
        grain: f64,
    ) -> [f64; 3] {
        // Suggest strata only where a slope exposes them and the pixel
        // footprint resolves them. Anchor to the reference datum across epochs.
        let mut gain = 1. + self.grain * grain;
        if self.bedding > 0. && slope > 0.04 && vertical_span < 40. {
            let band = (height * std::f64::consts::TAU / 96.).sin();
            gain += self.bedding
                * band
                * smoothstep(0.04, 0.35, slope)
                * smoothstep(40., 16., vertical_span);
        }
        let damp = 1. - 0.16 * smoothstep(0.2, 1.2, moisture);
        self.colour.map(|c| c * gain * damp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daena_physical::engine::TectonicSetting::*;

    #[test]
    fn exposed_materials_differ_at_matched_climate_and_slope() {
        use Material::*;
        let [shield, basalt, sandstone, shale, sediment] =
            [Crystalline, Volcanic, Sandstone, Shale, Sediment].map(Rock::material);
        let arc = Rock::profile(SurfaceGeology {
            material: Volcanic,
            setting: VolcanicArc,
            emphasis: 255,
        });
        for moisture in [0., 0.6, 2.] {
            let rgb = |rock: Rock| palette::linear_to_srgb(rock.bare(0., 0.2, 4., moisture, 0.));
            let samples = [shield, arc, sandstone, shale, sediment].map(rgb);
            for (i, colour) in samples.iter().enumerate() {
                assert!(!samples[..i].contains(colour));
            }
            assert!(rgb(arc)[0] < rgb(shield)[0]);
            assert!(rgb(sandstone)[0] > rgb(sandstone)[2] + 60);
            assert!(rgb(sediment)[1] > rgb(sandstone)[1]);
        }
        assert!(arc.grain > basalt.grain && arc.relief > basalt.relief);
        assert!(shield.relief > sandstone.relief && sandstone.relief > shale.relief);
        assert!(shale.relief > sediment.relief && sediment.grain < shield.grain);
        for rock in [sandstone, shale] {
            let bed = |height, ground| rock.bare(height, 0.4, ground * 0.4, 0., 0.);
            assert_ne!(bed(24., 10.), bed(72., 10.));
            assert_eq!(bed(24., 100.), bed(72., 100.));
        }
    }

    #[test]
    fn relief_is_anchored_to_world_pixels_across_crops_and_wrap() {
        let surface = super::super::tests::fixture().surface();
        let mut overview = relief_row(surface, 256., 0.);
        for x in 0..256 {
            let centre = f64::from(x) + 0.5;
            let lon = super::super::render::mercator_longitude(centre, 256.);
            let p = super::super::render::direction_from_lon_lat(lon, 0.);
            assert_eq!(overview(centre), Rock::sample(surface, p).relief);
        }
        for world in [1024., 8192., 131072.] {
            let mut complete = relief_row(surface, world, 0.35);
            let mut crop = relief_row(surface, world, 0.35);
            let mut wrapped = relief_row(surface, world, 0.35);
            for i in 0..240 {
                let x = world - 32. + f64::from(i) / 2. + 0.25;
                let gain = complete(x);
                assert!((0.71..1.47).contains(&gain));
                if i > 13 {
                    assert_eq!(gain, crop(x));
                }
                assert_eq!(gain, wrapped(x - world));
            }
        }
    }

    #[test]
    fn native_rocks_match_inspection_on_different_planets() {
        use super::super::{render_imagery_pixels, AtlasTerrain};
        use daena_physical::engine::{generate, Settings, WorldPreset};
        use daena_physical::planetary::{PlanetaryConfiguration, PlanetaryPreset};
        use daena_physical::NoopProgress;
        for (preset, radius, pressure, tilt) in [
            (WorldPreset::Desert, 4_000_000, 60_000, 5_000),
            (WorldPreset::Shattered, 9_000_000, 160_000, 40_000),
        ] {
            let planet = PlanetaryConfiguration {
                preset: PlanetaryPreset::Custom,
                radius_metres: radius,
                surface_pressure_pa: pressure,
                axial_tilt_milli_deg: tilt,
                ..PlanetaryConfiguration::earth_like()
            };
            let settings = Settings::from_parts(831_429, preset, 32, radius, 0, planet);
            let generated = generate(settings, &mut NoopProgress).unwrap();
            let terrain = AtlasTerrain::from_source(generated.source(), Some(-21_000)).unwrap();
            let surface = terrain.surface();
            let mut materials = std::collections::BTreeSet::new();
            for cell in 0..surface.cell_count() as u32 {
                if surface.ocean(cell) || surface.ice(cell) || surface.wet_lake(cell) {
                    continue;
                }
                let (lat, lon) = surface.cell_lat_lon_degrees(cell);
                let p = surface.direction_of(cell);
                let native = surface.geology_at(p);
                if lat.abs() > 80. || materials.contains(&(native.material as u8)) {
                    continue;
                }
                let sample = terrain.inspect_sample(
                    (lon * 1e6).round() as i32,
                    (lat * 1e6).round() as i32,
                    9,
                );
                if sample.surface != "land" {
                    continue;
                }
                assert_eq!(sample.geology, Some(native.into()));
                let rock = Rock::sample(surface, p);
                assert!((rock.relief - Rock::profile(native).relief).abs() < 1e-9);
                let world = super::super::render::mercator_world_px(9);
                let x = ((lon / 360. + 0.5) * world) as u32;
                let y =
                    ((0.5 - lat.to_radians().tan().asinh() / std::f64::consts::TAU) * world) as u32;
                let pixel = render_imagery_pixels(&terrain, 9, x, y, 1, 1, 1);
                let crop = render_imagery_pixels(&terrain, 9, x.saturating_sub(3), y - 3, 7, 7, 1);
                let offset = (21 + x.min(3) as usize) * 4;
                assert_eq!(&pixel, &crop[offset..offset + 4]);
                materials.insert(native.material as u8);
            }
            assert!(materials.len() >= 3, "{preset:?} {materials:?}");
        }
    }
}
