//! Point readout for Studio inspect on terrain sessions.

use super::render::{direction_from_lon_lat, ground_metres_per_pixel};
use super::{AtlasTerrain, TerrainCover};
use crate::control;
use crate::overlay::{AtlasGeologySample, AtlasSurfaceSample};
use daena_physical::engine::{Material, SurfaceGeology, TectonicSetting};

impl From<SurfaceGeology> for AtlasGeologySample {
    fn from(rock: SurfaceGeology) -> Self {
        let material = match rock.material {
            Material::Crystalline => "Crystalline basement",
            Material::Volcanic => "Volcanic rock",
            Material::Sandstone => "Sandstone",
            Material::Shale => "Shale",
            Material::Sediment => "Loose sediment",
        };
        let setting = match rock.setting {
            TectonicSetting::ContinentalInterior => "Continental interior",
            TectonicSetting::OceanicInterior => "Oceanic interior",
            TectonicSetting::Collision => "Continental collision",
            TectonicSetting::Subduction => "Subduction margin",
            TectonicSetting::VolcanicArc => "Volcanic arc",
            TectonicSetting::Rift => "Continental rift",
            TectonicSetting::Spreading => "Spreading margin",
            TectonicSetting::Transform => "Transform boundary",
        };
        Self {
            material: material.into(),
            setting: setting.into(),
        }
    }
}

impl AtlasTerrain {
    /// Inspect readout at a point, as the terrain tiles paint it at zoom `z`.
    ///
    /// Elevation is the detailed height, so it agrees with the map. Climate and
    /// biome come from the nearest canonical cell. The terrain carries no winds,
    /// seasonal climate or storm fields: those are zero or empty.
    #[must_use]
    pub fn inspect_sample(&self, lon_micro: i32, lat_micro: i32, z: u32) -> AtlasSurfaceSample {
        let lon = (f64::from(lon_micro) / 1_000_000.0).to_radians();
        let lat = (f64::from(lat_micro) / 1_000_000.0).to_radians();
        let direction = direction_from_lon_lat(lon, lat);
        let ground_m = ground_metres_per_pixel(z, lat, self.radius_m);
        let sample = self.sample_fields(direction, ground_m);
        let ice = sample.ice.extent >= 0.5;
        let surface = self.surface();
        let cell = surface.cell_at_direction(direction) as usize;
        let sea_level_mm = self.sea_level_mm;
        let elevation_mm = (sample.height * 1000.0).round() as i32;
        // Dry basins can lie below sea level. Keep the exact class used
        // by the raster even when rounding the height to millimetres.
        let kind = match sample.cover {
            _ if ice => "ice",
            TerrainCover::Land => "land",
            TerrainCover::Lake => "lake",
            TerrainCover::Ocean => "ocean",
        };
        let water_surface_mm = if sample.cover == TerrainCover::Lake {
            sample
                .lake
                .map_or(sea_level_mm, |b| self.lake_level_mm[b.cell])
        } else {
            sea_level_mm
        };
        let temperature_centi_c = surface.temperature_centi_c.get(cell).copied().unwrap_or(0);
        let precipitation_mm = surface
            .precipitation_mm
            .get(cell)
            .map_or(0, |&mm| i32::try_from(mm).unwrap_or(i32::MAX));
        let biome_class = surface.biome_class.get(cell).copied().map_or(0, i32::from);
        let climate = format!(
            "{} ({})",
            control::biome_name(biome_class),
            control::biome_group_name(control::biome_group(biome_class))
        );
        let biome_reason = format!(
            "Annual {:.1} °C, {} mm/year precipitation, elevation {:.0} m.",
            f64::from(temperature_centi_c) / 100.0,
            precipitation_mm.max(0),
            f64::from(elevation_mm.saturating_sub(sea_level_mm)) / 1_000.0,
        );
        let river = if sample.cover == TerrainCover::Land {
            self.rivers.inspect(surface, cell, direction, ground_m, z)
        } else {
            None
        };
        AtlasSurfaceSample {
            geology: (sample.cover == TerrainCover::Land && !ice)
                .then(|| surface.geology_at(direction).into()),
            river,
            lon_micro,
            lat_micro,
            elevation_mm,
            water_surface_mm,
            temperature_centi_c,
            temperature_nh_summer_centi_c: 0,
            temperature_nh_winter_centi_c: 0,
            seasonal_range_centi_c: 0,
            freeze: String::new(),
            wind_east_milli: 0,
            wind_north_milli: 0,
            wind_east_nh_summer_milli: 0,
            wind_north_nh_summer_milli: 0,
            wind_east_nh_winter_milli: 0,
            wind_north_nh_winter_milli: 0,
            wind_divergence_nano_per_s: 0,
            wind_divergence_nh_summer_nano_per_s: 0,
            wind_divergence_nh_winter_nano_per_s: 0,
            wind_band: String::new(),
            wind_band_nh_summer: String::new(),
            wind_band_nh_winter: String::new(),
            precipitation_mm,
            aridity_ppm: 0,
            precipitation_nh_summer_mm: 0,
            precipitation_nh_winter_mm: 0,
            climate,
            biome_reason,
            storm_suitability_ppm: 0,
            storm_track_ppm: 0,
            storm_intensity_ppm: 0,
            storm_reason: String::new(),
            surface: kind.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fixture;

    fn micro(direction: [f64; 3]) -> (i32, i32) {
        let lat = direction[2].clamp(-1.0, 1.0).asin().to_degrees();
        let lon = direction[1].atan2(direction[0]).to_degrees();
        (
            (lon * 1_000_000.0).round() as i32,
            (lat * 1_000_000.0).round() as i32,
        )
    }

    #[test]
    fn inspect_matches_dry_basins_and_lake_levels() {
        let terrain = fixture();
        let surface = terrain.surface();
        let mut dry = 0;
        let mut wet = 0;
        for cell in 0..surface.cell_count() as u32 {
            if surface.ocean(cell) || surface.ice(cell) {
                continue;
            }
            let (lon, lat) = micro(surface.direction_of(cell));
            if surface.wet_lake(cell) {
                let sample = terrain.inspect_sample(lon, lat, 5);
                assert_eq!(sample.surface, "lake");
                assert!(sample.river.is_none());
                assert!(sample.geology.is_none());
                let level = surface.lake(surface.lake_id(cell)).unwrap().level_mm;
                assert_eq!(sample.water_surface_mm, level);
                wet += 1;
            } else if surface.elevation_mm[cell as usize] < surface.sea_level_mm {
                let sample = terrain.inspect_sample(lon, lat, 5);
                if sample.elevation_mm < surface.sea_level_mm {
                    assert_eq!(sample.surface, "land", "dry basin cell {cell}");
                    dry += 1;
                }
            }
        }
        assert!(dry > 0 && wet > 0, "dry {dry}, wet {wet}");
    }

    #[test]
    fn cold_water_world_reports_geology_only_on_ice_free_land() {
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::{PlanetaryConfiguration, PlanetaryPreset},
            NoopProgress,
        };
        let planet = PlanetaryConfiguration {
            preset: PlanetaryPreset::Custom,
            retained_heat_centi_c: -2_000,
            rotation_period_seconds: 259_200,
            ocean_salinity_mg_kg: 5_000,
            ..PlanetaryConfiguration::earth_like()
        };
        let settings = Settings::from_parts(
            831_429,
            WorldPreset::WaterWorld,
            32,
            planet.radius_metres,
            0,
            planet,
        );
        let generated = generate(settings, &mut NoopProgress).unwrap();
        let terrain = super::AtlasTerrain::from_source(generated.source(), None).unwrap();
        let surface = terrain.surface();
        let mut land_ice = 0;
        let mut pack = 0;
        for cell in 0..surface.cell_count() as u32 {
            let p = surface.direction_of(cell);
            let (lon, lat) = micro(p);
            if lat.abs() > 85_000_000 {
                continue;
            }
            let sample = terrain.inspect_sample(lon, lat, 7);
            assert_eq!(sample.geology.is_some(), sample.surface == "land");
            if sample.surface == "ice" {
                if surface.ocean(cell) {
                    pack += 1;
                } else {
                    land_ice += 1;
                }
            }
        }
        assert!(pack > 0 && land_ice > 0, "pack {pack}, land ice {land_ice}");
    }

    #[test]
    fn inspect_sample_reads_land_and_ocean_cells() {
        let terrain = fixture();
        let surface = terrain.surface();
        let land = terrain.auto_site_cell();
        let ocean = (0..surface.cell_count() as u32)
            .find(|&cell| surface.ocean(cell) && surface.elevation_mm[cell as usize] < -2_000_000)
            .expect("deep ocean cell");

        let (lon, lat) = micro(surface.direction_of(land));
        let sample = terrain.inspect_sample(lon, lat, 6);
        assert_eq!(sample.surface, "land");
        assert_eq!(
            sample.geology,
            Some(surface.geology_at(surface.direction_of(land)).into())
        );
        assert!(sample.elevation_mm >= sample.water_surface_mm);
        assert_eq!(
            sample.temperature_centi_c,
            surface.temperature_centi_c[land as usize]
        );
        assert!(!sample.climate.is_empty());

        let (lon, lat) = micro(surface.direction_of(ocean));
        let sample = terrain.inspect_sample(lon, lat, 6);
        assert_eq!(sample.surface, "ocean");
        assert!(sample.geology.is_none());
        assert_eq!(sample.water_surface_mm, terrain.sea_level_mm());
        assert!(sample.elevation_mm < sample.water_surface_mm);
    }
}
