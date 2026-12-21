//! Fixed geography for isolating atmospheric storage and lapse effects.
use daena_worldgen::{derive_world, generate_tectonics, CubeSphere, NoProgress, WorldSettings};

fn main() {
    let mut s = WorldSettings {
        seed: 7,
        resolution: 64,
        ..WorldSettings::default()
    };
    let t = generate_tectonics(&s, &mut NoProgress).unwrap();
    let grid = CubeSphere::new(s.resolution, s.radius_m).unwrap();
    // A flat continent facing an ocean, with a north-south mountain belt.
    let bed: Vec<i32> = (0..grid.cell_count() as u32)
        .map(|i| {
            let [x, y, _] = grid.position(i);
            if x < 0. {
                -3_000_000
            } else if y.abs() < 0.1 {
                3_000_000
            } else {
                100_000
            }
        })
        .collect();
    for (density, pressure) in [
        (5514, 101325),
        (5514, 50662),
        (5514, 202650),
        (2757, 101325),
        (11028, 101325),
    ] {
        s.planet.mean_density_kg_m3 = density;
        s.planet.surface_pressure_pa = pressure;
        let w = derive_world(&s, &t, &bed, &mut NoProgress).unwrap();
        assert!(bed
            .iter()
            .zip(&w.ocean)
            .all(|(&h, &wet)| (h < 0) == (wet == 1)));
        let mut sums = [[0.; 4]; 2];
        for (i, &h) in bed.iter().enumerate() {
            let z = grid.position(i as u32)[2].abs();
            if h < 0 || !(0.5..0.8660254).contains(&z) {
                continue;
            }
            let a = grid.area_m2(i as u32);
            let row = &mut sums[usize::from(h > 100_000)];
            row[0] += a;
            row[1] += a * f64::from(w.climate.t_annual_c[i]);
            row[2] += a * f64::from(w.climate.t_warm_c[i] - w.climate.t_cold_c[i]);
            row[3] += a * f64::from(w.climate.p_annual_mm[i]);
        }
        for (zone, [a, temp, range, rain]) in ["plain", "ridge"].into_iter().zip(sums) {
            println!(
                "{density} {pressure} {zone} mean_C {:.3} range_K {:.3} rain_mm {:.2}",
                temp / a,
                range / a,
                rain / a
            );
        }
    }
}
