use crate::grid::{CubeSphere, NONE};
use crate::hydrology::{self, LakeKind, RiverEnd};
use crate::routing::{route, BasinBalance, CarveStats, DomainIndex, OutletInputs, RoutingScratch};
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

/// One pit with a 300 m spill. A high rim separates the channel from
/// the surrounding ocean. The shallow slope gives all four cells one root.
fn synthetic_basin(floor: f32) -> (CubeSphere, Vec<f32>, Vec<u8>) {
    let (grid, mut h, _, _) = bowl();
    let mut domain = vec![0; grid.cell_count()];
    for c in 0..grid.cell_count() {
        if h[c] < 800.0 && h[c] > 0.0 {
            domain[c] = 1;
            for nb in grid.neighbors(c as u32) {
                if nb != NONE && h[nb as usize] == 800.0 {
                    domain[nb as usize] = 1;
                }
            }
        }
    }
    for (j, c) in basin_cells(&grid).into_iter().enumerate() {
        h[c as usize] = floor + j as f32;
    }
    for (z, &land) in h.iter_mut().zip(&domain) {
        if land == 0 {
            *z = 0.0;
        }
    }
    (grid, h, domain)
}

fn carve(
    grid: &CubeSphere,
    h: &mut [f32],
    domain: &[u8],
    field: &ClimateSummary,
    uplift: &[f32],
    glaciated: &[u8],
) -> CarveStats {
    let index = DomainIndex::active(grid, domain);
    let slots = index.cells();
    let elev: Vec<_> = slots.iter().map(|&c| h[c as usize]).collect();
    let ice: Vec<_> = slots.iter().map(|&c| glaciated[c as usize]).collect();
    let (runoff, loss) = water_rates(field);
    let runoff: Vec<_> = slots.iter().map(|&c| runoff[c as usize]).collect();
    let loss: Vec<_> = slots.iter().map(|&c| loss[c as usize]).collect();
    let balance: Vec<_> = slots
        .iter()
        .map(|&c| field.ice_balance_mm[c as usize] / 1000.0)
        .collect();
    RoutingScratch::with_index(&index)
        .carve_overflow_outlets(
            grid,
            &index,
            h,
            OutletInputs {
                elev: &elev,
                domain,
                uplift,
                glaciated: &ice,
                balance: BasinBalance {
                    runoff_m_yr: &runoff,
                    lake_loss_m_yr: &loss,
                    ice_m_yr: &balance,
                },
            },
            &|| false,
        )
        .unwrap()
}

fn water_rates(field: &ClimateSummary) -> (Vec<f32>, Vec<f32>) {
    (0..field.runoff_mm.len())
        .map(|i| {
            let runoff = field.runoff_mm[i];
            let loss = crate::water::lake_loss_mm(
                runoff,
                field.p_annual_mm[i],
                field.pet_annual_mm[i],
                field.ice_balance_mm[i],
            );
            (runoff / 1000.0, (loss / 1000.0) as f32)
        })
        .unzip()
}

fn basin_cells(grid: &CubeSphere) -> [u32; 4] {
    [
        grid.id(0, 4, 0),
        grid.id(0, 4, 1),
        grid.id(0, 5, 0),
        grid.id(0, 5, 1),
    ]
}

fn check_outlet(
    grid: &CubeSphere,
    h: &[f32],
    domain: &[u8],
    field: &ClimateSummary,
    pit: u32,
    expected: f64,
) -> crate::Hydrology {
    let n = grid.cell_count();
    let (runoff, loss) = water_rates(field);
    let mut scratch = RoutingScratch::new(n);
    let ice: Vec<_> = field.ice_balance_mm.iter().map(|v| v / 1000.0).collect();
    let routed = route(
        grid,
        h,
        domain,
        None,
        &mut scratch,
        Some(&BasinBalance {
            runoff_m_yr: &runoff,
            lake_loss_m_yr: &loss,
            ice_m_yr: &ice,
        }),
    );
    let closed = expected == 0.0;
    assert_eq!(routed.closed_pits.contains(&pit), closed);
    let mut cut = h.to_vec();
    let stats = carve(grid, &mut cut, domain, field, &vec![0.0; n], &vec![0; n]);
    assert_eq!(stats.kept_arid, routed.closed_basins);
    assert_eq!(cut[pit as usize] == h[pit as usize], closed);
    let ocean: Vec<_> = domain.iter().map(|&v| 1 - v).collect();
    let hydro = settle(grid, h, &ocean, field);
    let lake = hydro.lakes.iter().find(|l| l.minimum_cell == pit).unwrap();
    assert!(
        (lake.outflow_m3 - expected).abs() <= 1e-10 * expected.max(1.0),
        "{lake:?} expected {expected}"
    );
    assert_eq!(lake.kind == LakeKind::Fresh, !closed);
    let (land, sea, lost) = balance(grid, &ocean, &field.runoff_mm, &hydro, YEAR);
    assert!((land - sea - lost).abs() <= land * 1e-10);
    hydro
}

#[test]
fn routed_glacier_melt_can_open_a_lake_only_up_to_the_ice_supply() {
    let (grid, mut h, domain) = synthetic_basin(50.);
    let [pit, side_a, source, side_b] = basin_cells(&grid);
    // A single channel carries ice from the source to the warm pit.
    h[side_a as usize] = 800.;
    h[side_b as usize] = 800.;
    let mut field = climate(grid.cell_count(), 0., 0., 0.);
    field.p_annual_mm[source as usize] = 500.;
    field.ice_balance_mm[source as usize] = 500.;
    let supply = 0.5 * grid.area_m2(source);
    let area = grid.area_m2(pit);
    for (ablation_mm, pet_mm) in [(100., 50.), (2000., 50.), (2000., 1000.)] {
        field.ice_balance_mm[pit as usize] = -ablation_mm;
        field.pet_annual_mm[pit as usize] = pet_mm;
        let melt = supply.min(f64::from(ablation_mm) * area / 1000.);
        let spill = (melt - f64::from(pet_mm) * area / 1000.).max(0.);
        let hydro = check_outlet(&grid, &h, &domain, &field, pit, spill);
        assert!((hydro.glacier_melt_m3 - melt).abs() < melt * 1e-10);
        assert!((hydro.lakes[0].inflow_m3 - melt).abs() < melt * 1e-10);
    }
}

#[test]
fn same_spill_budget_weights_unequal_cells_and_ignores_dry_slopes() {
    let (grid, h, domain) = synthetic_basin(50.0);
    let cells = basin_cells(&grid);
    let mut by_area = cells;
    by_area.sort_by(|&a, &b| grid.area_m2(a).total_cmp(&grid.area_m2(b)));
    let [small, _, _, large] = by_area;
    let difference = grid.area_m2(large) - grid.area_m2(small);
    assert!(difference > 0.0);
    // Arid uplands do not consume lake water. On the floor the four
    // unweighted net depths always sum to zero, even after swapping rain.
    for sign in [0.0, 1.0, -1.0] {
        let mut field = climate(grid.cell_count(), 0.0, 0.0, 50_000.0);
        for c in cells {
            let i = c as usize;
            field.runoff_mm[i] = 1000.0;
            field.p_annual_mm[i] = 1500.0;
            field.pet_annual_mm[i] = 1500.0;
        }
        field.pet_annual_mm[large as usize] -= 500.0 * sign;
        field.pet_annual_mm[small as usize] += 500.0 * sign;
        let hydro = check_outlet(
            &grid,
            &h,
            &domain,
            &field,
            cells[0],
            if sign > 0.0 { 0.5 * difference } else { 0.0 },
        );
        if sign == 0.0 {
            assert_eq!(hydro.lakes[0].level_m, 300.0);
            assert_eq!(hydro.lakes[0].evaporated_m3, hydro.lakes[0].inflow_m3);
        }
    }
}

#[test]
fn flat_basin_stays_at_the_sill_within_input_precision() {
    let (grid, mut h, domain) = synthetic_basin(50.0);
    let cells = basin_cells(&grid);
    for cell in cells {
        h[cell as usize] = 50.0;
    }
    let ocean: Vec<_> = domain.iter().map(|&v| 1 - v).collect();
    for pet in [1000.0_f32.next_down(), 1000.0, 1000.0_f32.next_up()] {
        let mut field = climate(grid.cell_count(), 0.0, 0.0, 0.0);
        for c in cells {
            field.runoff_mm[c as usize] = 1000.0;
            field.p_annual_mm[c as usize] = 1000.0;
            field.pet_annual_mm[c as usize] = pet;
        }
        let hydro = settle(&grid, &h, &ocean, &field);
        assert_eq!(hydro.lakes.len(), 1);
        let lake = &hydro.lakes[0];
        assert_eq!(lake.kind, LakeKind::Saline);
        assert_eq!(lake.level_m, 300.0);
        assert_eq!(lake.outflow_m3, 0.0);
    }
}

#[test]
fn tied_shoreline_uses_only_the_remaining_water_at_local_loss_rates() {
    let (grid, mut h, ocean, _) = bowl();
    let [a, b, c, d] = basin_cells(&grid);
    h[c as usize] = h[b as usize];
    let mut field = climate(grid.cell_count(), 0.0, 0.0, 0.0);
    field.runoff_mm[a as usize] = 1000.0;
    field.p_annual_mm[a as usize] = 1250.0;
    field.pet_annual_mm[a as usize] = 750.0;
    field.pet_annual_mm[b as usize] = 1000.0;
    field.pet_annual_mm[c as usize] = 2000.0;
    // The floor supplies half a metre of water to the 70 m shoreline.
    // A hotter slope above that line cannot consume any of it.
    let floor = grid.area_m2(a);
    let fraction = 0.5 * floor / (grid.area_m2(b) + 2.0 * grid.area_m2(c));
    let area = floor + fraction * (grid.area_m2(b) + grid.area_m2(c));
    for upland_pet in [0.0, 50_000.0] {
        field.pet_annual_mm[d as usize] = upland_pet;
        let hydro = settle(&grid, &h, &ocean, &field);
        let lake = &hydro.lakes[0];
        assert_eq!(lake.kind, LakeKind::Saline);
        assert_eq!(lake.level_m, 70.0);
        assert!((lake.area_m2 - area).abs() < 1e-12 * area);
        assert_eq!(lake.volume_m3, 30.0 * floor);
        assert_eq!(lake.evaporated_m3, floor);
        assert_eq!(lake.outflow_m3, 0.0);
        assert_eq!(hydro.lake_id[a as usize], lake.id);
        for cell in [b, c, d] {
            assert_eq!(hydro.lake_id[cell as usize], NONE);
        }
    }
}

#[test]
fn upstream_lake_supplies_only_its_surplus_to_the_lower_basin() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut h = vec![0.0; n];
    let mut domain = vec![0; n];
    let id = |x| grid.id(0, x, 8);
    for x in 1..=7 {
        for y in 7..=9 {
            let c = grid.id(0, x, y) as usize;
            domain[c] = 1;
            h[c] = 900.0;
        }
    }
    for (x, z) in [40.0, 80.0, 120.0, 20.0, 300.0, 160.0]
        .into_iter()
        .enumerate()
    {
        h[id(x as u32 + 1) as usize] = z;
    }
    let upper = id(6);
    let lower = id(4);
    for pet in [200.0, 800.0] {
        let mut field = climate(n, 0.0, 0.0, 0.0);
        field.runoff_mm[upper as usize] = 1000.0;
        field.p_annual_mm[upper as usize] = 1250.0;
        field.pet_annual_mm[upper as usize] = 750.0;
        field.pet_annual_mm[lower as usize] = pet;
        let mut cut = h.clone();
        let stats = carve(&grid, &mut cut, &domain, &field, &vec![0.0; n], &vec![0; n]);
        assert_eq!(stats.carved, if pet == 200.0 { 2 } else { 1 });
        assert!(cut[id(5) as usize] < cut[upper as usize]);
        assert!(cut[id(5) as usize] > cut[lower as usize]);
        let surplus = 0.5 * grid.area_m2(upper);
        let expected = (surplus - f64::from(pet) / 1000.0 * grid.area_m2(lower)).max(0.0);
        assert_eq!(expected > 0.0, pet == 200.0);
        let hydro = check_outlet(&grid, &h, &domain, &field, lower, expected);
        assert_eq!(hydro.lakes.len(), 2);
        let parent = hydro
            .lakes
            .iter()
            .find(|l| l.minimum_cell == lower)
            .unwrap();
        assert_eq!(parent.inflow_m3, surplus);
        assert!((hydro.discharge_m3s[id(3) as usize] * YEAR - expected).abs() < 0.001);
    }
}

#[test]
fn outlet_without_a_lower_endpoint_leaves_the_bed_and_rim_intact() {
    let (grid, mut h, domain) = synthetic_basin(0.25);
    // The proposed cut ends below the sea surface. A deep ocean floor
    // cannot supply the extra fall required by the outlet.
    for (height, &land) in h.iter_mut().zip(&domain) {
        if land == 0 {
            *height = -4000.0;
        }
    }
    let n = grid.cell_count();
    let field = climate(n, 1000.0, 1500.0, 750.0);
    let before = h.clone();
    let stats = carve(&grid, &mut h, &domain, &field, &vec![0.0; n], &vec![0; n]);
    assert_eq!(stats.carved, 0);
    assert_eq!(h, before);
    let ocean: Vec<_> = domain.iter().map(|&v| 1 - v).collect();
    assert!(settle(&grid, &h, &ocean, &field).lakes[0].outflow_m3 > 0.0);
}

fn assert_flow_paths(grid: &CubeSphere, h: &[f32], ocean: &[u8], hydro: &crate::Hydrology) {
    let mut seen = vec![false; grid.cell_count()];
    for &c in &hydro.pop_order {
        let i = c as usize;
        assert!(!seen[i]);
        let r = hydro.receiver[i];
        if r != c {
            assert!(grid.neighbors(c).contains(&r));
            assert!(seen[r as usize]);
            if ocean[i] == 0 && hydro.lake_id[i] == NONE && hydro.discharge_m3s[i] > 0.0 {
                assert!(h[r as usize] <= h[i] + 0.001, "uphill {c} -> {r}");
            }
        }
        seen[i] = true;
    }
    assert!(seen.iter().zip(ocean).all(|(&seen, &sea)| seen || sea != 0));

    // A dry saddle cannot join disconnected areas under one lake ID.
    seen.fill(false);
    let mut stack = Vec::new();
    for lake in &hydro.lakes {
        assert_eq!(hydro.lake_id[lake.minimum_cell as usize], lake.id);
        stack.push(lake.minimum_cell);
        seen[lake.minimum_cell as usize] = true;
        while let Some(c) = stack.pop() {
            for nb in grid.neighbors(c) {
                if nb != NONE && !seen[nb as usize] && hydro.lake_id[nb as usize] == lake.id {
                    seen[nb as usize] = true;
                    stack.push(nb);
                }
            }
        }
    }
    assert!(hydro
        .lake_id
        .iter()
        .zip(seen)
        .all(|(&id, visited)| id == NONE || visited));
}

// The inner saddle can be reached long before the combined lake can
// reach the outer sill. Local runoff must stay on its side until then.
#[test]
fn inner_saddle_transfers_only_surplus_and_outer_sill_counts_both_beds() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let id = |x| grid.id(0, x, 8);
    let mut h = vec![0.0; n];
    let mut domain = vec![0; n];
    for x in 1..=8 {
        for y in 7..=9 {
            let c = grid.id(0, x, y) as usize;
            h[c] = 900.0;
            domain[c] = 1;
        }
    }
    for (x, z) in [40.0, 80.0, 300.0, 20.0, 140.0, 50.0, 40.0]
        .into_iter()
        .enumerate()
    {
        h[id(x as u32 + 1) as usize] = z;
    }
    let ocean: Vec<_> = domain.iter().map(|&v| 1 - v).collect();
    let left = id(4);
    let right = id(7);
    let saddle = id(5);
    for (wet, dry) in [(left, right), (right, left)] {
        let mut field = climate(n, 0.0, 0.0, 0.0);
        field.runoff_mm[wet as usize] = 1000.0;
        field.p_annual_mm[wet as usize] = 1250.0;
        field.pet_annual_mm[wet as usize] = 750.0;
        field.pet_annual_mm[dry as usize] = 3000.0;
        let hydro = settle(&grid, &h, &ocean, &field);
        assert_flow_paths(&grid, &h, &ocean, &hydro);
        let donor = hydro.lakes.iter().find(|l| l.minimum_cell == wet).unwrap();
        let recipient = hydro.lakes.iter().find(|l| l.minimum_cell == dry).unwrap();
        let excess = 0.5 * grid.area_m2(wet);
        assert_eq!(donor.spill_cell, saddle);
        assert_eq!(donor.level_m, 140.0);
        assert_eq!(donor.outflow_m3, excess);
        assert_eq!(recipient.inflow_m3, excess);
        assert_eq!(recipient.kind, LakeKind::SaltFlat);
        assert_eq!(hydro.discharge_m3s[id(3) as usize], 0.0);
        let mut cut = h.clone();
        let stats = carve(&grid, &mut cut, &domain, &field, &vec![0.0; n], &vec![0; n]);
        assert_eq!(stats.carved, 0);
        assert_eq!(cut, h);
        // The saddle itself is underwater at the outer sill.
        field.pet_annual_mm[dry as usize] = 0.0;
        field.pet_annual_mm[saddle as usize] = 200.0;
        let expected = excess - 0.2 * grid.area_m2(saddle);
        let full = check_outlet(&grid, &h, &domain, &field, left, expected);
        assert_eq!(full.lakes.len(), 1);
        assert_eq!(full.lakes[0].level_m, 300.0);
    }
}

#[test]
fn separate_bowls_at_the_same_spill_do_not_share_runoff() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let mut h = vec![800.0; n];
    let mut ocean = vec![0; n];
    let mouth = grid.id(0, 0, 8);
    ocean[mouth as usize] = 1;
    h[mouth as usize] = 0.0;
    let spill = grid.id(0, 1, 8);
    h[spill as usize] = 300.0;
    let wet = grid.id(0, 2, 7);
    let dry = grid.id(0, 2, 9);
    h[wet as usize] = 50.0;
    h[dry as usize] = 10.0;
    let mut field = climate(n, 0.0, 0.0, 0.0);
    field.runoff_mm[wet as usize] = 1000.0;
    field.p_annual_mm[wet as usize] = 1000.0;
    field.pet_annual_mm[dry as usize] = 5000.0;
    let hydro = settle(&grid, &h, &ocean, &field);
    assert_eq!(hydro.lakes.len(), 1);
    assert_eq!(hydro.lakes[0].minimum_cell, wet);
    assert_eq!(hydro.lakes[0].outflow_m3, grid.area_m2(wet));
    assert_eq!(hydro.lake_id[dry as usize], NONE);
    assert_flow_paths(&grid, &h, &ocean, &hydro);
}

#[test]
fn three_beds_on_tied_passes_share_only_the_available_overflow() {
    let grid = CubeSphere::new(16, RADIUS).unwrap();
    let n = grid.cell_count();
    let id = |x| grid.id(0, x, 8);
    let mut h = vec![800.0; n];
    let mut ocean = vec![0; n];
    ocean[id(0) as usize] = 1;
    for (x, z) in [0.0, 300.0, 40.0, 100.0, 20.0, 100.0, 50.0]
        .into_iter()
        .enumerate()
    {
        h[id(x as u32) as usize] = z;
    }
    // One metre of loss per orbit on every flooded square metre.
    // The centre feeds both sides and partly wets the flat passes.
    let mut field = climate(n, 0.0, 0.0, 1000.0);
    let centre = id(4) as usize;
    field.runoff_mm[centre] = 3950.0;
    field.p_annual_mm[centre] = 3950.0;
    let hydro = settle(&grid, &h, &ocean, &field);
    assert_flow_paths(&grid, &h, &ocean, &hydro);
    assert_eq!(hydro.lakes.len(), 3);
    let donor = &hydro.lakes[hydro.lake_id[centre] as usize];
    let required = grid.area_m2(id(2)) + grid.area_m2(id(6));
    assert!((donor.outflow_m3 - required).abs() < 1e-10 * required);
    for lake in &hydro.lakes {
        assert_eq!(lake.level_m, 100.0);
        assert!((lake.area_m2 - lake.evaporated_m3).abs() < 1e-10 * lake.area_m2);
    }
    let (input, export, lost) = balance(&grid, &ocean, &field.runoff_mm, &hydro, YEAR);
    assert_eq!(export, 0.0);
    assert!((input - lost).abs() < 1e-10 * input);
}

#[test]
fn tied_saddles_conserve_water_without_zero_depth_fresh_lakes() {
    let grid = CubeSphere::new(8, RADIUS).unwrap();
    let n = grid.cell_count();
    // Quantized relief forces multiple saddles to meet at the same level.
    let mut x = 1043u64;
    let mut rand = || {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        (x >> 32) as u32
    };
    for trial in 0..64 {
        let mut h = vec![0.; n];
        let mut ocean = vec![1; n];
        let mut field = climate(n, 0., 0., 0.);
        for i in 0..64 {
            h[i] = if i % 8 == 0 || i % 8 == 7 || i / 8 == 0 || i / 8 == 7 {
                12.0
            } else {
                1.0 + (rand() % 5) as f32
            };
            ocean[i] = 0;
            field.runoff_mm[i] = (rand() % 3) as f32 * 50.;
            field.p_annual_mm[i] = field.runoff_mm[i];
            field.pet_annual_mm[i] = if trial < 32 {
                200.0
            } else {
                (rand() % 5) as f32 * 150.0
            };
        }
        let hydro = settle(&grid, &h, &ocean, &field);
        assert!(
            hydro
                .lakes
                .iter()
                .all(|l| l.kind == LakeKind::SaltFlat || l.volume_m3 > 0.),
            "zero-volume wet lake in terrain {trial}"
        );
        assert_flow_paths(&grid, &h, &ocean, &hydro);
        if trial < 32 {
            for lake in &hydro.lakes {
                if lake.kind != LakeKind::SaltFlat {
                    assert!(
                        (0.2 * lake.area_m2 - lake.evaporated_m3).abs() < 1e-9 * lake.inflow_m3,
                        "shoreline loss on terrain {trial}: {lake:?}"
                    );
                }
            }
        }
        let (input, output, lost) = balance(&grid, &ocean, &field.runoff_mm, &hydro, YEAR);
        assert!(
            (input - output - lost).abs() < 1e-9 * input,
            "{trial} input {input} export {output} losses {lost}"
        );
    }
}

/// A through-cut needs a surplus and no geological exemption.
#[test]
fn breach_rule_drains_overflowing_basins_only() {
    for floor in [200.0, 50.0] {
        let (grid, mut h, domain) = synthetic_basin(floor);
        let ocean: Vec<_> = domain.iter().map(|&v| 1 - v).collect();
        let n = grid.cell_count();
        let field = climate(n, 1000.0, 1500.0, 750.0);
        let uplift = vec![0.0; n];
        let ice = vec![0; n];
        for glacial in [false, true] {
            let mut shift = uplift.clone();
            let mut cover = ice.clone();
            let c = basin_cells(&grid)[0] as usize;
            if glacial {
                cover[c] = 1;
            } else {
                shift[c] = -1e-3;
            }
            let mut protected = h.clone();
            let stats = carve(&grid, &mut protected, &domain, &field, &shift, &cover);
            assert_eq!(stats.kept_glacial, u32::from(glacial));
            assert_eq!(stats.kept_subsiding, u32::from(!glacial));
            assert_eq!(stats.carved, 0);
            assert_eq!(protected, h);
            assert_eq!(settle(&grid, &protected, &ocean, &field).lakes.len(), 1);
        }
        let arid = climate(n, 5.0, 100.0, 3000.0);
        let mut dry = h.clone();
        let stats = carve(&grid, &mut dry, &domain, &arid, &uplift, &ice);
        assert_eq!(stats.kept_arid, 1);
        assert_eq!(stats.carved, 0);
        assert_eq!(dry, h);
        let hydro = settle(&grid, &dry, &ocean, &arid);
        assert_eq!(hydro.lakes.len(), 1);
        assert!(matches!(
            hydro.lakes[0].kind,
            LakeKind::Saline | LakeKind::SaltFlat
        ));

        let stats = carve(&grid, &mut h, &domain, &field, &uplift, &ice);
        assert_eq!(stats.carved, 1);
        assert!(h[basin_cells(&grid)[0] as usize] < floor);
        assert!(settle(&grid, &h, &ocean, &field).lakes.is_empty());
    }
}

fn balance(
    grid: &CubeSphere,
    ocean: &[u8],
    runoff: &[f32],
    hydro: &crate::Hydrology,
    orbit_seconds: f64,
) -> (f64, f64, f64) {
    let mut land = hydro.glacier_melt_m3;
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
    assert_eq!(dry.glacier_melt_m3, 0.0);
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
fn orbital_lake_loss_excludes_retained_snow_and_unrealized_melt() {
    use crate::water::lake_loss_mm;
    assert_eq!(lake_loss_mm(200., 1000., 500., 600.), 300.);
    assert_eq!(lake_loss_mm(600., 1000., 500., -600.), 100.);
}

#[test]
fn glacier_ablation_releases_only_delivered_ice_along_a_river() {
    let (grid, h, ocean, spill) = bowl();
    let first = grid.id(0, 2, 0);
    let second = grid.id(0, 1, 0);
    let mut field = climate(grid.cell_count(), 0., 0., 0.);
    field.ice_balance_mm[first as usize] = -100.;
    field.ice_balance_mm[second as usize] = -2000.;
    let dry = settle(&grid, &h, &ocean, &field);
    assert_eq!(dry.glacier_melt_m3, 0.);
    assert!(dry.glacier_sources_mm.is_empty());
    assert!(dry.discharge_m3s.iter().all(|&q| q == 0.));

    field.p_annual_mm[spill as usize] = 500.;
    field.ice_balance_mm[spill as usize] = 500.;
    let wet = settle(&grid, &h, &ocean, &field);
    let source = 0.5 * grid.area_m2(spill);
    let release = 0.1 * grid.area_m2(first);
    assert_eq!(wet.discharge_m3s[spill as usize], 0.);
    assert_ne!(wet.ice_cover[first as usize], 0);
    assert_eq!(wet.ice_cover[second as usize], 0);
    assert!((wet.glacier_melt_m3 - source).abs() < source * 1e-12);
    assert_eq!(
        wet.glacier_sources_mm,
        vec![
            (first, 100.),
            (
                second,
                (1000. * (source - release) / grid.area_m2(second)) as f32
            )
        ]
    );
    for (cell, volume) in [
        (first, release),
        (second, source),
        (grid.id(0, 0, 0), source),
    ] {
        assert!((wet.discharge_m3s[cell as usize] * YEAR - volume).abs() < volume * 1e-12);
    }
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
        let mut field = climate(
            grid.cell_count(),
            0.0,
            (1250.0 * years) as f32,
            (500.0 * years) as f32,
        );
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
        assert_flow_paths(&w.grid, &w.elevation_m, &w.ocean, &w.hydrology);
        assert_discharge_monotone(&w.hydrology);
        let g = settings.planet.atmosphere(radius_m).gravity_m_s2();
        for path in &w.hydrology.rivers {
            for edge in path.cells.windows(2) {
                let section = w.river_section(edge[0]).unwrap();
                let q = w.hydrology.discharge_m3s[edge[0] as usize];
                let v = section.velocity_m_s();
                assert!(v * v < g * section.mean_depth_m());
                let routed = v * (section.width_m() * section.mean_depth_m());
                assert!((routed - q).abs() <= f64::EPSILON * q);
            }
        }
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
    let wet = climate_runoff(&wet_mm, 6000.0, 2000.0);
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
    let low = climate_runoff(&low_mm, 500.0, 1000.0);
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
    // Each square metre of open water costs one extra m³ per orbit.
    assert!((lake.area_m2 - lake.inflow_m3).abs() <= 1e-12 * lake.inflow_m3);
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
    let wet = climate_runoff(&wet_mm, 6000.0, 2000.0);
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
    let low = climate_runoff(&low_mm, 500.0, 1000.0);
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
