use crate::climate::{
    coarse_with, daily_insolation, declination, diffuse_meridional, land_fractions,
    spin_up_on_land, ClimateOptions, SpinupStart,
};
use crate::grid::CubeSphere;
use crate::{
    generate, ClimateField, NoProgress, PlanetSettings, Preset, World, WorldSettings,
    NH_SUMMER_SOLSTICE, NH_WINTER_SOLSTICE,
};
use std::time::Instant;

const RADIUS: f64 = 6_371_000.0;

#[test]
fn atmospheric_column_scales_with_gravity_pressure_and_height() {
    let mut planet = earth_orbit();
    let air = planet.atmosphere(RADIUS);
    assert!((air.gravity_m_s2() - 9.82).abs() < 0.01);
    assert_eq!(air.pressure_pa(0.), 101_325.);
    assert!((air.pressure_pa(3000.) - 70_100.).abs() < 150.);
    assert!((air.cooling_k(3000.) - 19.5).abs() < 1e-9);
    assert!(air.pressure_pa(11001.) < air.pressure_pa(11000.));
    assert!(air.pressure_pa(11000.) - air.pressure_pa(11001.) < 4.);
    assert!(air.pressure_pa(20000.) < air.pressure_pa(11001.));
    assert_eq!(air.cooling_k(20000.), 71.5);
    planet.surface_pressure_pa *= 2;
    for z in [0., 3000., 12000.] {
        let thick = planet.atmosphere(RADIUS);
        assert_eq!(thick.column_mass_kg_m2(z), 2. * air.column_mass_kg_m2(z));
        assert_eq!(
            thick.heat_capacity_j_m2_k(z),
            2. * air.heat_capacity_j_m2_k(z)
        );
    }
    planet.surface_pressure_pa /= 2;
    planet.mean_density_kg_m3 *= 2;
    let heavy = planet.atmosphere(RADIUS);
    assert_eq!(
        heavy.gravity_m_s2(),
        earth_orbit().atmosphere(2. * RADIUS).gravity_m_s2()
    );
    assert_eq!(heavy.column_mass_kg_m2(0.), air.column_mass_kg_m2(0.) / 2.);
    assert_eq!(heavy.pressure_pa(1500.), air.pressure_pa(3000.));
    for (mean_density_kg_m3, surface_pressure_pa) in [
        (999, 101325),
        (12001, 101325),
        (5514, 19999),
        (5514, 300001),
    ] {
        assert!(PlanetSettings {
            mean_density_kg_m3,
            surface_pressure_pa,
            ..planet
        }
        .validate()
        .is_err());
    }
}

#[test]
fn atmospheric_storage_damps_seasons_and_gravity_cools_highlands() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let ocean = vec![0; n];
    let mut height = vec![0.; n];
    let site = grid.cell_at(crate::direction_from_lat_lon(45., 0.)) as usize;
    let solve = |surface_pressure_pa| {
        let planet = PlanetSettings {
            surface_pressure_pa,
            ..earth_orbit()
        };
        coarse_with(
            &grid,
            &height,
            &ocean,
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap()
    };
    let thin = solve(50_000);
    let thick = solve(200_000);
    let range = |field: &ClimateField| {
        let months = field.t_c.chunks_exact(n).map(|m| m[site]);
        months.clone().reduce(f32::max).unwrap() - months.reduce(f32::min).unwrap()
    };
    assert!(range(&thin) > range(&thick));
    // Hold the regional weather fixed to isolate the terrain correction.
    height[site] = 3000.;
    for (mean_density_kg_m3, expected) in [(2757, 9.75), (5514, 19.5), (11028, 39.)] {
        let planet = PlanetSettings {
            mean_density_kg_m3,
            surface_pressure_pa: 50_000,
            ..earth_orbit()
        };
        let summary =
            crate::climate::downscale(&grid, &height, &ocean, &planet, &thin, &|| false).unwrap();
        let mut peak = f32::NEG_INFINITY;
        for month in 0..12 {
            let (t, _) =
                crate::climate::month_at(&grid, &thin, &height, &ocean, &planet, site, month);
            assert!((thin.t_c[month * n + site] - t - expected).abs() < 1e-4);
            peak = peak.max(t);
        }
        assert!((summary.t_warm_c[site] - peak).abs() < 1e-4);
    }
    height[site] = -500.;
    let baseline = thin.t_c[site];
    let mut mask = ocean;
    for (wet, warming) in [(0, 3.25), (1, 0.)] {
        mask[site] = wet;
        let (t, _) =
            crate::climate::month_at(&grid, &thin, &height, &mask, &earth_orbit(), site, 0);
        assert!((t - baseline - warming).abs() < 1e-4);
    }
}

#[test]
fn atmospheric_rain_stays_within_available_energy_on_a_small_eccentric_planet() {
    let mut settings = Preset::Earthlike.settings();
    settings.seed = 7;
    settings.resolution = 64;
    settings.radius_m = 1e6;
    settings.planet.mean_density_kg_m3 = 1000;
    settings.planet.surface_pressure_pa = 20_000;
    settings.planet.axial_tilt_deg = 80.;
    settings.planet.eccentricity = 0.5;
    settings.planet.rotation_hours = 36.;
    let world = generate(&settings, &mut NoProgress).unwrap();
    let planet = &settings.planet;
    let mean_flux = planet.solar_constant() / (4. * (1. - planet.eccentricity.powi(2)).sqrt());
    let rain = world.climate.stats.p_global_mm;
    let latent = rain * 2.45e6 / planet.year_seconds();
    assert!(
        latent > 0. && latent < mean_flux,
        "{rain} mm, {latent} W/m² vs {mean_flux}"
    );
}

#[test]
fn atmospheric_extremes_keep_mixed_worlds_finite() {
    for (radius, density, pressure) in [
        (1e6, 1000, 300_000),
        (2e7, 12_000, 20_000),
        (1e6, 1000, 20_000),
        (2e7, 12_000, 300_000),
    ] {
        let grid = CubeSphere::new(16, radius).unwrap();
        let ocean: Vec<_> = (0..grid.cell_count())
            .map(|i| u8::from(i % 3 == 0))
            .collect();
        let h: Vec<_> = ocean
            .iter()
            .map(|&w| if w == 0 { 6000. } else { -1000. })
            .collect();
        let planet = PlanetSettings {
            mean_density_kg_m3: density,
            surface_pressure_pa: pressure,
            ..earth_orbit()
        };
        planet.validate().unwrap();
        let field = coarse_with(
            &grid,
            &h,
            &ocean,
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap();
        assert!(field.t_c.iter().all(|t| t.is_finite()));
        assert!(field.p_mm.iter().all(|p| p.is_finite() && *p >= 0.));
    }
}

fn earth_orbit() -> PlanetSettings {
    PlanetSettings {
        eccentricity: 0.0,
        ..PlanetSettings::default()
    }
}

fn month_insolation(planet: &PlanetSettings, month: usize, lat: f64) -> f64 {
    let lambda = std::f64::consts::TAU * (month as f64) / 12.0;
    let delta = declination(planet.axial_tilt_deg.to_radians(), lambda);
    let solar = planet.solar_constant()
        / (1.0 - planet.eccentricity.powi(2)).sqrt()
        / planet.orbital_month_weights()[month];
    daily_insolation(solar, lat, delta)
}

fn annual_at(planet: &PlanetSettings, lat: f64) -> f64 {
    planet
        .orbital_month_weights()
        .into_iter()
        .enumerate()
        .map(|(month, weight)| weight * month_insolation(planet, month, lat))
        .sum::<f64>()
        / 12.0
}

#[test]
fn insolation_matches_earth_limits() {
    let planet = earth_orbit();
    let solar = planet.solar_constant();
    let grid = CubeSphere::new(32, RADIUS).unwrap();
    let mut sum = 0.0;
    let mut area = 0.0;
    for cell in 0..grid.cell_count() {
        let (lat, _) = grid.lat_lon(cell as u32);
        let annual = annual_at(&planet, lat);
        let weight = grid.area_m2(cell as u32);
        sum += annual * weight;
        area += weight;
    }
    let mean = sum / area;
    let target = solar / 4.0;
    let rel = (mean - target).abs() / target;
    assert!(rel < 0.005, "global {mean} target {target} rel {rel}");

    let equator = annual_at(&planet, 0.0);
    assert!(
        (410.0..=425.0).contains(&equator),
        "equator annual {equator}"
    );
    let north = annual_at(&planet, std::f64::consts::FRAC_PI_2);
    let south = annual_at(&planet, -std::f64::consts::FRAC_PI_2);
    assert!(
        (165.0..=180.0).contains(&north),
        "north pole annual {north}"
    );
    assert!(
        (165.0..=180.0).contains(&south),
        "south pole annual {south}"
    );
}

#[test]
fn zero_tilt_has_no_equator_season_and_dark_poles() {
    let planet = PlanetSettings {
        eccentricity: 0.0,
        axial_tilt_deg: 0.0,
        ..PlanetSettings::default()
    };
    let equator: Vec<f64> = (0..12)
        .map(|month| month_insolation(&planet, month, 0.0))
        .collect();
    let spread = equator.iter().copied().fold(f64::MIN, f64::max)
        - equator.iter().copied().fold(f64::MAX, f64::min);
    assert!(spread < 1e-6, "equator spread {spread}");
    assert!(annual_at(&planet, std::f64::consts::FRAC_PI_2).abs() < 1e-8);
    assert!(annual_at(&planet, -std::f64::consts::FRAC_PI_2).abs() < 1e-8);
}

#[test]
fn polar_hour_angle_is_finite() {
    let declinations = [
        0.0,
        0.4,
        -0.4,
        1.0,
        -1.0,
        std::f64::consts::FRAC_PI_2,
        -std::f64::consts::FRAC_PI_2,
    ];
    let latitudes = [
        0.0,
        1.2,
        -1.2,
        std::f64::consts::FRAC_PI_2,
        -std::f64::consts::FRAC_PI_2,
        std::f64::consts::FRAC_PI_2 - 1e-12,
        -std::f64::consts::FRAC_PI_2 + 1e-12,
        std::f64::consts::FRAC_PI_2 - 1e-7,
        -(std::f64::consts::FRAC_PI_2 - 1e-7),
    ];
    for lat in latitudes {
        for decl in declinations {
            let q = daily_insolation(1361.0, lat, decl);
            assert!(q.is_finite() && q >= 0.0, "lat {lat} decl {decl} -> {q}");
        }
    }
}

#[test]
fn band_diffusion_conserves_heat() {
    let mut capacity = vec![0.0; 64];
    let mut temperature = vec![0.0; 64];
    for (band, (c, t)) in capacity.iter_mut().zip(temperature.iter_mut()).enumerate() {
        *c = 1.0e7 + band as f64 * 3.2e6;
        *t = (band as f64 - 31.5) * 0.8;
    }
    let next = diffuse_meridional(&capacity, &temperature, 0.45, 2.6298e6);
    assert!(next.iter().all(|value| value.is_finite()));
    let before: f64 = capacity.iter().zip(&temperature).map(|(c, t)| c * t).sum();
    let after: f64 = capacity.iter().zip(&next).map(|(c, t)| c * t).sum();
    let rel = (after - before).abs() / before.abs();
    assert!(
        rel < 1e-9,
        "relative heat drift {rel} before {before} after {after}"
    );
}

fn coarse_range(world: &World) -> String {
    let t = &world.climate_field.t_c;
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for value in t {
        lo = lo.min(*value);
        hi = hi.max(*value);
    }
    format!("{} min {lo} max {hi}", coarse_annual_t(world))
}

fn coarse_annual_t(world: &World) -> String {
    let grid = &world.climate_field.grid;
    let n = grid.cell_count();
    let mut bands = [(0.0, 0.0); 6];
    let mut global = (0.0, 0.0);
    for cell in 0..n {
        let lat = grid.lat_lon(cell as u32).0.to_degrees();
        let mut annual = 0.0;
        for month in 0..12 {
            annual += f64::from(world.climate_field.t_c[month * n + cell]);
        }
        annual /= 12.0;
        let area = grid.area_m2(cell as u32);
        global.0 += annual * area;
        global.1 += area;
        let idx = if lat < -70.0 {
            0
        } else if lat < -30.0 {
            1
        } else if lat < 0.0 {
            2
        } else if lat < 30.0 {
            3
        } else if lat < 70.0 {
            4
        } else {
            5
        };
        bands[idx].0 += annual * area;
        bands[idx].1 += area;
    }
    format!(
        "coarse {:.2} bands {:.1}/{:.1}/{:.1}/{:.1}/{:.1}/{:.1}",
        global.0 / global.1,
        bands[0].0 / bands[0].1.max(1.0),
        bands[1].0 / bands[1].1.max(1.0),
        bands[2].0 / bands[2].1.max(1.0),
        bands[3].0 / bands[3].1.max(1.0),
        bands[4].0 / bands[4].1.max(1.0),
        bands[5].0 / bands[5].1.max(1.0)
    )
}

fn world_at(offset: f64) -> World {
    world_seed_offset(1, offset)
}

fn world_seed(seed: u64) -> World {
    world_seed_offset(seed, 0.0)
}

fn world_seed_offset(seed: u64, offset: f64) -> World {
    generate(
        &WorldSettings {
            resolution: 64,
            seed,
            planet: PlanetSettings {
                temperature_offset_c: offset,
                ..PlanetSettings::default()
            },
            ..WorldSettings::default()
        },
        &mut NoProgress,
    )
    .unwrap()
}

fn spin_note(world: &World) -> String {
    let field = &world.climate_field;
    if field.spinup_pair_t.is_empty() {
        return format!(
            "residual {} years {} converged {}",
            field.spinup_residual_k, field.spinup_years, field.converged
        );
    }
    let n = field.grid.cell_count();
    let pair = &field.spinup_pair_t;
    let mut worst = 0.0f32;
    let mut note = format!("residual {}", field.spinup_residual_k);
    for month in 0..12 {
        for (cell, ocean) in world.ocean.iter().enumerate().take(n) {
            let idx = month * n + cell;
            let delta = (pair[12 * n + idx] - pair[idx]).abs();
            if delta >= worst {
                worst = delta;
                let lat = field.grid.lat_lon(cell as u32).0.to_degrees();
                note = format!(
                    "residual {} worst m {month} lat {lat:.1} d {delta:.2} prev {} last {} ocean {}",
                    field.spinup_residual_k,
                    pair[idx],
                    pair[12 * n + idx],
                    ocean
                );
            }
        }
    }
    note
}

fn maritime_winter(world: &World) -> (f64, f64, usize, usize) {
    let grid = &world.climate_field.grid;
    let n = grid.cell_count();
    let winter = NH_WINTER_SOLSTICE * n;
    let mut coast = 0.0;
    let mut coast_a = 0.0;
    let mut coast_n = 0usize;
    let mut inland = 0.0;
    let mut inland_a = 0.0;
    let mut inland_n = 0usize;
    for cell in 0..n {
        if world.ocean[cell] != 0 {
            continue;
        }
        let lat = grid.lat_lon(cell as u32).0.to_degrees();
        if !(40.0..=60.0).contains(&lat) {
            continue;
        }
        let maritime = f64::from(world.climate_field.maritime[cell]);
        let temperature = f64::from(world.climate_field.t_c[winter + cell]);
        let area = grid.area_m2(cell as u32);
        if maritime > 0.5 {
            coast += temperature * area;
            coast_a += area;
            coast_n += 1;
        } else if maritime < 0.1 {
            inland += temperature * area;
            inland_a += area;
            inland_n += 1;
        }
    }
    (
        mean(coast, coast_a),
        mean(inland, inland_a),
        coast_n,
        inland_n,
    )
}

#[test]
fn earthlike_n64_climate_is_in_range() {
    assert_eq!(NH_SUMMER_SOLSTICE, 3);
    assert_eq!(NH_WINTER_SOLSTICE, 9);
    let world = world_at(0.0);
    let coast = crate::climate::westerly_coast_contrast(
        &world.climate_field.grid,
        &world.ocean,
        &world.climate_field.t_c,
        &world.climate_field.wind,
    );
    assert!(
        coast.coast_c.is_finite()
            && coast.inland_c.is_finite()
            && coast.coast_n > 0
            && coast.inland_n > 0,
        "coast {} inland {} n {}/{}",
        coast.coast_c,
        coast.inland_c,
        coast.coast_n,
        coast.inland_n
    );
    let stats = world.climate.stats;
    assert!(
        (8.0..=20.0).contains(&stats.t_global_c),
        "global T {} equator {} polar {} P {} years {} residual {} converged {} sea-level {}",
        stats.t_global_c,
        stats.t_equator_c,
        stats.t_polar_c,
        stats.p_global_mm,
        stats.spinup_years,
        world.climate_field.spinup_residual_k,
        world.climate_field.converged,
        coarse_range(&world)
    );
    assert!(stats.t_equator_c > 20.0, "equator T {}", stats.t_equator_c);
    assert!(stats.t_polar_c < -5.0, "polar T {}", stats.t_polar_c);
    assert!(
        (600.0..=1400.0).contains(&stats.p_global_mm),
        "global P {} T {} equator T {} polar T {} eqP {} subP {} years {} delta {}",
        stats.p_global_mm,
        stats.t_global_c,
        stats.t_equator_c,
        stats.t_polar_c,
        stats.p_equator_mm,
        stats.p_subtropical_land_mm,
        stats.spinup_years,
        world.climate_field.spinup_residual_k
    );
    assert!(
        stats.p_equator_mm > stats.p_subtropical_land_mm,
        "equator P {} subtropical land P {}",
        stats.p_equator_mm,
        stats.p_subtropical_land_mm
    );
    assert_spinup(&world);
    // Published schedule caps the seasonal spin-up at 20 years.
    assert!(stats.spinup_years <= 20, "years {}", stats.spinup_years);
    assert!(
        (stats.phi_h_deg - 30.0).abs() < 1e-9,
        "phi_h {}",
        stats.phi_h_deg
    );
    let (land_summer, land_winter, ocean_summer, ocean_winter, land_n, ocean_n) =
        continentality(&world);
    assert!(
        land_n > 0 && ocean_n > 0,
        "land cells {land_n} ocean cells {ocean_n}"
    );
    assert!(
        land_summer > ocean_summer,
        "NH summer land {land_summer} ocean {ocean_summer} n={land_n}/{ocean_n}"
    );
    assert!(
        land_winter < ocean_winter,
        "NH winter land {land_winter} ocean {ocean_winter} n={land_n}/{ocean_n}"
    );
    assert!(world.climate.t_annual_c.iter().all(|v| v.is_finite()));
    assert!(world.climate.p_annual_mm.iter().all(|v| v.is_finite()));
    assert!(world.climate_field.wind.iter().all(|v| v.is_finite()));
    // An ice margin may still move at the end of the published pass.
    let drift = spin_drift_rms(&world);
    assert!(
        world.climate_field.converged || drift < 0.1,
        "seed 1 drift {drift} {}",
        spin_note(&world)
    );
    let (maritime, interior, maritime_n, interior_n) = maritime_winter(&world);
    assert!(
        maritime_n > 0 && interior_n > 0,
        "maritime cells {maritime_n} interior cells {interior_n}"
    );
    assert!(
        maritime > interior,
        "NH winter maritime {maritime} interior {interior} n={maritime_n}/{interior_n}"
    );
}

fn assert_spinup(world: &World) {
    let field = &world.climate_field;
    let residual = field.spinup_residual_k;
    // An isolated glacier or ice front can dominate the peak. The RMS
    // check below measures the planet as a whole.
    assert!(
        field.converged || residual < 3.0,
        "residual {residual} converged {}",
        field.converged
    );
    if field.converged {
        assert!(residual < 0.02, "converged residual {residual}");
        assert!(field.spinup_pair_t.is_empty());
        return;
    }
    // The published schedule stops at 20 years even when cells still flicker.
    assert_eq!(field.spinup_years, 20, "unconverged years");
    assert_pair_mean(&field.t_c, &field.spinup_pair_t, "temperature");
}

fn assert_pair_mean(stored: &[f32], pair: &[f32], label: &str) {
    assert_eq!(pair.len(), stored.len() * 2, "{label} pair");
    let half = stored.len();
    let mut mean = Vec::with_capacity(half);
    for i in 0..half {
        mean.push(0.5 * (pair[i] + pair[half + i]));
    }
    assert_close(stored, &mean, label);
}

fn assert_close(stored: &[f32], mean: &[f32], label: &str) {
    assert_eq!(stored.len(), mean.len(), "{label}");
    for (i, (got, expect)) in stored.iter().zip(mean).enumerate() {
        let err = (got - expect).abs();
        assert!(err < 1e-3, "{label} {i} stored {got} mean {expect}");
    }
}

fn continentality(world: &World) -> (f64, f64, f64, f64, usize, usize) {
    let grid = &world.climate_field.grid;
    let n = grid.cell_count();
    let summer = NH_SUMMER_SOLSTICE * n;
    let winter = NH_WINTER_SOLSTICE * n;
    let mut land_s = 0.0;
    let mut land_w = 0.0;
    let mut land_a = 0.0;
    let mut ocean_s = 0.0;
    let mut ocean_w = 0.0;
    let mut ocean_a = 0.0;
    let mut land_n = 0usize;
    let mut ocean_n = 0usize;
    for cell in 0..n {
        let lat = grid.lat_lon(cell as u32).0.to_degrees();
        if !(30.0..=55.0).contains(&lat) {
            continue;
        }
        let area = grid.area_m2(cell as u32);
        let warm = f64::from(world.climate_field.t_c[summer + cell]);
        let cold = f64::from(world.climate_field.t_c[winter + cell]);
        if world.ocean[cell] == 0 && interior_land(world, cell as u32) {
            land_s += warm * area;
            land_w += cold * area;
            land_a += area;
            land_n += 1;
        } else if world.ocean[cell] == 1 {
            ocean_s += warm * area;
            ocean_w += cold * area;
            ocean_a += area;
            ocean_n += 1;
        }
    }
    (
        mean(land_s, land_a),
        mean(land_w, land_a),
        mean(ocean_s, ocean_a),
        mean(ocean_w, ocean_a),
        land_n,
        ocean_n,
    )
}

fn interior_land(world: &World, cell: u32) -> bool {
    let neighbors = world.grid.neighbors(cell);
    let mut seen = 0;
    for slot in [0usize, 2, 4, 6] {
        let nb = neighbors[slot];
        if nb == crate::grid::NONE {
            return false;
        }
        if world.ocean[nb as usize] != 0 {
            return false;
        }
        seen += 1;
    }
    seen == 4
}

fn mean(sum: f64, area: f64) -> f64 {
    if area > 0.0 {
        sum / area
    } else {
        0.0
    }
}

#[test]
fn temperature_offset_is_monotonic() {
    let cold = world_at(-15.0);
    let base = world_at(0.0);
    let hot = world_at(10.0);
    assert!(
        cold.climate.stats.t_global_c < base.climate.stats.t_global_c,
        "cold {} converged {} residual {} base {} converged {} residual {}",
        cold.climate.stats.t_global_c,
        cold.climate_field.converged,
        cold.climate_field.spinup_residual_k,
        base.climate.stats.t_global_c,
        base.climate_field.converged,
        base.climate_field.spinup_residual_k
    );
    let cold_ice = ice_months(&cold);
    let base_ice = ice_months(&base);
    let hot_ice = ice_months(&hot);
    assert!(
        cold_ice > base_ice && hot_ice < base_ice,
        "ice cold {cold_ice} base {base_ice} hot {hot_ice}"
    );
}

#[test]
fn salinity_changes_ocean_ice_on_unequal_seasons_but_leaves_dry_land_alone() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let solve = |salt, wet: bool| {
        let planet = PlanetSettings {
            ocean_salinity_mg_kg: salt,
            temperature_offset_c: -5.,
            eccentricity: 0.25,
            ..earth_orbit()
        };
        let h = vec![if wet { -3000. } else { 100. }; n];
        coarse_with(
            &grid,
            &h,
            &vec![u8::from(wet); n],
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap()
    };
    let fresh = solve(0, false);
    let salt = solve(42_000, false);
    assert_eq!(fresh.t_c, salt.t_c);
    assert_eq!(fresh.s_land, salt.s_land);
    assert_eq!(fresh.p_mm, salt.p_mm);
    assert!(salt
        .p_mm
        .iter()
        .chain(&salt.sea_ice_thickness_m)
        .all(|&x| x == 0.));

    let weights = PlanetSettings {
        eccentricity: 0.25,
        ..earth_orbit()
    }
    .orbital_month_weights();
    let pack = |salt| {
        let field = solve(salt, true);
        let mut area = 0.;
        let mut volume = 0.;
        for (m, weight) in weights.iter().enumerate() {
            for i in 0..n {
                let a = grid.area_m2(i as u32) * weight / 12.;
                let k = m * n + i;
                area += a * f64::from(field.s_ocean[k]);
                volume += a * f64::from(field.sea_ice_thickness_m[k]);
            }
        }
        (area, volume)
    };
    let fresh = pack(0);
    let saline = pack(35_000);
    assert!(
        fresh.0 > saline.0 && fresh.1 > saline.1,
        "{fresh:?} {saline:?}"
    );
}

#[test]
fn salinity_respects_shelf_inventory_across_gravity_and_pressure_extremes() {
    for (radius, density, pressure, hours, salt) in [
        (1e6, 1000, 300_000, 240., 0),
        (2e7, 12_000, 20_000, 6., 42_000),
        (1e6, 1000, 20_000, 12., 7_625),
        (2e7, 12_000, 300_000, 120., 35_000),
    ] {
        let grid = CubeSphere::new(16, radius).unwrap();
        let n = grid.cell_count();
        let planet = PlanetSettings {
            mean_density_kg_m3: density,
            surface_pressure_pa: pressure,
            ocean_salinity_mg_kg: salt,
            rotation_hours: hours,
            axial_tilt_deg: 60.,
            eccentricity: 0.3,
            temperature_offset_c: -12.,
            ..earth_orbit()
        };
        planet.validate().unwrap();
        let height: Vec<f32> = (0..n)
            .map(|i| [150., -0.125, -10., -3000.][i % 4])
            .collect();
        let ocean: Vec<u8> = height.iter().map(|z| u8::from(*z < 0.)).collect();
        let field = coarse_with(
            &grid,
            &height,
            &ocean,
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap();
        let water = planet.ocean_properties().water_kg_m3;
        for (k, &h) in field.sea_ice_thickness_m.iter().enumerate() {
            let limit = ((-f64::from(height[k % n])).max(0.) * water / 910.) as f32;
            assert!(
                (0.0..=limit).contains(&h),
                "{salt} mg/kg, ice {h} > {limit}"
            );
            assert!((0.0..=1.).contains(&field.s_ocean[k]));
            assert!(field.t_c[k].is_finite());
            assert!(field.p_mm[k].is_finite() && field.p_mm[k] >= 0.);
            assert!(field.ocean_current_ms[k].iter().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn a_cold_shelf_freezes_through_while_deep_pack_stays_afloat() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let ocean = vec![1; n];
    let planet = PlanetSettings {
        temperature_offset_c: -40.0,
        axial_tilt_deg: 0.0,
        eccentricity: 0.0,
        ..earth_orbit()
    };
    let mut elevation = vec![-4000.0; n];
    let shelf = grid.cell_at(crate::direction_from_lat_lon(80.0, 0.0)) as usize;
    let deep = grid.cell_at(crate::direction_from_lat_lon(-80.0, 0.0)) as usize;
    elevation[shelf] = -0.125;
    let field = coarse_with(
        &grid,
        &elevation,
        &ocean,
        &planet,
        &ClimateOptions::published(),
        &|| false,
    )
    .unwrap();
    assert!(field.sea_ice_transport_m3 > 0.0);
    let cap = (0.125 * planet.ocean_properties().water_kg_m3 / 910.0) as f32;
    for m in 0..12 {
        let i = m * n + shelf;
        assert!((field.sea_ice_thickness_m[i] - cap).abs() < 1e-6);
        assert_eq!(field.s_ocean[i], 1.0);
        assert_eq!(field.ocean_current_ms[i], [0.0; 2]);
        let thickness = field.sea_ice_thickness_m[m * n + deep];
        assert!((1.0..4000.0 * cap / 0.125).contains(&thickness));
        assert_eq!(field.s_land[i], 0.0);
    }
}

#[test]
fn cold_pack_storage_is_stable_across_short_and_long_orbits() {
    for (orbit, radius, rotation_hours, axial_tilt_deg) in [
        (0.5, RADIUS, 24., 23.44),
        (2.0, RADIUS, 24., 23.44),
        (0.5, 2e6, 8., 35.),
        (2.0, 12e6, 72., 50.),
    ] {
        let grid = CubeSphere::new(16, radius).unwrap();
        let n = grid.cell_count();
        let ocean = vec![1; n];
        let elevation = vec![-3000.0; n];
        let planet = PlanetSettings {
            orbit_au: orbit,
            star_luminosity: orbit * orbit,
            rotation_hours,
            axial_tilt_deg,
            temperature_offset_c: -30.0,
            eccentricity: 0.2,
            ..earth_orbit()
        };
        planet.validate().unwrap();
        let run =
            |options| coarse_with(&grid, &elevation, &ocean, &planet, &options, &|| false).unwrap();
        let published = run(ClimateOptions::published());
        let reference = run(ClimateOptions {
            spinup_limit: 80,
            stop_rms_k: 0.0,
            ..ClimateOptions::published()
        });
        let weights = planet.orbital_month_weights();
        let mut volume = 0.;
        let mut drift = 0.;
        for (i, (&h, &later)) in published
            .sea_ice_thickness_m
            .iter()
            .zip(&reference.sea_ice_thickness_m)
            .enumerate()
        {
            let area = weights[i / n] * grid.area_m2((i % n) as u32);
            assert!(h > 0. && h <= 3000. * 1025. / 910.);
            volume += area * f64::from(h);
            // Opposing changes cannot cancel between cells or seasons.
            drift += area * f64::from((later - h).abs());
        }
        assert!(
            drift < 0.01 * volume,
            "orbit {orbit}, radius {radius}, drift {}",
            drift / volume
        );
    }
}

#[test]
fn sea_ice_volume_and_extent_follow_the_pack_on_different_orbits() {
    let grid = CubeSphere::new(32, RADIUS).unwrap();
    let n = grid.cell_count();
    let ocean: Vec<u8> = (0..n)
        .map(|i| u8::from(grid.lat_lon(i as u32).1.abs() > 0.8))
        .collect();
    let mut thawing = false;
    for (orbit, tilt, offset) in [(0.5, 0.0, 15.0), (1.0, 23.44, -15.0), (2.0, 60.0, -5.0)] {
        let planet = PlanetSettings {
            orbit_au: orbit,
            star_luminosity: orbit * orbit,
            eccentricity: 0.2,
            axial_tilt_deg: tilt,
            temperature_offset_c: offset,
            ..earth_orbit()
        };
        planet.validate().unwrap();
        let elevation: Vec<_> = ocean.iter().map(|&w| -1000.0 * f32::from(w)).collect();
        let field = coarse_with(
            &grid,
            &elevation,
            &ocean,
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap();
        assert_eq!(field.sea_ice_thickness_m.len(), 12 * n);
        let summary =
            crate::climate::downscale(&grid, &elevation, &ocean, &planet, &field, &|| false)
                .unwrap();
        for cell in 0..n {
            let months = (0..12)
                .filter(|&m| {
                    f64::from(field.s_ocean[m * n + cell]) >= crate::climate::SEA_ICE_EXTENT
                })
                .count();
            assert_eq!(usize::from(summary.sea_ice_months[cell]), months);
        }
        let mut peak = 0.0_f32;
        for (i, &h) in field.sea_ice_thickness_m.iter().enumerate() {
            let ice = field.s_ocean[i];
            assert!(h.is_finite() && h >= 0.0 && (0.0..=1.0).contains(&ice));
            assert_eq!(h == 0.0, ice == 0.0);
            if ocean[i % n] == 0 {
                assert_eq!(h, 0.0);
            }
            thawing |= ice > 0.15 && field.t_c[i] > 0.0;
            peak = peak.max(h);
        }
        if offset > 0.0 {
            assert_eq!(peak, 0.0);
            assert_eq!(field.sea_ice_transport_m3, 0.0);
        } else {
            assert!(peak > 0.0);
            assert!(field.sea_ice_transport_m3 > 0.0);
        }
    }
    assert!(thawing, "a persistent pack should survive some warm months");
}

fn ice_months(world: &World) -> f64 {
    let mut sum = 0.0;
    let mut area = 0.0;
    for cell in 0..world.grid.cell_count() {
        let weight = world.grid.area_m2(cell as u32);
        sum += f64::from(world.climate.sea_ice_months[cell]) * weight;
        area += weight;
    }
    sum / area
}

#[test]
fn climate_matches_across_thread_counts() {
    let one = generate_threads(1);
    let four = generate_threads(4);
    assert_eq!(one.elevation_hash(), four.elevation_hash());
    assert_eq!(one.climate_hash(), four.climate_hash());
    assert_eq!(one.climate.t_annual_c, four.climate.t_annual_c);
    assert_eq!(one.climate.p_annual_mm, four.climate.p_annual_mm);
    assert_eq!(
        one.climate.stats.p_global_mm,
        four.climate.stats.p_global_mm
    );
    assert_eq!(one.climate.stats.t_global_c, four.climate.stats.t_global_c);
    // Independently reduce the published fine cells in serial order.
    let mut weighted = 0.;
    let mut area = 0.;
    for (i, &rain) in one.climate.p_annual_mm.iter().enumerate() {
        let a = one.grid.area_m2(i as u32);
        weighted += a * f64::from(rain);
        area += a;
    }
    assert!((one.climate.stats.p_global_mm - weighted / area).abs() < 1e-8);
    assert_eq!(one.climate.sea_ice_months, four.climate.sea_ice_months);
    assert_eq!(one.climate_field.t_c, four.climate_field.t_c);
    assert_eq!(one.climate_field.p_mm, four.climate_field.p_mm);
    assert_eq!(one.climate_field.wind, four.climate_field.wind);
    assert_eq!(
        one.climate_field.ocean_current_ms,
        four.climate_field.ocean_current_ms
    );
    assert_eq!(one.climate_field.q_wm2, four.climate_field.q_wm2);
    assert_eq!(one.climate_field.s_land, four.climate_field.s_land);
    assert_eq!(one.climate_field.s_ocean, four.climate_field.s_ocean);
    assert_eq!(
        one.climate_field.sea_ice_thickness_m,
        four.climate_field.sea_ice_thickness_m
    );
    assert_eq!(
        one.climate_field.sea_ice_transport_m3,
        four.climate_field.sea_ice_transport_m3
    );
    assert_eq!(one.climate_field.maritime, four.climate_field.maritime);
}

fn generate_threads(threads: usize) -> World {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    pool.install(|| world_at(0.0))
}

#[test]
fn nonconverged_spin_stores_the_two_year_mean() {
    let current_t = [1.0, 3.0];
    let previous_t = [5.0, 7.0];
    let published = crate::climate::publish_spin(current_t.to_vec(), &previous_t, false);
    assert!((published.temperature[0] - 3.0).abs() < 1e-12);
    assert!((published.temperature[1] - 5.0).abs() < 1e-12);
    let kept = crate::climate::publish_spin(current_t.to_vec(), &previous_t, true);
    assert_eq!(kept.temperature, current_t);
}

/// Area-weighted RMS same-month change over the last raw spin-up year, K.
/// Zero after a converged spin-up.
fn spin_drift_rms(world: &World) -> f64 {
    let field = &world.climate_field;
    let pair = &field.spinup_pair_t;
    if pair.is_empty() {
        return 0.0;
    }
    let n = field.grid.cell_count();
    let half = pair.len() / 2;
    let mut sum = 0.0;
    let mut area = 0.0;
    for index in 0..half {
        let cell_area = field.grid.area_m2((index % n) as u32);
        let change = f64::from(pair[half + index] - pair[index]);
        sum += cell_area * change * change;
        area += cell_area;
    }
    (sum / area).sqrt()
}

/// Check climate-wide drift separately from changes at individual ice fronts.
#[test]
fn default_earth_spinup_settles_for_seed_7() {
    let world = world_seed(7);
    let drift = spin_drift_rms(&world);
    assert!(
        world.climate_field.converged || drift < 0.1,
        "seed 7 drift {drift} {}",
        spin_note(&world)
    );
}

/// Meridians crossing the ocean from 40° to the pole must pass the sea-ice
/// edge once. When cover followed each cell's own temperature, every cell was
/// bistable and the edge came out as alternating frozen and open rows.
#[test]
fn sea_ice_edges_are_single_fronts() {
    for seed in [1, 7] {
        let world = world_seed(seed);
        let field = &world.climate_field;
        let n = field.grid.cell_count();
        let mut extra = 0;
        for step in 0..72 {
            let lon = -180.0 + 5.0 * f64::from(step);
            for sign in [1.0, -1.0] {
                let mut previous: Option<bool> = None;
                let mut toggles = 0;
                for k in 0..180 {
                    let lat = sign * (40.0 + 0.25 * f64::from(k));
                    let point = crate::direction_from_lat_lon(lat, lon);
                    if world.ocean[world.grid.cell_at(point) as usize] != 1 {
                        previous = None;
                        continue;
                    }
                    let cell = field.grid.cell_at(point) as usize;
                    let cover: f32 = (0..12).map(|m| field.s_ocean[m * n + cell]).sum();
                    // Hysteresis: seasonal pack sits near half cover all
                    // year, and the old stripes flipped between 0 and 1.
                    let cover = cover / 12.0;
                    let icy = if cover > 0.6 {
                        true
                    } else if cover < 0.4 {
                        false
                    } else {
                        match previous {
                            Some(state) => state,
                            None => continue,
                        }
                    };
                    if previous.is_some_and(|old| old != icy) {
                        toggles += 1;
                    }
                    previous = Some(icy);
                }
                extra += toggles.max(1) - 1;
            }
        }
        // Per-cell bistability gave 80–95 extra crossings per seed; a polynya
        // by a coast can add one or two.
        assert!(
            extra <= 4,
            "seed {seed}: {extra} extra sea-ice edge crossings"
        );
    }
}

#[test]
fn continental_rain_reaches_mid_latitudes() {
    // Seed 7 is the most arid world checked: once moisture carries across
    // months (no start-up floor), it is about 0.38 ice-free desert at n = 64
    // and n = 512, against 0.08–0.21 for eight other seeds at n = 256, with
    // about 520 mm of land rain against a median near 780 mm. So this test allows
    // 0.40 desert and 500 mm. The other rain bounds are the full targets.
    let world = world_seed(7);
    let rain = world.land_moisture();
    assert!(
        rain.desert_fraction <= 0.40,
        "ice-free desert {}",
        rain.desert_fraction
    );
    assert!(
        rain.p_midlat_mm >= 350.0,
        "mid-latitude land P {}",
        rain.p_midlat_mm
    );
    assert!(
        (850.0..=1200.0).contains(&world.climate.stats.p_global_mm),
        "global P {}",
        world.climate.stats.p_global_mm
    );
    assert!(
        (500.0..=1000.0).contains(&rain.p_land_mm),
        "land P {}",
        rain.p_land_mm
    );
}

#[test]
fn orbital_depths_drive_erosion_at_fixed_physical_rates() {
    let grid = CubeSphere::new(32, RADIUS).unwrap();
    let n = grid.cell_count();
    let h = vec![0.0; n];
    let ocean = vec![0; n];
    let domain = vec![1; n];
    let index = crate::routing::DomainIndex::full(n);
    let mut field = coarse_with(
        &grid,
        &h,
        &ocean,
        &earth_orbit(),
        &ClimateOptions::published(),
        &|| false,
    )
    .unwrap();
    // Prescribe 1 mm/day in unequal sectors. Cold cells accumulate snow,
    // warm cells have a net evaporative deficit and negative ice balance.
    field.q_wm2.fill(400.0);
    // One warm rain-fed cell with zero PET isolates the runoff weighting.
    for month in field.q_wm2.chunks_mut(n) {
        month[n / 2] = 0.0;
    }
    for month in field.t_c.chunks_mut(n) {
        month[..n / 2].fill(-20.0);
        month[n / 2..].fill(20.0);
    }
    let water = |planet: &PlanetSettings, field: &mut ClimateField| {
        for (month, weight) in field.p_mm.chunks_mut(n).zip(planet.orbital_month_weights()) {
            month.fill((planet.month_seconds() * weight / 86_400.0) as f32);
        }
        crate::climate::surface_water(&grid, &h, &ocean, &domain, &index, planet, field, &|| false)
            .unwrap()
    };
    let reference = PlanetSettings {
        eccentricity: 0.3,
        ..earth_orbit()
    };
    let base = water(&reference, &mut field);
    assert!((base.weight[n / 2] - 365.25 / 400.0).abs() < 1e-6);
    assert!((base.runoff_m_yr[0] + base.ice_m_yr[0] - 0.36525).abs() < 1e-6);
    assert!(base.runoff_m_yr[0] < 0.001);
    assert!(base.ice_m_yr[0] > 0.0 && base.ice_m_yr[n - 1] < 0.0);
    assert!(base.lake_loss_m_yr[n - 1] > 0.0);
    for orbit_au in [0.5, 2.0] {
        let planet = PlanetSettings {
            orbit_au,
            star_luminosity: orbit_au * orbit_au,
            ..reference
        };
        let other = water(&planet, &mut field);
        for (a, b) in [
            (&base.weight, &other.weight),
            (&base.runoff_m_yr, &other.runoff_m_yr),
            (&base.lake_loss_m_yr, &other.lake_loss_m_yr),
            (&base.ice_m_yr, &other.ice_m_yr),
        ] {
            for (&x, &y) in a.iter().zip(b) {
                assert!((x - y).abs() <= 1e-6 * x.abs().max(1.0), "{x} vs {y}");
            }
        }
    }
}

#[test]
fn derived_earth_orbit() {
    let planet = PlanetSettings::default();
    assert!((planet.solar_constant() - 1361.0).abs() < 1e-9);
    assert!((planet.year_seconds() - 3.15576e7).abs() < 1e-6);
    assert!((planet.month_seconds() * 12.0 - planet.year_seconds()).abs() < 1e-6);
}

/// Ocean cells whose annual sea-ice state disagrees with every wet neighbour.
fn isolated_ice_flips(world: &World) -> (usize, usize) {
    let field = &world.climate_field;
    let grid = &field.grid;
    let n = grid.cell_count();
    let icy: Vec<bool> = (0..n)
        .map(|cell| {
            let total: f32 = (0..12).map(|m| field.s_ocean[m * n + cell]).sum();
            total / 12.0 > 0.5
        })
        .collect();
    let mut flips = 0;
    for cell in 0..n {
        // A dry island in the pack has no ocean to freeze.
        if field.ocean_fraction[cell] == 0.0 {
            continue;
        }
        let mut wet = grid
            .neighbors(cell as u32)
            .into_iter()
            .filter(|&nb| nb != crate::grid::NONE && field.ocean_fraction[nb as usize] > 0.0)
            .peekable();
        if wet.peek().is_some() && wet.all(|nb| icy[nb as usize] != icy[cell]) {
            flips += 1;
        }
    }
    (
        flips,
        field.ocean_fraction.iter().filter(|&&w| w > 0.0).count(),
    )
}

/// Cold, bistable planets must not leave single climate cells on the other
/// ice-albedo branch (open water inside a frozen equator, or the reverse).
#[test]
fn cold_worlds_have_no_single_cell_ice_flips() {
    for offset in [-15.0, -25.0] {
        let world = generate(
            &WorldSettings {
                resolution: 128,
                seed: 7,
                planet: PlanetSettings {
                    temperature_offset_c: offset,
                    ..PlanetSettings::default()
                },
                ..WorldSettings::default()
            },
            &mut NoProgress,
        )
        .unwrap();
        let (flips, cells) = isolated_ice_flips(&world);
        assert!(
            flips * 1000 <= cells,
            "offset {offset}: {flips} isolated ice flips among {cells} climate cells"
        );
    }
}

/// A polar band that is mostly land with a few ocean cells. Meridional
/// transport used to raise every cell of a band by the same temperature, so
/// those ocean cells took the band's whole heat convergence and ran past
/// 200 °C. Transport is now a flux per unit area.
#[test]
fn ocean_cells_in_a_land_band_stay_physical() {
    let grid = CubeSphere::new(32, RADIUS).unwrap();
    let land: Vec<f64> = (0..grid.cell_count())
        .map(|cell| {
            let lat = grid.lat_lon(cell as u32).0.to_degrees();
            if lat < -62.0 && cell % 9 != 0 {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    let ocean_in_cap = (0..grid.cell_count())
        .filter(|cell| grid.lat_lon(*cell as u32).0.to_degrees() < -62.0 && land[*cell] == 0.0)
        .count();
    assert!(ocean_in_cap > 0, "no ocean cell inside the polar land cap");
    let t = spin_up_on_land(&grid, &land, &PlanetSettings::default());
    let n = grid.cell_count();
    for (index, value) in t.iter().enumerate() {
        let cell = index % n;
        let lat = grid.lat_lon(cell as u32).0.to_degrees();
        assert!(
            value.is_finite() && (-80.0..=50.0).contains(value),
            "month {} cell {cell} lat {lat:.1} land {} T {value}",
            index / n,
            land[cell]
        );
    }
}

/// Use the same generated surface for the scheduled and extended passes.
/// Keep this focused diagnostic separate from the multi-rule ice study.
#[test]
#[ignore = "200-year climate diagnostic on three n=256 surfaces"]
fn ice_front_drift_on_published_surfaces() {
    for preset in [Preset::Earthlike, Preset::Frozen, Preset::Shattered] {
        let world = study_world(preset, 7);
        let options = ClimateOptions {
            spinup_limit: 200,
            stop_rms_k: 0.0,
            stop_max_k: 0.0,
            ..ClimateOptions::published()
        };
        let (field, _) = run_coarse(&world, &options);
        let published = &world.climate_field;
        let year = published.spinup_years;
        let at_limit = drift_at(&field, year).unwrap();
        assert_eq!(at_limit[0], published.spinup_residual_k);
        assert_eq!(at_limit[1], published.spinup_rms_k);
        let late = drift_at(&field, 160).unwrap();
        let end = drift_at(&field, 200).unwrap();
        let volume = |f: &ClimateField| {
            let weights = world.settings.planet.orbital_month_weights();
            let n = f.grid.cell_count();
            f.sea_ice_thickness_m
                .iter()
                .enumerate()
                .map(|(index, &h)| {
                    let i = index % n;
                    f64::from(h)
                        * f64::from(f.ocean_fraction[i])
                        * f.grid.area_m2(i as u32)
                        * weights[index / n]
                        / (12.0 * 1e9)
                })
                .sum::<f64>()
        };
        let initial = volume(published);
        let extended = volume(&field);
        println!("{preset:?} ice volume {initial:.0} -> {extended:.0} km3");
        if matches!(preset, Preset::Frozen) {
            // A settled ice edge used to conceal >100% volume growth.
            assert!((extended - initial).abs() < 0.05 * initial);
        }
        println!("{preset:?} year {year} {at_limit:?}, 160 {late:?}, 200 {end:?}");
        assert!(
            at_limit[0] < 1.0 && at_limit[1] < 0.05,
            "{preset:?} {at_limit:?}"
        );
        assert!(end[0] < 0.02 && end[1] < 0.001, "{preset:?} {end:?}");
        assert!(end[5] > 0.0 && (end[5] - late[5]).abs() < end[5] * 0.005);
    }
}

fn study_specs() -> Vec<(String, Preset, u64)> {
    let mut specs = Vec::new();
    for seed in 1..=9 {
        specs.push((format!("earthlike-seed{seed}"), Preset::Earthlike, seed));
    }
    for (name, preset) in [
        ("frozen", Preset::Frozen),
        ("hothouse", Preset::Hothouse),
        ("desert", Preset::Desert),
        ("archipelago", Preset::Archipelago),
    ] {
        specs.push((format!("{name}-seed7"), preset, 7));
    }
    specs
}

fn study_world(preset: Preset, seed: u64) -> World {
    generate(
        &WorldSettings {
            resolution: 256,
            seed,
            ..preset.settings()
        },
        &mut NoProgress,
    )
    .unwrap()
}

fn run_coarse(world: &World, options: &ClimateOptions) -> (ClimateField, f64) {
    let started = Instant::now();
    let field = coarse_with(
        &world.grid,
        &world.elevation_m,
        &world.ocean,
        &world.settings.planet,
        options,
        &|| false,
    )
    .unwrap();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    (field, ms)
}

struct Weights {
    areas: Vec<f64>,
    total_area: f64,
    land: Vec<f64>,
    land_area: f64,
}

fn study_weights(world: &World, field: &ClimateField) -> Weights {
    let n = field.grid.cell_count();
    let mut areas = Vec::with_capacity(n);
    let mut total_area = 0.0;
    for cell in 0..n {
        let area = field.grid.area_m2(cell as u32);
        areas.push(area);
        total_area += area;
    }
    let land = land_fractions(&world.grid, &world.elevation_m, &world.ocean, &field.grid).unwrap();
    let mut land_area = 0.0;
    for cell in 0..n {
        if land[cell] >= 0.5 {
            land_area += areas[cell];
        }
    }
    Weights {
        areas,
        total_area,
        land,
        land_area,
    }
}

fn annual_precip(field: &ClimateField) -> Vec<f64> {
    let n = field.grid.cell_count();
    let mut out = Vec::with_capacity(n);
    for cell in 0..n {
        let mut sum = 0.0;
        for month in 0..12 {
            sum += f64::from(field.p_mm[month * n + cell]);
        }
        out.push(sum);
    }
    out
}

fn global_temperature(field: &ClimateField, weights: &Weights) -> f64 {
    let n = field.grid.cell_count();
    let mut sum = 0.0;
    for cell in 0..n {
        let area = weights.areas[cell];
        for month in 0..12 {
            sum += area * f64::from(field.t_c[month * n + cell]);
        }
    }
    sum / (weights.total_area * 12.0)
}

#[allow(clippy::needless_range_loop)]
fn global_precip(annual: &[f64], weights: &Weights) -> f64 {
    let mut sum = 0.0;
    for cell in 0..annual.len() {
        sum += weights.areas[cell] * annual[cell];
    }
    sum / weights.total_area
}

#[allow(clippy::needless_range_loop)]
fn land_precip(annual: &[f64], weights: &Weights) -> f64 {
    let mut sum = 0.0;
    for cell in 0..annual.len() {
        if weights.land[cell] >= 0.5 {
            sum += weights.areas[cell] * annual[cell];
        }
    }
    if weights.land_area > 0.0 {
        sum / weights.land_area
    } else {
        0.0
    }
}

fn cover_area(cover: &[f32], weights: &Weights) -> f64 {
    let n = weights.areas.len();
    let mut sum = 0.0;
    for cell in 0..n {
        let area = weights.areas[cell];
        for month in 0..12 {
            if cover[month * n + cell] >= 0.5 {
                sum += area;
            }
        }
    }
    sum / 12.0
}

fn rel_pct(run: f64, reference: f64) -> f64 {
    if reference == 0.0 {
        if run == 0.0 {
            0.0
        } else {
            100.0
        }
    } else {
        (run - reference) / reference * 100.0
    }
}

struct Reference {
    field: ClimateField,
    weights: Weights,
    annual_p: Vec<f64>,
    p_glob: f64,
    p_land: f64,
    t_glob: f64,
    ice: f64,
    snow: f64,
}

impl Reference {
    fn new(field: ClimateField, weights: Weights) -> Self {
        let annual_p = annual_precip(&field);
        let p_glob = global_precip(&annual_p, &weights);
        let p_land = land_precip(&annual_p, &weights);
        let t_glob = global_temperature(&field, &weights);
        let ice = cover_area(&field.s_ocean, &weights);
        let snow = cover_area(&field.s_land, &weights);
        Self {
            field,
            weights,
            annual_p,
            p_glob,
            p_land,
            t_glob,
            ice,
            snow,
        }
    }
}

#[derive(Clone, Copy)]
struct Metrics {
    t_rms: f64,
    t_max: f64,
    t_glob: f64,
    ice_pct: f64,
    snow_pct: f64,
    p_rms_pct: f64,
    p_glob_pct: f64,
    p_land_pct: f64,
}

impl Metrics {
    fn zero() -> Self {
        Self {
            t_rms: 0.0,
            t_max: 0.0,
            t_glob: 0.0,
            ice_pct: 0.0,
            snow_pct: 0.0,
            p_rms_pct: 0.0,
            p_glob_pct: 0.0,
            p_land_pct: 0.0,
        }
    }
}

#[allow(clippy::needless_range_loop)]
fn metrics(run: &ClimateField, reference: &Reference) -> Metrics {
    let n = run.grid.cell_count();
    let mut sum_t = 0.0;
    let mut max_t = 0.0f64;
    for cell in 0..n {
        let area = reference.weights.areas[cell];
        for month in 0..12 {
            let index = month * n + cell;
            let diff = f64::from(run.t_c[index]) - f64::from(reference.field.t_c[index]);
            sum_t += area * diff * diff;
            max_t = max_t.max(diff.abs());
        }
    }
    let t_rms = (sum_t / (reference.weights.total_area * 12.0)).sqrt();
    let annual = annual_precip(run);
    let p_glob = global_precip(&annual, &reference.weights);
    let p_land = land_precip(&annual, &reference.weights);
    let mut sum_p = 0.0;
    for cell in 0..n {
        let diff = annual[cell] - reference.annual_p[cell];
        sum_p += reference.weights.areas[cell] * diff * diff;
    }
    let p_rms_pct = (sum_p / reference.weights.total_area).sqrt() / reference.p_glob * 100.0;
    Metrics {
        t_rms,
        t_max: max_t,
        t_glob: global_temperature(run, &reference.weights) - reference.t_glob,
        ice_pct: rel_pct(cover_area(&run.s_ocean, &reference.weights), reference.ice),
        snow_pct: rel_pct(cover_area(&run.s_land, &reference.weights), reference.snow),
        p_rms_pct,
        p_glob_pct: rel_pct(p_glob, reference.p_glob),
        p_land_pct: rel_pct(p_land, reference.p_land),
    }
}

fn start_name(start: SpinupStart) -> &'static str {
    match start {
        SpinupStart::Uniform => "uniform",
        SpinupStart::AnnualEquilibrium => "annual",
    }
}

fn check_metrics(label: &str, start: SpinupStart, k: u32, metrics: &Metrics) {
    let values = [
        metrics.t_rms,
        metrics.t_max,
        metrics.t_glob,
        metrics.ice_pct,
        metrics.snow_pct,
        metrics.p_rms_pct,
        metrics.p_glob_pct,
        metrics.p_land_pct,
    ];
    for (index, value) in values.iter().enumerate() {
        assert!(
            value.is_finite(),
            "{label} {} k {k} metric {index} is {value}",
            start_name(start)
        );
    }
}

fn check_reference(label: &str, reference: &Reference) {
    for (name, value) in [
        ("p_glob", reference.p_glob),
        ("p_land", reference.p_land),
        ("t_glob", reference.t_glob),
        ("ice", reference.ice),
        ("snow", reference.snow),
    ] {
        assert!(value.is_finite(), "{label} reference {name} is {value}");
    }
    let last = reference
        .field
        .spinup_drift
        .last()
        .copied()
        .unwrap_or([0.0; 6]);
    for (index, value) in last.iter().enumerate() {
        assert!(
            value.is_finite(),
            "{label} reference last drift {index} is {value}"
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn format_run(
    kind: &str,
    world: &str,
    start: SpinupStart,
    k: u32,
    warmup: usize,
    field: &ClimateField,
    metrics: &Metrics,
    ms: f64,
) -> String {
    let last = field.spinup_drift.last().copied().unwrap_or([0.0; 6]);
    format!(
        "{kind}\t{world}\t{}\t{k}\t{warmup}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.3}\t{:.6}\t{:.6}\t{:.6}",
        start_name(start),
        field.spinup_years,
        field.spinup_eq_iters,
        field.converged,
        metrics.t_rms,
        metrics.t_max,
        metrics.t_glob,
        metrics.ice_pct,
        metrics.snow_pct,
        metrics.p_rms_pct,
        metrics.p_glob_pct,
        metrics.p_land_pct,
        ms,
        last[0],
        last[1],
        last[2],
    )
}

#[test]
#[ignore]
fn climate_spinup_study() {
    let mut run_rows = Vec::new();
    let mut drift_rows = Vec::new();
    for (label, preset, seed) in study_specs() {
        let world = study_world(preset, seed);
        let reference_options = ClimateOptions {
            start: SpinupStart::Uniform,
            spinup_limit: 200,
            stop_rms_k: f64::INFINITY,
            stop_max_k: 0.02,
            moisture_warmup_months: 36,
            sea_ice_albedo_smoothed: false,
            ..ClimateOptions::default()
        };
        let (reference_field, reference_ms) = run_coarse(&world, &reference_options);
        let weights = study_weights(&world, &reference_field);
        let reference = Reference::new(reference_field, weights);
        check_reference(&label, &reference);
        run_rows.push(format_run(
            "ref",
            &label,
            SpinupStart::Uniform,
            200,
            36,
            &reference.field,
            &Metrics::zero(),
            reference_ms,
        ));

        for start in [SpinupStart::Uniform, SpinupStart::AnnualEquilibrium] {
            for k in [3, 5, 8, 10, 12, 15, 20, 25, 30, 40] {
                let options = ClimateOptions {
                    start,
                    spinup_limit: k,
                    stop_rms_k: 0.0,
                    stop_max_k: 0.0,
                    moisture_warmup_months: 12,
                    sea_ice_albedo_smoothed: false,
                    ..ClimateOptions::default()
                };
                let (field, ms) = run_coarse(&world, &options);
                let metrics = metrics(&field, &reference);
                check_metrics(&label, start, k, &metrics);
                run_rows.push(format_run(
                    "start", &label, start, k, 12, &field, &metrics, ms,
                ));
            }
        }

        for warmup in [0, 1, 2, 3, 6, 12] {
            let options = ClimateOptions {
                start: SpinupStart::Uniform,
                spinup_limit: 200,
                stop_rms_k: f64::INFINITY,
                stop_max_k: 0.02,
                moisture_warmup_months: warmup,
                sea_ice_albedo_smoothed: false,
                ..ClimateOptions::default()
            };
            let (field, ms) = run_coarse(&world, &options);
            let metrics = metrics(&field, &reference);
            check_metrics(&label, SpinupStart::Uniform, 200, &metrics);
            run_rows.push(format_run(
                "warmup",
                &label,
                SpinupStart::Uniform,
                200,
                warmup,
                &field,
                &metrics,
                ms,
            ));
        }

        for start in [SpinupStart::Uniform, SpinupStart::AnnualEquilibrium] {
            let options = ClimateOptions {
                start,
                spinup_limit: 60,
                stop_rms_k: 0.0,
                stop_max_k: 0.0,
                moisture_warmup_months: 12,
                sea_ice_albedo_smoothed: false,
                ..ClimateOptions::default()
            };
            let (field, _ms) = run_coarse(&world, &options);
            for (year, entry) in field.spinup_drift.iter().enumerate() {
                for (index, value) in entry.iter().enumerate() {
                    assert!(
                        value.is_finite(),
                        "{label} {} year {} drift {index} is {value}",
                        start_name(start),
                        year + 1
                    );
                }
                drift_rows.push(format!(
                    "{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}",
                    label,
                    start_name(start),
                    year + 1,
                    entry[0],
                    entry[1],
                    entry[2],
                ));
            }
        }
    }

    println!("RUNS");
    println!("kind\tworld\tstart\tk\twarmup\tyears\teq_iters\tconverged\tt_rms\tt_max\tt_glob\tice_pct\tsnow_pct\tp_rms_pct\tp_glob_pct\tp_land_pct\tms\tlast_max\tlast_rms\tlast_annual");
    for row in &run_rows {
        println!("{row}");
    }
    println!("DRIFT");
    println!("world\tstart\tyear\tmax\trms\tannual_mean");
    for row in &drift_rows {
        println!("{row}");
    }
}

fn year_or_none(year: Option<u32>) -> String {
    year.map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_string())
}

fn first_year_from_start(drift: &[[f64; 6]], column: usize, limit: f64) -> Option<u32> {
    drift
        .iter()
        .enumerate()
        .find(|(_, entry)| entry[column] < limit)
        .map(|(index, _)| index as u32 + 1)
}

fn drift_at(field: &ClimateField, year: u32) -> Option<&[f64; 6]> {
    field.spinup_drift.get(year as usize - 1)
}

fn annual_ice_area(field: &ClimateField, weights: &Weights) -> f64 {
    let n = field.grid.cell_count();
    let mut sum = 0.0;
    for cell in 0..n {
        let area = weights.areas[cell] * (1.0 - weights.land[cell]);
        let mut ice = 0.0;
        for month in 0..12 {
            ice += f64::from(field.s_ocean[month * n + cell]);
        }
        sum += area * ice / 12.0;
    }
    sum * 1.0e-12
}

fn perennial_seasonal(field: &ClimateField, weights: &Weights) -> (f64, f64) {
    let n = field.grid.cell_count();
    let mut perennial = 0.0;
    let mut seasonal = 0.0;
    for cell in 0..n {
        let mut months = 0u8;
        for month in 0..12 {
            if f64::from(field.s_ocean[month * n + cell]) >= crate::climate::SEA_ICE_EXTENT {
                months += 1;
            }
        }
        let area = weights.areas[cell] * (1.0 - weights.land[cell]);
        if months >= 11 {
            perennial += area;
        } else if (4..=10).contains(&months) {
            seasonal += area;
        }
    }
    (perennial * 1.0e-12, seasonal * 1.0e-12)
}

fn polar_temperature(field: &ClimateField, weights: &Weights) -> f64 {
    let n = field.grid.cell_count();
    let mut sum = 0.0;
    let mut area = 0.0;
    for cell in 0..n {
        let lat = field.grid.lat_lon(cell as u32).0.to_degrees().abs();
        if lat > 70.0 {
            let cell_area = weights.areas[cell];
            for month in 0..12 {
                sum += cell_area * f64::from(field.t_c[month * n + cell]);
            }
            area += cell_area * 12.0;
        }
    }
    if area > 0.0 {
        sum / area
    } else {
        0.0
    }
}

fn front_crossings(world: &World, field: &ClimateField) -> usize {
    let n = field.grid.cell_count();
    let mut extra = 0usize;
    for step in 0..72 {
        let lon = -180.0 + 5.0 * f64::from(step);
        for sign in [1.0, -1.0] {
            let mut previous: Option<bool> = None;
            let mut toggles = 0usize;
            for k in 0..180 {
                let lat = sign * (40.0 + 0.25 * f64::from(k));
                let point = crate::direction_from_lat_lon(lat, lon);
                if world.ocean[world.grid.cell_at(point) as usize] != 1 {
                    previous = None;
                    continue;
                }
                let cell = field.grid.cell_at(point) as usize;
                let cover: f32 = (0..12).map(|month| field.s_ocean[month * n + cell]).sum();
                let cover = cover / 12.0;
                let icy = if cover > 0.6 {
                    true
                } else if cover < 0.4 {
                    false
                } else {
                    match previous {
                        Some(state) => state,
                        None => continue,
                    }
                };
                if previous.is_some_and(|old| old != icy) {
                    toggles += 1;
                }
                previous = Some(icy);
            }
            extra += toggles.max(1) - 1;
        }
    }
    extra
}

const SEA_ICE_RULES: [(&str, f64, bool); 5] = [
    ("R0", -8.0, false),
    ("R1", -15.0, false),
    ("R2", -20.0, false),
    ("R3", -8.0, true),
    ("R4", -15.0, true),
];

fn sea_ice_options(ramp_end_c: f64, smoothed: bool, limit: u32) -> ClimateOptions {
    ClimateOptions {
        start: SpinupStart::Uniform,
        spinup_limit: limit,
        stop_rms_k: 0.0,
        stop_max_k: 0.0,
        sea_ice_ramp_end_c: ramp_end_c,
        sea_ice_albedo_smoothed: smoothed,
        ..ClimateOptions::default()
    }
}

fn sea_ice_row(
    label: &str,
    rule: &str,
    world: &World,
    field: &ClimateField,
    weights: &Weights,
    ms: f64,
) -> String {
    let at40 = drift_at(field, 40).copied().unwrap_or([0.0; 6]);
    let at200 = drift_at(field, 200).copied().unwrap_or([0.0; 6]);
    let rms01 = first_year_from_start(&field.spinup_drift, 1, 0.01);
    let rms005 = first_year_from_start(&field.spinup_drift, 1, 0.005);
    let max05 = first_year_from_start(&field.spinup_drift, 0, 0.5);
    let (perennial, seasonal) = perennial_seasonal(field, weights);
    let polar = polar_temperature(field, weights);
    let front = front_crossings(world, field);
    let values = [
        at40[0], at40[1], at40[2], at40[3], at40[4], at40[5], at200[0], at200[1], at200[2],
        at200[3], at200[4], at200[5], perennial, seasonal, polar,
    ];
    for value in values {
        assert!(value.is_finite(), "{label} {rule} metric is {value}");
    }
    format!(
        "{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t{:.3}",
        rule,
        label,
        year_or_none(rms01),
        year_or_none(rms005),
        year_or_none(max05),
        at40[1],
        at40[0],
        at40[2],
        at40[5],
        at40[3],
        at40[4],
        at200[1],
        at200[0],
        at200[2],
        at200[5],
        at200[3],
        at200[4],
        perennial,
        seasonal,
        polar,
        front,
        ms,
    )
}

#[test]
#[ignore]
fn climate_sea_ice_study() {
    let mut rows = Vec::new();
    let mut change_rows = Vec::new();
    for (label, preset, seed) in study_specs() {
        let world = study_world(preset, seed);
        let mut rule_values = Vec::new();
        for (rule, ramp_end_c, smoothed) in SEA_ICE_RULES {
            let options = sea_ice_options(ramp_end_c, smoothed, 200);
            let (field, ms) = run_coarse(&world, &options);
            let weights = study_weights(&world, &field);
            rows.push(sea_ice_row(&label, rule, &world, &field, &weights, ms));
            if label == "earthlike-seed7" || label == "frozen-seed7" {
                let options40 = sea_ice_options(ramp_end_c, smoothed, 40);
                let (field40, _ms40) = run_coarse(&world, &options40);
                let weights40 = study_weights(&world, &field40);
                let global = global_temperature(&field40, &weights40);
                let polar = polar_temperature(&field40, &weights40);
                let sea_ice = annual_ice_area(&field40, &weights40);
                let (perennial, seasonal) = perennial_seasonal(&field40, &weights40);
                for value in [global, polar, sea_ice, perennial, seasonal] {
                    assert!(value.is_finite(), "{label} {rule} year-40 value is {value}");
                }
                rule_values.push((rule, global, polar, sea_ice, perennial, seasonal));
            }
        }
        if label == "earthlike-seed7" || label == "frozen-seed7" {
            let (_, r0_global, r0_polar, r0_sea_ice, r0_perennial, r0_seasonal) = rule_values[0];
            for (rule, global, polar, sea_ice, perennial, seasonal) in rule_values {
                change_rows.push(format!(
                    "{}\t{}\t{:+.3}\t{:+.3}\t{:+.3}\t{:+.3}\t{:+.3}",
                    rule,
                    label,
                    global - r0_global,
                    polar - r0_polar,
                    sea_ice - r0_sea_ice,
                    perennial - r0_perennial,
                    seasonal - r0_seasonal,
                ));
            }
        }
    }

    println!("SEAICE");
    println!("rule\tworld\tfirst_rms01\tfirst_rms005\tfirst_max05\trms40\tmax40\tglobal40\tseaice40\tglacier40\tsnow40\trms200\tmax200\tglobal200\tseaice200\tglacier200\tsnow200\tperennial\tseasonal\tpolar\tfront\tms");
    for row in &rows {
        println!("{row}");
    }
    println!("R0CHANGE");
    println!("rule\tworld\td_globalT\td_polarT\td_seaice\td_perennial\td_seasonal");
    for row in &change_rows {
        println!("{row}");
    }
}

// A symmetric continent with sea on both sides. At these latitudes the
// annual wind reverses when the planet's rotation period increases.
fn continent_climate(planet: PlanetSettings, ridge_m: f32) -> ClimateField {
    let grid = CubeSphere::new(64, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut elevation = vec![0.0; n];
    let mut ocean = vec![0; n];
    for cell in 0..n {
        let lon = grid.lat_lon(cell as u32).1.to_degrees();
        ocean[cell] = u8::from(lon.abs() > 45.0);
        if ocean[cell] == 1 {
            elevation[cell] = -1000.0;
        }
        if (-45.0..-41.0).contains(&lon) {
            elevation[cell] = ridge_m;
        }
    }
    coarse_with(
        &grid,
        &elevation,
        &ocean,
        &planet,
        &ClimateOptions::published(),
        &|| false,
    )
    .unwrap()
}

fn continent_seasons(rotation_hours: f64, ridge_m: f32) -> [(f64, f64); 3] {
    let field = continent_climate(
        PlanetSettings {
            rotation_hours,
            ..earth_orbit()
        },
        ridge_m,
    );
    let grid = &field.grid;
    let n = grid.cell_count();
    // Sea-level air temperatures on the low plains behind each coast.
    let temperatures = [-38.0, 0.0, 38.0].map(|lon| {
        let mut area = 0.0;
        let mut cold = 0.0;
        let mut warm = 0.0;
        for cell in 0..n {
            let (phi, lambda) = grid.lat_lon(cell as u32);
            if !(40.0..45.0).contains(&phi.to_degrees().abs())
                || (lambda.to_degrees() - lon).abs() > 2.0
            {
                continue;
            }
            let a = grid.area_m2(cell as u32);
            let months = (0..12).map(|m| f64::from(field.t_c[m * n + cell]));
            cold += a * months.clone().fold(f64::INFINITY, f64::min);
            warm += a * months.fold(f64::NEG_INFINITY, f64::max);
            area += a;
        }
        assert!(area > 0.0);
        (cold / area, warm / area)
    });
    eprintln!("rotation {rotation_hours} h, ridge {ridge_m} m, west/centre/east (cold, warm): {temperatures:.2?}");
    temperatures
}

#[test]
fn maritime_moderation_follows_winds_and_weakens_behind_a_ridge() {
    let [west, centre, east] = continent_seasons(24.0, 0.0);
    let [sheltered, _, _] = continent_seasons(24.0, 3000.0);
    let [west_slow, _, east_slow] = continent_seasons(96.0, 0.0);
    assert!(west.0 > centre.0 && west.1 < centre.1);
    assert!(west.0 > east.0 && west.1 < east.1);
    assert!(east_slow.0 > west_slow.0 && east_slow.1 < west_slow.1);
    assert!(west.0 > sheltered.0 && west.1 < sheltered.1);
}

// Use the same partly submerged coastline with different year lengths and
// radiative forcing. Keep the stellar flux at the semi-major axis fixed.
#[test]
fn maritime_spinup_responds_to_orbit_and_forcing_on_mixed_coasts() {
    let grid = CubeSphere::new(32, 4_000_000.0).unwrap();
    let n = grid.cell_count();
    let land: Vec<_> = (0..n)
        .map(|cell| {
            let lon = grid.lat_lon(cell as u32).1.to_degrees().abs();
            ((55.0 - lon) / 20.0).clamp(0.0, 1.0)
        })
        .collect();
    let coast: Vec<_> = (0..n)
        .filter(|&cell| {
            land[cell] > 0.0
                && land[cell] < 1.0
                && grid.lat_lon(cell as u32).0.to_degrees().abs() < 55.0
        })
        .collect();
    assert!(!coast.is_empty());
    let seasons = |planet: PlanetSettings| {
        planet.validate().unwrap();
        let t = spin_up_on_land(&grid, &land, &planet);
        assert!(t.iter().all(|v| v.is_finite()));
        let mut mean = 0.0;
        let mut range = 0.0;
        for &cell in &coast {
            let months = (0..12).map(|m| t[m * n + cell]);
            mean += months.clone().sum::<f64>() / 12.0;
            range += months.clone().fold(f64::NEG_INFINITY, f64::max)
                - months.fold(f64::INFINITY, f64::min);
        }
        (mean / coast.len() as f64, range / coast.len() as f64)
    };
    let short = PlanetSettings {
        rotation_hours: 8.0,
        orbit_au: 0.5,
        star_luminosity: 0.25,
        axial_tilt_deg: 0.0,
        greenhouse_wm2: 40.0,
        ..earth_orbit()
    };
    let long = PlanetSettings {
        rotation_hours: 96.0,
        orbit_au: 2.0,
        star_luminosity: 4.0,
        axial_tilt_deg: 60.0,
        eccentricity: 0.2,
        greenhouse_wm2: -15.0,
        ..earth_orbit()
    };
    let (warm, steady) = seasons(short);
    let (cold, variable) = seasons(long);
    assert!(cold < warm);
    assert!(steady < 1.0 && variable > 10.0, "{steady} / {variable}");
}

#[test]
fn seasonal_winds_reverse_the_exposed_coast_near_the_hadley_edge() {
    let field = continent_climate(earth_orbit(), 0.0);
    let grid = &field.grid;
    let n = grid.cell_count();
    // Mirror the sample points to compare exactly the same latitudes.
    for north in [true, false] {
        let summer = if north {
            NH_SUMMER_SOLSTICE
        } else {
            NH_WINTER_SOLSTICE
        };
        let winter = (summer + 6) % 12;
        let [west, east] = [-42.5, 42.5].map(|lon| {
            let mut sums = [0.0; 4];
            let mut area = 0.0;
            for cell in 0..n {
                let (phi, lambda) = grid.lat_lon(cell as u32);
                if (phi > 0.0) != north
                    || (phi.to_degrees().abs() - field.phi_h_deg).abs() > 2.5
                    || (lambda.to_degrees() - lon).abs() > 2.0
                {
                    continue;
                }
                let u = |month: usize| {
                    let start = 3 * month * n + cell;
                    -lambda.sin() * f64::from(field.wind[start])
                        + lambda.cos() * f64::from(field.wind[start + n])
                };
                let a = grid.area_m2(cell as u32);
                area += a;
                sums[0] += a * u(winter);
                sums[1] += a * u(summer);
                sums[2] += a * f64::from(field.t_c[winter * n + cell]);
                sums[3] += a * f64::from(field.t_c[summer * n + cell]);
            }
            assert!(area > 0.0);
            sums.map(|sum| sum / area)
        });
        eprintln!("north {north} (winter/summer zonal wind and temperature) west {west:.2?} east {east:.2?}");
        assert!(west[0] > 0.0 && west[1] < 0.0);
        assert!(east[0] > 0.0 && east[1] < 0.0);
        assert!(west[2] > east[2]);
        assert!(east[3] < west[3]);
    }
}

#[test]
fn seasonal_winds_stay_steady_without_orbital_seasons() {
    let field = continent_climate(
        PlanetSettings {
            axial_tilt_deg: 0.0,
            ..earth_orbit()
        },
        0.0,
    );
    let n = field.grid.cell_count();
    let mut weight = 0.0;
    let mut change = 0.0;
    for cell in 0..n {
        let (phi, _) = field.grid.lat_lon(cell as u32);
        if (phi.to_degrees().abs() - field.phi_h_deg).abs() > 5.0 {
            continue;
        }
        let area = field.grid.area_m2(cell as u32);
        weight += area;
        for component in 0..3 {
            let wind = |month: usize| f64::from(field.wind[(3 * month + component) * n + cell]);
            change += area * (wind(NH_SUMMER_SOLSTICE) - wind(NH_WINTER_SOLSTICE)).powi(2);
        }
    }
    let rms = (change / weight).sqrt();
    assert!(rms < 0.1, "spurious seasonal wind change {rms} m/s");
}

#[test]
fn seasonal_winds_remain_tangent_on_small_fast_and_large_slow_planets() {
    for (radius, rotation_hours, orbit_au, axial_tilt_deg) in [
        (1_000_000.0, 2.0, 0.25, 60.0),
        (20_000_000.0, 2400.0, 4.0, 90.0),
    ] {
        let planet = PlanetSettings {
            rotation_hours,
            axial_tilt_deg,
            orbit_au,
            star_luminosity: orbit_au * orbit_au,
            eccentricity: 0.2,
            ..PlanetSettings::default()
        };
        planet.validate().unwrap();
        let grid = CubeSphere::new(32, radius).unwrap();
        let n = grid.cell_count();
        let ocean: Vec<_> = (0..n)
            .map(|i| u8::from(grid.lat_lon(i as u32).1.abs() > 0.8))
            .collect();
        let elevation: Vec<_> = ocean.iter().map(|&w| -1000.0 * f32::from(w)).collect();
        let field = coarse_with(
            &grid,
            &elevation,
            &ocean,
            &planet,
            &ClimateOptions::published(),
            &|| false,
        )
        .unwrap();
        assert!(field.t_c.iter().all(|v| v.is_finite()));
        let currents = &field.ocean_current_ms;
        assert_eq!(currents.len(), 12 * n);
        assert!(currents.iter().any(|v| v[0].abs() > 1e-4));
        assert!(currents[..n]
            .iter()
            .zip(&currents[6 * n..])
            .any(|(a, b)| (a[0] - b[0]).abs() > 1e-5));
        for (i, &[u, v]) in currents.iter().enumerate() {
            assert!(u.hypot(v) <= 2.0);
            if ocean[i % n] == 0 {
                assert_eq!([u, v], [0.0; 2]);
            }
        }
        for month in 0..12 {
            for cell in 0..n {
                let p = grid.position(cell as u32);
                let wind = |k: usize| f64::from(field.wind[(3 * month + k) * n + cell]);
                let radial = p[0] * wind(0) + p[1] * wind(1) + p[2] * wind(2);
                assert!(radial.abs() < 1e-6);
                // The strongest belt is (8,1) m/s and thermal flow is capped at 5 m/s.
                assert!(wind(0).hypot(wind(1)).hypot(wind(2)) <= 8.0_f64.hypot(1.0) + 5.000001);
            }
        }
        let belt = |month: usize| {
            field.itcz_lat_deg[month * 64..(month + 1) * 64]
                .iter()
                .sum::<f32>()
                / 64.0
        };
        assert!(field
            .itcz_lat_deg
            .iter()
            .all(|&lat| f64::from(lat.abs()) <= field.phi_h_deg + 1e-5));
        eprintln!(
            "radius {radius}: summer {}, winter {}",
            belt(NH_SUMMER_SOLSTICE),
            belt(NH_WINTER_SOLSTICE)
        );
        assert!(belt(NH_SUMMER_SOLSTICE) > 0.0);
        assert!(belt(NH_WINTER_SOLSTICE) < 0.0);
    }
}
