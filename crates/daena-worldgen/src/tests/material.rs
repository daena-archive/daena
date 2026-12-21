use crate::evolution::{
    diffusion_step, erode, smooth, supported_height, ErodeJob, ErodeOptions, ErosionBuffers,
};
use crate::material::{sample, Hillslope, MaterialMap, Slopes};
use crate::routing::{DomainIndex, RoutingScratch};
use crate::{
    generate_tectonics, prepare_surface, CubeSphere, ErosionParams, Material, NoProgress,
    WorldSettings,
};
use Material::*;

#[test]
fn materials_mix_by_area_and_refine_without_moving_contacts() {
    let mut settings = WorldSettings {
        seed: 7,
        resolution: 64,
        ..Default::default()
    };
    let mut t = generate_tectonics(&settings, &mut NoProgress).unwrap();
    let src = CubeSphere::new(t.n, settings.radius_m).unwrap();
    let coarse = CubeSphere::new(32, settings.radius_m).unwrap();
    for (i, id) in [Crystalline, Volcanic, Sandstone, Shale, Sediment]
        .iter()
        .enumerate()
    {
        assert_eq!(*id as usize, i);
        assert!(t.material.contains(id));
    }
    // Make one child at a distorted face edge a soft inclusion.
    std::sync::Arc::make_mut(&mut t.material).fill(Crystalline);
    t.k_rock.fill(Crystalline.incision());
    let corner = src.id(2, 0, 0);
    std::sync::Arc::make_mut(&mut t.material)[corner as usize] = Sediment;
    t.k_rock[corner as usize] = Sediment.incision();
    let (k, slopes) = sample(&src, &t, &coarse, &|| false).unwrap();
    let parent = src.parent_id(corner);
    let f = src.area_m2(corner) / coarse.area_m2(parent);
    let check = |actual: f32, hard: f64, soft: f64| {
        assert!((f64::from(actual) - (hard + (soft - hard) * f)).abs() < 1e-6);
    };
    check(k[parent as usize], 0.70, 1.60);
    let mixed = slopes.at(parent as usize);
    check(mixed.critical, 1.25, 0.60);
    check(mixed.diffusion, 0.65, 1.80);
    settings.resolution *= 2;
    let dst = CubeSphere::new(settings.resolution, settings.radius_m).unwrap();
    assert!(matches!(
        sample(&src, &t, &dst, &|| true),
        Err(crate::WorldError::Cancelled)
    ));
    let fine = prepare_surface(&settings, &t, &mut NoProgress).unwrap();
    for (i, &id) in fine.material.iter().enumerate() {
        let parent = fine.grid.parent_id(i as u32) as usize;
        assert_eq!(id, t.material[parent]);
        assert_eq!(fine.plate[i], t.plate[parent]);
        assert_eq!(fine.crust[i], t.crust[parent]);
        assert!(fine.k_rock[i].is_finite() && fine.k_rock[i] > 0.0);
    }
}

#[test]
fn diffusion_is_reciprocal_bounded_and_flat_across_corner_contacts() {
    let grid = CubeSphere::new(8, 1_500_000.0).unwrap();
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let domain = vec![1; n];
    let mut aux = vec![0.0; n];
    let mut ids = vec![Sediment; n];
    let cell = grid.id(0, 0, 0);
    ids[cell as usize] = Crystalline;
    let slopes = Slopes::Resolved(MaterialMap::new(ids.into(), grid.n, grid.n));
    for kappa in [0.02, 1e100] {
        let step = diffusion_step(
            &grid,
            ErosionParams {
                kappa,
                ..Default::default()
            },
        );
        let mut h = vec![123.0; n];
        smooth(&grid, &index, &domain, &mut h, &mut aux, &slopes, step);
        assert!(h.iter().all(|v| *v == 123.0));
        h.fill(0.0);
        h[cell as usize] = 100.0;
        smooth(&grid, &index, &domain, &mut h, &mut aux, &slopes, step);
        let volume: f64 = h
            .iter()
            .enumerate()
            .map(|(i, v)| f64::from(*v) * grid.area_m2(i as u32))
            .sum();
        assert!((volume / (100.0 * grid.area_m2(cell)) - 1.0).abs() < 1e-7);
        for nb in grid.edge_neighbors(cell) {
            let expected =
                100.0 * step.area_m2 * (2.0 * 0.65 * 1.8 / (0.65 + 1.8)) / grid.area_m2(nb);
            assert!((f64::from(h[nb as usize]) / expected - 1.0).abs() < 1e-6);
        }
        // Hit the stability limit with four fast neighbours.
        let fastest = Slopes::Resolved(MaterialMap::new(vec![Sediment; n].into(), grid.n, grid.n));
        h.fill(0.0);
        h[grid.id(2, 0, 4) as usize] = 100.0;
        for _ in 0..4 {
            smooth(&grid, &index, &domain, &mut h, &mut aux, &fastest, step);
            assert!(h.iter().all(|v| (0.0..=100.0).contains(v)));
        }
    }
}

// A valley on one face with fixed walls and one outlet. Use the real
// routing, stream-power, slope and diffusion passes on the same relief.
fn valley(
    profile: impl Fn(u32) -> Material,
    params: ErosionParams,
    iterations: u32,
) -> (Vec<f32>, RoutingScratch) {
    let grid = CubeSphere::new(16, 200_000.0).unwrap();
    let ids: Vec<_> = (0..grid.cell_count())
        .map(|i| profile(grid.decode(i as u32).1))
        .collect();
    let rock: Vec<_> = ids.iter().map(|id| id.incision()).collect();
    erode_valley(
        &grid,
        &rock,
        &Slopes::Resolved(MaterialMap::new(ids.into(), grid.n, grid.n)),
        params,
        iterations,
    )
}

fn erode_valley(
    grid: &CubeSphere,
    rock: &[f32],
    slopes: &Slopes,
    params: ErosionParams,
    iterations: u32,
) -> (Vec<f32>, RoutingScratch) {
    let n = grid.cell_count();
    let mut h = vec![2400.0; n];
    let mut domain = vec![0; n];
    let outlet = grid.id(0, 1, 8) as usize;
    // The bank must grade to the water surface, even on small planets
    // where a single coastal step can span a deep offshore trench.
    h[outlet] = -4_000.0;
    for x in 2..=13 {
        for y in 3..=13 {
            let i = grid.id(0, x, y) as usize;
            h[i] = (100 * (x - 1) + 220 * y.abs_diff(8)) as f32;
            domain[i] = 1;
        }
    }
    let index = DomainIndex::full(n);
    let mut scratch = RoutingScratch::new(n);
    let report = erode(
        ErodeJob {
            grid,
            index: &index,
            h: &mut h,
            domain: &domain,
            uplift: &vec![0.0; n],
            k_rock: rock,
            slopes,
            scratch: &mut scratch,
            buffers: &mut ErosionBuffers::new(n),
            water: None,
            options: &ErodeOptions {
                iterations,
                params,
                dt_yr: 10_000.0,
                record_steps: false,
                check_bounds: true,
                stage: None,
            },
        },
        &mut NoProgress,
    )
    .unwrap();
    assert_eq!(report.pits_last, 0);
    assert_eq!(report.violations, 0);
    (h, scratch)
}

#[test]
fn paired_valleys_incision_once_local_thresholds_and_open_contacts() {
    let grid = CubeSphere::new(16, 200_000.0).unwrap();
    let mouth = grid.id(0, 2, 8) as usize;
    let outlet = grid.id(0, 1, 8);
    let params = ErosionParams {
        kappa: 0.0,
        ..Default::default()
    };
    let mut depths = Vec::new();
    for id in [Crystalline, Shale] {
        let (h, route) = valley(|_| id, params, 1);
        assert_eq!(route.receiver[mouth], outlet);
        let d = f64::from(route.receiver_dist[mouth]);
        let f =
            params.k * f64::from(id.incision()) * 10_000.0 * route.area[mouth].powf(params.m) / d;
        assert!((f64::from(h[mouth]) - 100.0 / (1.0 + f)).abs() < 1e-4);
        depths.push(100.0 - h[mouth]);
        let limited = ErosionParams {
            k: 0.0,
            s_c: 0.002,
            ..params
        };
        let (capped, _) = valley(|_| id, limited, 1);
        let factor = if id == Crystalline { 1.25 } else { 0.80 };
        assert!((f64::from(capped[mouth]) - d * limited.s_c * factor).abs() < 1e-4);
    }
    assert!(depths[1] > depths[0]);
    println!("one-step mouth incision (m) {depths:?}");
    let mut relief = Vec::new();
    for (lower, upper) in [
        (Crystalline, Crystalline),
        (Shale, Shale),
        (Crystalline, Shale),
        (Shale, Crystalline),
    ] {
        let (h, route) = valley(
            |x| if x < 8 { lower } else { upper },
            ErosionParams::default(),
            4,
        );
        let mut slopes = Vec::new();
        for x in 2..=13 {
            let i = grid.id(0, x, 8) as usize;
            let downstream = grid.id(0, x - 1, 8);
            assert_eq!(route.receiver[i], downstream);
            let drop_m = h[i] - h[downstream as usize].max(0.0);
            assert!(drop_m > 0.0);
            slopes.push(drop_m * 1000.0 / route.receiver_dist[i]);
        }
        slopes.sort_unstable_by(f32::total_cmp);
        let rise = h[grid.id(0, 13, 8) as usize];
        relief.push(rise);
        println!("lower {lower:?}, upper {upper:?}: relief {rise:.1} m, channel p10/50/90 {:.2?} m/km, outlet {:.1} km²",
            [slopes[1], slopes[6], slopes[10]],route.area[mouth]/1e6);
    }
    assert!(relief[0] > relief[1], "weak valley should have less relief");
}

#[test]
fn identical_properties_reproduce_uniform_valley() {
    let grid = CubeSphere::new(16, 200_000.0).unwrap();
    let n = grid.cell_count();
    // Sandstone has unit slope and diffusion. Move its uniform incision
    // factor into global K, then erase all material distinctions.
    let params = ErosionParams {
        s_c: 0.005,
        ..Default::default()
    };
    let (reference, route) = valley(|_| Sandstone, params, 4);
    let uniform = Slopes::Mixed(vec![
        Hillslope {
            critical: 1.0,
            diffusion: 1.0
        };
        n
    ]);
    let (control, other) = erode_valley(
        &grid,
        &vec![1.0; n],
        &uniform,
        ErosionParams {
            k: params.k * f64::from(Sandstone.incision()),
            ..params
        },
        4,
    );
    assert_eq!(control, reference);
    assert_eq!(route.receiver, other.receiver);
    assert_eq!(route.area, other.area);
}

#[test]
fn load_feedback_is_implicit_for_rivers_and_basin_floors() {
    for limit in [1200.0, 9500.0, 18_000.0] {
        for f in [0.0, 0.5, 4.0] {
            let old = 0.85 * limit;
            let receiver = 0.45 * limit;
            let mut last = 0.0;
            for uplift in [0.1, 500.0, 12_000.0, 1.0e6] {
                let free = (old + uplift + f * receiver) / (1.0 + f);
                let z = supported_height(free, uplift / (1.0 + f), limit);
                let effective = uplift * (1.0 - (z / limit).powi(2));
                assert!((z - old - effective + f * (z - receiver)).abs() < 1e-8);
                assert!(z > last && z > receiver && z < limit);
                last = z;
            }
        }
    }
    assert_eq!(supported_height(300.0, -100.0, 9500.0), 300.0);
    assert_eq!(supported_height(-100.0, 200.0, 9500.0), -100.0);
}

#[test]
fn relief_stays_bounded_at_different_radii_and_support_heights() {
    use crate::Preset;
    for (preset, radius, limit) in [
        (Preset::Desert, 20_000_000.0, 9500.0),
        (Preset::Frozen, 6_371_000.0, 6000.0),
        (Preset::Shattered, 1_000_000.0, 2500.0),
    ] {
        let mut settings = preset.settings();
        settings.resolution = 64;
        settings.seed = 7;
        settings.radius_m = radius;
        settings.tectonic_activity = 2.0;
        settings.erosion.max_elevation_m = limit;
        let t = generate_tectonics(&settings, &mut NoProgress).unwrap();
        let evolved = crate::evolution::evolve(
            &settings,
            &t,
            crate::sealevel::Target::LandFraction(settings.land_fraction),
            &mut NoProgress,
        )
        .unwrap();
        for level in evolved.stats {
            println!(
                "{preset:?} n={} maximum {} clamped {}",
                level.n, level.max_elevation_m, level.clamped_cells
            );
            assert_eq!(level.clamped_cells, 0);
            assert_eq!(level.clamp_events, 0);
            assert!(level.max_elevation_m > 0.0 && level.max_elevation_m < limit as f32);
        }
        assert!(evolved.fields.h.iter().all(|h| h.is_finite()));
    }
}

#[test]
fn compact_provinces_preserve_rows_and_faces_at_every_refinement() {
    let ids: Vec<_> = (0..6 * 32 * 32)
        .map(|i| [Crystalline, Volcanic, Sandstone, Shale, Sediment][i % 5])
        .collect();
    for scale in [1, 2, 4, 8] {
        let map = MaterialMap::new(ids.clone().into(), 32, 32 * scale);
        let grid = CubeSphere::new(32 * scale, 6_371_000.0).unwrap();
        assert_eq!(map.iter().len(), grid.cell_count());
        for (cell, id) in map.iter().enumerate() {
            let (face, x, y) = grid.decode(cell as u32);
            let expected = face * 32 * 32 + (y / scale) * 32 + x / scale;
            assert_eq!(*id, ids[expected as usize]);
        }
    }
}

#[test]
fn coastal_diffusion_uses_only_bank_material_and_sea_level() {
    let grid = CubeSphere::new(8, 1_000_000.0).unwrap();
    let n = grid.cell_count();
    let cell = grid.id(0, 3, 4) as usize;
    let mut domain = vec![0; n];
    domain[cell] = 1;
    let index = DomainIndex::full(n);
    let step = diffusion_step(&grid, ErosionParams::default());
    let mut aux = vec![0.0; n];
    for (depth, rock) in [(0.0, Crystalline), (-4000.0, Sediment)] {
        let mut h = vec![depth; n];
        h[cell] = 100.0;
        let mut ids = vec![rock; n];
        ids[cell] = Volcanic;
        let slopes = Slopes::Resolved(MaterialMap::new(ids.into(), grid.n, grid.n));
        let clips = smooth(&grid, &index, &domain, &mut h, &mut aux, &slopes, step);
        assert_eq!(clips, 0);
        let expected = 100.0 * (1.0 - 4.0 * 0.85 * step.area_m2 / grid.area_m2(cell as u32));
        assert!((f64::from(h[cell]) - expected).abs() < 1e-5);
        for nb in grid.edge_neighbors(cell as u32) {
            assert_eq!(h[nb as usize], depth);
        }
    }
}

#[test]
fn safety_counter_retains_clips_from_earlier_iterations() {
    // The normal initializer bounds the surface. Supply an out-of-range
    // elevation directly to exercise the fallback on the first step.
    let grid = CubeSphere::new(16, 200_000.0).unwrap();
    let n = grid.cell_count();
    let index = DomainIndex::full(n);
    let mut h = vec![0.0; n];
    let mut domain = vec![0; n];
    let peak = grid.id(0, 4, 4) as usize;
    domain[peak] = 1;
    h[peak] = 2500.0;
    let report = erode(
        ErodeJob {
            grid: &grid,
            index: &index,
            h: &mut h,
            buffers: &mut ErosionBuffers::new(n),
            domain: &domain,
            uplift: &vec![0.0; n],
            k_rock: &vec![1.0; n],
            slopes: &Slopes::Resolved(MaterialMap::new(vec![Sandstone; n].into(), grid.n, grid.n)),
            scratch: &mut RoutingScratch::new(n),
            water: None,
            options: &ErodeOptions {
                iterations: 2,
                dt_yr: 1.0,
                params: ErosionParams {
                    max_elevation_m: 1000.0,
                    ..Default::default()
                },
                record_steps: false,
                check_bounds: true,
                stage: None,
            },
        },
        &mut NoProgress,
    )
    .unwrap();
    assert_eq!(report.clamped_last, 0);
    assert_eq!(report.clamp_events, 1);
    assert!(h[peak] < 1000.0);
}
