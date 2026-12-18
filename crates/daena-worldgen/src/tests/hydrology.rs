use crate::grid::{CubeSphere, NONE};
use crate::hydrology::{self, LakeKind, RiverEnd};
use crate::routing::{route, DomainIndex, RoutingScratch};
use crate::{generate, ClimateStats, ClimateSummary, NoProgress, PlanetSettings, WorldSettings};

const RADIUS: f64 = 6_371_000.0;
const YEAR: f64 = 3.15576e7;

fn empty_stats() -> ClimateStats {
    ClimateStats {
        t_global_c: 0.0,
        t_equator_c: 0.0,
        t_polar_c: 0.0,
        p_global_mm: 0.0,
        p_equator_mm: 0.0,
        p_subtropical_land_mm: 0.0,
        spinup_years: 0,
        spinup_converged: true,
        spinup_residual_k: 0.0,
        phi_h_deg: 30.0,
    }
}

fn climate_runoff(runoff: &[f32], precip: f32, pet: f32) -> ClimateSummary {
    let n = runoff.len();
    ClimateSummary {
        t_annual_c: vec![15.0; n],
        t_warm_c: vec![20.0; n],
        t_cold_c: vec![5.0; n],
        p_annual_mm: vec![precip; n],
        p_dry_month_mm: vec![(precip / 12.0).max(0.0); n],
        pet_annual_mm: vec![pet; n],
        runoff_mm: runoff.to_vec(),
        ice_balance_mm: vec![0.0; n],
        sea_ice_months: vec![0; n],
        stats: empty_stats(),
    }
}

fn climate(n: usize, runoff: f32, precip: f32, pet: f32) -> ClimateSummary {
    ClimateSummary {
        t_annual_c: vec![15.0; n],
        t_warm_c: vec![20.0; n],
        t_cold_c: vec![5.0; n],
        p_annual_mm: vec![precip; n],
        p_dry_month_mm: vec![(precip / 12.0).max(0.0); n],
        pet_annual_mm: vec![pet; n],
        runoff_mm: vec![runoff; n],
        ice_balance_mm: vec![0.0; n],
        sea_ice_months: vec![0; n],
        stats: empty_stats(),
    }
}

fn settle(grid: &CubeSphere, h: &[f32], ocean: &[u8], field: &ClimateSummary) -> crate::Hydrology {
    hydrology::build(
        grid,
        h,
        ocean,
        field,
        &WorldSettings::default(),
        None,
        &|| false,
    )
    .unwrap()
}

/// Ocean at (0,0), a rising channel, and one pit behind a sill at 300 m.
fn bowl() -> (CubeSphere, Vec<f32>, Vec<u8>, u32) {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut h = vec![800.0f32; n];
    let mut ocean = vec![0u8; n];
    let id = |i, j| grid.id(0, i, j);
    let mouth = id(0, 0);
    ocean[mouth as usize] = 1;
    h[mouth as usize] = 0.0;
    h[id(1, 0) as usize] = 100.0;
    h[id(2, 0) as usize] = 200.0;
    let spill = id(3, 0);
    h[spill as usize] = 300.0;
    h[id(4, 0) as usize] = 40.0;
    h[id(4, 1) as usize] = 70.0;
    h[id(5, 0) as usize] = 110.0;
    h[id(5, 1) as usize] = 150.0;
    (grid, h, ocean, spill)
}

/// A synthetic closed basin behind a 300 m spill. `floor` sets its depth.
fn synthetic_basin(floor: f32) -> (CubeSphere, Vec<f32>, Vec<u8>, Vec<f32>, Vec<f32>) {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut h = vec![800.0f32; n];
    let mut domain = vec![1u8; n];
    let id = |i, j| grid.id(0, i, j);
    let mouth = id(0, 0);
    domain[mouth as usize] = 0;
    h[mouth as usize] = 0.0;
    h[id(1, 0) as usize] = 100.0;
    h[id(2, 0) as usize] = 200.0;
    h[id(3, 0) as usize] = 300.0;
    h[id(4, 0) as usize] = floor;
    h[id(4, 1) as usize] = floor;
    h[id(5, 0) as usize] = floor;
    h[id(5, 1) as usize] = floor;
    let runoff = vec![1000.0f32; n];
    let evap = vec![0.0f32; n];
    (grid, h, domain, runoff, evap)
}

fn basin_cells(grid: &CubeSphere) -> [u32; 4] {
    [
        grid.id(0, 4, 0),
        grid.id(0, 4, 1),
        grid.id(0, 5, 0),
        grid.id(0, 5, 1),
    ]
}

/// The breach rule: every overflowing basin drains with a visible outlet
/// unless it subsides or was glacially overdeepened. Arid basins keep water.
#[test]
fn breach_rule_drains_overflowing_basins_only() {
    // Wet and shallow: floor 200, spill 300, 100 m deep.
    let (grid, mut h, domain, runoff, _) = synthetic_basin(200.0);
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::with_index(&index);
    let _ = route(&grid, &h, &domain, None, &mut scratch, None);
    let uplift = vec![0.0f32; n];
    let carved = scratch.carve_overflow_outlets(
        &index,
        &mut h,
        &uplift,
        Some((&runoff, &vec![0.0f32; n])),
        None,
    );
    assert_eq!(carved.carved, 1, "wet shallow basin should be breached");
    let lowest = basin_cells(&grid)
        .iter()
        .map(|&cell| h[cell as usize])
        .fold(f32::INFINITY, f32::min);
    assert!(
        lowest < 200.0,
        "outlet must cut below the basin floor, got {lowest}"
    );
    let ocean: Vec<u8> = domain.iter().map(|flag| 1 - *flag).collect();
    let climate = climate_runoff(&vec![1000.0f32; n], 100.0, 0.0);
    let hydro = settle(&grid, &h, &ocean, &climate);
    assert!(hydro.lakes.is_empty(), "drained basin must not hold a lake");

    // Wet and deep: floor 50, spill 300, 250 m deep. Depth is no defence.
    let (grid, mut h, domain, runoff, _) = synthetic_basin(50.0);
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::with_index(&index);
    let _ = route(&grid, &h, &domain, None, &mut scratch, None);
    let uplift = vec![0.0f32; n];
    let carved = scratch.carve_overflow_outlets(
        &index,
        &mut h,
        &uplift,
        Some((&runoff, &vec![0.0f32; n])),
        None,
    );
    assert_eq!(
        carved.carved, 1,
        "wet deep basin must drain when it overflows"
    );
    let lowest = basin_cells(&grid)
        .iter()
        .map(|&cell| h[cell as usize])
        .fold(f32::INFINITY, f32::min);
    assert!(
        lowest < 50.0,
        "outlet must cut below the deep basin floor, got {lowest}"
    );

    // Wet and deep, but actively subsiding: keep the rift lake.
    let (grid, mut h, domain, runoff, _) = synthetic_basin(50.0);
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::with_index(&index);
    let _ = route(&grid, &h, &domain, None, &mut scratch, None);
    let mut uplift = vec![0.0f32; n];
    for cell in basin_cells(&grid) {
        uplift[cell as usize] = -1.0e-3;
    }
    let carved = scratch.carve_overflow_outlets(
        &index,
        &mut h,
        &uplift,
        Some((&runoff, &vec![0.0f32; n])),
        None,
    );
    assert_eq!(carved.kept_subsiding, 1, "subsiding basin must be kept");
    assert_eq!(carved.carved, 0);
    let ocean: Vec<u8> = domain.iter().map(|flag| 1 - *flag).collect();
    let climate = climate_runoff(&vec![1000.0f32; n], 100.0, 0.0);
    let hydro = settle(&grid, &h, &ocean, &climate);
    assert_eq!(hydro.lakes.len(), 1, "subsiding basin keeps its lake");

    // Wet and deep, but glacially overdeepened: keep the glacial lake.
    let (grid, mut h, domain, runoff, _) = synthetic_basin(50.0);
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::with_index(&index);
    let _ = route(&grid, &h, &domain, None, &mut scratch, None);
    let uplift = vec![0.0f32; n];
    let mut glaciated = vec![0u8; n];
    for cell in basin_cells(&grid) {
        glaciated[cell as usize] = 1;
    }
    let carved = scratch.carve_overflow_outlets(
        &index,
        &mut h,
        &uplift,
        Some((&runoff, &vec![0.0f32; n])),
        Some(&glaciated),
    );
    assert_eq!(carved.kept_glacial, 1, "glacial basin must be kept");
    assert_eq!(carved.carved, 0);
    let ocean: Vec<u8> = domain.iter().map(|flag| 1 - *flag).collect();
    let climate = climate_runoff(&vec![1000.0f32; n], 100.0, 0.0);
    let hydro = settle(&grid, &h, &ocean, &climate);
    assert_eq!(hydro.lakes.len(), 1, "glacial basin keeps its lake");

    // Arid and shallow: floor 200, spill 300, but evaporation wins.
    let (grid, mut h, domain, _, _) = synthetic_basin(200.0);
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::with_index(&index);
    let _ = route(&grid, &h, &domain, None, &mut scratch, None);
    let runoff = vec![5.0f32; n];
    let evap = vec![10.0f32; n];
    let uplift = vec![0.0f32; n];
    let carved =
        scratch.carve_overflow_outlets(&index, &mut h, &uplift, Some((&runoff, &evap)), None);
    assert_eq!(carved.kept_arid, 1, "arid basin must not be breached");
    assert_eq!(carved.carved, 0);
    let ocean: Vec<u8> = domain.iter().map(|flag| 1 - *flag).collect();
    let climate = climate_runoff(&runoff, 100.0, 3000.0);
    let hydro = settle(&grid, &h, &ocean, &climate);
    assert_eq!(hydro.lakes.len(), 1, "arid basin keeps a lake");
    assert!(
        matches!(hydro.lakes[0].kind, LakeKind::Saline | LakeKind::SaltFlat),
        "arid lake should be saline or a salt flat, got {:?}",
        hydro.lakes[0].kind
    );
}

fn balance(
    grid: &CubeSphere,
    ocean: &[u8],
    runoff: &[f32],
    hydro: &crate::Hydrology,
    orbit_seconds: f64,
) -> (f64, f64, f64) {
    let mut land = 0.0;
    let mut into_ocean = 0.0;
    for cell in 0..grid.cell_count() {
        let q = hydro.discharge_m3s[cell] * orbit_seconds;
        if ocean[cell] == 1 {
            into_ocean += q;
        } else {
            land += f64::from(runoff[cell]).max(0.0) / 1000.0 * grid.area_m2(cell as u32);
        }
    }
    let evap: f64 = hydro.lakes.iter().map(|lake| lake.evaporated_m3).sum();
    (land, into_ocean, evap)
}

fn orbits() -> [(PlanetSettings, f64); 3] {
    // Keep flux at the semi-major axis fixed while varying both a and M.
    let reference = PlanetSettings::default();
    [
        (
            PlanetSettings {
                orbit_au: 0.5,
                star_mass: 2.0,
                star_luminosity: 0.25,
                ..reference
            },
            0.25,
        ),
        (reference, 1.0),
        (
            PlanetSettings {
                star_mass: 0.25,
                eccentricity: 0.3,
                ..reference
            },
            2.0,
        ),
    ]
}

#[test]
fn orbital_discharge_distinguishes_fixed_rate_from_fixed_volume() {
    // One land cell of exactly 1 km² draining straight to the ocean.
    let radius = 1000.0 / CubeSphere::new(8, 1.0).unwrap().area_m2(0).sqrt();
    let grid = CubeSphere::new(8, radius).unwrap();
    let n = grid.cell_count();
    let mut ocean = vec![1; n];
    let mut h = vec![0.0; n];
    ocean[0] = 0;
    h[0] = 10.0;
    let rate = 1000.0 / 86_400.0; // 1 mm per 24 hours
    for (planet, years) in orbits() {
        for (mm, expected) in [(365.25 * years, rate), (365.25, rate / years)] {
            let field = climate(n, mm as f32, mm as f32, 0.0);
            for factor in [0.999, 1.001] {
                let settings = WorldSettings {
                    planet,
                    river_min_m3s: rate * factor,
                    ..WorldSettings::default()
                };
                let hydro = hydrology::build(&grid, &h, &ocean, &field, &settings, None, &|| false)
                    .unwrap();
                assert!(hydro.lakes.is_empty());
                let mouth = hydro.receiver[0] as usize;
                assert_eq!(ocean[mouth], 1);
                assert!((hydro.discharge_m3s[0] - expected).abs() < 1e-12);
                assert_eq!(hydro.discharge_m3s[mouth], hydro.discharge_m3s[0]);
                assert_eq!(
                    hydro.rivers.len(),
                    usize::from(expected >= settings.river_min_m3s)
                );
            }
        }
    }
}

#[test]
fn zero_threshold_excludes_dry_cells_and_routed_ice() {
    let (grid, h, ocean, spill) = bowl();
    let settings = WorldSettings {
        river_min_m3s: 0.0,
        planet: PlanetSettings {
            orbit_au: 2.0,
            eccentricity: 0.6,
            ..PlanetSettings::default()
        },
        ..WorldSettings::default()
    };
    let mut field = climate(grid.cell_count(), 0.0, 0.0, 0.0);
    field.ice_balance_mm.fill(500.0);
    let dry = hydrology::build(&grid, &h, &ocean, &field, &settings, None, &|| false).unwrap();
    assert_ne!(dry.ice_cover[spill as usize], 0);
    assert!(dry.discharge_m3s.iter().all(|&q| q == 0.0));
    assert!(dry.rivers.is_empty());
    assert!(dry.lake_id.iter().all(|&id| id == NONE));

    field.runoff_mm[spill as usize] = 0.001;
    let wet = hydrology::build(&grid, &h, &ocean, &field, &settings, None, &|| false).unwrap();
    assert_eq!(wet.rivers.len(), 1);
    assert_eq!(wet.rivers[0].cells[0], spill);
    assert_eq!(wet.rivers[0].end, RiverEnd::Ocean);
    assert!(wet.rivers[0].max_discharge_m3s > 0.0);
}

#[test]
fn zero_river_threshold_does_not_paint_dry_land() {
    let settings = WorldSettings {
        resolution: 32,
        ..WorldSettings::default()
    };
    let mut world = generate(&settings, &mut NoProgress).unwrap();
    world.hydrology.discharge_m3s.fill(0.0);
    let render = |w: &crate::World| crate::render_equirect(w, crate::Layer::Rivers, 128, 64);
    let dry = render(&world);
    world.settings.river_min_m3s = 0.0;
    assert!(render(&world) == dry);
}

#[test]
fn orbital_lake_losses_are_subtracted_before_converting_to_discharge() {
    let (grid, h, ocean, spill) = bowl();
    let area: f64 = basin_cells(&grid).iter().map(|&c| grid.area_m2(c)).sum();
    for (planet, years) in orbits() {
        let settings = WorldSettings {
            planet,
            ..WorldSettings::default()
        };
        let mut field = climate(grid.cell_count(), 0.0, 0.0, (250.0 * years) as f32);
        for cell in basin_cells(&grid) {
            field.runoff_mm[cell as usize] = (1000.0 * years) as f32;
        }
        let hydro =
            hydrology::build(&grid, &h, &ocean, &field, &settings, None, &|| false).unwrap();
        assert_eq!(hydro.lakes.len(), 1);
        let lake = &hydro.lakes[0];
        assert_eq!(lake.kind, LakeKind::Fresh);
        assert!((lake.inflow_m3 / area - years).abs() < 1e-12);
        assert!((lake.evaporated_m3 / area - 0.25 * years).abs() < 1e-12);
        assert!((lake.outflow_m3 / area - 0.75 * years).abs() < 1e-12);
        let expected = 0.75 * area / YEAR;
        assert!((hydro.discharge_m3s[spill as usize] / expected - 1.0).abs() < 1e-12);
    }
}

#[test]
fn orbital_water_balance_survives_reconstruction_and_epoch_changes() {
    let settings = WorldSettings {
        resolution: 32,
        seed: 7,
        planet: PlanetSettings {
            star_mass: 0.25,
            eccentricity: 0.3,
            ..PlanetSettings::default()
        },
        ..WorldSettings::default()
    };
    let world = generate(&settings, &mut NoProgress).unwrap();
    let tectonics = crate::generate_tectonics(&settings, &mut NoProgress).unwrap();
    let reference = world.source_elevation_mm();
    let derived = crate::derive_world(&settings, &tectonics, &reference, &mut NoProgress).unwrap();
    assert_eq!(world.hydrology, derived.hydrology);
    let epoch =
        crate::derive_epoch(&settings, &tectonics, &reference, 0, -3.0, &mut NoProgress).unwrap();
    for w in [&world, &derived, &epoch] {
        let (land, ocean, losses) = balance(
            &w.grid,
            &w.ocean,
            &w.climate.runoff_mm,
            &w.hydrology,
            2.0 * YEAR,
        );
        assert!(ocean > 0.0);
        assert!(
            (land - ocean - losses).abs() < land * 1e-9,
            "land {land}, ocean {ocean}, losses {losses}"
        );
    }
}

#[test]
fn orbital_budget_closes_across_planet_sizes_and_climates() {
    for (radius_m, land_fraction, orbit_au, star_mass, tilt, rotation, offset) in [
        (1.0e6, 0.1, 0.25, 1.0, 0.0, 8.0, 12.0),
        (2.0e7, 0.8, 4.0, 1.0, 60.0, 96.0, -15.0),
        (4.0e6, 0.5, 1.3, 0.7, 80.0, 36.0, 0.0),
    ] {
        let settings = WorldSettings {
            seed: 7,
            resolution: 32,
            radius_m,
            land_fraction,
            planet: PlanetSettings {
                orbit_au,
                star_mass,
                star_luminosity: orbit_au * orbit_au,
                eccentricity: 0.2,
                axial_tilt_deg: tilt,
                rotation_hours: rotation,
                temperature_offset_c: offset,
                ..PlanetSettings::default()
            },
            ..WorldSettings::default()
        };
        let w = generate(&settings, &mut NoProgress).unwrap();
        let (land, ocean, losses) = balance(
            &w.grid,
            &w.ocean,
            &w.climate.runoff_mm,
            &w.hydrology,
            settings.planet.year_seconds(),
        );
        assert!(land > 0.0 && ocean > 0.0 && losses >= 0.0);
        assert!(
            (land - ocean - losses).abs() < land * 1e-9,
            "{settings:?}: {land} {ocean} {losses}"
        );
        assert!(w
            .hydrology
            .discharge_m3s
            .iter()
            .all(|q| q.is_finite() && *q >= 0.0));
        assert!(w
            .hydrology
            .lake_id
            .iter()
            .all(|&id| id == NONE || (id as usize) < w.hydrology.lakes.len()));
        assert_discharge_monotone(&w.hydrology);
    }
}

#[test]
fn flood_orders_receivers_and_reaches_the_ocean() {
    let (grid, h, ocean, _) = bowl();
    let field = climate(grid.cell_count(), 0.0, 0.0, 0.0);
    let hydro = settle(&grid, &h, &ocean, &field);
    let n = grid.cell_count();
    let mut rank = vec![0u32; n];
    for (i, &cell) in hydro.pop_order.iter().enumerate() {
        rank[cell as usize] = i as u32;
    }
    for cell in 0..n {
        if ocean[cell] == 1 {
            continue;
        }
        assert!(hydro.filled_m[cell] + 1e-3 >= h[cell]);
        let mut cursor = cell as u32;
        let mut guard = 0;
        while ocean[cursor as usize] == 0 {
            let next = hydro.receiver[cursor as usize];
            assert_ne!(next, NONE);
            assert!(rank[next as usize] < rank[cursor as usize]);
            cursor = next;
            guard += 1;
            assert!(guard < n, "cycle");
        }
    }
}

#[test]
fn closed_basin_fills_drains_or_turns_saline() {
    let (grid, h, ocean, spill) = bowl();
    let n = grid.cell_count();
    let spill_h = f64::from(h[spill as usize]);

    let pit = [
        grid.id(0, 4, 0),
        grid.id(0, 4, 1),
        grid.id(0, 5, 0),
        grid.id(0, 5, 1),
    ];
    let dry_mm = vec![0.0f32; n];
    let dry = climate_runoff(&dry_mm, 0.0, 5000.0);
    let none = settle(&grid, &h, &ocean, &dry);
    assert!(none.lakes.is_empty(), "zero runoff still made a lake");

    let mut wet_mm = vec![0.0f32; n];
    for cell in pit {
        wet_mm[cell as usize] = 5000.0;
    }
    let wet = climate_runoff(&wet_mm, 4000.0, 5000.0);
    let full = settle(&grid, &h, &ocean, &wet);
    assert_eq!(full.lakes.len(), 1);
    let lake = &full.lakes[0];
    assert_eq!(lake.kind, LakeKind::Fresh);
    assert_eq!(lake.spill_cell, spill);
    assert_eq!(lake.minimum_cell, grid.id(0, 4, 0));
    assert!(
        (lake.level_m - spill_h).abs() < 1e-6,
        "level {}",
        lake.level_m
    );
    let evap = lake.area_m2 * 1.0;
    assert!((lake.evaporated_m3 - evap).abs() / lake.inflow_m3 < 1e-9);
    assert!((lake.outflow_m3 - (lake.inflow_m3 - lake.evaporated_m3)).abs() < 1e-6);

    let mut low_mm = vec![0.0f32; n];
    for cell in pit {
        low_mm[cell as usize] = 500.0;
    }
    let low = climate_runoff(&low_mm, 0.0, 1000.0);
    let salt = settle(&grid, &h, &ocean, &low);
    assert_eq!(salt.lakes.len(), 1);
    let lake = &salt.lakes[0];
    assert_eq!(lake.kind, LakeKind::Saline);
    assert_eq!(lake.spill_cell, spill);
    assert_eq!(salt.lake_id[lake.minimum_cell as usize], lake.id);
    assert!(
        lake.level_m > 40.0 && lake.level_m < spill_h,
        "level {}",
        lake.level_m
    );
    let target = lake.inflow_m3 / 1.0;
    let slack = (0..n)
        .filter(|cell| salt.lake_id[*cell] == lake.id)
        .map(|cell| grid.area_m2(cell as u32))
        .fold(0.0, f64::max);
    assert!(
        (lake.area_m2 - target).abs() <= slack + 1.0,
        "area {} target {target} slack {slack}",
        lake.area_m2
    );
    assert_eq!(lake.outflow_m3, 0.0);

    for (label, field, hydro) in [("wet", &wet, &full), ("salt", &low, &salt)] {
        let (land, ocean_in, evap) = balance(&grid, &ocean, &field.runoff_mm, hydro, YEAR);
        let err = (land - ocean_in - evap).abs() / land.max(1.0);
        assert!(
            err < 1e-9,
            "{label} balance {err} land {land} ocean {ocean_in} evap {evap}"
        );
        assert_discharge_monotone(hydro);
        assert_rivers(&grid, &ocean, hydro);
    }
}

#[test]
fn lake_minimum_cell_is_the_lowest_cell_not_the_smallest_id() {
    let (grid, mut h, ocean, spill) = bowl();
    let n = grid.cell_count();
    h[grid.id(0, 4, 0) as usize] = 80.0;
    h[grid.id(0, 4, 1) as usize] = 20.0;
    h[grid.id(0, 5, 0) as usize] = 40.0;
    h[grid.id(0, 5, 1) as usize] = 60.0;
    let pit = [
        grid.id(0, 4, 0),
        grid.id(0, 4, 1),
        grid.id(0, 5, 0),
        grid.id(0, 5, 1),
    ];
    let mut wet_mm = vec![0.0f32; n];
    for cell in pit {
        wet_mm[cell as usize] = 5000.0;
    }
    let wet = climate_runoff(&wet_mm, 4000.0, 5000.0);
    let full = settle(&grid, &h, &ocean, &wet);
    assert_eq!(full.lakes.len(), 1);
    assert_eq!(full.lakes[0].spill_cell, spill);
    assert_eq!(full.lakes[0].minimum_cell, grid.id(0, 4, 1));

    // A salt flat should mark only the lowest cell, even if the exit
    // marker occupied a different cell before settlement.
    let mut trickle = climate(n, 0.0, 0.0, 1000.0);
    trickle.runoff_mm[pit[0] as usize] = 1.0;
    let flat = settle(&grid, &h, &ocean, &trickle);
    assert_eq!(flat.lakes[0].kind, LakeKind::SaltFlat);
    assert_eq!(flat.lake_id[pit[1] as usize], 0);
    assert_eq!(flat.lake_id.iter().filter(|&&id| id != NONE).count(), 1);

    let mut low_mm = vec![0.0f32; n];
    for cell in pit {
        low_mm[cell as usize] = 500.0;
    }
    let low = climate_runoff(&low_mm, 0.0, 1000.0);
    let salt = settle(&grid, &h, &ocean, &low);
    assert_eq!(salt.lakes.len(), 1);
    assert_eq!(salt.lakes[0].minimum_cell, grid.id(0, 4, 1));
}

#[test]
fn generated_lake_minimum_cells_are_the_lowest_cell() {
    let world = world(0.0, 1.0, 1);
    for lake in &world.hydrology.lakes {
        let mut best: Option<(f32, u32)> = None;
        for (cell, id) in world.hydrology.lake_id.iter().enumerate() {
            if *id != lake.id {
                continue;
            }
            let height = world.elevation_m[cell];
            if best.is_none_or(|(best_h, best_cell)| {
                height < best_h || (height == best_h && (cell as u32) < best_cell)
            }) {
                best = Some((height, cell as u32));
            }
        }
        assert_eq!(lake.minimum_cell, best.unwrap().1, "lake {}", lake.id);
    }
}

fn assert_discharge_monotone(hydro: &crate::Hydrology) {
    for cell in 0..hydro.receiver.len() {
        if hydro.lake_exit[cell] == 1 {
            continue;
        }
        let dest = hydro.receiver[cell] as usize;
        if dest == cell || dest >= hydro.receiver.len() {
            continue;
        }
        assert!(
            hydro.discharge_m3s[cell] <= hydro.discharge_m3s[dest] + 1e-6,
            "cell {cell} {} downstream {}",
            hydro.discharge_m3s[cell],
            hydro.discharge_m3s[dest]
        );
    }
}

fn assert_rivers(grid: &CubeSphere, ocean: &[u8], hydro: &crate::Hydrology) {
    let n = grid.cell_count();
    let mut river = vec![false; n];
    for cell in 0..n {
        river[cell] =
            ocean[cell] == 0 && hydro.lake_id[cell] == NONE && hydro.discharge_m3s[cell] >= 100.0;
    }
    for segment in &hydro.rivers {
        assert!(!segment.cells.is_empty());
        for pair in segment.cells.windows(2) {
            assert_eq!(hydro.receiver[pair[0] as usize], pair[1]);
        }
        let last = *segment.cells.last().unwrap() as usize;
        match segment.end {
            RiverEnd::Ocean => assert_eq!(ocean[last], 1),
            RiverEnd::Lake => assert_ne!(hydro.lake_id[last], NONE),
            RiverEnd::Confluence => assert!(river[last] || hydro.lake_id[last] != NONE),
        }
        for cell in &segment.cells[..segment.cells.len() - 1] {
            assert!(river[*cell as usize], "non-river in segment {}", cell);
        }
    }
}

#[test]
fn no_ocean_has_one_root() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut h = vec![50.0f32; n];
    h[0] = 10.0;
    let ocean = vec![0u8; n];
    let field = climate(n, 10.0, 10.0, 0.0);
    let settings = WorldSettings {
        river_min_m3s: 1.0e12,
        ..WorldSettings::default()
    };
    let hydro = hydrology::build(&grid, &h, &ocean, &field, &settings, None, &|| false).unwrap();
    let roots: Vec<u32> = (0..n)
        .filter(|&cell| hydro.receiver[cell] == cell as u32)
        .map(|cell| cell as u32)
        .collect();
    assert_eq!(roots, vec![0]);
    for cell in 0..n {
        let mut cursor = cell as u32;
        let mut guard = 0;
        while hydro.receiver[cursor as usize] != cursor {
            cursor = hydro.receiver[cursor as usize];
            guard += 1;
            assert!(guard < n);
        }
        assert_eq!(cursor, 0);
    }
}

#[test]
fn cold_offset_holds_more_ice_and_threads_match() {
    let base = world(0.0, 1.0, 1);
    let cold = world(-15.0, 1.0, 1);
    let four = world(0.0, 1.0, 4);
    assert_eq!(base.hydrology_hash(), four.hydrology_hash());
    assert_eq!(base.biome_hash(), four.biome_hash());
    assert_eq!(base.elevation_hash(), four.elevation_hash());
    let base_ice = ice_area(&base);
    let cold_ice = ice_area(&cold);
    assert!(cold_ice > base_ice, "cold {cold_ice} base {base_ice}");
}

fn ice_area(world: &crate::World) -> f64 {
    let mut area = 0.0;
    for cell in 0..world.grid.cell_count() {
        if world.hydrology.ice_cover[cell] > 0 {
            area += world.grid.area_m2(cell as u32);
        }
    }
    area
}

fn world(offset: f64, precip: f64, threads: usize) -> crate::World {
    let settings = WorldSettings {
        resolution: 64,
        seed: 1,
        planet: PlanetSettings {
            temperature_offset_c: offset,
            precipitation_scale: precip,
            ..PlanetSettings::default()
        },
        ..WorldSettings::default()
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    pool.install(|| generate(&settings, &mut NoProgress).unwrap())
}
