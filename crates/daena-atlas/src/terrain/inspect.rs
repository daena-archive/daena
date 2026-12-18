//! Point readout for Studio inspect on terrain sessions.

use super::render::{direction_from_lon_lat, ground_metres_per_pixel};
use super::{AtlasTerrain, TerrainCover};
use crate::control;
use crate::overlay::{AtlasGeologySample, AtlasSurfaceSample, AtlasTerrainClimate};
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
    /// Temperatures follow the same elevation correction as Imagery.
    /// Biome and geology are categorical readings from the native grids.
    #[must_use]
    pub fn inspect_sample(&self, lon_micro: i32, lat_micro: i32, z: u32) -> AtlasSurfaceSample {
        self.inspect_theme(lon_micro, lat_micro, z, None)
    }

    pub fn inspect_theme(
        &self,
        lon_micro: i32,
        lat_micro: i32,
        z: u32,
        theme: Option<super::Theme>,
    ) -> AtlasSurfaceSample {
        if let Some(month) = theme
            .and_then(super::Theme::fixed_month)
            .filter(|&m| Some(m) != self.month)
        {
            return self
                .for_month(Some(month))
                .inspect_theme(lon_micro, lat_micro, z, theme);
        }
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
                .map_or(sea_level_mm, |b| self.lake_level_mm(b.cell))
        } else {
            sea_level_mm
        };
        let (cells, weights) = surface.bilinear_stencil(direction);
        let air_height = if sample.cover == TerrainCover::Land {
            sample.height
        } else {
            f64::from(water_surface_mm) / 1000.
        };
        let local = self.local_climate(direction, cells, weights, air_height);
        // Report the height effect relative to the native terrain. Ocean
        // air is at sea level even over a deep bed.
        let adjustment = cells
            .into_iter()
            .zip(weights)
            .map(|(i, w)| {
                if surface.ocean(i) {
                    0.
                } else {
                    w * surface.cooling_k(f64::from(self.elevation_m[i as usize]) - self.sea_m)
                }
            })
            .sum::<f64>()
            - surface.cooling_k(air_height - self.sea_m);
        let temperature_centi_c = (local.annual_c * 100.).round() as i32;
        let precipitation_mm = local.precipitation_mm.round() as i32;
        let warm = (local.warm_c * 100.).round() as i32;
        let cold = (local.cold_c * 100.).round() as i32;
        let freeze = if warm < 0 {
            "permanent"
        } else if cold < 0 {
            "seasonal"
        } else {
            "none"
        };
        let biome_class = surface.biome_class.get(cell).copied().map_or(0, i32::from);
        let climate = format!(
            "{} ({})",
            control::biome_name(biome_class),
            control::biome_group_name(control::biome_group(biome_class))
        );
        let biome_reason = format!(
            "Native cell · {:.1} °C annual mean, {} mm precipitation per orbit, {:.0} m relative to sea level.",
            f64::from(surface.temperature_centi_c[cell]) / 100.,
            surface.precipitation_mm[cell],
            f64::from(surface.elevation_mm[cell].saturating_sub(sea_level_mm)) / 1_000.,
        );
        let river = if sample.cover == TerrainCover::Land {
            self.rivers.inspect(surface, cell, direction, ground_m, z)
        } else {
            None
        };
        // A detailed bank can be land even when the nearest native cell
        // is submerged. Use the strongest land tap rather than assigning
        // that water cell's outlet and ice release to the bank.
        let drainage_cell =
            super::thematic::drainage_cell(surface, sample, cell as u32, cells, weights);
        let [track, intensity] = surface.storm_activity(direction);
        let [east, north] = surface.wind_ms(direction, self.month);
        AtlasSurfaceSample {
            terrain_climate: Some(AtlasTerrainClimate {
                thematic: theme.map(|layer| layer.reading(self, direction, ground_m, sample)),
                landform: drainage_cell
                    .filter(|_| sample.cover == TerrainCover::Land)
                    .map(|c| {
                        let i = c as usize;
                        let local_high = surface.neighbors(c).iter().all(|&n| {
                            n == super::TOOL_SURFACE_NONE
                                || surface.elevation_mm[n as usize] < surface.elevation_mm[i]
                        });
                        crate::overlay::AtlasLandformSample {
                            slope_ppm: surface.slope_ppm[i],
                            relief_m: self.relief_m[i].round() as u32,
                            local_high,
                        }
                    }),
                hazard_ppm: Some(super::thematic::hazards(surface, cells, weights)),
                drainage: drainage_cell.map(|c| {
                    use crate::overlay::BasinSurface;
                    // A lake can overflow into another closed basin.
                    let basin_surface = if sample.cover == TerrainCover::Lake {
                        Some(if surface.overflowing_lake(c) {
                            BasinSurface::OverflowingLake
                        } else {
                            BasinSurface::ClosedLake
                        })
                    } else if surface.is_lake(c) && !surface.wet_lake(c) {
                        Some(BasinSurface::SaltFlat)
                    } else {
                        None
                    };
                    crate::overlay::AtlasDrainageSample {
                        basin_surface,
                        closed_basin: !surface.ocean(surface.receiver_root(c)),
                        runoff_um_day: (sample.cover == TerrainCover::Land)
                            .then(|| surface.runoff_um_day(c)),
                        glacier_melt: surface.glacier_melt(c),
                    }
                }),
                marine: (sample.cover == TerrainCover::Ocean).then(|| {
                    crate::overlay::AtlasMarineSample {
                        depth_mm: sea_level_mm.abs_diff(elevation_mm),
                        setting: AtlasGeologySample::from(surface.geology_at(direction)).setting,
                        temperature_centi_c: surface
                            .marine_temperature_c(direction, self.month)
                            .map(|c| (100. * c).round() as i32),
                        current_um_s: surface
                            .ocean_current_ms(direction, self.month)
                            .map(|v| v.map(|c| (1e6 * c).round() as i32)),
                    }
                }),
                season: self.month.zip(local.season).map(|(month, s)| {
                    let land = sample.cover == TerrainCover::Land;
                    let sea = sample.cover == TerrainCover::Ocean;
                    crate::overlay::AtlasSeasonSample {
                        month,
                        duration_milli_days: (1000. * s.days).round() as u32,
                        temperature_centi_c: (100. * s.temperature_c).round() as i32,
                        land_snow_ppm: land.then(|| (s.snow * 1e6).round() as u32),
                        land_precipitation_mm: land.then(|| s.precipitation_mm.round() as u32),
                        sea_ice_ppm: sea.then(|| (sample.ice.extent * 1e6).round() as u32),
                        sea_ice_thickness_mm: sample
                            .ice
                            .thickness_m
                            .map(|h| (h * 1000.).round() as u32),
                    }
                }),
                warmest_month_centi_c: warm,
                coldest_month_centi_c: cold,
                elevation_adjustment_centi_c: (adjustment * 100.).round() as i32,
                pet_mm: local.pet_mm.round() as u32,
            }),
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
            seasonal_range_centi_c: warm.abs_diff(cold),
            freeze: freeze.into(),
            wind_east_milli: (east * 1000.).round() as i32,
            wind_north_milli: (north * 1000.).round() as i32,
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
            aridity_ppm: ((1. - local.moisture()).max(0.) * 1_000_000.).round() as i32,
            precipitation_nh_summer_mm: 0,
            precipitation_nh_winter_mm: 0,
            climate,
            biome_reason,
            storm_suitability_ppm: super::thematic::genesis(surface, cells, weights) as i32,
            storm_track_ppm: (track * 1e6).round() as i32,
            storm_intensity_ppm: (intensity * 1e6).round() as i32,
            storm_reason: "Annual densities relative to each world peak.".into(),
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
    fn drainage_reads_the_settled_basin_and_the_epoch_runoff() {
        use crate::overlay::BasinSurface;
        let terrain = fixture();
        let s = terrain.surface();
        let mut seen = [false; 4];
        for c in 0..s.cell_count() as u32 {
            if !s.is_lake(c) && !s.glacier_melt(c) {
                continue;
            }
            let (lon, lat) = micro(s.direction_of(c));
            let sample = terrain.inspect_sample(lon, lat, 10);
            let drainage = sample.terrain_climate.unwrap().drainage.unwrap();
            let monthly = terrain
                .for_month(Some(4.try_into().unwrap()))
                .inspect_sample(lon, lat, 10);
            assert_eq!(
                monthly.terrain_climate.unwrap().drainage.as_ref(),
                Some(&drainage)
            );
            assert_eq!(drainage.glacier_melt, s.glacier_melt(c));
            seen[3] |= drainage.glacier_melt;
            if let Some(l) = s.lake(s.lake_id(c)) {
                let (kind, k) = if !l.has_water {
                    assert!(super::super::streams::tree(terrain, c).is_none());
                    (BasinSurface::SaltFlat, 2)
                } else if l.overflowing {
                    (BasinSurface::OverflowingLake, 0)
                } else {
                    assert!(drainage.closed_basin);
                    (BasinSurface::ClosedLake, 1)
                };
                seen[k] = true;
                assert_eq!(drainage.basin_surface, Some(kind));
                assert_eq!(drainage.runoff_um_day.is_none(), l.has_water);
            } else {
                assert_eq!(drainage.runoff_um_day, Some(s.runoff_um_day(c)));
            }
        }
        assert!(seen.iter().all(|v| *v), "basins and melt {seen:?}");
    }

    #[test]
    fn exposed_banks_take_drainage_from_adjacent_land() {
        let terrain = fixture();
        let s = terrain.surface();
        let mut found = [false; 2];
        for c in 0..s.cell_count() as u32 {
            let kind = usize::from(s.wet_lake(c));
            if found[kind] || (!s.ocean(c) && !s.wet_lake(c)) {
                continue;
            }
            let wet = s.direction_of(c);
            for n in s.neighbors(c) {
                if n as usize >= s.cell_count() || s.is_lake(n) || s.ocean(n) {
                    continue;
                }
                let dry = s.direction_of(n);
                let p = super::super::unit(std::array::from_fn(|i| wet[i] * 0.52 + dry[i] * 0.48));
                if s.cell_at_direction(p) != c {
                    continue;
                }
                let (lon, lat) = micro(p);
                let sample = terrain.inspect_sample(lon, lat, 10);
                if sample.surface != "land" {
                    continue;
                }
                let d = sample
                    .terrain_climate
                    .unwrap()
                    .drainage
                    .expect("exposed bank");
                assert_eq!(d.basin_surface, None);
                assert_eq!(d.runoff_um_day, Some(s.runoff_um_day(n)));
                assert_eq!(d.glacier_melt, s.glacier_melt(n));
                assert_eq!(d.closed_basin, !s.ocean(s.receiver_root(n)));
                found[kind] = true;
                break;
            }
            if found == [true, true] {
                break;
            }
        }
        assert_eq!(found, [true, true], "ocean and lake banks");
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
                assert!(sample.terrain_climate.unwrap().marine.is_none());
                assert!(sample.river.is_none());
                assert!(sample.geology.is_none());
                let level = surface.lake(surface.lake_id(cell)).unwrap().level_mm;
                assert_eq!(sample.water_surface_mm, level);
                wet += 1;
            } else if surface.elevation_mm[cell as usize] < surface.sea_level_mm {
                let sample = terrain.inspect_sample(lon, lat, 5);
                if sample.elevation_mm < surface.sea_level_mm {
                    assert_eq!(sample.surface, "land", "dry basin cell {cell}");
                    assert!(sample.terrain_climate.unwrap().marine.is_none());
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
            let sample = terrain.inspect_theme(lon, lat, 7, Some(super::super::Theme::Geology));
            assert_eq!(sample.geology.is_some(), sample.surface == "land");
            let climate = sample.terrain_climate.as_ref().unwrap();
            let material = &climate.thematic.as_ref().unwrap().value;
            if climate.marine.is_some() {
                assert_eq!(material, "Ocean");
            } else if let Some(rock) = &sample.geology {
                assert_eq!(material, &rock.material);
            } else if climate
                .drainage
                .as_ref()
                .is_some_and(|d| d.runoff_um_day.is_some())
            {
                assert_eq!(material, "Unavailable");
            } else {
                assert_eq!(material, "Lake");
            }
            if sample.surface == "ice" {
                if surface.ocean(cell) {
                    let sea = sample.terrain_climate.unwrap().marine.unwrap();
                    if let Some(t) = sea.temperature_centi_c {
                        assert!(t >= -30, "5 g/kg water below freezing: {t}");
                    }
                    pack += 1;
                } else {
                    land_ice += 1;
                }
            }
        }
        assert!(pack > 0 && land_ice > 0, "pack {pack}, land ice {land_ice}");
    }

    #[test]
    fn inspect_tracks_the_selected_pack_without_changing_the_epoch() {
        let annual = fixture();
        let surface = annual.surface();
        let a = 4.try_into().unwrap();
        let ocean = super::super::seasonal_pack_site(annual);
        let (lon, lat) = micro(surface.direction_of(ocean));
        let mean = annual.inspect_sample(lon, lat, 6);
        let climate = mean.terrain_climate.unwrap();
        assert!(climate.season.is_none());
        let sea = climate.marine.unwrap();
        let mut ocean_means = [0.; 3];
        let mut winds = [0.; 2];
        for m in 1..=12 {
            let month = m.try_into().unwrap();
            let view = annual.for_month(Some(month));
            assert!(std::sync::Arc::ptr_eq(&annual.data, &view.data));
            let sample = view.inspect_sample(lon, lat, 6);
            let climate = sample.terrain_climate.unwrap();
            let reading = climate.marine.unwrap();
            assert_eq!(reading.depth_mm, sea.depth_mm);
            let [u, v] = reading.current_um_s.unwrap();
            let t = reading.temperature_centi_c.unwrap();
            for (avg, value) in ocean_means.iter_mut().zip([u, v, t]) {
                *avg += surface.month_days(month) / surface.orbital_days * f64::from(value);
            }
            let now = climate.season.unwrap();
            assert_eq!(now.month, month);
            assert!(now.land_snow_ppm.is_none());
            assert_eq!(sample.temperature_centi_c, mean.temperature_centi_c);
            let [cover, h] = surface.sea_ice(surface.direction_of(ocean), month);
            assert!((f64::from(now.sea_ice_ppm.unwrap()) - cover * 1e6).abs() < 2.);
            assert!((f64::from(now.sea_ice_thickness_mm.unwrap()) - h * 1000.).abs() < 1.);
            assert_eq!(sample.surface == "ice", cover >= 0.5);
            let w = surface.month_days(month) / surface.orbital_days;
            winds[0] += w * f64::from(sample.wind_east_milli);
            winds[1] += w * f64::from(sample.wind_north_milli);
        }
        let [u, v] = sea.current_um_s.unwrap();
        for (avg, value) in ocean_means
            .into_iter()
            .zip([u, v, sea.temperature_centi_c.unwrap()])
        {
            assert!((avg - f64::from(value)).abs() < 1.);
        }
        assert!((winds[0] - f64::from(mean.wind_east_milli)).abs() < 1.);
        assert!((winds[1] - f64::from(mean.wind_north_milli)).abs() < 1.);
        let (lon, lat) = micro(surface.direction_of(annual.auto_site_cell()));
        let land = annual.for_month(Some(a)).inspect_sample(lon, lat, 6);
        let now = land.terrain_climate.unwrap().season.unwrap();
        assert!(now.land_snow_ppm.unwrap() <= 1_000_000);
        assert!(now.land_precipitation_mm.is_some());
        assert_eq!(now.sea_ice_thickness_mm, None);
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
        let climate = sample.terrain_climate.unwrap();
        assert!(climate.marine.is_none());
        let index = land as usize;
        let adjustment = surface.cooling_k(f64::from(surface.elevation_mm[index]) / 1000.)
            - surface.cooling_k(f64::from(sample.elevation_mm) / 1000.);
        assert!((f64::from(climate.elevation_adjustment_centi_c) - adjustment * 100.).abs() < 1.);
        let months = surface.monthly_air_c(
            surface.direction_of(land),
            f64::from(surface.elevation_mm[index]) / 1000.,
        );
        for (actual, expected) in [
            (
                sample.temperature_centi_c,
                f64::from(surface.temperature_centi_c[index]),
            ),
            (
                climate.warmest_month_centi_c,
                100. * months.into_iter().fold(f64::NEG_INFINITY, f64::max),
            ),
            (
                climate.coldest_month_centi_c,
                100. * months.into_iter().fold(f64::INFINITY, f64::min),
            ),
        ] {
            assert!((f64::from(actual) - expected - adjustment * 100.).abs() < 1.);
        }
        assert_eq!(climate.pet_mm, surface.pet_mm[index]);
        assert!(!sample.climate.is_empty());

        let (lon, lat) = micro(surface.direction_of(ocean));
        let sample = terrain.inspect_sample(lon, lat, 6);
        assert_eq!(sample.surface, "ocean");
        let climate = sample.terrain_climate.unwrap();
        assert_eq!(climate.elevation_adjustment_centi_c, 0);
        assert!(climate.drainage.is_none());
        let sea = climate.marine.unwrap();
        assert_eq!(
            sea.depth_mm,
            sample.water_surface_mm.abs_diff(sample.elevation_mm)
        );
        assert!(sea.temperature_centi_c.is_some() && sea.current_um_s.is_some());
        assert!(sample.geology.is_none());
        assert_eq!(sample.water_surface_mm, terrain.sea_level_mm());
        assert!(sample.elevation_mm < sample.water_surface_mm);
    }
}
