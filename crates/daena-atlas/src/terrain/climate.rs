//! Climate at the displayed terrain height. All distances use the captured
//! epoch's sea level. The annual view uses monthly extrema, not solstices.

use super::{smoothstep, AtlasTerrain};

#[derive(Clone, Copy, Default)]
pub(super) struct Climate {
    pub warm_c: f64,
    pub cold_c: f64,
    pub precipitation_mm: f64,
    pub pet_mm: f64,
    pub annual_c: f64,
    pub season: Option<Season>,
}

#[derive(Clone, Copy)]
pub(super) struct Season {
    pub temperature_c: f64,
    pub snow: f64,
    pub precipitation_mm: f64,
    pub days: f64,
}

impl AtlasTerrain {
    #[inline]
    pub(super) fn local_climate(
        &self,
        direction: impl Into<daena_physical::engine::CubePoint>,
        cells: [u32; 4],
        weights: [f64; 4],
        height: f64,
    ) -> Climate {
        let s = self.surface();
        // Sample temperatures on the climate grid before computing extrema.
        // Only the displayed height enters the engine's capped lapse profile.
        let direction = direction.into();
        let months = s.monthly_air_c(direction, height - self.sea_m);
        let mut climate = Climate {
            warm_c: months.into_iter().fold(f64::NEG_INFINITY, f64::max),
            cold_c: months.into_iter().fold(f64::INFINITY, f64::min),
            annual_c: months
                .into_iter()
                .zip(s.orbital_month_weights)
                .map(|(t, w)| t * w)
                .sum::<f64>()
                / 12.,
            ..Default::default()
        };
        // These fields include fine-grid orography and evaporative demand.
        for (cell, w) in cells.into_iter().zip(weights) {
            let i = cell as usize;
            climate.precipitation_mm += w * f64::from(s.precipitation_mm[i]);
            climate.pet_mm += w * f64::from(s.pet_mm[i]);
        }
        climate.season = self.month.map(|month| {
            let [snow, precipitation_mm] = s.land_season(direction, month);
            Season {
                temperature_c: months[month.index()],
                snow,
                precipitation_mm,
                days: s.month_days(month),
            }
        });
        climate
    }

    #[cfg(test)]
    pub(super) fn cell_moisture(&self, i: usize) -> f32 {
        moisture(
            f64::from(self.surface.precipitation_mm[i]),
            f64::from(self.surface.pet_mm[i]),
        ) as f32
    }
}

fn moisture(precipitation: f64, pet: f64) -> f64 {
    if precipitation <= 0. {
        0.
    } else if pet <= 0. {
        4.
    } else {
        (precipitation / pet).min(4.)
    }
}

impl Climate {
    // Regional snow carries memory of earlier months. Allow local
    // snowfall on colder ridges and melt in warm valleys. The model
    // publishes cover, not snow depth or a daily melt history.
    pub fn seasonal_snow(self, supply: f64) -> f64 {
        let Some(season) = self.season else {
            return 0.;
        };
        let snowfall = smoothstep(2., -2., season.temperature_c)
            * smoothstep(0., 0.5, season.precipitation_mm / season.days);
        let retention = smoothstep(6., 0., season.temperature_c);
        supply * retention * (season.snow + (1. - season.snow) * snowfall)
    }

    // Seasonal colour only. Dormant plants and evergreen canopy remain
    // present. Use a daily rate because orbital months vary in duration.
    pub fn greenness(self, forest_share: f64) -> f64 {
        let Some(season) = self.season else {
            return 1.;
        };
        let warmth = smoothstep(-3., 10., season.temperature_c);
        let water = smoothstep(0., 2., season.precipitation_mm / season.days);
        let active = warmth * (0.45 + 0.55 * water);
        let evergreen = forest_share * smoothstep(0., -8., self.cold_c);
        active + (1. - active) * (0.2 + 0.55 * evergreen)
    }

    pub fn moisture(self) -> f64 {
        moisture(self.precipitation_mm, self.pet_mm)
    }

    // P/PET alone is unbounded in freezing air. Taper the visual cover
    // under trace precipitation using a rate independent of orbit length.
    pub fn supply(self, orbital_days: f64) -> f64 {
        smoothstep(0., 25., self.precipitation_mm * (365.25 / orbital_days))
    }

    // Follow the engine's 10 C warmest-month treeline, with a soft transition
    // for unresolved slopes. Water stress limits canopy even in warm valleys.
    pub fn tree_suitability(self, moisture: f64) -> f64 {
        smoothstep(8., 12., self.warm_c) * smoothstep(0.12, 0.45, moisture)
    }

    pub fn growth(self, moisture: f64, supply: f64) -> f64 {
        let thaw = smoothstep(0., 8., self.warm_c);
        // A brief hot summer need not kill dormant vegetation. Suppress
        // green cover when even the coldest month is persistently hot.
        let heat = 1. - smoothstep(35., 50., self.cold_c);
        supply * thaw * heat * smoothstep(0., 0.12, moisture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daena_physical::{
        engine::{generate, Settings, WorldPreset},
        planetary::{PlanetaryConfiguration, PlanetaryPreset},
        NoopProgress,
    };

    #[test]
    fn local_lapse_uses_the_epoch_surface_and_planet_gravity() {
        for (radius, density, pressure, tilt, eccentricity, epoch) in [
            (4_000_000, 4200, 60_000, 40_000, 200_000, -21000),
            (9_000_000, 7500, 160_000, 5_000, 0, 0),
        ] {
            let planet = PlanetaryConfiguration {
                preset: PlanetaryPreset::Custom,
                radius_metres: radius,
                mean_density_kg_m3: density,
                surface_pressure_pa: pressure,
                eccentricity_ppm: eccentricity,
                axial_tilt_milli_deg: tilt,
                ..PlanetaryConfiguration::earth_like()
            };
            let settings =
                Settings::from_parts(831429, WorldPreset::Shattered, 32, radius, 0, planet);
            let generated = generate(settings, &mut NoopProgress).unwrap();
            let terrain = AtlasTerrain::from_source(generated.source(), Some(epoch)).unwrap();
            let s = terrain.surface();
            assert_eq!(s.axial_tilt_deg, f64::from(tilt) / 1000.);
            // Different orbital speeds must weight the monthly liquid
            // estimates and both current components before rounding.
            let sea = (0..s.cell_count() as u32)
                .filter(|&i| s.ocean(i))
                .map(|i| s.direction_of(i))
                .find(|&p| s.ocean_current_ms(p, None).is_some())
                .unwrap();
            let marine = |m| {
                let [u, v] = s.ocean_current_ms(sea, m).unwrap();
                [u, v, s.marine_temperature_c(sea, m).unwrap()]
            };
            let mut mean = [0.; 3];
            let mut sum_days = 0.;
            let mut sum_temp = 0.;
            let mut days = Vec::new();
            let cell = terrain.auto_site_cell();
            let p = s.direction_of(cell);
            let height = f64::from(terrain.elevation_m[cell as usize]);
            let months = s.monthly_air_c(p, height - terrain.sea_m);
            for m in 1..=12 {
                let month = m.try_into().unwrap();
                let view = terrain.for_month(Some(month));
                let now = view
                    .local_climate(p, [cell; 4], [0.25; 4], height)
                    .season
                    .unwrap();
                assert_eq!(now.temperature_c, months[month.index()]);
                assert!((0.0..=1.).contains(&now.snow));
                assert!(now.precipitation_mm >= 0.);
                days.push(now.days);
                for (avg, now_value) in mean.iter_mut().zip(marine(Some(month))) {
                    *avg += now_value * now.days / s.orbital_days;
                }
                sum_days += now.days;
                sum_temp += now.days * now.temperature_c;
            }
            for (avg, annual) in mean.into_iter().zip(marine(None)) {
                assert!((avg - annual).abs() < 1e-8);
            }
            assert!((sum_days - s.orbital_days).abs() < 1e-8);
            assert_eq!(days.windows(2).any(|w| w[0] != w[1]), eccentricity != 0);
            assert!(
                (sum_temp / sum_days
                    - terrain
                        .local_climate(p, [cell; 4], [0.25; 4], height)
                        .annual_c)
                    .abs()
                    < 1e-8
            );
            let lapse = 6.5 * radius as f64 / 6_371_000. * f64::from(density) / 5514.;
            for i in 0..s.cell_count() {
                let at = |height| {
                    terrain.local_climate(
                        s.direction_of(i as u32),
                        [i as u32; 4],
                        [0.25; 4],
                        height,
                    )
                };
                let h = if s.ocean(i as u32) {
                    terrain.sea_m
                } else {
                    f64::from(terrain.elevation_m[i])
                };
                let here = at(h);
                assert!((here.annual_c * 100. - f64::from(s.temperature_centi_c[i])).abs() < 0.51);
                assert!(here.cold_c <= here.annual_c + 1e-8 && here.warm_c >= here.annual_c - 1e-8);
                let sea = at(terrain.sea_m);
                let high = at(terrain.sea_m + 1000.);
                assert!((sea.warm_c - high.warm_c - lapse).abs() < 1e-6);
                assert!((sea.cold_c - high.cold_c - lapse).abs() < 1e-6);
                assert!((at(terrain.sea_m - 500.).warm_c - sea.warm_c - 0.5 * lapse).abs() < 1e-6);
                assert!((sea.warm_c - at(terrain.sea_m + 25_000.).warm_c - 71.5).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn solstice_views_follow_the_simulated_hemispheres_and_year_length() {
        for (preset, tilt, mass, salt) in [
            (WorldPreset::WaterWorld, 85_000, 500_000, 0),
            (WorldPreset::Desert, 0, 2_000_000, 42_000),
        ] {
            let planet = PlanetaryConfiguration {
                preset: PlanetaryPreset::Custom,
                star_mass_ppm: mass,
                axial_tilt_milli_deg: tilt,
                eccentricity_ppm: 0,
                ocean_salinity_mg_kg: salt,
                rotation_period_seconds: 43_200,
                ..PlanetaryConfiguration::earth_like()
            };
            let settings =
                Settings::from_parts(831429, preset, 32, planet.radius_metres, 0, planet);
            let generated = generate(settings, &mut NoopProgress).unwrap();
            let terrain = AtlasTerrain::from_source(generated.source(), None).unwrap();
            let a = terrain.for_month(Some(4.try_into().unwrap()));
            let b = terrain.for_month(Some(10.try_into().unwrap()));
            let mut delta = [0.; 2];
            for lat in [-70, 70] {
                for lon in (-180..180).step_by(15) {
                    let read = |view: &AtlasTerrain| {
                        view.inspect_sample(lon * 1_000_000, lat * 1_000_000, 5)
                    };
                    let first = read(&a);
                    let second = read(&b);
                    assert_eq!(first.elevation_mm, second.elevation_mm);
                    // Fixed solstice styles must still match the captured climate
                    // when the year, tilt and rotation differ from Earth's.
                    for (theme, expected) in [
                        (super::super::Theme::SummerTemperature, &first),
                        (super::super::Theme::WinterTemperature, &second),
                    ] {
                        let climate = expected.terrain_climate.as_ref().unwrap();
                        let season = climate.season.as_ref().unwrap();
                        let sample =
                            terrain.inspect_theme(lon * 1_000_000, lat * 1_000_000, 5, Some(theme));
                        let read = sample.terrain_climate.unwrap();
                        assert_eq!(read.season.as_ref(), Some(season));
                        let reading = read.thematic.unwrap();
                        assert_eq!(
                            reading.value,
                            format!("{:.2} °C", f64::from(season.temperature_centi_c) / 100.)
                        );
                    }
                    for (theme, expected) in [
                        (super::super::Theme::SummerPrecipitation, &first),
                        (super::super::Theme::WinterPrecipitation, &second),
                    ] {
                        let climate = expected.terrain_climate.as_ref().unwrap();
                        let sample =
                            terrain.inspect_theme(lon * 1_000_000, lat * 1_000_000, 5, Some(theme));
                        let read = sample.terrain_climate.unwrap();
                        assert_eq!(read.season, climate.season);
                        let value = read.thematic.unwrap().value;
                        if let Some(mm) = climate.season.as_ref().unwrap().land_precipitation_mm {
                            assert_eq!(value, format!("{mm} mm/month"));
                        } else {
                            assert_eq!(
                                value,
                                if climate.marine.is_some() {
                                    "Ocean"
                                } else {
                                    "Lake"
                                }
                            );
                        }
                    }
                    assert_eq!(
                        first.terrain_climate.as_ref().unwrap().drainage,
                        second.terrain_climate.as_ref().unwrap().drainage
                    );
                    for sample in [&first, &second] {
                        if let Some(sea) = sample.terrain_climate.as_ref().unwrap().marine.as_ref()
                        {
                            assert_eq!(
                                sea.depth_mm,
                                sample.elevation_mm.abs_diff(sample.water_surface_mm)
                            );
                            if let Some(t) = sea.temperature_centi_c {
                                assert!(t >= if salt == 0 { 0 } else { -240 });
                            }
                        }
                    }
                    let first = first.terrain_climate.unwrap().season.unwrap();
                    let second = second.terrain_climate.unwrap().season.unwrap();
                    assert_eq!(first.duration_milli_days, second.duration_milli_days);
                    assert!(
                        (f64::from(first.duration_milli_days) * 0.012
                            - terrain.surface().orbital_days)
                            .abs()
                            <= 0.0061
                    );
                    delta[usize::from(lat > 0)] +=
                        f64::from(first.temperature_centi_c - second.temperature_centi_c) / 2400.;
                }
            }
            if tilt == 0 {
                assert!(delta.into_iter().all(|v| v.abs() < 0.1), "{delta:?}");
            } else {
                assert!(delta[0] < 0. && delta[1] > 0., "{delta:?}");
            }
        }
    }

    #[test]
    fn snow_and_dormancy_follow_local_conditions_and_month_duration() {
        let month = |temperature_c, snow, rate: f64, days| Climate {
            season: Some(Season {
                temperature_c,
                snow,
                precipitation_mm: rate * days,
                days,
            }),
            cold_c: -20.,
            ..Climate::default()
        };
        let winter = month(-5., 0.8, 0., 12.);
        assert_eq!(winter.seasonal_snow(1.), 0.8);
        assert_eq!(winter.seasonal_snow(0.), 0.);
        assert_eq!(month(8., 0.8, 1., 20.).seasonal_snow(1.), 0.);
        assert_eq!(
            month(-5., 0., 0.2, 8.).seasonal_snow(1.),
            month(-5., 0., 0.2, 80.).seasonal_snow(1.)
        );
        assert!(winter.greenness(1.) > winter.greenness(0.));
        assert!(month(25., 0., 2., 8.).greenness(0.) > month(25., 0., 0., 8.).greenness(0.));
    }

    #[test]
    fn moisture_limits_cover_even_at_zero_demand_and_scales_with_orbit_length() {
        let dry = Climate {
            warm_c: 17.,
            cold_c: 2.,
            ..Climate::default()
        };
        assert_eq!(dry.moisture(), 0.);
        assert_eq!(dry.supply(365.25), 0.);
        let trace = Climate {
            precipitation_mm: 5.,
            ..dry
        };
        assert_eq!(trace.moisture(), 4.);
        let longer = Climate {
            precipitation_mm: 10.,
            ..trace
        };
        assert_eq!(trace.supply(365.25), longer.supply(730.5));
        assert!(trace.supply(365.25) < 0.2);
        assert_eq!(trace.tree_suitability(0.05), 0.);
        assert_eq!(trace.tree_suitability(1.), 1.);
        let hot = Climate {
            warm_c: 60.,
            cold_c: 52.,
            ..trace
        };
        assert_eq!(hot.growth(1., 1.), 0.);
    }
}
