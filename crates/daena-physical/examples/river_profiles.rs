//! Release diagnostic. Arguments are preset, seed and cube face resolution.
use daena_physical::{
    engine::{generate, Settings, WorldPreset},
    planetary::PlanetaryConfiguration,
    products::RiverSection,
    NoopProgress,
};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let preset = args.next().unwrap_or_else(|| "earthlike".into());
    let seed = args.next().map_or(7, |s| s.parse().expect("integer seed"));
    let n = args
        .next()
        .map_or(256, |s| s.parse().expect("integer resolution"));
    let planet = PlanetaryConfiguration::earth_like();
    let settings = Settings::from_parts(
        seed,
        WorldPreset::parse(&preset).expect("preset"),
        n,
        planet.radius_metres,
        0,
        planet,
    );
    let t = Instant::now();
    let p = generate(settings, &mut NoopProgress).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let hydro = p.hydrology();
    let reaches = || hydro.river_sections.iter().flatten().copied();
    let count = reaches().count();
    println!(
        "{} {} {} {} {:?}",
        ms,
        p.source().len(),
        hydro.rivers.len(),
        count,
        p.hashes()
    );
    if count == 0 {
        return;
    }
    let quantiles = |metric: fn(RiverSection) -> f64| {
        let mut values: Vec<_> = reaches().map(metric).collect();
        values.sort_unstable_by(f64::total_cmp);
        [
            values[count / 2],
            values[count * 95 / 100],
            values[count - 1],
        ]
    };
    let residual = reaches()
        .map(|s| {
            let q = s.width_m() * s.mean_depth_m() * s.velocity_m_s();
            ((q - s.discharge_m3s()) / s.discharge_m3s()).abs()
        })
        .fold(0., f64::max);
    println!(
        "p50/p95/max width_m {:?} depth_m {:?} speed_m_s {:?} relative_error {residual:e}",
        quantiles(RiverSection::width_m),
        quantiles(RiverSection::mean_depth_m),
        quantiles(RiverSection::velocity_m_s)
    );
}
