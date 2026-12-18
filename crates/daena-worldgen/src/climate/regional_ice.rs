//! Matched-surface timestep study for slowly expanding regional ice.
use super::*;
use crate::{generate, NoProgress, Preset, WorldSettings};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Experiment {
    Control,
    Refine { after: u32, steps: usize },
    HoldAlbedo { orbit: u32, region: u32 },
}

impl Experiment {
    pub(super) fn steps(self, year: u32) -> usize {
        match self {
            Self::Refine { after, steps } if year > after => steps,
            _ => 1,
        }
    }

    pub(super) fn albedo(
        self,
        water: Option<(&ocean::Coast, &ocean::Basin)>,
        n: usize,
    ) -> Option<HeldCover> {
        let Self::HoldAlbedo { orbit, region } = self else {
            return None;
        };
        let (coast, basin) = water?;
        let cells = (0..n)
            .filter(|&i| basin.component(coast, i) == region)
            .collect();
        Some(HeldCover {
            orbit,
            cells,
            monthly: vec![0.; n * MONTHS],
        })
    }
}

pub(super) struct HeldCover {
    orbit: u32,
    cells: Vec<usize>,
    monthly: Vec<f64>,
}

impl HeldCover {
    // Capture cover after transport, exactly when the radiation solve reads
    // it. Keep all other cells and all non-radiative terms interactive.
    pub(super) fn sample(&mut self, year: u32, month: usize, ice: &[f64]) -> Option<&[f64]> {
        if year < self.orbit {
            return None;
        }
        let base = month * ice.len();
        let row = &mut self.monthly[base..base + ice.len()];
        if year == self.orbit {
            row.copy_from_slice(ice);
            return None;
        }
        let mut start = 0;
        for &i in &self.cells {
            row[start..i].copy_from_slice(&ice[start..i]);
            start = i + 1;
        }
        row[start..].copy_from_slice(&ice[start..]);
        Some(row)
    }
}

#[derive(Default)]
struct Ice {
    area_km2: f64,
    volume_km3: f64,
    perennial_km2: f64,
}

impl Ice {
    fn add(&mut self, other: &Self) {
        self.area_km2 += other.area_km2;
        self.volume_km3 += other.volume_km3;
        self.perennial_km2 += other.perennial_km2;
    }
}

fn inventory(field: &ClimateField, planet: &PlanetSettings) -> Vec<Ice> {
    let n = field.grid.cell_count();
    let weights = planet.orbital_month_weights();
    (0..n)
        .map(|i| {
            let wet = f64::from(field.ocean_fraction[i]) * field.grid.area_m2(i as u32) / 1e6;
            let mut ice = Ice::default();
            let mut perennial = true;
            for (m, weight) in weights.iter().enumerate() {
                let k = m * n + i;
                let cover = f64::from(field.s_ocean[k]);
                let area = wet * weight / MONTHS as f64;
                ice.area_km2 += area * cover;
                ice.volume_km3 += area * f64::from(field.sea_ice_thickness_m[k]) / 1000.;
                perennial &= cover >= SEA_ICE_EXTENT;
            }
            if perennial {
                ice.perennial_km2 = wet;
            }
            ice
        })
        .collect()
}

// Use the solver's actual connected water components, including fine
// coastline barriers. Never pool unrelated isolated wet cells under NONE.
fn components(world: &crate::World) -> Vec<u32> {
    let grid = &world.climate_field.grid;
    let geo = build_geo(grid);
    let land = aggregate(
        &world.grid,
        &world.elevation_m,
        &world.ocean,
        grid,
        world.settings.planet.atmosphere(grid.radius_m),
    )
    .unwrap();
    let edges: Vec<_> = (0..geo.len())
        .map(|i| HeatEdges::new(grid, &geo, i))
        .collect();
    let relief = Relief {
        fine: &world.grid,
        elevation: &world.elevation_m,
        ocean: &world.ocean,
    };
    let coast = ocean::Coast::new(
        grid,
        Some(&relief),
        &land,
        &edges,
        world.settings.planet.atmosphere(grid.radius_m),
    );
    let basin = ocean::Basin::new(
        &coast,
        grid,
        &geo,
        &land,
        &edges,
        world.settings.planet.rotation_hours,
    );
    (0..geo.len()).map(|i| basin.component(&coast, i)).collect()
}

#[test]
#[ignore = "Shattered seed 7 fixed-terrain timestep study through orbit 200"]
fn shattered_regional_ice() {
    let settings = WorldSettings {
        seed: 7,
        resolution: 256,
        ..Preset::Shattered.settings()
    };
    let world = generate(&settings, &mut NoProgress).unwrap();
    let planet = &settings.planet;
    let published = &world.climate_field;
    let start = published.spinup_years;
    let original = inventory(published, planet);
    let ids = components(&world);
    let run = |years, ice_study| {
        let now = std::time::Instant::now();
        let field = coarse_with(
            &world.grid,
            &world.elevation_m,
            &world.ocean,
            planet,
            &ClimateOptions {
                spinup_limit: years,
                stop_rms_k: 0.,
                ice_study,
                ..ClimateOptions::published()
            },
            &|| false,
        )
        .unwrap();
        (field, now.elapsed().as_secs_f64())
    };
    let (reference, seconds) = run(200, Experiment::Control);
    let extended = inventory(&reference, planet);
    let mut gains = std::collections::BTreeMap::new();
    for (i, &id) in ids.iter().enumerate() {
        if id != NONE {
            *gains.entry(id).or_insert(0_f64) += extended[i].volume_km3 - original[i].volume_km3;
        }
    }
    let (&region, _) = gains.iter().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    let members: Vec<_> = (0..ids.len()).filter(|&i| ids[i] == region).collect();
    let (mut south, mut north) = (90_f64, -90_f64);
    for &i in &members {
        let lat = published.grid.lat_lon(i as u32).0.to_degrees();
        south = south.min(lat);
        north = north.max(lat);
    }
    println!(
        "Largest volume gain in {} cells between {south:.2} and {north:.2} degrees",
        members.len()
    );
    let report = |year, trial: Experiment, cells: &[Ice], elapsed: f64| {
        let mut all = Ice::default();
        let mut sea = Ice::default();
        for (i, ice) in cells.iter().enumerate() {
            assert!(ice.volume_km3.is_finite() && ice.volume_km3 >= 0.);
            all.add(ice);
            if ids[i] == region {
                sea.add(ice);
            }
        }
        println!(
            "year {year}, {trial:?}, global and regional km² / km³ {:.0} / {:.0}, {:.0} / {:.0}, perennial extent {:.0} km², {elapsed:.2} s",
            all.area_km2, all.volume_km3, sea.area_km2, sea.volume_km3, sea.perennial_km2
        );
        sea
    };
    let published_seconds = world
        .timings
        .iter()
        .find(|(stage, _)| *stage == "climate_coarse")
        .unwrap()
        .1
        / 1000.;
    report(start, Experiment::Control, &original, published_seconds);
    report(200, Experiment::Control, &extended, seconds);
    let compare = |years, experiment| {
        let (field, seconds) = run(years, experiment);
        if !matches!(experiment, Experiment::Refine { after: 0, .. }) {
            assert_eq!(
                &field.spinup_drift[..start as usize],
                published.spinup_drift.as_slice()
            );
        }
        report(years, experiment, &inventory(&field, planet), seconds)
    };
    compare(
        200,
        Experiment::HoldAlbedo {
            orbit: start,
            region,
        },
    );
    for steps in [2, 4, 8] {
        compare(
            200,
            Experiment::Refine {
                after: start,
                steps,
            },
        );
    }
    for steps in [2, 4] {
        for years in [start, 200] {
            compare(years, Experiment::Refine { after: 0, steps });
        }
    }
}
