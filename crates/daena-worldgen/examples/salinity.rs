//! Matched surface, star and orbit across the uniform salinity sweep.
use daena_worldgen::{derive_world, generate_tectonics, CubeSphere, NoProgress, WorldSettings};

fn main() {
    let mut s = WorldSettings {
        seed: 7,
        resolution: 128,
        ..WorldSettings::default()
    };
    let t = generate_tectonics(&s, &mut NoProgress).unwrap();
    let grid = CubeSphere::new(s.resolution, s.radius_m).unwrap();
    println!("surface offset_C g/kg mean_C range_K rain_mm ice_Mkm2 ice_km3 years max_K rms_K");
    for (surface, offset, eccentricity) in [
        ("coast", -5., 0.0167),
        ("coast", 6., 0.0167),
        ("shelf", 6., 0.0167),
        ("ocean", -5., 0.25),
        ("dry", 0., 0.25),
    ] {
        let bed: Vec<_> = (0..grid.cell_count() as u32)
            .map(|i| {
                let [x, y, z] = grid.position(i);
                match surface {
                    "ocean" => -3_000_000,
                    "dry" => 100_000,
                    _ if x + 0.35 * y + 0.2 * z > 0.4 => 100_000,
                    "shelf" => -10_000,
                    _ => -3_000_000,
                }
            })
            .collect();
        s.planet.temperature_offset_c = offset;
        s.planet.eccentricity = eccentricity;
        for salt in [0, 10, 35, 42] {
            s.planet.ocean_salinity_mg_kg = salt * 1000;
            let w = derive_world(&s, &t, &bed, &mut NoProgress).unwrap();
            let f = &w.climate_field;
            let n = f.grid.cell_count();
            let mut area = 0.;
            let mut range = 0.;
            let mut ice = 0.;
            let mut volume = 0.;
            let weights = s.planet.orbital_month_weights();
            for i in 0..n {
                let a = f.grid.area_m2(i as u32);
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for (m, weight) in weights.iter().enumerate() {
                    let k = m * n + i;
                    let wet = a * f64::from(f.ocean_fraction[i]) * weight / 12.;
                    ice += wet * f64::from(f.s_ocean[k]);
                    volume += wet * f64::from(f.sea_ice_thickness_m[k]);
                    low = low.min(f.t_c[k]);
                    high = high.max(f.t_c[k]);
                }
                area += a;
                range += a * f64::from(high - low);
            }
            println!(
                "{surface} {offset} {salt} {:.3} {:.3} {:.2} {:.3} {:.0} {} {:.4} {:.5}",
                w.climate.stats.t_global_c,
                range / area,
                w.climate.stats.p_global_mm,
                ice / 1e12,
                volume / 1e9,
                f.spinup_years,
                f.spinup_residual_k,
                f.spinup_rms_k
            );
        }
    }
}
