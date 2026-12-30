//! Streamlines in global pixel coordinates. Project the local east/north
//! tangent at every midpoint, including when crossing a cube face. Nothing
//! here advances time or feeds back into the physical surface.
use crate::projection::AtlasProjection;
use rayon::prelude::*;

pub(crate) type Point = [f64; 2];

#[derive(Clone, Copy)]
pub(crate) enum Field {
    Wind,
    Current,
}

impl Field {
    fn limits(self) -> (f64, f64) {
        match self {
            Self::Wind => (0.1, 6.),
            Self::Current => (0.001, 0.05),
        }
    }

    // Width in tenths of a pixel. Quantize to share styles and coalesce
    // adjacent segments. Repeated pulses taper towards the flow direction.
    fn width(self, speed: f64, distance: f64) -> u8 {
        let t = speed / (speed + self.limits().1);
        let base = 8 + 2 * (8. * t).round() as u8;
        match (distance + 6.).rem_euclid(40.) as u8 {
            0..=1 => 48,
            2..=3 => 36,
            4..=5 => 24,
            6..=7 => 12,
            8..=9 => 6,
            _ => base,
        }
    }
}

#[derive(Clone, Copy)]
struct Tangent {
    unit: Point,
    speed: f64,
}

fn translate(p: Point, v: Point, distance: f64) -> Point {
    [p[0] + distance * v[0], p[1] + distance * v[1]]
}

fn aligned(a: Point, b: Point) -> bool {
    a[0] * b[0] + a[1] * b[1] > 0.94
}

/// `window` is an unwrapped projected rectangle. Callers clip only after
/// tracing. The bounded halo and fixed seed phases make each tile local.
/// The sample callback receives longitude and latitude in radians.
pub(crate) fn trace<Check: FnMut(Point, Point, f64) -> bool>(
    projection: AtlasProjection,
    world: f64,
    window: [f64; 4],
    field: Field,
    velocity: impl Fn(f64, f64) -> Option<Point> + Sync,
    clearance: impl Fn() -> Check + Sync,
    mut emit: impl FnMut(&[Point], u8),
) {
    use std::f64::consts::TAU;
    const REACH: f64 = 52.;
    const HALO: f64 = REACH + 24.;
    let [left, top, right, bottom] = window;
    let height = if projection == AtlasProjection::WebMercator {
        world
    } else {
        world / 2.
    };
    let sample = |[x, y]: Point| {
        if y <= 0. || y >= height {
            return None;
        }
        let lat = projection.latitude(y, world);
        let [east, north] = velocity((x.rem_euclid(world) / world - 0.5) * TAU, lat)?;
        let speed = east.hypot(north);
        if !speed.is_finite() || speed < field.limits().0 {
            return None;
        }
        let dy = -north * projection.north_scale(lat);
        let length = east.hypot(dy);
        if length > 1e-12 {
            Some(Tangent {
                unit: [east / length, dy / length],
                speed,
            })
        } else {
            None
        }
    };
    // Half a climate cell at overview, at most two screen pixels at
    // closer zooms. Stop on sharp turns instead of bridging a stagnation.
    let step = (world / 512.).clamp(0.5, 2.);
    let count = (REACH / step).floor() as usize;
    let rows = ((top - HALO) / 32.).floor() as i64..((bottom + HALO) / 32.).ceil() as i64;
    let cols = ((left - HALO) / 64.).floor() as i64..((right + HALO) / 64.).ceil() as i64;
    // Give earlier seeds priority near converging lines. Occupy the raw
    // paths, even if hidden, so visibility never depends on a chain of
    // neighbours outside the halo. Index the same 4 px cells across tiles.
    let x0 = (left / 4.).floor() as i64 - 7;
    let y0 = (top / 4.).floor() as i64 - 7;
    let stride = ((right / 4.).ceil() as i64 - x0 + 7) as usize;
    let rows_high = ((bottom / 4.).ceil() as i64 - y0 + 7) as usize;
    let mut occupied = vec![false; stride * rows_high];
    let slot = |[x, y]: Point| {
        let i = (x / 4.).floor() as i64 - x0;
        let j = (y / 4.).floor() as i64 - y0;
        (i > 0 && i < stride as i64 - 1 && j > 0 && j < rows_high as i64 - 1)
            .then(|| j as usize * stride + i as usize)
    };
    let integrate = |seed: Point| {
        let start = sample(seed)?;
        let mut clear = clearance();
        let mut points = Vec::with_capacity(2 * count + 1);
        let mut widths = Vec::with_capacity(2 * count);
        points.push(seed);
        for sign in [-1., 1.] {
            let mut p = seed;
            let mut tangent = start;
            let delta = sign * step;
            for i in 0..count {
                // No continuation can get back to the visible area or its
                // spacing neighbours with the remaining length.
                let remaining = HALO - i as f64 * step;
                if p[0] < left - remaining
                    || p[0] > right + remaining
                    || p[1] < top - remaining
                    || p[1] > bottom + remaining
                {
                    break;
                }
                let Some(mid) = sample(translate(p, tangent.unit, delta / 2.)) else {
                    break;
                };
                if !aligned(tangent.unit, mid.unit) {
                    break;
                }
                let q = translate(p, mid.unit, delta);
                let Some(end) = sample(q) else { break };
                if !aligned(mid.unit, end.unit) {
                    break;
                }
                let width = field.width(mid.speed, (i as f64 + 0.5) * delta);
                if !clear(p, q, f64::from(width) / 20.) {
                    break;
                }
                // A returning branch must not wind over the other
                // branch, or trace the same closed loop twice.
                if i > 3 && (q[0] - seed[0]).hypot(q[1] - seed[1]) <= step
                    || sign > 0.
                        && points.len() > i + 2
                        && (q[0] - points[0][0]).hypot(q[1] - points[0][1]) < step
                {
                    break;
                }
                points.push(q);
                widths.push(width);
                p = q;
                tangent = end;
            }
            if sign < 0. {
                points.reverse();
                widths.reverse();
            }
        }
        Some((points, widths))
    };
    // Only ocean tiles pay for the detailed coastline and ice masks.
    // Evaluate those seeds in parallel, then thin and emit in the same
    // order regardless of the thread count. Stream large raster views.
    let mut seeds = Vec::new();
    for row in rows {
        for col in cols.clone() {
            // A staggered lattice, periodic over 128 pixels in both axes.
            let shift = i64::from(matches!(field, Field::Current));
            let seed = [
                (col * 64 + 12 - shift * 8 + 16 * (row + 2 * shift).rem_euclid(4)) as f64,
                (row * 32 + 12 - shift * 8 + 16 * (col + shift).rem_euclid(2)) as f64,
            ];
            if seed[0] < left - HALO
                || seed[0] > right + HALO
                || seed[1] < top - HALO
                || seed[1] > bottom + HALO
            {
                continue;
            }
            seeds.push(seed);
        }
    }
    for batch in seeds.chunks(128) {
        let paths: Vec<_> = match field {
            Field::Current => batch.par_iter().copied().map(integrate).collect(),
            Field::Wind => batch.iter().copied().map(integrate).collect(),
        };
        for (points, mut widths) in paths.into_iter().flatten() {
            if widths.len() as f64 * step < 6. {
                continue;
            }
            for (pair, width) in points.windows(2).zip(&mut widths) {
                if pair.iter().any(|&p| slot(p).is_some_and(|k| occupied[k])) {
                    *width = 0;
                }
            }
            for &p in &points {
                if let Some(k) = slot(p) {
                    for j in [k - stride, k, k + stride] {
                        occupied[j - 1..=j + 1].fill(true);
                    }
                }
            }
            // Discard orphan marks left between two other lines. Apply
            // the length test to a continuous run, before tile clipping.
            for run in widths.split_mut(|w| *w == 0) {
                if run.len() as f64 * step < 12. {
                    run.fill(0);
                }
            }
            let mut begin = 0;
            for end in 1..=widths.len() {
                if end == widths.len() || widths[end] != widths[begin] {
                    if widths[begin] > 0 {
                        emit(&points[begin..=end], widths[begin]);
                    }
                    begin = end;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn streamlines_match_the_preview_in_both_directions() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Case {
            east_milli: f64,
            runs: Vec<[i32; 3]>,
        }
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../tests/fixtures/streamlines.json")).unwrap();
        for case in cases {
            let mut runs = Vec::new();
            trace(
                AtlasProjection::Equirectangular,
                1024.,
                [0., 0., 256., 256.],
                Field::Wind,
                |_, _| Some([case.east_milli / 1000., 0.]),
                || |_, _, _| true,
                |line, w| {
                    let [x, y] = line[0];
                    let end = line.last().unwrap()[0];
                    if y == 12. && x.min(end) >= 104. && x.max(end) <= 176. {
                        runs.push([x as i32, end as i32, i32::from(w)]);
                    }
                },
            );
            assert_eq!(runs, case.runs);
        }
        assert_eq!(Field::Current.width(0.05, 20.), 16);
    }

    #[test]
    fn streamlines_follow_a_vortex_without_winding_twice() {
        let mut length = 0.;
        // Only the seed at (60,108) falls in this annulus. Convert
        // the circular pixel tangent back into east/north components.
        trace(
            AtlasProjection::Equirectangular,
            1024.,
            [0., 0., 128., 256.],
            Field::Wind,
            |lon, lat| {
                let x = (lon / TAU + 0.5) * 1024. - 60.;
                let y = (0.25 - lat / TAU) * 1024. - 122.;
                ((13. ..15.).contains(&x.hypot(y))).then(|| [-y, -x / lat.cos()])
            },
            || |_, _, _| true,
            |line, _| {
                for pair in line.windows(2) {
                    let [x, y] = pair[0];
                    let [u, v] = pair[1];
                    assert!(((x - 60.).hypot(y - 122.) - 14.).abs() < 0.1);
                    assert!((x - 60.) * (v - y) - (y - 122.) * (u - x) > 0.);
                    length += (u - x).hypot(v - y);
                }
            },
        );
        assert!((80. ..90.).contains(&length), "length {length}");
    }

    #[test]
    fn streamlines_stop_at_a_thin_barrier_missing_flow_or_reversal() {
        for mode in 0..3 {
            let mut seen = false;
            trace(
                AtlasProjection::WebMercator,
                1024.,
                [0., 0., 256., 256.],
                Field::Current,
                |lon, _| {
                    let x = (lon / TAU + 0.5) * 1024.;
                    match mode {
                        1 if (119. ..=121.).contains(&x) => None,
                        2 if x >= 120. => Some([-0.01, 0.]),
                        _ => Some([0.01, 0.]),
                    }
                },
                || {
                    |a: Point, b: Point, _| {
                        mode != 0 || a[0].max(b[0]) < 120. || a[0].min(b[0]) > 120.
                    }
                },
                |line, _| {
                    seen = true;
                    let start = line[0][0];
                    let end = line.last().unwrap()[0];
                    assert!(start.max(end) <= 120. || start.min(end) >= 120.);
                },
            );
            assert!(seen);
        }
    }
}
