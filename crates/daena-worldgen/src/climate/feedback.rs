//! Matched terrain diagnostic for the seasonal steering and rain experiments.
use super::*;

#[derive(Default)]
pub(super) struct Prediction {
    pub temperature: Vec<f64>,
    pub ice: Vec<f32>,
}

/// Replay the last predictor. The published winds already include the
/// heat response, so using them here would change the forcing.
pub(super) fn ocean_forcing(
    grid: &CubeSphere,
    geo: &[Geo],
    land: &[CoarseLand],
    relief: &Relief<'_>,
    planet: &PlanetSettings,
) -> (Prediction, MonthlyWind) {
    let rot = rotation_of(planet.rotation_hours);
    let (maritime, _) = Maritime::annual(
        grid,
        geo,
        land,
        &rot,
        planet.atmosphere(grid.radius_m),
        true,
    );
    let mut pred = Prediction::default();
    let mut wind = MonthlyWind::default();
    let spin = spin_up(
        &mut wind,
        Some(&mut pred),
        Some(relief),
        grid,
        planet,
        geo,
        land,
        maritime,
        &monthly_insolation(geo, planet),
        &rot,
        &ClimateOptions::published(),
        &|| false,
    )
    .unwrap();
    diagnose_circulation(
        &spin.circulation,
        &mut wind,
        grid,
        geo,
        &pred.temperature,
        planet.axial_tilt_deg,
        &rot,
    );
    (pred, wind)
}

#[derive(Default, Clone, Copy)]
struct Mean(f64, f64);

impl Mean {
    fn add(&mut self, x: f64, weight: f64) {
        self.0 += x * weight;
        self.1 += weight;
    }

    // No frozen fetch on an ice-free world. Leave that sample missing.
    fn value(self) -> f64 {
        self.0 / self.1
    }
}

#[test]
#[ignore = "fixed-surface rainfall and ocean feedback study"]
fn feedback_study() {
    for (name, radius, hours, tilt, offset, eccentricity) in [
        ("temperate", 6.371e6, 24., 23.44, 0., 0.0167),
        ("cold", 6.371e6, 24., 23.44, -15., 0.0167),
        ("fast", 2.0e6, 8., 35., 0., 0.1),
        ("slow", 12.0e6, 72., 50., 0., 0.3),
    ] {
        let planet = PlanetSettings {
            rotation_hours: hours,
            axial_tilt_deg: tilt,
            temperature_offset_c: offset,
            eccentricity,
            ..Default::default()
        };
        let grid = CubeSphere::new(32, radius).unwrap();
        let geo = build_geo(&grid);
        let n = geo.len();
        // A broad asymmetric continent from the tropics into the polar cap.
        let mut ocean = vec![1; n];
        let mut h = vec![-1000.0; n];
        for (i, g) in geo.iter().enumerate() {
            if (g.lon.to_degrees() - 12.0 * g.lat.sin()).abs() < 53.0 && g.lat.to_degrees() > -52.0
            {
                ocean[i] = 0;
                h[i] = 100.0;
            }
        }
        let land = aggregate(&grid, &h, &ocean, &grid, &planet).unwrap();
        let rot = rotation_of(hours);
        for limit in [PUBLISHED_SPINUP_LIMIT, 60, 200] {
            let (maritime, _) =
                Maritime::annual(&grid, &geo, &land, &rot, planet.atmosphere(radius), false);
            let insolation = monthly_insolation(&geo, &planet);
            let relief = Relief {
                fine: &grid,
                elevation: &h,
                ocean: &ocean,
            };
            let mut pred = Prediction::default();
            let mut wind = MonthlyWind::default();
            let spin = spin_up(
                &mut wind,
                Some(&mut pred),
                Some(&relief),
                &grid,
                &planet,
                &geo,
                &land,
                maritime,
                &insolation,
                &rot,
                &ClimateOptions {
                    spinup_limit: limit,
                    stop_rms_k: if limit == PUBLISHED_SPINUP_LIMIT {
                        PUBLISHED_STOP_RMS_K
                    } else {
                        0.0
                    },
                    ..ClimateOptions::published()
                },
                &|| false,
            )
            .unwrap();
            println!(
                "{name} spin years {}, final max {:.4} K rms {:.4} K",
                spin.years, spin.delta_k, spin.rms_k
            );
            let itcz = diagnose_circulation(
                &spin.circulation,
                &mut wind,
                &grid,
                &geo,
                &spin.temperature,
                tilt,
                &rot,
            );
            let mut first = MonthlyWind::default();
            diagnose_circulation(
                &spin.circulation,
                &mut first,
                &grid,
                &geo,
                &pred.temperature,
                tilt,
                &rot,
            );
            let edges: Vec<_> = (0..n).map(|i| HeatEdges::new(&grid, &geo, i)).collect();
            let coast = ocean::Coast::new(&grid, Some(&relief), &land, &edges, &planet);
            let basin = ocean::Basin::new(&coast, &grid, &geo, &land, &edges, hours);
            let areas: Vec<_> = geo
                .iter()
                .enumerate()
                .map(|(i, g)| g.area * f64::from(ocean[i]))
                .collect();
            let mut heat = [Mean::default(); 2];
            let mut cover = [Mean::default(); 2];
            let mut opposite = [Mean::default(); 2];
            let mut ice_error = Mean::default();
            let mut volume_km3 = 0.0;
            let mut coast_wind = [Mean::default(); 2];
            let mut coast_flow = [Mean::default(); 2];
            let mut coast_t = [Mean::default(); 2];
            let mut fetch = [Mean::default(); 2];
            let mut velocity = vec![[0.0; 2]; n];
            for (m, weight) in planet.orbital_month_weights().into_iter().enumerate() {
                let start = m * n;
                let dt = planet.month_seconds() * weight;
                let t = &spin.temperature[start..start + n];
                for (k, (winds, ice)) in [(&first[m], &pred.ice), (&wind[m], &spin.thickness_m)]
                    .into_iter()
                    .enumerate()
                {
                    let pack: Vec<_> = land
                        .iter()
                        .enumerate()
                        .map(|(i, l)| l.ice_cover(ice[start + i]))
                        .collect();
                    let (flow, _) = basin
                        .month(
                            &coast,
                            &geo,
                            winds,
                            &pack,
                            &areas,
                            dt,
                            &mut velocity,
                            ocean::Transport::Published,
                            &|| false,
                        )
                        .unwrap();
                    if k == 0 {
                        assert_eq!(velocity, spin.ocean_current_ms[start..start + n]);
                    }
                    for (i, g) in geo.iter().enumerate() {
                        let a = g.area * weight;
                        if ocean[i] != 0 {
                            if k == 1 {
                                volume_km3 += a * f64::from(ice[start + i]) / (MONTHS as f64 * 1e9);
                                let delta = pack[i] - land[i].ice_cover(pred.ice[start + i]);
                                ice_error.add(f64::from(delta).powi(2), a);
                            }
                            cover[k].add(f64::from(pack[i]), a);
                            if edges[i].neighbors.iter().any(|&j| ocean[j as usize] == 0) {
                                if k == 1 && (15.0..35.0).contains(&g.lat.to_degrees()) {
                                    let side = usize::from(g.lon.to_degrees() > 12.0 * g.lat.sin());
                                    coast_wind[side].add(dot3(winds[i], g.north), a);
                                    coast_flow[side].add(f64::from(velocity[i][1]), a);
                                    coast_t[side].add(t[i], a);
                                }
                                heat[k].add(flow.convergence(i, &edges[i], t, areas[i]).abs(), a);
                            }
                        } else if k == 1 {
                            let u = first[m][i];
                            let v = wind[m][i];
                            let belt_lat = circulation_latitude(
                                g.lat.to_degrees(),
                                interpolate_itcz(&itcz[m], g.lon),
                            );
                            let near = (belt_lat.abs() - rot.phi_h_deg).abs() < 8.;
                            if norm(u) > 1.0 && norm(v) > 1.0 {
                                opposite[usize::from(near)].add(f64::from(dot3(u, v) < 0.0), a);
                                let point = march_upwind(g.pos, v, 500_000., radius);
                                let up = grid.cell_at(point) as usize;
                                if ocean[up] != 0 {
                                    let frozen = f64::from(pack[up]);
                                    fetch[0].add((t[up] - t[i]).abs(), a * (1.0 - frozen));
                                    fetch[1].add((t[up] - t[i]).abs(), a * frozen);
                                }
                            }
                        }
                    }
                }
            }
            println!(
                "{name} opposing outside/edge % {:.3?}, ice % {:.2?}, coastal |Q| {:.2?}, open/ice |dT| {:.2?}",
                opposite.map(|x|x.value()*100.0), cover.map(|x|x.value()*100.0),
                heat.map(Mean::value), fetch.map(Mean::value)
            );
            println!(
                "{name} ice volume {volume_km3:.0} km3, ice rms pp {:.2}, northern west/east coast northward wind {:.2?} current {:.4?} T {:.2?}",
                ice_error.value().sqrt()*100., coast_wind.map(Mean::value),
                coast_flow.map(Mean::value), coast_t.map(Mean::value)
            );
            if limit != PUBLISHED_SPINUP_LIMIT {
                continue;
            }
            let stationary = vec![[0.0; 2]; MONTHS * n];
            for (eddy_scale, still) in [(0.5, false), (1., false), (1.5, false), (1., true)] {
                let rain = precipitate(
                    &PrecipIn {
                        planet: &planet,
                        grid: &grid,
                        geo: &geo,
                        land: &land,
                        temperature: &spin.temperature,
                        thickness_m: &spin.thickness_m,
                        insolation: &insolation,
                        wind: &wind,
                        current: if still {
                            &stationary
                        } else {
                            &spin.ocean_current_ms
                        },
                        itcz: &itcz,
                        phi_h_deg: rot.phi_h_deg,
                        phi_f_deg: rot.phi_f_deg,
                        warmup_months: PUBLISHED_MOISTURE_WARMUP_MONTHS,
                        eddy_scale,
                    },
                    &|| false,
                )
                .unwrap();
                assert!(rain.iter().all(|&p| p.is_finite() && p >= 0.));
                let mut means = [Mean::default(); 5];
                for (i, g) in geo.iter().enumerate().filter(|(i, _)| ocean[*i] == 0) {
                    let p = (0..12).map(|m| f64::from(rain[m * n + i])).sum::<f64>();
                    let lat = g.lat.to_degrees().abs();
                    let x = g.lon.to_degrees() - 12.0 * g.lat.sin();
                    if (60.0..70.0).contains(&lat) {
                        means[0].add(p, g.area);
                    }
                    if (15.0..35.0).contains(&lat) {
                        let coast_m = (53.0 - x.abs()).to_radians() * radius * g.lat.cos();
                        if coast_m < 500_000.0 {
                            means[if x > 0.0 { 2 } else { 1 }].add(p, g.area);
                        }
                        if coast_m > 1_000_000.0 {
                            means[3].add(p, g.area);
                        }
                    }
                    if (lat - rot.phi_h_deg).abs() < 5.0 {
                        means[4].add(p, g.area);
                    }
                }
                println!(
                    "{name} eddy {eddy_scale} still {still}, rain polar/west/east/interior/edge {:.1?}",
                    means.map(Mean::value)
                );
            }
        }
    }
}

#[test]
fn evaporation_tracks_relative_wind_only_on_exposed_water() {
    let grid = CubeSphere::new(16, 6.371e6).unwrap();
    let place = &build_geo(&grid)[grid.id(4, 7, 10) as usize];
    let ctx = MoistureCtx {
        sea: PlanetSettings::default().ocean_properties(),
        air: PlanetSettings::default().atmosphere(grid.radius_m),
        grid: &grid,
        itcz: &[0.; LON_BINS],
        phi_h_deg: 30.,
        phi_f_deg: 60.,
        precip_scale: 1.,
        eddy_scale: 1.,
    };
    let water = CoarseLand {
        land_frac: 0.,
        elev_min: 0.,
        cooling_k: 0.,
        ocean_heat: 0.,
        air_heat: 0.,
        elev_barrier: 0.,
        max_ice_m: 1000.,
    };
    let prep = |land_frac, ice, current| {
        moisture_cell(
            &ctx,
            place,
            &CoarseLand { land_frac, ..water },
            25.,
            250.,
            250.,
            place.north.map(|x| 4. * x),
            [0., current],
            ice,
        )
        .1
    };
    let still = prep(0., 0., 0.);
    assert!(
        (still.ocean_factor * still.w_sat - EVAP_MM_PER_6H * ctx.sea.water_activity).abs() < 1e-12
    );
    let light = MoistureCtx {
        air: PlanetSettings {
            mean_density_kg_m3: 2757,
            ..PlanetSettings::default()
        }
        .atmosphere(grid.radius_m),
        ..ctx
    };
    let (_, deep) = moisture_cell(
        &light,
        place,
        &water,
        25.,
        250.,
        250.,
        place.north.map(|x| 4. * x),
        [0.; 2],
        0.,
    );
    assert_eq!(deep.w_sat, 2. * still.w_sat);
    assert!(
        (deep.ocean_factor * deep.w_sat - EVAP_MM_PER_6H * ctx.sea.water_activity).abs() < 1e-12
    );
    let thin = PlanetSettings {
        surface_pressure_pa: 20_000,
        ..PlanetSettings::default()
    }
    .atmosphere(grid.radius_m);
    assert_eq!(
        saturation_mm(thin, 25.) * ctx.sea.water_activity,
        still.w_sat
    );
    let thin_ctx = MoistureCtx { air: thin, ..ctx };
    let hot = |salt| {
        let sea = PlanetSettings {
            ocean_salinity_mg_kg: salt,
            ..Default::default()
        }
        .ocean_properties();
        let high = CoarseLand {
            land_frac: 0.5,
            elev_barrier: 3000.,
            ..water
        };
        moisture_cell(
            &MoistureCtx { sea, ..thin_ctx },
            place,
            &high,
            130.,
            300.,
            300.,
            [0.; 3],
            [0.; 2],
            0.,
        )
        .1
    };
    let fresh = hot(0);
    let brine = hot(42000);
    assert_eq!(fresh.w_sat, 0.1 * thin.column_mass_kg_m2(0.));
    assert_eq!(brine.w_sat, fresh.w_sat);
    assert_eq!(brine.rain_threshold, fresh.rain_threshold);
    assert!(brine.rain_threshold <= 0.1 * thin.column_mass_kg_m2(3000.));
    assert!(prep(0., 0., 1.).ocean_factor < still.ocean_factor);
    assert!(prep(0., 0., -1.).ocean_factor > still.ocean_factor);
    assert_eq!(prep(0.5, 0.5, 0.).ocean_factor, 0.25 * still.ocean_factor);
    assert_eq!(prep(0., 1., -1.).ocean_factor, 0.);
    assert_eq!(prep(1., 0., -1.).ocean_factor, 0.);
    let (after, rain, _) = column_step(&still, still.w_sat, 0.);
    assert!((after + rain - still.w_sat).abs() < 1e-12);
}

#[test]
fn leads_supply_moisture_at_freezing_and_exchange_cannot_exceed_the_deficit() {
    let grid = CubeSphere::new(16, 6_371_000.).unwrap();
    let g = &build_geo(&grid)[grid.id(0, 7, 9) as usize];
    let sea = CoarseLand {
        land_frac: 0.,
        elev_min: 0.,
        cooling_k: 0.,
        ocean_heat: 0.,
        air_heat: 0.,
        elev_barrier: 0.,
        max_ice_m: 500.,
    };
    let ctx = MoistureCtx {
        sea: PlanetSettings::default().ocean_properties(),
        air: PlanetSettings::default().atmosphere(grid.radius_m),
        grid: &grid,
        itcz: &[0.; LON_BINS],
        phi_h_deg: 12.,
        phi_f_deg: 51.,
        precip_scale: 4.,
        eddy_scale: 1.,
    };
    for land_frac in [0., 1.] {
        let dry = CoarseLand {
            land_frac,
            max_ice_m: 0.,
            ..sea
        };
        let (_, cell) = moisture_cell(&ctx, g, &dry, 30., 300., 300., [0.; 3], [0.; 2], 0.);
        assert_eq!(column_step(&cell, 0., 0.), (0., 0., 0.));
        let (stored, rain, _) = column_step(&cell, 0., 0.5);
        assert!(stored + rain <= 0.65 * 0.5 * land_frac);
    }
    for t in [-50., ctx.sea.freezing_c, 30., 80., 1200.] {
        let (_, cell) = moisture_cell(
            &ctx,
            g,
            &sea,
            t,
            300.,
            300.,
            g.east.map(|x| 13. * x),
            [-3., 0.],
            0.75,
        );
        assert_eq!(
            cell.w_sat,
            (ctx.sea.water_activity * saturation_mm(ctx.air, t.max(ctx.sea.freezing_c)))
                .min(0.1 * ctx.air.column_mass_kg_m2(0.))
        );
        assert!(cell.w_sat.is_finite());
        let factor = 0.25;
        assert_eq!(cell.ocean_factor, factor);
        for frac in [0., 0.5, 1., 1.5] {
            let initial = cell.w_sat * frac;
            let (stored, rain, evap) = column_step(&cell, initial, 0.);
            let supplied = stored + rain - initial;
            assert!((supplied - evap).abs() < 1e-9);
            let energy_limit = 0.25 * 300. * 0.72 * STEP_SECONDS / VAPORIZATION_J_KG;
            let expected = (factor * (cell.w_sat - initial).max(0.)).min(energy_limit);
            assert!((supplied - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn cold_air_cannot_drive_liquid_heat_transport_below_freezing() {
    let freezing_c = PlanetSettings::default().ocean_properties().freezing_c;
    for air in [-90., -15., freezing_c] {
        assert_eq!(liquid_heat(air - freezing_c, 0., 0.1), 0.);
        // Advected heat remains available to the mixing step even if
        // the overlying atmosphere is still much colder than the lead.
        assert_eq!(liquid_heat(air - freezing_c, 20., 0.1), 2.);
    }
    assert_eq!(liquid_heat(5., -10., 0.1), 4.);
}

#[test]
fn downscaled_rain_uses_the_same_chart_at_cell_centres_and_seams() {
    let coarse = CubeSphere::new(16, 2.0e6).unwrap();
    let field: Vec<_> = (0..coarse.cell_count())
        .map(|i| ((i * 79) % 211) as f32)
        .collect();
    for n in [16, 32, 64] {
        let fine = CubeSphere::new(n, coarse.radius_m).unwrap();
        for i in 0..fine.cell_count() {
            let direct = climate_stencil(&fine, &coarse, i).sample(&field);
            let (face, x, y) = coarse.face_coords(fine.position(i as u32));
            let spherical = coarse.chart_stencil(face, x, y).sample(&field);
            assert!((direct - spherical).abs() < 1e-9, "cell {i} at n={n}");
            if n == coarse.n {
                assert_eq!(direct, f64::from(field[i]));
            }
        }
    }
}
