use super::*;
use crate::Preset;

#[test]
fn finite_rotation_is_reversible_and_tracks_the_plate_velocity() {
    let settings = WorldSettings::default();
    let plate = &make_plates(&settings)[0];
    let p = plate.site;
    let forward = Rotation::new(plate, RECONSTRUCTION_YR).apply(p);
    let back = Rotation::new(plate, -RECONSTRUCTION_YR).apply(forward);
    assert!(angle_between(back, p) < 1e-14);
    assert!((dot3(plate.axis, forward) - dot3(plate.axis, p)).abs() < 1e-14);
    assert!(dot3(velocity(plate, p, settings.radius_m), forward) > 0.);
}

#[test]
fn activity_changes_crust_history_at_fixed_present_plate_geometry() {
    let make = |tectonic_activity| {
        let settings = WorldSettings {
            seed: 7,
            resolution: 64,
            tectonic_activity,
            ..Preset::Shattered.settings()
        };
        build(&settings, 64, &|| false).unwrap()
    };
    let slow = make(0.2);
    let fast = make(2.0);
    assert_eq!(slow.plate, fast.plate);
    assert_ne!(slow.crust, fast.crust);
    let grid = CubeSphere::new(64, WorldSettings::default().radius_m).unwrap();
    for t in [&slow, &fast] {
        for h in &t.hotspots {
            let host = t.plate[grid.cell_at(h.origin) as usize];
            let plate = &t.plates[host as usize];
            for (i, &p) in h.points.iter().enumerate() {
                assert_eq!(t.plate[grid.cell_at(p) as usize], host);
                let expected = Rotation::new(plate, i as f64 * 6e6).apply(h.origin);
                assert!(angle_between(expected, p) < 1e-12);
            }
        }
    }
    assert!(fast.hotspots.iter().any(|h| h.points.len() > 1));
}

#[test]
fn old_hotspot_relief_stays_on_the_host_without_ongoing_uplift() {
    let origin = [1., 0., 0.];
    let old = [0., 1., 0.];
    let plume = Hotspot {
        origin,
        points: vec![origin, old],
    };
    let sample = |host, point| hotspot_relief(&[(2, &plume)], host, true, 6_371_000., point);
    assert_eq!(sample(2, origin), (300., 6.0e-4));
    assert_eq!(sample(2, old), (300. * 0.62, 0.));
    assert_eq!(sample(3, old), (0., 0.));
}

#[test]
fn deformation_stays_on_its_source_plate_across_planet_sizes() {
    for (radius_m, tectonic_activity, land_fraction, plate_count) in [
        (1.0e6, 0.2, 0.9, 48),
        (1.0e6, 2.0, 0.02, 2),
        (2.0e7, 0.2, 0.02, 48),
        (2.0e7, 2.0, 0.9, 8),
    ] {
        let settings = WorldSettings {
            seed: 7,
            resolution: 32,
            radius_m,
            tectonic_activity,
            land_fraction,
            plate_count,
            ..WorldSettings::default()
        };
        let grid = CubeSphere::new(32, radius_m).unwrap();
        let t = build(&settings, 32, &|| false).unwrap();
        let fields = class_fields(&grid, &t.plate, &t.boundaries);
        for field in [
            fields.collision,
            fields.arc,
            fields.trench,
            fields.rift,
            fields.transform,
        ] {
            for (i, &record) in field.seed.iter().enumerate() {
                if record != NONE {
                    assert_eq!(t.boundaries[record as usize].plate_a, t.plate[i]);
                }
            }
        }
        let rates = half_spreading_rates(&grid, &t.boundaries, &t.plate, &t.crust);
        for (i, &distance) in t.d_ridge.iter().enumerate() {
            assert_eq!(distance.is_finite(), rates.at(i) > 0.);
            assert!(t.base_m[i].is_finite() && t.uplift_m_yr[i].is_finite());
            assert!(t.k_rock[i] > 0. && t.k_rock[i].is_finite());
        }
    }
}

#[test]
fn hidden_plate_has_no_false_spreading_or_earthquake_sources() {
    let mut settings = WorldSettings {
        resolution: 32,
        plate_count: 2,
        ..WorldSettings::default()
    };
    // If one site's extra weight exceeds the separation of the sites,
    // the spherical triangle inequality guarantees a single winner.
    settings.seed = (0..10_000)
        .find(|&seed| {
            let p = make_plates(&WorldSettings {
                seed,
                ..settings.clone()
            });
            angle_between(p[0].site, p[1].site) < (p[0].weight_rad - p[1].weight_rad).abs()
        })
        .unwrap();
    let world = crate::generate(&settings, &mut crate::NoProgress).unwrap();
    assert!(world.tectonics.boundaries.is_empty());
    assert!(world.tectonics.d_ridge.iter().all(|d| d.is_infinite()));
    assert!(world.hazards.quake_rate_km2.iter().all(|&rate| rate == 0.));
    assert!(world.elevation_m.iter().all(|h| h.is_finite()));
}

#[test]
fn ridge_age_uses_half_opening_and_cannot_cross_land_or_another_plate() {
    let grid = CubeSphere::new(16, 2e7).unwrap();
    let ridge = grid.id(0, 4, 5);
    let flank = grid.id(0, 5, 5);
    let beyond = grid.id(0, 7, 5);
    let mut plate = vec![0; grid.cell_count()];
    let mut crust = vec![1; grid.cell_count()];
    let diagonal = grid.id(0, 6, 6);
    for c in [ridge, flank, beyond, diagonal] {
        crust[c as usize] = 0;
    }
    let cross = grid.id(0, 4, 4);
    plate[cross as usize] = 1;
    crust[cross as usize] = 0;
    let mut b = BoundaryRecord {
        cell: ridge,
        neighbor: cross,
        plate_a: 0,
        plate_b: 1,
        crust_a: 0,
        crust_b: 0,
        kind: BoundaryKind::Divergent,
        convergence_m_yr: -0.04,
        shear_m_yr: 0.,
        convergence_raw_m_yr: -0.04,
        shear_raw_m_yr: 0.,
        subducts: SubductSide::None,
    };
    let dist = ridge_distance(&grid, &plate, &crust, std::slice::from_ref(&b));
    assert_eq!(dist[ridge as usize], 0.);
    assert_eq!(dist[flank as usize], grid.neighbor_distance(ridge, 0));
    assert!(dist[beyond as usize].is_infinite());
    assert!(dist[diagonal as usize].is_infinite());
    assert!(dist[cross as usize].is_infinite());
    for (rate, age) in [(0.04, 50.), (0.08, 25.)] {
        b.convergence_m_yr = -rate;
        let mut separate = b.clone();
        separate.cell = beyond;
        separate.convergence_m_yr = -0.02;
        let speeds = half_spreading_rates(&grid, &[b.clone(), separate], &plate, &crust);
        assert!((crust_age_myr(1e6, speeds.at(flank as usize)) - age).abs() < 1e-5);
        assert!((crust_age_myr(1e6, speeds.at(beyond as usize)) - 100.).abs() < 1e-5);
        assert!(crust_age_myr(1e6, speeds.at(cross as usize)).is_infinite());
        assert!(crust_age_myr(1e6, speeds.at(diagonal as usize)).is_infinite());
    }
}
