use super::*;
use crate::climate::{aggregate, build_geo, HeatEdges};
use crate::PlanetSettings;

pub(super) fn fixture<T>(
    fine: &CubeSphere,
    coarse: &CubeSphere,
    depth: &[f32],
    run: impl FnOnce(Layer<'_>) -> T,
) -> T {
    let planet = PlanetSettings::default();
    let geo = build_geo(coarse);
    let ocean: Vec<_> = depth.iter().map(|&h| u8::from(h > 0.)).collect();
    let elevation: Vec<_> = depth.iter().map(|h| -h).collect();
    let relief = Relief {
        fine,
        elevation: &elevation,
        ocean: &ocean,
    };
    let land = aggregate(fine, &elevation, &ocean, coarse, &planet).unwrap();
    let edges: Vec<_> = (0..geo.len())
        .map(|i| HeatEdges::new(coarse, &geo, i))
        .collect();
    let coast = Coast::new(coarse, Some(&relief), &land, &edges, &planet);
    run(Layer::new(
        coarse,
        &coast,
        &geo,
        &relief,
        planet.rotation_hours,
    ))
}

#[test]
fn a_shelf_at_rest_stays_still_and_a_pulse_crosses_a_cube_seam() {
    let grid = CubeSphere::new(16, 6_371_000.).unwrap();
    let n = grid.cell_count();
    let depth: Vec<_> = (0..n).map(|i| if i % 5 == 0 { 3. } else { 150. }).collect();
    fixture(&grid, &grid, &depth, |mut layer| {
        let calm = vec![[0.; 3]; n];
        let ice = vec![0.; n];
        layer.advance(&calm, &ice, 86400., 1, &|| false).unwrap();
        assert!(layer
            .state
            .iter()
            .zip(&layer.cells)
            .all(|(s, c)| s.h == c.rest && s.velocity == [0.; 3]));
        let k = layer
            .coast
            .links
            .iter()
            .position(|e| grid.decode(e.a).0 != grid.decode(e.b).0)
            .unwrap();
        let edge = &layer.coast.links[k];
        let (a, b) = (edge.a as usize, edge.b as usize);
        layer.state[a].h += 0.5;
        layer.state[a].temperature = 10.;
        layer
            .moments
            .resize(layer.through.len(), Moments::default());
        let (initial, energy) = layer.totals();
        layer.advance(&calm, &ice, 600., 1, &|| false).unwrap();
        assert!(layer.through[k].volume > 0. && layer.state[b].temperature > 0.);
        assert!(dot3(layer.state[b].velocity, edge.outward_m) > 0.);
        assert_eq!(layer.through[k].heat, 10. * layer.through[k].volume);
        // In this single step the interface mean is 5 K and the
        // donor is 10 K. All excess heat is the upwind correction.
        let flux = layer.through[k];
        assert_eq!(layer.moments[k].temperature_seconds, 600. * 5.);
        assert_eq!(layer.moments[k].centred_heat, 5. * flux.volume);
        layer
            .advance(&calm, &ice, 5. * 86400., 1, &|| false)
            .unwrap();
        let (final_water, end) = layer.totals();
        assert!(end < energy && layer.budget.friction > 0.);
        assert!((final_water.volume / initial.volume - 1.).abs() < 1e-12);
        assert!((final_water.heat / initial.heat - 1.).abs() < 1e-12);
        for (s, g) in layer.state.iter().zip(layer.geo) {
            assert!(s.h > 0. && (0. ..=10.).contains(&s.temperature));
            assert!(dot3(s.velocity, g.pos).abs() < 1e-12);
        }
    });
}

#[test]
fn tracer_uses_the_donors_local_axis_and_stops_at_grounded_ice() {
    let grid = CubeSphere::new(8, 6_371_000.).unwrap();
    let n = grid.cell_count();
    let a = grid.id(0, 7, 3);
    let b = grid.edge_neighbors(a)[0];
    assert_ne!(grid.decode(a).0, grid.decode(b).0);
    for (from, to) in [(a, b), (b, a)] {
        let neighbors = grid.edge_neighbors(from);
        let side = neighbors.iter().position(|&i| i == to).unwrap();
        let behind = neighbors[(side + 2) % 4] as usize;
        for blocked in [false, true] {
            fixture(&grid, &grid, &vec![100.; n], |mut layer| {
                for s in &mut layer.state {
                    s.temperature = 4.;
                }
                let mut ice = vec![0.; n];
                if blocked {
                    ice[behind] = 1.;
                }
                layer.state[behind].temperature = 2.;
                layer.state[to as usize].temperature = 6.;
                layer.state[from as usize].h += 0.5;
                let before = layer.totals().0;
                let calm = vec![[0.; 3]; n];
                layer.advance(&calm, &ice, 600., 1, &|| false).unwrap();
                let k = layer.coast.sides[from as usize][side] as usize - 1;
                let flux = layer.through[k];
                assert_ne!(flux.volume, 0.);
                let face_t = if blocked { 4. } else { 5. };
                assert_eq!(flux.heat, flux.volume * face_t);
                layer
                    .advance(&calm, &ice, 5. * 86400., 1, &|| false)
                    .unwrap();
                assert!(layer
                    .state
                    .iter()
                    .all(|s| (2. ..=6.).contains(&s.temperature)));
                assert!((layer.totals().0.heat / before.heat - 1.).abs() < 1e-12);
            });
        }
    }
    assert_eq!(limited_face(7., 5., 1.), 4.);
    assert_eq!(limited_face(1., 5., 2.), 5.);
}

#[test]
fn a_fine_barrier_a_sill_and_grounded_ice_control_the_same_passage() {
    let grid = CubeSphere::new(8, 6_371_000.).unwrap();
    let fine = CubeSphere::new(32, grid.radius_m).unwrap();
    let (a, b) = (grid.id(0, 3, 3) as usize, grid.id(0, 4, 3) as usize);
    let mut depth = vec![0.; fine.cell_count()];
    // Two deep cells share one edge. A strip of fine land runs down
    // that edge. Remove just one pixel to open a shallow strait.
    for y in 12..16 {
        for x in 12..20 {
            if x != 15 {
                depth[fine.id(0, x, y) as usize] = 200.;
            }
        }
    }
    fixture(&fine, &grid, &depth, |layer| {
        assert!(layer.passages.is_empty())
    });
    depth[fine.id(0, 15, 13) as usize] = 2.;
    fixture(&fine, &grid, &depth, |mut layer| {
        assert_eq!(layer.passages.len(), 1);
        assert_eq!(layer.passages[0].sill, 2.);
        let n = grid.cell_count();
        let mut wind = vec![[0.; 3]; n];
        wind[a] = layer.geo[a].east.map(|x| x * 10.);
        let mut ice = vec![0.; n];
        layer.state[a].temperature = 5.;
        let initial = layer.totals().0;
        layer.advance(&wind, &ice, 86400., 1, &|| false).unwrap();
        let flux = layer.through[0];
        assert!(flux.volume > 0. && flux.heat > 0.);
        let water = layer.cells[b].area * (layer.state[b].h - layer.cells[b].rest);
        assert!((water / flux.volume - 1.).abs() < 1e-9);
        let heat = layer.cells[b].area * layer.state[b].h * layer.state[b].temperature;
        assert!((heat / flux.heat - 1.).abs() < 1e-12);
        ice[b] = 1.;
        layer.advance(&wind, &ice, 86400., 1, &|| false).unwrap();
        assert_eq!(layer.through[0].volume, 0.);
        assert_eq!(layer.through[0].heat, 0.);
        assert_eq!(layer.state[b].velocity, [0.; 3]);
        assert!(layer.budget.grounding > 0.);
        let after = layer.totals().0;
        assert!((after.volume / initial.volume - 1.).abs() < 1e-12);
        assert!((after.heat / initial.heat - 1.).abs() < 1e-12);
    });
}

#[test]
fn stress_turns_with_latitude_and_drag_dissipates_the_current_after_release() {
    let grid = CubeSphere::new(16, 6_371_000.).unwrap();
    let n = grid.cell_count();
    let open_energy = fixture(&grid, &grid, &vec![100.; n], |mut layer| {
        let wind: Vec<_> = layer.geo.iter().map(|g| g.east.map(|v| 10. * v)).collect();
        layer
            .advance(&wind, &vec![0.; n], 600., 1, &|| false)
            .unwrap();
        layer.totals().1
    });
    fixture(&grid, &grid, &vec![100.; n], |mut layer| {
        let wind: Vec<_> = layer.geo.iter().map(|g| g.east.map(|v| 10. * v)).collect();
        let mut ice = vec![0.5; n];
        layer.advance(&wind, &ice, 600., 1, &|| false).unwrap();
        let (_, energy) = layer.totals();
        assert!(energy > 0.);
        // A single step from rest with half the exposed surface gives
        // half the velocity and a quarter of the kinetic energy.
        assert!((energy / open_energy - 0.25).abs() < 1e-12);
        assert!(((layer.budget.wind_work - layer.budget.friction) / energy - 1.).abs() < 1e-12);
        for (g, s) in layer.geo.iter().zip(&layer.state) {
            assert!(dot3(s.velocity, g.east) > 0.);
            assert!(g.pos[2] * dot3(s.velocity, g.north) < 0.);
        }
        ice.fill(0.);
        layer
            .advance(&wind, &ice, 5. * 86400., 1, &|| false)
            .unwrap();
        let forced = layer.totals().1;
        layer
            .advance(&vec![[0.; 3]; n], &ice, 86400., 1, &|| false)
            .unwrap();
        let free = layer.totals().1;
        assert!(free > 0. && free < forced);
        layer
            .advance(&vec![[0.; 3]; n], &ice, 15. * 86400., 1, &|| false)
            .unwrap();
        assert!(layer.totals().1 < free);
    });
}

#[test]
fn cancellation_interrupts_a_sector_and_dry_worlds_remain_empty() {
    let grid = CubeSphere::new(8, 6_371_000.).unwrap();
    let n = grid.cell_count();
    fixture(&grid, &grid, &vec![0.; n], |mut layer| {
        layer
            .advance(&vec![[0.; 3]; n], &vec![0.; n], 86400., 1, &|| false)
            .unwrap();
        assert_eq!(layer.totals().0.volume, 0.);
        assert!(layer.through.is_empty());
    });
    fixture(&grid, &grid, &vec![100.; n], |mut layer| {
        let calls = std::cell::Cell::new(0);
        let wind: Vec<_> = layer.geo.iter().map(|g| g.east.map(|v| 10. * v)).collect();
        let result = layer.advance(&wind, &vec![0.; n], 86400., 1, &|| {
            calls.set(calls.get() + 1);
            calls.get() == 4
        });
        assert!(matches!(result, Err(WorldError::Cancelled)));
        assert_eq!(layer.budget.steps, 2);
        assert!(layer.budget.wind_work > 0.);
    });
}
