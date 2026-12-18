//! Compare erosion across material settings. Run with the release profile.
use daena_worldgen::{
    generate, generate_tectonics, prepare_surface, NoProgress, Preset, World, NONE,
};

fn percentiles(mut values: Vec<f32>) -> [f32; 3] {
    values.sort_unstable_by(f32::total_cmp);
    [10, 50, 90].map(|q| values[q * values.len() / 100])
}

fn report(world: &World) {
    let grid = &world.grid;
    let mut rock = Vec::new();
    let mut slopes = Vec::new();
    let mut heights = Vec::new();
    for (i, &height) in world.elevation_m.iter().enumerate() {
        if world.base_m[i] > 0.0 {
            rock.push(world.k_rock[i]);
        }
        if world.ocean[i] != 0 {
            continue;
        }
        heights.push(height);
        let receiver = world.receiver[i];
        if receiver == NONE || receiver == i as u32 {
            continue;
        }
        let neighbors = grid.neighbors(i as u32);
        if let Some(slot) = neighbors.iter().position(|&nb| nb == receiver) {
            let drop_m = (height - world.elevation_m[receiver as usize].max(0.0)).max(0.0);
            slopes.push(1000.0 * drop_m / grid.neighbor_distance(i as u32, slot));
        }
    }
    let [low, _, high] = percentiles(heights);
    println!(
        "n={} K {:?}, downhill m/km {:?}, p90-p10 {:.1} m, {} river segments, {} lakes",
        grid.n,
        percentiles(rock),
        percentiles(slopes),
        high - low,
        world.hydrology.rivers.len(),
        world.hydrology.lakes.len()
    );
}

fn main() {
    for preset in [Preset::Earthlike, Preset::Desert, Preset::Frozen] {
        let mut settings = preset.settings();
        settings.seed = 7;
        settings.resolution = 256;
        println!("{preset:?}");
        let world = generate(&settings, &mut NoProgress).expect("generate");
        report(&world);
        if preset == Preset::Earthlike {
            provinces(&world);
        }
    }
}

// Compare independent tectonic builds below the cap and inheritance above it.
fn provinces(world: &World) {
    let grid = &world.grid;
    let t = &world.tectonics;
    let mut settings = world.settings.clone();
    settings.resolution = grid.n / 2;
    let coarse = generate_tectonics(&settings, &mut NoProgress).unwrap();
    settings.resolution = grid.n * 2;
    let fine = prepare_surface(&settings, t, &mut NoProgress).unwrap();
    let mut by_setting = [[0.0; 5]; 5];
    let mut edges = [(0, 0, 0.0); 2];
    let mut same = 0.0;
    let mut area = 0.0;
    for (i, &id) in t.material.iter().enumerate() {
        let cell = i as u32;
        let a = grid.area_m2(cell);
        let setting = if t.crust[i] == 0 {
            0
        } else if t.uplift_m_yr[i] < 0.0 {
            1
        } else if (t.d_arc[i] - 200_000.0).abs() < 120_000.0 {
            2
        } else if t.d_edge[i] <= 800_000.0 {
            3
        } else {
            4
        };
        by_setting[setting][id as usize] += a;
        area += a;
        if coarse.material[grid.parent_id(cell) as usize] == id {
            same += a;
        }
        for nb in grid.edge_neighbors(cell) {
            if nb <= cell {
                continue;
            }
            let seam = grid.decode(cell).0 != grid.decode(nb).0;
            let (count, changed, jump) = &mut edges[usize::from(seam)];
            *count += 1;
            *changed += usize::from(id != t.material[nb as usize]);
            *jump += f64::from((t.k_rock[i] - t.k_rock[nb as usize]).abs());
        }
    }
    for (name, values) in ["oceanic", "subsiding", "arc", "margin", "interior"]
        .iter()
        .zip(by_setting)
    {
        let total = values.iter().sum::<f64>();
        if total > 0.0 {
            println!(
                "{name} {:.0} km² {:.1?} %",
                total / 1e6,
                values.map(|a| a * 100.0 / total)
            );
        }
    }
    for (kind, (count, changed, jump)) in ["within", "seam"].iter().zip(edges) {
        println!(
            "{kind} {count} edges, {:.2}% contacts, mean |ΔK| {:.4}",
            changed as f64 * 100.0 / count as f64,
            jump / count as f64
        );
    }
    let mismatches = fine
        .material
        .iter()
        .enumerate()
        .filter(|(i, id)| **id != t.material[fine.grid.parent_id(*i as u32) as usize])
        .count();
    println!(
        "128→256 agreement {:.2}% by area, 256→512 mismatches {mismatches}",
        100.0 * same / area
    );
}
