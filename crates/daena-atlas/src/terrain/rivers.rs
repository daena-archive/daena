//! Engine rivers carved into `h(p)`, on one centre-line with the vector tiles.
//!
//! Each run is the cell-centre polyline from [`river_runs`], smoothed with two
//! Chaikin passes. A hash-addressed meander in the `"meander"` domain offsets
//! that line. The raster evaluates the offset on the fly. Vector tiles sample
//! the same function.

use daena_physical::engine::{ToolSurface, TOOL_SURFACE_NONE};
use daena_physical::hydro_claim::canonical_river_id;

use daena_physical::products::RiverSection;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

use super::noise::{domain_seed, splitmix64};
use super::smoothstep;

/// Meander wavelength is `12 · w`, and never shorter than this.
const MIN_MEANDER_M: f64 = 1_000.0;
/// `|d(offset)/ds|` stays under this for a sine of wavelength `λ`.
const MEANDER_SLOPE_LIMIT: f64 = 0.8;
/// Second-octave weight. The sum is normalised so `|offset| ≤ A`.
const MEANDER_OCTAVE_2: f64 = 0.5;
const MEANDER_OCTAVE_2_MIX: u64 = 0xD1B5_4A32_D192_ED03;
/// Box radius for the along-run slope, in cells.
const SLOPE_SMOOTH_CELLS: f64 = 2.0;
/// Plains meander below this rise/run; mountains are straight above the top.
const FLAT_SLOPE_LO: f64 = 0.002;
const FLAT_SLOPE_HI: f64 = 0.02;
/// Bed stays at least this far above sea level, except the ocean-mouth ramp.
const BED_ABOVE_SEA_M: f64 = 1.0;
/// Detail factor `k` in `canonical − k · amplitude`.
///
/// On the n=64 fixture the 1st percentile of `(uncarved − canonical) / amplitude`
/// is −0.3509 at ground 1 m. The minimum of 13_816 land samples is −0.8528. Valley shoulders still reach about
/// −1.10, so `k` sits above that excursion.
const BED_DETAIL_K: f64 = 1.20;
/// Coarse vector pieces hold about this many samples, so a tile span stays local.
const EXPORT_PIECE_POINTS: usize = 8;

#[derive(Clone, Copy)]
struct Seg {
    /// Index of the segment start in the point arrays. The end is `i0 + 1`.
    i0: u32,
    run: u32,
}

struct RunRec {
    start: u32,
    count: u32,
    river: u32,
    length_m: f32,
    half_cell_m: f32,
    max_width_m: f32,
    first_section: u32,
    // Shared dimensions at pinned joins, or TOOL_SURFACE_NONE.
    start_join: u32,
    end_join: u32,
    from_lake: bool,
    to_water: bool,
    valley_m: f32,
    lambda_m: f32,
    amp_cap_m: f32,
    reach_rad_sq: f32,
    seed: u64,
}

impl RunRec {
    fn set_bounds(&mut self, cell_m: f64, radius_m: f64) {
        let width = f64::from(self.max_width_m);
        // Round the wavelength up and the amplitude down so f32 storage
        // cannot violate the slope limit at fractional channel widths.
        let lambda = ((12.0 * width).max(MIN_MEANDER_M) as f32).next_up();
        let slope_limit = MEANDER_SLOPE_LIMIT * f64::from(lambda) / std::f64::consts::TAU;
        let mut amp_cap = (2.5 * width).min(0.2 * cell_m).min(slope_limit);
        let valley = valley_width(width, cell_m);
        if amp_cap + valley > 0.5 * cell_m {
            amp_cap = (0.5 * cell_m - valley).max(0.0);
        }
        let reach = amp_cap + valley;
        let reach_rad = (reach * 1.2) / radius_m;

        self.valley_m = valley as f32;
        self.lambda_m = lambda;
        self.amp_cap_m = (amp_cap as f32).next_down().max(0.);
        self.reach_rad_sq = (reach_rad * reach_rad) as f32;
    }

    fn edge_count(&self) -> usize {
        self.count as usize / 4 - 1
    }
}

/// The full edge survives tile clipping. Both sides of a boundary
/// approach the same width and depth while retaining their own flow.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub start: f64,
    pub end: f64,
    pub section: RiverSection,
    previous: Option<(f64, f64)>,
    next: Option<(f64, f64)>,
    pub from_lake: bool,
    pub source: Option<crate::overlay::ChannelSource>,
    pub to_water: bool,
}

// The deeper section sets the junction depth. Start with the narrower
// width and widen it as needed to pass both flows at no more than the
// faster approach speed. Keep the engine's 2:1 minimum aspect ratio.
// Both width and depth are bounded by the two physical sections.
fn junction(a: RiverSection, b: RiverSection) -> (f64, f64) {
    let depth = a.mean_depth_m().max(b.mean_depth_m());
    let flow = a.discharge_m3s().max(b.discharge_m3s());
    let speed = a.velocity_m_s().max(b.velocity_m_s());
    let width = a
        .width_m()
        .min(b.width_m())
        .max(2. * depth)
        .max(flow / (depth * speed));
    (width.min(a.width_m().max(b.width_m())), depth)
}

fn taper_length(width: f64, length: f64) -> f64 {
    (6. * width).min(0.45 * length)
}

impl Reach {
    pub fn max_width(&self) -> f64 {
        self.section
            .width_m()
            .max(self.previous.map_or(0., |p| p.0))
            .max(self.next.map_or(0., |p| p.0))
    }

    pub fn taper(&self) -> f64 {
        taper_length(self.max_width(), self.end - self.start)
    }

    pub fn at(&self, s: f64) -> RiverSection {
        let length = self.taper();
        let (distance, other) = if s - self.start < length {
            (s - self.start, self.previous)
        } else if self.end - s < length {
            (self.end - s, self.next)
        } else {
            return self.section;
        };
        let Some((width, depth)) = other else {
            return self.section;
        };
        let t = smoothstep(0., length, distance);
        // Both dimensions use the same blend. Their product, and
        // width × depth^(3/2), cannot fall below both endpoint values.
        // Thus neither speed nor Froude number overshoots.
        RiverSection::from_dimensions(
            self.section.discharge_m3s(),
            lerp(width, self.section.width_m(), t),
            lerp(depth, self.section.mean_depth_m(), t),
        )
        .unwrap_or(self.section)
    }
}

struct RiverRec {
    source_cell: u32,
    order: u16,
    surface_index: u32,
    run_start: u32,
    run_count: u32,
}

struct RawRun {
    first_section: usize,
    points: Vec<[f64; 3]>,
    ocean_mouth: bool,
    from_lake: bool,
    to_water: bool,
}

/// Smoothed, meandered centre-lines and the per-cell segment index.
pub(super) struct RiverGeometry {
    index: CellIndex,
    segs: Vec<Seg>,
    xyz: Vec<[f32; 3]>,
    /// Unit vertex normals. Along a chord these are interpolated, so the
    /// displaced curve does not jump at a Chaikin vertex.
    normal: Vec<[f32; 3]>,
    arc: Vec<f32>,
    bed: Vec<f32>,
    slope: Vec<f32>,
    runs: Vec<RunRec>,
    joins: Vec<(f64, f64)>,
    rivers: Vec<RiverRec>,
    radius_m: f64,
    sea_m: f64,
    cell_m: f64,
    max_valley_m: f32,
    max_width_m: f32,
}

impl RiverGeometry {
    pub(super) fn build(
        surface: &ToolSurface,
        elevation_m: &[f32],
        amplitude_m: &[f32],
        terrain_seed: u64,
        cell_m: f64,
        radius_m: f64,
        sea_m: f64,
    ) -> Self {
        let domain = domain_seed(terrain_seed, "meander");
        // A joining river ends exactly on the receiving cell. Pin that
        // vertex on the through channel as well, before smoothing either.
        let junctions: HashSet<_> = surface.rivers.iter().map(|r| r.mouth_cell).collect();
        // Two smoothing passes give four vertices per cell, counting
        // junctions once in each adjoining run. Avoid retaining slack in
        // all five vertex buffers on the largest worlds.
        let mut run_count = 0;
        let mut edges = 0;
        // The engine starts tracing on dry land. Connect only real spills
        // routed directly into a channel head, never a nearby closed basin.
        let outlets: Vec<_> = surface
            .rivers
            .iter()
            .map(|r| {
                surface.neighbors(r.source_cell).into_iter().find(|&c| {
                    c != TOOL_SURFACE_NONE
                        && surface.overflowing_lake(c)
                        && surface.receiver(c) == r.source_cell
                        && !r.sections.is_empty()
                })
            })
            .collect();
        for (river, outlet) in surface.rivers.iter().zip(&outlets) {
            edges += river.sections.len() + usize::from(outlet.is_some());
            run_count += usize::from(outlet.is_some());
            run_count += river
                .cells
                .iter()
                .skip(1)
                .filter(|c| junctions.contains(c))
                .count();
        }
        let vertices = 4 * (edges + run_count);
        let mut xyz = Vec::with_capacity(vertices);
        let mut normal = Vec::with_capacity(vertices);
        let mut arc = Vec::with_capacity(vertices);
        let mut bed = Vec::with_capacity(vertices);
        let mut slope = Vec::with_capacity(vertices);
        let mut runs = Vec::with_capacity(run_count);
        let mut rivers = Vec::with_capacity(surface.rivers.len());
        let mut segs = Vec::with_capacity(vertices - run_count);

        for (surface_index, river) in surface.rivers.iter().enumerate() {
            let mut raw_runs = river_runs(surface, river, &junctions);
            if let Some(wet) = outlets[surface_index] {
                raw_runs.insert(
                    0,
                    RawRun {
                        first_section: 0,
                        points: vec![
                            surface.direction_of(wet),
                            surface.direction_of(river.source_cell),
                        ],
                        ocean_mouth: false,
                        from_lake: true,
                        to_water: false,
                    },
                );
            }
            if raw_runs.is_empty() {
                continue;
            }
            let run_start = runs.len() as u32;
            let seed = meander_seed(domain, river.source_cell);
            for raw in raw_runs {
                let smoothed = chaikin_twice(&raw.points);
                let sections =
                    &river.sections[raw.first_section..raw.first_section + raw.points.len() - 1];
                let width = sections.iter().map(|s| s.width_m()).fold(0., f64::max);
                push_run(
                    surface,
                    elevation_m,
                    amplitude_m,
                    &smoothed,
                    raw.ocean_mouth,
                    RunBuild {
                        river: rivers.len() as u32,
                        width,
                        first_section: raw.first_section as u32,
                        from_lake: raw.from_lake,
                        to_water: raw.to_water,
                        seed,
                        cell_m,
                        radius_m,
                        sea_m,
                    },
                    &mut xyz,
                    &mut normal,
                    &mut arc,
                    &mut bed,
                    &mut slope,
                    &mut runs,
                    &mut segs,
                );
            }
            let run_count = runs.len() as u32 - run_start;
            if run_count == 0 {
                continue;
            }
            rivers.push(RiverRec {
                source_cell: river.source_cell,
                order: river.strahler_order.max(1),
                surface_index: surface_index as u32,
                run_start,
                run_count,
            });
        }

        drop(outlets);
        drop(junctions);
        let joins = link_runs(surface, &rivers, &mut runs);
        let mut max_valley_m = 0.0f32;
        let mut max_width_m = 0.0f32;
        for run in &mut runs {
            run.set_bounds(cell_m, radius_m);
            max_valley_m = max_valley_m.max(run.valley_m);
            max_width_m = max_width_m.max(run.max_width_m);
        }
        let index = build_index(surface, &xyz, &segs, &runs, cell_m, radius_m);
        Self {
            index,
            segs,
            xyz,
            normal,
            arc,
            bed,
            slope,
            runs,
            joins,
            rivers,
            radius_m,
            sea_m,
            cell_m,
            max_valley_m,
            max_width_m,
        }
    }

    pub(super) fn storage_bytes(&self) -> usize {
        let mut bytes = 0usize;
        bytes += self.index.storage_bytes();
        bytes += self.segs.capacity() * std::mem::size_of::<Seg>();
        bytes += self.xyz.capacity() * std::mem::size_of::<[f32; 3]>();
        bytes += self.normal.capacity() * std::mem::size_of::<[f32; 3]>();
        bytes += self.arc.capacity() * std::mem::size_of::<f32>();
        bytes += self.bed.capacity() * std::mem::size_of::<f32>();
        bytes += self.slope.capacity() * std::mem::size_of::<f32>();
        bytes += self.joins.capacity() * std::mem::size_of::<(f64, f64)>();
        bytes += self.runs.capacity() * std::mem::size_of::<RunRec>();
        bytes += self.rivers.capacity() * std::mem::size_of::<RiverRec>();
        bytes
    }

    pub(super) fn river_count(&self) -> usize {
        self.rivers.len()
    }

    /// Carved height. `h` is returned unchanged far from every river, in a wet
    /// lake, or where the channel and the valley are both narrower than a pixel.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn carve(
        &self,
        surface: &ToolSurface,
        p: [f64; 3],
        h: f64,
        relief: f64,
        ground_m: f64,
        cell: u32,
        wet: u8,
        canon: f64,
        amplitude: f64,
    ) -> f64 {
        if self.runs.is_empty() || wet != 0 {
            return h;
        }
        if ground_m >= f64::from(self.max_valley_m) && ground_m >= 2.0 * f64::from(self.max_width_m)
        {
            return h;
        }
        let Some(hit) = self.closest(p, self.index.at(cell as usize)) else {
            return h;
        };
        let run = &self.runs[hit.run as usize];
        if hit.distance >= f64::from(run.valley_m) {
            return h;
        }
        let section = self.section(surface, run, hit.s);
        let width = section.width_m();
        let valley = valley_width(width, self.cell_m);
        if hit.distance >= valley || valley <= 0.0 {
            return h;
        }
        let valley_fade = smoothstep(ground_m, 3.0 * ground_m, valley);
        let channel_fade = smoothstep(0.5 * ground_m, 2.0 * ground_m, width);
        if valley_fade == 0.0 && channel_fade == 0.0 {
            return h;
        }
        let sea_floor = self.sea_m + BED_ABOVE_SEA_M;
        let local = canon - BED_DETAIL_K * amplitude;
        // The stored bed is floored at sea + 1 m. Use the local sink when it
        // stays above that floor. Where the uncarved ground is already below
        // the floor, the floor is not a cut, so keep the local sink.
        let bed = if h < sea_floor || canon < self.sea_m {
            hit.bed.min(local)
        } else {
            let floor = hit.bed.min(sea_floor);
            hit.bed.min(local).max(floor)
        };
        let hit = Hit { bed, ..hit };
        let half = 0.5 * width;
        let bank = (hit.distance - half).max(0.0);
        // The floor meets this pixel's uncarved height by `0.6 V`, so the
        // blend from there out to `V` has no step. A deep bed (running minimum
        // in mountains) makes a steep wall; a plains bed only `k · a` down stays shallow.
        let span = (0.6 * valley - half).max(1.0);
        let rise = (h - hit.bed).max(0.0);
        let wall = (relief / self.cell_m).max(0.0).max(rise / span);
        let valley_floor = hit.bed + wall * bank;
        let lowered = h.min(valley_floor);
        let mut carved = h + valley_fade * (lowered - h);
        if hit.distance < half {
            let bottom = hit.bed - section.mean_depth_m() * channel_fade;
            if carved > bottom {
                carved = bottom;
            }
        }
        let blend = smoothstep(0.6 * valley, valley, hit.distance);
        carved + blend * (h - carved)
    }

    /// Absolute distance in metres from `p` to the displaced centre-line.
    /// A point with no indexed segment returns a large value.
    #[cfg(test)]
    pub(super) fn displaced_distance(&self, p: [f64; 3], cell: u32) -> f64 {
        self.closest(p, self.index.at(cell as usize))
            .map(|hit| hit.distance)
            .unwrap_or(1.0e9)
    }

    /// Distance to this run, ignoring the cell index. Tests use it when the
    /// index misses.
    #[cfg(test)]
    fn distance_along_run(&self, p: [f64; 3], run_index: usize) -> f64 {
        let Some(run) = self.runs.get(run_index) else {
            return 1.0e9;
        };
        let start = run.start as usize;
        let last = start + run.count as usize - 1;
        let mut best = 1.0e9f64;
        for index in start..last {
            let a = f64_3(self.xyz[index]);
            let b = f64_3(self.xyz[index + 1]);
            let (t, _) = chord_t_d2(p, a, b);
            let Some((t, centre, normal)) = self.located_frame(index, p, t) else {
                continue;
            };
            let signed = dot(sub(p, centre), normal) * self.radius_m;
            let s0 = f64::from(self.arc[index]);
            let s1 = f64::from(self.arc[index + 1]);
            let s = s0 + t * (s1 - s0);
            let slope = lerp(
                f64::from(self.slope[index]),
                f64::from(self.slope[index + 1]),
                t,
            );
            let offset = meander_offset(run, s, slope);
            best = best.min((signed - offset).abs());
        }
        best
    }

    #[cfg(test)]
    fn listed_segments(&self, cell: u32) -> usize {
        self.index.at(cell as usize).len()
    }

    /// `(max segments in one cell, nonempty cells, total listings)`.
    #[cfg(test)]
    pub(super) fn segment_list_stats(&self) -> (u32, u32, u64) {
        let mut max = 0u32;
        let mut nonempty = 0u32;
        let mut sum = 0u64;
        for window in self.index.offsets.windows(2) {
            let count = window[1] - window[0];
            if count == 0 {
                continue;
            }
            nonempty += 1;
            sum += u64::from(count);
            max = max.max(count);
        }
        (max, nonempty, sum)
    }

    /// Every indexed run at `cell` is narrower than a z pixel, so carving is a no-op.
    #[cfg(test)]
    fn cell_is_all_faded(&self, cell: u32, ground_m: f64) -> bool {
        let ids = self.index.at(cell as usize);
        if ids.is_empty() {
            return false;
        }
        for &id in ids {
            let seg = self.segs[id as usize];
            let run = &self.runs[seg.run as usize];
            let valley_fade = smoothstep(ground_m, 3.0 * ground_m, f64::from(run.valley_m));
            let channel_fade =
                smoothstep(0.5 * ground_m, 2.0 * ground_m, f64::from(run.max_width_m));
            if valley_fade != 0.0 || channel_fade != 0.0 {
                return false;
            }
        }
        true
    }

    pub(super) fn midpoint_lonlat(&self, order: Option<u16>) -> Option<(f64, f64)> {
        let run = self.longest_run(order)?;
        let length = f64::from(self.runs[run].length_m);
        let direction = self.displaced_direction(run, length * 0.5)?;
        Some(lonlat_tuple(direction))
    }

    /// Displaced lon/lat samples from `s_start` to `s_end`, including both ends.
    pub(super) fn sample_run_span(
        &self,
        run_index: u32,
        step_m: f64,
        s_start: f64,
        s_end: f64,
    ) -> Vec<[f64; 2]> {
        self.samples_marked(run_index, step_m, s_start, s_end)
            .into_iter()
            .map(|(_, lonlat)| lonlat)
            .collect()
    }

    fn samples_marked(
        &self,
        run_index: u32,
        step_m: f64,
        s_start: f64,
        s_end: f64,
    ) -> Vec<(f64, [f64; 2])> {
        let Some(run) = self.runs.get(run_index as usize) else {
            return Vec::new();
        };
        let length = f64::from(run.length_m);
        if length <= 0.0 || run.count < 2 {
            return Vec::new();
        }
        let s_start = s_start.clamp(0.0, length);
        let s_end = s_end.clamp(s_start, length);
        let step = step_m.max(1.0);
        let count = ((s_end - s_start) / step).ceil() as usize;
        let mut samples = Vec::with_capacity(count + 1);
        let mut s = s_start;
        while s < s_end {
            if let Some(direction) = self.displaced_direction(run_index as usize, s) {
                samples.push((s, direction_lonlat(direction)));
            }
            s += step;
        }
        if let Some(direction) = self.displaced_direction(run_index as usize, s_end) {
            let end = direction_lonlat(direction);
            if samples.last().is_none_or(|last| last.1 != end) {
                samples.push((s_end, end));
            }
        }
        samples
    }

    /// Coarse displaced polylines for tile rejection. One entry per river that
    /// has a run.
    pub(super) fn export_rivers(&self, step_m: f64) -> Vec<ExportedRiver> {
        self.rivers
            .par_iter()
            .with_min_len(64)
            .filter_map(|river| {
                let mut pieces = Vec::new();
                for run_index in river.run_start..river.run_start + river.run_count {
                    let run = &self.runs[run_index as usize];
                    let length = f64::from(run.length_m);
                    let marked = self.samples_marked(run_index, step_m, 0.0, length);
                    let pad_m = f64::from(run.amp_cap_m)
                        + f64::from(run.valley_m.max(run.max_width_m * 0.5));
                    push_local_pieces(&marked, run_index, pad_m, self.radius_m, &mut pieces);
                }
                (!pieces.is_empty()).then(|| ExportedRiver {
                    id: canonical_river_id(river.source_cell),
                    order: river.order,
                    pieces: pieces.into_boxed_slice(),
                })
            })
            .collect()
    }

    fn longest_run(&self, order: Option<u16>) -> Option<usize> {
        let mut best: Option<(usize, f32, u32)> = None;
        for (index, run) in self.runs.iter().enumerate() {
            let river = &self.rivers[run.river as usize];
            let keep = match order {
                None => river.order >= 4,
                Some(order) => river.order == order,
            };
            if !keep || run.count < 2 {
                continue;
            }
            let replace = match best {
                None => true,
                Some((best_index, length, source)) => {
                    run.length_m > length
                        || (run.length_m == length && river.source_cell < source)
                        || (run.length_m == length
                            && river.source_cell == source
                            && index < best_index)
                }
            };
            if replace {
                best = Some((index, run.length_m, river.source_cell));
            }
        }
        best.map(|(index, _, _)| index)
    }

    // Two Chaikin passes produce four samples per input vertex.
    // Interior vertex j lies halfway along chord 4j+1. Use the same
    // arc-length intervals in the carve, tile renderer and inspection.
    fn boundary(&self, run: &RunRec, j: usize) -> f64 {
        if j == 0 {
            return 0.;
        }
        if j >= run.edge_count() {
            return f64::from(run.length_m);
        }
        let i = run.start as usize + 4 * j + 1;
        (f64::from(self.arc[i]) + f64::from(self.arc[i + 1])) * 0.5
    }

    fn sections<'a>(&self, surface: &'a ToolSurface, run: &RunRec) -> &'a [RiverSection] {
        let river = &surface.rivers[self.rivers[run.river as usize].surface_index as usize];
        let first = run.first_section as usize;
        &river.sections[first..first + run.edge_count()]
    }

    fn edge_at(&self, run: &RunRec, s: f64) -> usize {
        let mut lo = 0;
        let mut hi = run.edge_count();
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if s < self.boundary(run, mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        lo
    }

    fn channel_source(
        &self,
        surface: &ToolSurface,
        run: &RunRec,
        edge: usize,
    ) -> Option<crate::overlay::ChannelSource> {
        use crate::overlay::ChannelSource;
        if run.from_lake {
            return Some(ChannelSource::LakeOutlet);
        }
        let river = &surface.rivers[self.rivers[run.river as usize].surface_index as usize];
        let from = river.cells[run.first_section as usize + edge];
        surface
            .glacier_melt(from)
            .then_some(ChannelSource::GlacierMelt)
    }

    fn reach(&self, surface: &ToolSurface, run: &RunRec, edge: usize) -> Reach {
        let sections = self.sections(surface, run);
        let section = sections[edge];
        let previous = if edge > 0 {
            Some(junction(sections[edge - 1], section))
        } else {
            self.joins.get(run.start_join as usize).copied()
        };
        let next = if edge + 1 < sections.len() {
            Some(junction(section, sections[edge + 1]))
        } else {
            self.joins.get(run.end_join as usize).copied()
        };
        Reach {
            start: self.boundary(run, edge),
            end: self.boundary(run, edge + 1),
            section,
            previous,
            next,
            from_lake: run.from_lake,
            source: self.channel_source(surface, run, edge),
            to_water: run.to_water && edge + 1 == sections.len(),
        }
    }

    fn section(&self, surface: &ToolSurface, run: &RunRec, s: f64) -> RiverSection {
        let edge = self.edge_at(run, s);
        // Most raster samples lie in the uniform middle of a reach.
        // Avoid fetching either neighbouring run on that hot path.
        let a = self.boundary(run, edge);
        let b = self.boundary(run, edge + 1);
        let section = self.sections(surface, run)[edge];
        if (s - a).min(b - s) >= taper_length(f64::from(run.max_width_m.next_up()), b - a) {
            return section;
        }
        self.reach(surface, run, edge).at(s)
    }

    pub(super) fn run_width(&self, index: u32) -> f64 {
        f64::from(self.runs[index as usize].max_width_m)
    }

    pub(super) fn section_spans<'a>(
        &'a self,
        surface: &'a ToolSurface,
        index: u32,
        start: f64,
        end: f64,
    ) -> impl Iterator<Item = (Reach, f64)> + 'a {
        let run = &self.runs[index as usize];
        (self.edge_at(run, start)..=self.edge_at(run, end)).filter_map(move |i| {
            let reach = self.reach(surface, run, i);
            let mid = (reach.start + reach.end) * 0.5;
            let latitude = self.displaced_direction(index as usize, mid)?[2]
                .clamp(-1., 1.)
                .asin();
            Some((reach, latitude))
        })
    }

    /// Unit tangent components in the local east/north frame. Sample a
    /// fixed span around the reach centre, independent of clipping and zoom.
    pub(super) fn reach_tangent(&self, run: u32, reach: &Reach) -> Option<[f64; 2]> {
        let index = run as usize;
        let mid = (reach.start + reach.end) * 0.5;
        let delta = ((reach.end - reach.start) * 0.5).min(5.);
        let p = self.displaced_direction(index, mid)?;
        let a = self.displaced_direction(index, mid - delta)?;
        let b = self.displaced_direction(index, mid + delta)?;
        let flow = sub(b, a);
        let east = cross([0., 0., 1.], p);
        let north = cross(p, east);
        let (e, n) = (dot(flow, east), dot(flow, north));
        let length = e.hypot(n);
        if length > 0. {
            Some([e / length, n / length])
        } else {
            None
        }
    }

    /// Intersect the terminal curve with the same epoch and zoom dependent
    /// water mask as the imagery. Always bracket on the full reach so a tile
    /// that contains only its wet tail cannot produce a second mouth.
    pub(super) fn shore(
        &self,
        terrain: &super::AtlasTerrain,
        run: u32,
        reach: &Reach,
        z: u32,
    ) -> f64 {
        let (water, land) = if reach.from_lake {
            (reach.start, reach.end)
        } else {
            (reach.end, reach.start)
        };
        let mut row = super::RowDetail::default();
        let wet = |s| {
            let Some(p) = self.displaced_direction(run as usize, s) else {
                return false;
            };
            let ground =
                super::ground_metres_per_pixel(z, p[2].clamp(-1., 1.).asin(), self.radius_m);
            let parts = terrain.elevation_parts(super::unit(p), ground, true, &mut row);
            (parts.height < terrain.sea_m && terrain.ocean_support(parts.cells, parts.weights))
                || terrain
                    .lake_at(parts.height, parts.cells, parts.weights)
                    .is_some_and(|lake| lake.shore() > 0.)
        };
        let tolerance = super::ground_metres_per_pixel(z, 0., self.radius_m) * 0.01;
        first_shore(land, water, tolerance, wet)
    }

    /// Pick the displaced channel, including hairlines. Inspect considers
    /// all visible reaches in the index, even outside their carve radius.
    pub(super) fn inspect(
        &self,
        surface: &ToolSurface,
        cell: usize,
        p: [f64; 3],
        ground_m: f64,
        z: u32,
    ) -> Option<crate::overlay::AtlasRiverSample> {
        let tolerance = (2. * ground_m).min(self.cell_m * 0.25);
        let mut best: Option<Hit> = None;
        for &id in self.index.at(cell) {
            let seg = self.segs[id as usize];
            let run = &self.runs[seg.run as usize];
            if self.rivers[run.river as usize].order < super::vectors::min_strahler_order(z) {
                continue;
            }
            let i = seg.i0 as usize;
            let (t, distance2) = chord_t_d2(p, f64_3(self.xyz[i]), f64_3(self.xyz[i + 1]));
            let limit =
                (tolerance + f64::from(run.amp_cap_m) + 0.5 * f64::from(run.max_width_m) + 1.)
                    / self.radius_m;
            if distance2 > limit * limit {
                continue;
            }
            let Some(hit) = self.hit_at(i, t, seg.run, p) else {
                continue;
            };
            if hit.distance > self.section(surface, run, hit.s).width_m() * 0.5 + tolerance {
                continue;
            }
            // The outgoing reach owns the junction's combined discharge.
            if best.as_ref().is_none_or(|old| {
                // Allow for microdegree cursor and f32 vertex rounding.
                if hit.distance < 1. && old.distance < 1. && (hit.s < 1.) != (old.s < 1.) {
                    hit.s < 1.
                } else {
                    hit.distance < old.distance
                }
            }) {
                best = Some(hit);
            }
        }
        let hit = best?;
        let index = hit.run as usize;
        let run = &self.runs[index];
        let section = self.section(surface, run, hit.s);
        // A local downstream tangent in the globe's east/north frame
        // remains well defined across the antimeridian.
        let a = self.displaced_direction(index, (hit.s - 5.).max(0.))?;
        let b = self.displaced_direction(index, (hit.s + 5.).min(f64::from(run.length_m)))?;
        let flow = sub(b, a);
        let east = cross([0., 0., 1.], hit.position);
        let north = cross(hit.position, east);
        let bearing = dot(flow, east)
            .atan2(dot(flow, north))
            .to_degrees()
            .round()
            .rem_euclid(360.);
        Some(crate::overlay::AtlasRiverSample {
            id: canonical_river_id(self.rivers[run.river as usize].source_cell),
            source: self.channel_source(surface, run, self.edge_at(run, hit.s)),
            width_mm: (section.width_m() * 1000.).round() as u64,
            mean_depth_mm: (section.mean_depth_m() * 1000.).round() as u64,
            speed_mm_s: (section.velocity_m_s() * 1000.).round() as u64,
            discharge_l_s: (section.discharge_m3s() * 1000.).round() as u64,
            bearing_deg: bearing as u16,
        })
    }

    fn closest(&self, p: [f64; 3], ids: &[u32]) -> Option<Hit> {
        if ids.is_empty() {
            return None;
        }
        // Chord distance is cheap. The meander is not, so the second pass
        // keeps only chords that can still win once each curve shifts by `A`.
        // `d2` is a unit-sphere residual, so `A` is converted by the radius.
        let mut best_d2 = f64::INFINITY;
        let mut nearest = None;
        for &id in ids {
            let seg = self.segs[id as usize];
            let run = &self.runs[seg.run as usize];
            let a = f64_3(self.xyz[seg.i0 as usize]);
            let b = f64_3(self.xyz[seg.i0 as usize + 1]);
            let (t, d2) = chord_t_d2(p, a, b);
            if d2 > f64::from(run.reach_rad_sq) {
                continue;
            }
            if d2 < best_d2 {
                best_d2 = d2;
                nearest = Some((id, seg, t));
            }
        }
        // Once the nearest chord has a measured distance, the others
        // can win only if their maximum possible offset closes the gap.
        let (first, seg, t) = nearest?;
        let mut best = self.hit_at(seg.i0 as usize, t, seg.run, p)?;
        for &id in ids {
            if id == first {
                continue;
            }
            let seg = self.segs[id as usize];
            let run = &self.runs[seg.run as usize];
            let i0 = seg.i0 as usize;
            let a = f64_3(self.xyz[i0]);
            let b = f64_3(self.xyz[i0 + 1]);
            let (t, d2) = chord_t_d2(p, a, b);
            if d2 > f64::from(run.reach_rad_sq) {
                continue;
            }
            // The taper rises monotonically from either end of a run.
            // Bound each factor separately over this chord. Allow a metre
            // for rounding of the stored positions.
            let limit = best.distance + 1.;
            let distance2 = d2 * self.radius_m * self.radius_m;
            if distance2 > limit * limit {
                let cap = f64::from(run.amp_cap_m);
                if distance2 > (limit + cap).powi(2) {
                    continue;
                }
                let half = f64::from(run.half_cell_m);
                let up = smoothstep(0., half, f64::from(self.arc[i0 + 1]));
                let down = smoothstep(0., half, f64::from(run.length_m - self.arc[i0]));
                if distance2 > (limit + cap * up * down).powi(2) {
                    continue;
                }
            }
            if let Some(hit) = self.hit_at(i0, t, seg.run, p) {
                if hit.distance < best.distance {
                    best = hit;
                }
            }
        }
        Some(best)
    }

    fn hit_at(&self, i0: usize, t: f64, run_index: u32, p: [f64; 3]) -> Option<Hit> {
        let (t, centre, normal) = self.located_frame(i0, p, t)?;
        let run = &self.runs[run_index as usize];
        let signed = dot(sub(p, centre), normal) * self.radius_m;
        let s0 = f64::from(self.arc[i0]);
        let s1 = f64::from(self.arc[i0 + 1]);
        let s = s0 + t * (s1 - s0);
        let slope = lerp(f64::from(self.slope[i0]), f64::from(self.slope[i0 + 1]), t);
        let offset = meander_offset(run, s, slope);
        // A foot clamped to a chord end leaves `p` beyond that end. Count the
        // overshoot too, or the clamped chord under-reports the distance and
        // notches the bank at every vertex.
        let tangent = cross(normal, centre);
        let along = dot(sub(p, centre), tangent) * self.radius_m;
        let overshoot = if (t <= 0.0 && along < 0.0) || (t >= 1.0 && along > 0.0) {
            along
        } else {
            0.0
        };
        let position = normalize(add(centre, scale(normal, offset / self.radius_m)));
        Some(Hit {
            distance: (signed - offset).hypot(overshoot),
            bed: lerp(f64::from(self.bed[i0]), f64::from(self.bed[i0 + 1]), t),
            run: run_index,
            s,
            position,
        })
    }

    /// Nearest point on a displaced centre-line indexed at `cells`.
    ///
    /// `amp_m` is the meander cap `A` and `width_m` is the channel width `w`.
    /// Stream outlets use the band `A + w`.
    pub(super) fn nearest_centreline(
        &self,
        surface: &ToolSurface,
        cells: &[u32],
        point: [f64; 3],
    ) -> Option<CentrelineHit> {
        let mut best: Option<Hit> = None;
        for &cell in cells {
            let Some(hit) = self.closest(point, self.index.at(cell as usize)) else {
                continue;
            };
            let replace = match &best {
                None => true,
                Some(kept) => {
                    hit.distance < kept.distance
                        || (hit.distance == kept.distance && hit.run < kept.run)
                }
            };
            if replace {
                best = Some(hit);
            }
        }
        best.map(|hit| {
            let run = &self.runs[hit.run as usize];
            CentrelineHit {
                direction: hit.position,
                distance_m: hit.distance,
                amp_m: f64::from(run.amp_cap_m),
                width_m: self.section(surface, run, hit.s).width_m(),
            }
        })
    }

    /// Chord projection is a fraction of a chord off the parameter once the
    /// normal is not perpendicular to the chord. One or two steps along the
    /// tangent bring `t` back onto the displaced sample.
    fn located_frame(
        &self,
        index: usize,
        p: [f64; 3],
        t: f64,
    ) -> Option<(f64, [f64; 3], [f64; 3])> {
        let mut t = t;
        let mut frame = self.vertex_frame(index, t)?;
        let ds = (f64::from(self.arc[index + 1]) - f64::from(self.arc[index])).max(1.0);
        for _ in 0..2 {
            let (centre, normal) = frame;
            let tangent = cross(normal, centre);
            let tlen = dot(tangent, tangent).sqrt();
            if tlen < 1e-12 {
                break;
            }
            let tangent = scale(tangent, 1.0 / tlen);
            let along = dot(sub(p, centre), tangent) * self.radius_m;
            let next = (t + along / ds).clamp(0.0, 1.0);
            if t == next {
                break;
            }
            t = next;
            frame = self.vertex_frame(index, t)?;
            if along.abs() < 0.05 {
                break;
            }
        }
        Some((t, frame.0, frame.1))
    }

    /// Centre and cross-track normal with the vertex normal interpolated in `t`.
    fn vertex_frame(&self, index: usize, t: f64) -> Option<([f64; 3], [f64; 3])> {
        let a = f64_3(self.xyz[index]);
        let b = f64_3(self.xyz[index + 1]);
        let centre = normalize(mix(a, b, t));
        let n0 = f64_3(self.normal[index]);
        let n1 = f64_3(self.normal[index + 1]);
        let mixed = normalize(mix(n0, n1, t));
        let tangent = sub(mixed, scale(centre, dot(mixed, centre)));
        let len2 = dot(tangent, tangent);
        if len2 < 1e-24 {
            return chord_frame(a, b, t);
        }
        Some((centre, scale(tangent, 1.0 / len2.sqrt())))
    }

    fn displaced_direction(&self, run_index: usize, s: f64) -> Option<[f64; 3]> {
        let run = self.runs.get(run_index)?;
        if run.count < 2 {
            return None;
        }
        let length = f64::from(run.length_m);
        let s = s.clamp(0.0, length);
        let (index, t) = self.span_at(run, s);
        let (centre, normal) = self.vertex_frame(index, t)?;
        let slope = lerp(
            f64::from(self.slope[index]),
            f64::from(self.slope[index + 1]),
            t,
        );
        let offset = meander_offset(run, s, slope);
        Some(normalize(add(
            centre,
            scale(normal, offset / self.radius_m),
        )))
    }

    /// Frame of the displaced centre-line: position, cross-track normal, valley.
    #[cfg(test)]
    fn frame_at(&self, run_index: usize, s: f64) -> Option<LineFrame> {
        let run = self.runs.get(run_index)?;
        let length = f64::from(run.length_m);
        let s = s.clamp(0.0, length);
        let (index, t) = self.span_at(run, s);
        let (centre, normal) = self.vertex_frame(index, t)?;
        let slope = lerp(
            f64::from(self.slope[index]),
            f64::from(self.slope[index + 1]),
            t,
        );
        let offset = meander_offset(run, s, slope);
        let position = normalize(add(centre, scale(normal, offset / self.radius_m)));
        let radial = dot(normal, position);
        let normal = normalize(sub(normal, scale(position, radial)));
        Some(LineFrame {
            position,
            normal,
            valley_m: f64::from(run.valley_m),
        })
    }

    fn span_at(&self, run: &RunRec, s: f64) -> (usize, f64) {
        let start = run.start as usize;
        let last = start + run.count as usize - 1;
        let mut lo = start;
        let mut hi = last;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if f64::from(self.arc[mid]) <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if lo >= last {
            lo = last - 1;
        }
        let s0 = f64::from(self.arc[lo]);
        let s1 = f64::from(self.arc[lo + 1]);
        let t = if s1 > s0 {
            ((s - s0) / (s1 - s0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (lo, t)
    }
}

struct Hit {
    s: f64,
    distance: f64,
    bed: f64,
    run: u32,
    position: [f64; 3],
}

pub(super) struct CentrelineHit {
    pub direction: [f64; 3],
    pub distance_m: f64,
    pub amp_m: f64,
    pub width_m: f64,
}

#[cfg(test)]
struct LineFrame {
    position: [f64; 3],
    normal: [f64; 3],
    valley_m: f64,
}

struct RunBuild {
    from_lake: bool,
    to_water: bool,
    first_section: u32,
    river: u32,
    width: f64,
    seed: u64,
    cell_m: f64,
    radius_m: f64,
    sea_m: f64,
}

#[allow(clippy::too_many_arguments)]
fn push_run(
    surface: &ToolSurface,
    elevation_m: &[f32],
    amplitude_m: &[f32],
    points: &[[f64; 3]],
    ocean_mouth: bool,
    build: RunBuild,
    xyz: &mut Vec<[f32; 3]>,
    normal_out: &mut Vec<[f32; 3]>,
    arc_out: &mut Vec<f32>,
    bed_out: &mut Vec<f32>,
    slope_out: &mut Vec<f32>,
    runs: &mut Vec<RunRec>,
    segs: &mut Vec<Seg>,
) {
    let start = xyz.len() as u32;
    let mut canon = Vec::with_capacity(points.len());
    let mut sunk = Vec::with_capacity(points.len());
    let mut arc = Vec::with_capacity(points.len());
    arc.push(0.0);
    for (index, point) in points.iter().enumerate() {
        let (cells, weights) = surface.bicubic_stencil(*point);
        let mut elevation = 0.;
        let mut amplitude = 0.;
        for (&cell, weight) in cells.iter().zip(weights) {
            elevation += weight * f64::from(elevation_m[cell as usize]);
            amplitude += weight * f64::from(amplitude_m[cell as usize]);
        }
        let amplitude = amplitude.max(super::MIN_AMPLITUDE_M);
        canon.push(elevation);
        sunk.push(elevation - BED_DETAIL_K * amplitude);
        if index + 1 < points.len() {
            let step = great_circle(points[index], points[index + 1], build.radius_m);
            arc.push(arc[index] + step);
        }
    }
    let length = *arc.last().unwrap_or(&0.0);
    if length < 1.0 {
        return;
    }
    let half_cell = 0.5 * build.cell_m;
    // The synthetic outlet starts in open water. Its upstream control
    // is the lake stage, never the submerged bottom. Carry the grade to
    // the first dry river section without propagating a bathymetric pit.
    if build.from_lake {
        let wet = surface.cell_at_direction(points[0]);
        if let Some(lake) = surface.lake(surface.lake_id(wet)) {
            let stage = f64::from(lake.level_mm) / 1000.;
            let last = points.len() - 1;
            let downstream = if stage < build.sea_m + BED_ABOVE_SEA_M {
                sunk[last].min(stage)
            } else {
                sunk[last].clamp(build.sea_m + BED_ABOVE_SEA_M, stage)
            };
            for (i, &s) in arc.iter().enumerate() {
                canon[i] = lerp(stage, canon[last], s / length);
                sunk[i] = lerp(stage, downstream, s / length);
            }
        }
    }
    // Running minimum of the sunk series. Slope still uses the raw canonical.
    if build.first_section > 0 {
        if let Some(&upstream) = bed_out.last() {
            sunk[0] = sunk[0].min(f64::from(upstream));
        }
    }
    let bed = if build.from_lake {
        // An inland spill can be below global sea level.
        sunk
    } else {
        bed_profile(&sunk, &arc, build.sea_m, half_cell, ocean_mouth)
    };
    let slope = smooth_slope(&canon, &arc, SLOPE_SMOOTH_CELLS * build.cell_m);
    for point in points {
        xyz.push([point[0] as f32, point[1] as f32, point[2] as f32]);
    }
    for normal in vertex_normals(points) {
        normal_out.push([normal[0] as f32, normal[1] as f32, normal[2] as f32]);
    }
    for value in &arc {
        arc_out.push(*value as f32);
    }
    bed_out.extend(bed.iter().map(|value| *value as f32));
    slope_out.extend(slope.iter().map(|value| *value as f32));
    let run_index = runs.len() as u32;
    for index in 0..points.len() - 1 {
        segs.push(Seg {
            i0: start + index as u32,
            run: run_index,
        });
    }
    runs.push(RunRec {
        start,
        count: points.len() as u32,
        river: build.river,
        length_m: length as f32,
        half_cell_m: half_cell as f32,
        max_width_m: build.width as f32,
        first_section: build.first_section,
        start_join: TOOL_SURFACE_NONE,
        end_join: TOOL_SURFACE_NONE,
        from_lake: build.from_lake,
        to_water: build.to_water,
        // Computed after linking, once the widest bank is known.
        valley_m: 0.,
        lambda_m: 0.,
        amp_cap_m: 0.,
        reach_rad_sq: 0.,
        seed: build.seed,
    });
}

fn bed_profile(
    canon: &[f64],
    arc: &[f64],
    sea_m: f64,
    half_cell: f64,
    ocean_mouth: bool,
) -> Vec<f64> {
    let mut running = f64::INFINITY;
    let mut bed = Vec::with_capacity(canon.len());
    for value in canon {
        running = running.min(*value);
        bed.push(running.max(sea_m + BED_ABOVE_SEA_M));
    }
    if ocean_mouth && half_cell > 0.0 {
        let end = *arc.last().unwrap_or(&0.0);
        for (index, value) in bed.iter_mut().enumerate() {
            let from_end = end - arc[index];
            if from_end < half_cell {
                let t = from_end / half_cell;
                *value = sea_m + t * (*value - sea_m);
            }
        }
    }
    let mut floor = f64::INFINITY;
    for value in &mut bed {
        floor = floor.min(*value);
        *value = floor;
    }
    bed
}

fn smooth_slope(canon: &[f64], arc: &[f64], radius_m: f64) -> Vec<f64> {
    let n = canon.len();
    if n == 0 {
        return Vec::new();
    }
    let mut raw = vec![0.0; n];
    let mut weight = vec![0.0; n];
    for index in 0..n.saturating_sub(1) {
        let ds = (arc[index + 1] - arc[index]).max(1e-3);
        let slope = (canon[index + 1] - canon[index]).abs() / ds;
        raw[index] += slope;
        raw[index + 1] += slope;
        weight[index] += 1.0;
        weight[index + 1] += 1.0;
    }
    for index in 0..n {
        if weight[index] > 0.0 {
            raw[index] /= weight[index];
        }
    }
    let mut out = vec![0.0; n];
    for index in 0..n {
        let s = arc[index];
        let mut lo = index;
        while lo > 0 && s - arc[lo - 1] <= radius_m {
            lo -= 1;
        }
        let mut hi = index;
        while hi + 1 < n && arc[hi + 1] - s <= radius_m {
            hi += 1;
        }
        let mut sum = 0.0;
        let mut count = 0.0;
        for value in raw.iter().take(hi + 1).skip(lo) {
            sum += value;
            count += 1.0;
        }
        out[index] = if count > 0.0 { sum / count } else { 0.0 };
    }
    out
}

fn vertex_normals(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut acc = vec![[0.0; 3]; points.len()];
    for index in 0..points.len().saturating_sub(1) {
        let Some((_, normal)) = chord_frame(points[index], points[index + 1], 0.5) else {
            continue;
        };
        acc[index] = add(acc[index], normal);
        acc[index + 1] = add(acc[index + 1], normal);
    }
    acc.into_iter().map(normalize).collect()
}

/// Most cells are far from any river. A 64-cell block stores one bit per
/// occupied cell and the index of its first offset in a packed array.
/// Only occupied cells have segment lists. Lists remain in segment order.
struct CellIndex {
    occupied: Vec<u64>,
    base: Vec<u32>,
    offsets: Vec<u32>,
    ids: Vec<u32>,
}

impl CellIndex {
    fn from_sorted(count: usize, pairs: Vec<(u32, u32)>) -> Self {
        let mut occupied = vec![0u64; count.div_ceil(64)];
        let mut offsets = Vec::new();
        let mut ids = Vec::with_capacity(pairs.len());
        for (cell, id) in pairs {
            let mask = &mut occupied[cell as usize / 64];
            let bit = 1u64 << (cell % 64);
            if *mask & bit == 0 {
                *mask |= bit;
                offsets.push(ids.len() as u32);
            }
            ids.push(id);
        }
        offsets.push(ids.len() as u32);
        let mut n = 0;
        let base = occupied
            .iter()
            .map(|mask| {
                let start = n;
                n += mask.count_ones();
                start
            })
            .collect();
        Self {
            occupied,
            base,
            offsets,
            ids,
        }
    }

    #[inline]
    fn at(&self, cell: usize) -> &[u32] {
        let block = cell / 64;
        let Some(&mask) = self.occupied.get(block) else {
            return &[];
        };
        let bit = 1u64 << (cell % 64);
        if mask & bit == 0 {
            return &[];
        }
        let i = (self.base[block] + (mask & (bit - 1)).count_ones()) as usize;
        &self.ids[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }

    fn storage_bytes(&self) -> usize {
        self.occupied.capacity() * std::mem::size_of::<u64>()
            + (self.base.capacity() + self.offsets.capacity() + self.ids.capacity())
                * std::mem::size_of::<u32>()
    }
}

fn build_index(
    surface: &ToolSurface,
    xyz: &[[f32; 3]],
    segs: &[Seg],
    runs: &[RunRec],
    cell_m: f64,
    radius_m: f64,
) -> CellIndex {
    // Consecutive chords share neighbours. Build their listings in
    // batches, then order by cell and segment for deterministic ties.
    const BATCH: usize = 512;
    let mut pairs: Vec<_> = segs
        .par_chunks(BATCH)
        .enumerate()
        .flat_map_iter(|(batch, chunk)| {
            let mut pairs = Vec::with_capacity(2 * chunk.len());
            let mut cells = Vec::new();
            for (seg_id, seg) in chunk.iter().enumerate() {
                let run = &runs[seg.run as usize];
                let a = f64_3(xyz[seg.i0 as usize]);
                let b = f64_3(xyz[seg.i0 as usize + 1]);
                let reach = f64::from(run.amp_cap_m) + f64::from(run.valley_m);
                cells.clear();
                let steps = if great_circle(a, b, radius_m) > 0.5 * cell_m {
                    4
                } else {
                    2
                };
                let mut last = TOOL_SURFACE_NONE;
                for step in 0..=steps {
                    let t = f64::from(step) / f64::from(steps);
                    let point = normalize(mix(a, b, t));
                    let cell = surface.cell_at_direction(point);
                    if cell != last {
                        consider_cell(surface, cell, &mut cells);
                        last = cell;
                    }
                }
                for &cell in &cells {
                    if !segment_reaches_cell(surface, cell, a, b, reach, radius_m) {
                        continue;
                    }
                    pairs.push((cell, (batch * BATCH + seg_id) as u32));
                }
            }

            pairs
        })
        .collect();
    pairs.par_sort_unstable();
    // Each segment visits a deduplicated set of cells.
    CellIndex::from_sorted(surface.cell_count(), pairs)
}

fn consider_cell(surface: &ToolSurface, cell: u32, cells: &mut Vec<u32>) {
    push_unique(cells, cell);
    for neighbor in surface.neighbors(cell) {
        if neighbor != TOOL_SURFACE_NONE {
            push_unique(cells, neighbor);
        }
    }
}

fn push_unique(cells: &mut Vec<u32>, cell: u32) {
    if !cells.contains(&cell) {
        cells.push(cell);
    }
}

/// A segment can carve a cell when it comes within `reach` of that cell.
/// The cell's own radius is half the distance to its farthest neighbour:
/// nominal `cell_size` underestimates cells at cube-face corners.
fn segment_reaches_cell(
    surface: &ToolSurface,
    cell: u32,
    a: [f64; 3],
    b: [f64; 3],
    reach_m: f64,
    radius_m: f64,
) -> bool {
    let centre = surface.direction_of(cell);
    let (_, d2) = chord_t_d2(centre, a, b);
    let mut neighbor = 0.0f64;
    for slot in 0..8 {
        neighbor = neighbor.max(f64::from(surface.neighbor_distance_metres(cell, slot)));
    }
    let cover = if neighbor == 0.0 {
        0.0
    } else {
        0.55 * neighbor
    };
    let limit = (reach_m + cover) / radius_m;
    d2 <= limit * limit
}

fn valley_width(width: f64, cell_m: f64) -> f64 {
    // On small, wet planets a broad channel can exceed the normal
    // valley cap. The full half-width must fit before the shoulder fades.
    (8. * width).min(0.3 * cell_m).max(width * (0.5 / 0.6))
}

fn meander_offset(run: &RunRec, s: f64, slope: f64) -> f64 {
    let flat = 1.0 - smoothstep(FLAT_SLOPE_LO, FLAT_SLOPE_HI, slope);
    if flat == 0.0 {
        return 0.0;
    }
    let taper = end_taper(s, f64::from(run.length_m), f64::from(run.half_cell_m));
    if taper == 0.0 {
        return 0.0;
    }
    let amp = f64::from(run.amp_cap_m) * flat * taper;
    if amp == 0.0 {
        return 0.0;
    }
    let lambda = f64::from(run.lambda_m);
    let n1 = value_noise(run.seed, s / lambda);
    let n2 = value_noise(run.seed ^ MEANDER_OCTAVE_2_MIX, s / (lambda / 2.7));
    let n = (n1 + MEANDER_OCTAVE_2 * n2) / (1.0 + MEANDER_OCTAVE_2);
    amp * n
}

fn end_taper(s: f64, length: f64, half_cell: f64) -> f64 {
    if half_cell <= 0.0 {
        return 1.0;
    }
    smoothstep(0.0, half_cell, s) * smoothstep(0.0, half_cell, length - s)
}

fn value_noise(seed: u64, x: f64) -> f64 {
    let i = x.floor() as i64;
    let f = x - i as f64;
    let u = f * f * (3.0 - 2.0 * f);
    let h0 = hash_unit(seed, i);
    let h1 = hash_unit(seed, i + 1);
    h0 + (h1 - h0) * u
}

fn hash_unit(seed: u64, index: i64) -> f64 {
    let mixed = splitmix64(seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    (mixed >> 11) as f64 / ((1u64 << 53) as f64) * 2.0 - 1.0
}

fn meander_seed(domain: u64, source_cell: u32) -> u64 {
    let mut hash = domain;
    for byte in b"river:c" {
        hash = splitmix64(hash ^ u64::from(*byte));
    }
    for byte in source_cell.to_string().bytes() {
        hash = splitmix64(hash ^ u64::from(byte));
    }
    hash
}

// Walk from the exposed channel into water. Searching from the wet
// end instead can draw across a bay when the curve crosses a spit.
fn first_shore(land: f64, water: f64, tolerance: f64, mut wet: impl FnMut(f64) -> bool) -> f64 {
    if wet(land) {
        return land;
    }
    let mut dry = land;
    for i in 1..=8 {
        let mut inside = lerp(land, water, f64::from(i) / 8.);
        if !wet(inside) {
            dry = inside;
            continue;
        }
        for _ in 0..20 {
            if (dry - inside).abs() <= tolerance {
                break;
            }
            let mid = (dry + inside) * 0.5;
            if wet(mid) {
                inside = mid;
            } else {
                dry = mid;
            }
        }
        return (dry + inside) * 0.5;
    }
    water
}

/// A river id depends on trace order. Follow the greatest discharge
/// across a junction and leave room for the other tributaries' banks.
fn link_runs(surface: &ToolSurface, rivers: &[RiverRec], runs: &mut [RunRec]) -> Vec<(f64, f64)> {
    let river = |run: &RunRec| &surface.rivers[rivers[run.river as usize].surface_index as usize];
    let last =
        |run: &RunRec| river(run).sections[run.first_section as usize + run.edge_count() - 1];
    let mut arrivals = HashMap::new();
    for (index, run) in runs.iter().enumerate() {
        if run.to_water || run.from_lake {
            continue;
        }
        let end = run.first_section as usize + run.edge_count();
        let cell = river(run).cells[end];
        arrivals
            .entry(cell)
            .and_modify(|(main, side): &mut (usize, f64)| {
                let candidate = last(run);
                let incumbent = last(&runs[*main]);
                if candidate.discharge_m3s() > incumbent.discharge_m3s() {
                    *side = side.max(incumbent.width_m());
                    *main = index;
                } else {
                    *side = side.max(candidate.width_m());
                }
            })
            .or_insert((index, 0.));
    }
    let mut joins = Vec::with_capacity(arrivals.len());
    for i in 0..runs.len() {
        let run = &runs[i];
        if run.from_lake {
            continue;
        }
        let source = river(run).cells[run.first_section as usize];
        if let Some(&(up, side)) = arrivals.get(&source) {
            let b = river(run).sections[run.first_section as usize];
            let (width, depth) = junction(last(&runs[up]), b);
            let width = width.max(side);
            runs[i].max_width_m = runs[i].max_width_m.max(width as f32);
            runs[up].max_width_m = runs[up].max_width_m.max(width as f32);
            runs[i].start_join = joins.len() as u32;
            runs[up].end_join = joins.len() as u32;
            joins.push((width, depth));
        }
    }
    joins
}

/// Engine paths already end at the first wet receiver or confluence.
/// Each slice overlaps its neighbour at the junction, sharing no edges.
fn river_runs(
    surface: &ToolSurface,
    river: &daena_physical::engine::SurfaceRiver,
    junctions: &HashSet<u32>,
) -> Vec<RawRun> {
    let mut runs = Vec::new();
    let mut first_section = 0;
    for (i, &cell) in river.cells.iter().enumerate().skip(1) {
        if i == river.sections.len() || junctions.contains(&cell) {
            runs.push(RawRun {
                first_section,
                points: river.cells[first_section..=i]
                    .iter()
                    .map(|&c| surface.direction_of(c))
                    .collect(),
                ocean_mouth: surface.ocean(cell),
                from_lake: false,
                to_water: surface.ocean(cell) || surface.wet_lake(cell),
            });
            first_section = i;
        }
    }
    runs
}

fn chaikin_twice(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    chaikin_once(&chaikin_once(points))
}

fn chaikin_once(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len() * 2);
    out.push(points[0]);
    for pair in points.windows(2) {
        out.push(normalize(mix(pair[0], pair[1], 0.25)));
        out.push(normalize(mix(pair[0], pair[1], 0.75)));
    }
    out.push(*points.last().expect("run has an end"));
    out
}

pub(super) struct ExportedPiece {
    pub min_lon: f64,
    pub max_lon: f64,
    pub min_lat: f64,
    pub max_lat: f64,
    pub run: u32,
    pub s0: f64,
    pub s1: f64,
}

pub(super) struct ExportedRiver {
    pub id: String,
    pub order: u16,
    pub pieces: Box<[ExportedPiece]>,
}

fn push_local_pieces(
    samples: &[(f64, [f64; 2])],
    run: u32,
    pad_m: f64,
    radius_m: f64,
    pieces: &mut Vec<ExportedPiece>,
) {
    for part in split_marked(samples) {
        if part.len() < 2 {
            continue;
        }
        let mut start = 0usize;
        while start + 1 < part.len() {
            let end = (start + EXPORT_PIECE_POINTS - 1).min(part.len() - 1);
            let slice = &part[start..=end];
            pieces.push(exported_piece(slice, pad_m, radius_m, run));
            if end + 1 >= part.len() {
                break;
            }
            start = end;
        }
    }
}

fn split_marked(line: &[(f64, [f64; 2])]) -> Vec<Vec<(f64, [f64; 2])>> {
    if line.len() < 2 {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut current = vec![line[0]];
    for pair in line.windows(2) {
        if (pair[0].1[0] - pair[1].1[0]).abs() <= 180.0 {
            current.push(pair[1]);
            continue;
        }
        // Keep the crossing interval in the spatial index on both
        // sides, including when the first or last chord crosses.
        let [(s0, a), (s1, b)] = [pair[0], pair[1]];
        let edge = 180_f64.copysign(a[0]);
        let distance = (edge - a[0]).abs();
        let span = distance + (edge + b[0]).abs();
        let t = if span > 0. { distance / span } else { 0.5 };
        let s = lerp(s0, s1, t);
        let lat = lerp(a[1], b[1], t);
        current.push((s, [edge, lat]));
        parts.push(std::mem::take(&mut current));
        current.push((s, [-edge, lat]));
        current.push(pair[1]);
    }
    if current.len() >= 2 {
        parts.push(current);
    }
    parts
}

fn exported_piece(
    samples: &[(f64, [f64; 2])],
    pad_m: f64,
    radius_m: f64,
    run: u32,
) -> ExportedPiece {
    let mut min_lon = f64::MAX;
    let mut max_lon = f64::MIN;
    let mut min_lat = f64::MAX;
    let mut max_lat = f64::MIN;
    for (_, point) in samples {
        min_lon = min_lon.min(point[0]);
        max_lon = max_lon.max(point[0]);
        min_lat = min_lat.min(point[1]);
        max_lat = max_lat.max(point[1]);
    }
    let dlat = (pad_m / radius_m).to_degrees();
    let polar_lat = (min_lat.abs().max(max_lat.abs()) + dlat).min(85.05112878);
    let dlon = pad_m / (radius_m * polar_lat.to_radians().cos());
    let dlon = dlon.to_degrees();
    ExportedPiece {
        min_lon: min_lon - dlon,
        max_lon: max_lon + dlon,
        min_lat: min_lat - dlat,
        max_lat: max_lat + dlat,
        run,
        s0: samples[0].0,
        s1: samples[samples.len() - 1].0,
    }
}

fn f64_3(point: [f32; 3]) -> [f64; 3] {
    [
        f64::from(point[0]),
        f64::from(point[1]),
        f64::from(point[2]),
    ]
}

fn chord_t_d2(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, f64) {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let abz = b[2] - a[2];
    let apx = p[0] - a[0];
    let apy = p[1] - a[1];
    let apz = p[2] - a[2];
    let ab2 = abx * abx + aby * aby + abz * abz;
    if ab2 < 1e-24 {
        return (0.0, apx * apx + apy * apy + apz * apz);
    }
    let t = ((apx * abx + apy * aby + apz * abz) / ab2).clamp(0.0, 1.0);
    let dx = apx - t * abx;
    let dy = apy - t * aby;
    let dz = apz - t * abz;
    (t, dx * dx + dy * dy + dz * dz)
}

fn chord_frame(a: [f64; 3], b: [f64; 3], t: f64) -> Option<([f64; 3], [f64; 3])> {
    let centre = normalize(mix(a, b, t));
    let ab = sub(b, a);
    let radial = dot(ab, centre);
    let tangent = sub(ab, scale(centre, radial));
    let len2 = dot(tangent, tangent);
    if len2 < 1e-24 {
        return None;
    }
    let tangent = scale(tangent, 1.0 / len2.sqrt());
    let normal = cross(centre, tangent);
    Some((centre, normal))
}

fn great_circle(a: [f64; 3], b: [f64; 3], radius_m: f64) -> f64 {
    dot(a, b).clamp(-1.0, 1.0).acos() * radius_m
}

fn direction_lonlat(direction: [f64; 3]) -> [f64; 2] {
    let point = normalize(direction);
    let lat = point[2].clamp(-1.0, 1.0).asin().to_degrees();
    let lon = point[1].atan2(point[0]).to_degrees();
    [lon, lat]
}

fn lonlat_tuple(direction: [f64; 3]) -> (f64, f64) {
    let lonlat = direction_lonlat(direction);
    (lonlat[0], lonlat[1])
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let u = 1.0 - t;
    [
        a[0] * u + b[0] * t,
        a[1] * u + b[1] * t,
        a[2] * u + b[2] * t,
    ]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(point: [f64; 3]) -> [f64; 3] {
    let len = dot(point, point).sqrt();
    if len == 0.0 {
        point
    } else {
        scale(point, 1.0 / len)
    }
}

#[cfg(test)]
fn shift_metres(position: [f64; 3], normal: [f64; 3], metres: f64, radius_m: f64) -> [f64; 3] {
    let angle = metres / radius_m;
    normalize(add(
        scale(position, angle.cos()),
        scale(normal, angle.sin()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{
        ground_metres_per_pixel, lon_lat_to_tile, render_imagery_pixels, render_pixels,
        render_terrain_vector_tile, terrain_fixture, TerrainVectorLayer, TerrainVectors,
    };

    /// `BED_DETAIL_K` stays at least the measured 1st-percentile excursion.
    #[test]
    fn detail_factor_percentile_on_the_fixture() {
        let terrain = terrain_fixture();
        let radius = terrain.radius_m();
        let cell = terrain.cell_size_m();
        let count = terrain.surface().cell_count();
        let mut ratios = Vec::new();
        for cell_id in 0..count {
            let cell_id = cell_id as u32;
            if terrain.surface().ocean(cell_id) || terrain.surface().wet_lake(cell_id) {
                continue;
            }
            let centre = terrain.surface().direction_of(cell_id);
            for direction in [centre, offset_direction(centre, 0.25 * cell, radius)] {
                let amplitude = terrain.amplitude_at(direction);
                let height = terrain.detailed_elevation_uncarved(direction, 1.0);
                let canon = terrain.canonical_elevation(direction);
                ratios.push((height - canon) / amplitude);
            }
        }
        ratios.sort_by(f64::total_cmp);
        let n = ratios.len();
        let index = ((0.01 * n as f64).ceil() as usize).saturating_sub(1);
        let percentile = ratios[index];
        let minimum = ratios[0];
        println!(
            "detail/amplitude ground 1 n {n} min {minimum:.4} p01 {percentile:.4} k {BED_DETAIL_K}"
        );
        assert!(
            minimum >= -BED_DETAIL_K,
            "minimum {minimum:.4} is below -k ({BED_DETAIL_K})"
        );
        assert!(
            (-0.376..-0.326).contains(&percentile),
            "1st percentile {percentile:.4} drifted from the measured -0.351"
        );
    }

    #[test]
    fn sparse_index_preserves_boundaries_and_empty_cells() {
        let index =
            CellIndex::from_sorted(257, vec![(0, 4), (63, 7), (63, 8), (64, 11), (256, 17)]);
        for i in 0..=257 {
            let expected: &[u32] = match i {
                0 => &[4],
                63 => &[7, 8],
                64 => &[11],
                256 => &[17],
                _ => &[],
            };
            assert_eq!(index.at(i), expected);
        }
        assert!(CellIndex::from_sorted(256, vec![]).at(128).is_empty());
    }

    #[test]
    fn broad_channels_fit_inside_the_unfaded_valley() {
        for cell in [1400., 3000., 9000.] {
            for width in [10., 500., 1200.] {
                let valley = valley_width(width, cell);
                assert!(0.6 * valley >= width * 0.5);
                assert!(valley <= (0.3 * cell).max(width));
            }
        }
    }

    #[test]
    fn bank_transitions_keep_local_flow_and_reach_midpoints() {
        let small = RiverSection::from_dimensions(12., 10., 1.).unwrap();
        let large = RiverSection::from_dimensions(1000., 100., 10.).unwrap();
        for length in [50., 20_000.] {
            let reach = Reach {
                start: 0.,
                end: length,
                section: large,
                source: None,
                previous: Some(junction(small, large)),
                next: Some(junction(large, small)),
                from_lake: false,
                to_water: false,
            };
            assert_eq!(reach.at(length * 0.5), large);
            let contact = junction(small, large);
            assert!(contact.0 > small.width_m() && contact.0 < large.width_m());
            assert_eq!(reach.at(0.).width_m(), contact.0);
            assert_eq!(reach.at(length).width_m(), contact.0);
            let mut last = contact.0;
            for j in 1..=32 {
                let s = reach.taper() * f64::from(j) / 32.;
                let local = reach.at(s);
                assert!(local.width_m() > last && local.width_m() <= large.width_m());
                assert!((local.width_m() - reach.at(length - s).width_m()).abs() < 1e-9);
                assert!(
                    (local.width_m() * local.mean_depth_m() * local.velocity_m_s()
                        - large.discharge_m3s())
                    .abs()
                        < 1e-9
                );
                assert!(
                    local.velocity_m_s() <= large.velocity_m_s().max(small.velocity_m_s()) + 1e-12
                );
                let regime = |s: RiverSection| s.velocity_m_s().powi(2) / s.mean_depth_m();
                assert!(regime(local) <= regime(small).max(regime(large)) + 1e-12);
                last = local.width_m();
            }
        }
    }

    #[test]
    fn shoreline_follows_first_water_contact_in_both_directions() {
        let wet = |x: f64| (20.0..40.).contains(&x) || x >= 70.;
        assert!((first_shore(0., 100., 0.001, wet) - 20.).abs() < 0.001);
        assert!((first_shore(100., 0., 0.001, |s| wet(100. - s)) - 80.).abs() < 0.001);
        assert_eq!(first_shore(0., 100., 0.001, |_| true), 0.);
        assert_eq!(first_shore(100., 0., 0.001, |_| false), 0.);
    }

    #[test]
    fn water_connections_end_at_the_rendered_shore() {
        let t = terrain_fixture();
        let counts = check_shores(t, &TerrainVectors::new(t));
        assert!(
            counts.into_iter().all(|n| n > 0),
            "inlets, ocean mouths and outlets: {counts:?}"
        );
    }

    fn check_shores(t: &crate::terrain::AtlasTerrain, v: &TerrainVectors) -> [usize; 3] {
        use super::super::{
            vectors::{draw_tile, Props},
            TerrainCover,
        };
        let g = &t.rivers;
        let surface = t.surface();
        let mut counts = [0; 3];
        for (idx, run) in g.runs.iter().enumerate() {
            if !run.from_lake && !run.to_water {
                continue;
            }
            let river = &surface.rivers[g.rivers[run.river as usize].surface_index as usize];
            let kind = if run.from_lake {
                2
            } else {
                usize::from(surface.ocean(river.mouth_cell))
            };
            if counts[kind] >= 3 {
                continue;
            }
            let reach = g.reach(surface, run, run.edge_count() - 1);
            let sign = if run.from_lake { 1. } else { -1. };
            let width = reach.section.width_m();
            let shore = g.shore(t, idx as u32, &reach, 12);
            let p = g.displaced_direction(idx, shore).unwrap();
            let (lon, lat) = lonlat_of(p);
            if lat.abs() > 80. {
                continue;
            }
            let px = ground_metres_per_pixel(12, lat.to_radians(), t.radius_m());
            let cover = |s| t.sample_pixel(g.displaced_direction(idx, s).unwrap(), px).1;
            assert_eq!(cover(shore + sign * px * 0.25), TerrainCover::Land);
            assert_ne!(cover(shore - sign * px * 0.25), TerrainCover::Land);
            let (x, y) = lon_lat_to_tile(lon, lat, 12);
            let lines = draw_tile(t, v, TerrainVectorLayer::Rivers, 12, x, y).unwrap();
            let id = canonical_river_id(river.source_cell);
            if run.from_lake {
                assert!(lines.iter().any(|line| matches!(&line.props,Props::River{id:found,channel:Some(ch),..} if found==&id && ch.source==Some(crate::overlay::ChannelSource::LakeOutlet))));
            }
            let mut nearest = f64::INFINITY;
            for line in lines {
                if !matches!(&line.props, Props::River{id:found,..} if found==&id) {
                    continue;
                }
                let [lon, lat] = if run.from_lake {
                    line.ring[0]
                } else {
                    *line.ring.last().unwrap()
                };
                nearest = nearest.min(great_circle(
                    p,
                    direction_from_degrees(lon, lat),
                    t.radius_m(),
                ));
            }
            assert!(
                nearest <= 0.5 * width + px,
                "river {id}, shore gap {nearest}, width {width}"
            );
            counts[kind] += 1;
        }
        counts
    }

    #[test]
    fn river_sections_follow_custom_planets() {
        use crate::terrain::AtlasTerrain;
        use daena_physical::{
            engine::{generate, Settings, WorldPreset},
            planetary::{PlanetaryConfiguration, PlanetaryPreset},
        };
        for (radius, pressure, tilt, preset) in [
            (1_000_000, 70_000, 40_000, WorldPreset::Shattered),
            (20_000_000, 180_000, 5_000, WorldPreset::Pangea),
        ] {
            let planet = PlanetaryConfiguration {
                preset: PlanetaryPreset::Custom,
                radius_metres: radius,
                surface_pressure_pa: pressure,
                axial_tilt_milli_deg: tilt,
                ..PlanetaryConfiguration::earth_like()
            };
            let settings = Settings::from_parts(831429, preset, 64, radius, 0, planet);
            let world = settings.world_settings().unwrap();
            let gravity = world.planet.atmosphere(world.radius_m).gravity_m_s2();
            let source = generate(settings, &mut daena_physical::NoopProgress).unwrap();
            let terrain = AtlasTerrain::from_source(source.source(), None).unwrap();
            assert_eq!(terrain.radius_m(), radius as f64);
            let geometry = &terrain.rivers;
            let vectors = TerrainVectors::new(&terrain);
            let counts = check_shores(&terrain, &vectors);
            assert!(
                counts.iter().sum::<usize>() > 0,
                "no shoreline at radius {radius}"
            );
            let mut transitions = 0;
            let mut min_aspect = f64::INFINITY;
            for run in &geometry.runs {
                for edge in 0..run.edge_count() {
                    let reach = geometry.reach(terrain.surface(), run, edge);
                    for s in [reach.start, reach.end] {
                        let local = reach.at(s);
                        if local.width_m() == reach.section.width_m() {
                            continue;
                        }
                        transitions += 1;
                        min_aspect = min_aspect.min(local.width_m() / local.mean_depth_m());
                        assert_eq!(local.discharge_m3s(), reach.section.discharge_m3s());
                        assert!(local.velocity_m_s().powi(2) <= gravity * local.mean_depth_m());
                    }
                }
            }
            assert!(min_aspect >= 2. - 1e-10, "width/depth {min_aspect}");
            assert!(transitions > 0, "no transitions at radius {radius}");
            let mut checked = 0;
            for (index, run) in geometry.runs.iter().enumerate() {
                let river = &terrain.surface().rivers
                    [geometry.rivers[run.river as usize].surface_index as usize];
                let section = river.sections[run.first_section as usize];
                let mid = geometry.boundary(run, 1) * 0.5;
                let [lon, lat] =
                    direction_lonlat(geometry.displaced_direction(index, mid).unwrap());
                if lat.abs() > 80. {
                    continue;
                }
                let sample = terrain.inspect_sample(
                    (lon * 1e6).round() as i32,
                    (lat * 1e6).round() as i32,
                    12,
                );
                if sample.surface != "land" {
                    continue;
                }
                let reading = sample.river.expect("river on the drawn centre-line");
                assert_eq!(reading.id, canonical_river_id(river.source_cell));
                assert_eq!(
                    reading.speed_mm_s,
                    (section.velocity_m_s() * 1000.).round() as u64
                );
                let (x, y) = lon_lat_to_tile(lon, lat, 12);
                let bytes = render_terrain_vector_tile(
                    &terrain,
                    &vectors,
                    TerrainVectorLayer::Rivers,
                    12,
                    x,
                    y,
                )
                .unwrap();
                let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                let pixels = section.width_m()
                    / ground_metres_per_pixel(12, lat.to_radians(), radius as f64);
                let resolution =
                    super::super::vectors::WEB_MERCATOR_CIRCUMFERENCE / f64::from(256 << 12);
                assert!(
                    json["features"].as_array().unwrap().iter().any(|f| {
                        let props = &f["properties"];
                        props["id"] == reading.id
                            && (props["projected_width_m"].as_f64().unwrap() / resolution - pixels)
                                .abs()
                                < 0.001
                    }),
                    "radius {radius}, {lon} {lat}, width {pixels} px"
                );
                checked += 1;
                if checked == 4 {
                    break;
                }
            }
            assert_eq!(checked, 4, "radius {radius}");
        }
    }

    #[test]
    fn reaches_match_directed_engine_sections_and_pin_junctions() {
        let terrain = terrain_fixture();
        let geometry = &terrain.rivers;
        let surface = terrain.surface();
        let mut edges = 0;
        let mut joins = 0;
        let mut incoming = HashMap::<u32, Vec<(RiverSection, bool)>>::new();
        for run in &geometry.runs {
            if !run.from_lake && !run.to_water {
                let path =
                    &surface.rivers[geometry.rivers[run.river as usize].surface_index as usize];
                let cell = path.cells[run.first_section as usize + run.edge_count()];
                let section = geometry.section(surface, run, f64::from(run.length_m));
                incoming
                    .entry(cell)
                    .or_default()
                    .push((section, run.end_join != TOOL_SURFACE_NONE));
            }
        }
        for (index, run) in geometry.runs.iter().enumerate() {
            let river = &surface.rivers[geometry.rivers[run.river as usize].surface_index as usize];
            let first = run.first_section as usize;
            for (i, (reach, _)) in geometry
                .section_spans(surface, index as u32, 0., f64::MAX)
                .enumerate()
            {
                let Reach {
                    start: a,
                    end: b,
                    section,
                    ..
                } = reach;
                let expected = if run.from_lake {
                    Some(crate::overlay::ChannelSource::LakeOutlet)
                } else {
                    surface
                        .glacier_melt(river.cells[first + i])
                        .then_some(crate::overlay::ChannelSource::GlacierMelt)
                };
                assert_eq!(reach.source, expected);
                assert_eq!(section, river.sections[first + i]);
                assert_eq!(section, geometry.section(surface, run, (a + b) * 0.5));
                edges += usize::from(!run.from_lake);
            }
            if run.from_lake {
                let start = geometry.displaced_direction(index, 0.).unwrap();
                let wet = surface.cell_at_direction(start);
                assert!(surface.overflowing_lake(wet));
                assert_eq!(surface.receiver(wet), river.source_cell);
                let stage = f64::from(surface.lake(surface.lake_id(wet)).unwrap().level_mm) / 1000.;
                assert_eq!(geometry.bed[run.start as usize], stage as f32);
                continue;
            }
            if first > 0 {
                joins += 1;
                let downstream = geometry.section(surface, run, 0.);
                let arrivals = &incoming[&river.cells[first]];
                assert_eq!(arrivals.iter().filter(|(_, main)| *main).count(), 1);
                for &(upstream, main) in arrivals {
                    assert!(upstream.width_m() <= downstream.width_m());
                    if main {
                        assert_eq!(upstream.width_m(), downstream.width_m());
                        assert_eq!(upstream.mean_depth_m(), downstream.mean_depth_m());
                        assert!(arrivals
                            .iter()
                            .all(|(s, _)| s.discharge_m3s() <= upstream.discharge_m3s()));
                    }
                }
                let [lon, lat] = direction_lonlat(surface.direction_of(river.cells[first]));
                let sample = terrain.inspect_sample(
                    (lon * 1e6).round() as i32,
                    (lat * 1e6).round() as i32,
                    12,
                );
                if sample.surface == "land" {
                    let combined = sample.river.unwrap();
                    assert_eq!(combined.id, canonical_river_id(river.source_cell));
                    assert_eq!(
                        combined.discharge_l_s,
                        (river.sections[first].discharge_m3s() * 1000.).round() as u64
                    );
                }
            }
            for (s, cell) in [
                (0., river.cells[first]),
                (
                    f64::from(run.length_m),
                    river.cells[first + run.edge_count()],
                ),
            ] {
                let p = geometry.displaced_direction(index, s).unwrap();
                assert!(dot(p, surface.direction_of(cell)) > 1. - 1e-12);
            }
        }
        assert_eq!(
            edges,
            surface
                .rivers
                .iter()
                .map(|r| r.sections.len())
                .sum::<usize>()
        );
        assert!(joins > 0);
    }

    #[test]
    fn river_index_keeps_short_dateline_crossings() {
        for sign in [-1., 1.] {
            let points = [(0., [sign * 179., -4.]), (20., [-sign * 179., 2.])];
            let parts = split_marked(&points);
            assert_eq!(
                parts,
                vec![
                    vec![points[0], (10., [sign * 180., -1.])],
                    vec![(10., [-sign * 180., -1.]), points[1]]
                ]
            );
        }
    }

    #[test]
    fn river_inspect_follows_flow_and_measures_the_carved_section() {
        let terrain = terrain_fixture();
        let g = &terrain.rivers;
        let surface = terrain.surface();
        let mut checked = 0;
        for (index, run) in g.runs.iter().enumerate() {
            for (reach, _) in g.section_spans(surface, index as u32, 0., f64::MAX) {
                let Reach {
                    start: a,
                    end: b,
                    section,
                    ..
                } = reach;
                let s = a + (b - a) * 0.25;
                let p = g.displaced_direction(index, s).unwrap();
                let [lon, lat] = direction_lonlat(p);
                if lat.abs() > 80. {
                    continue;
                }
                let sample = terrain.inspect_sample(
                    (lon * 1e6).round() as i32,
                    (lat * 1e6).round() as i32,
                    12,
                );
                if sample.surface != "land" {
                    continue;
                }
                let reading = sample.river.expect("land channel is inspectable");
                assert_eq!(reading.source, reach.source);
                let seasonal = terrain
                    .for_month(Some(4.try_into().unwrap()))
                    .inspect_sample((lon * 1e6).round() as i32, (lat * 1e6).round() as i32, 12);
                assert_eq!(seasonal.river.as_ref(), Some(&reading));
                assert_eq!(
                    reading.id,
                    canonical_river_id(g.rivers[run.river as usize].source_cell)
                );
                assert_eq!(reading.width_mm, (section.width_m() * 1000.).round() as u64);
                assert_eq!(
                    reading.mean_depth_mm,
                    (section.mean_depth_m() * 1000.).round() as u64
                );
                assert_eq!(
                    reading.speed_mm_s,
                    (section.velocity_m_s() * 1000.).round() as u64
                );
                assert_eq!(
                    reading.discharge_l_s,
                    (section.discharge_m3s() * 1000.).round() as u64
                );
                let [next_lon, next_lat] =
                    direction_lonlat(g.displaced_direction(index, s + 5.).unwrap());
                let angle = f64::from(reading.bearing_deg).to_radians();
                let east = (next_lon - lon).to_radians().sin() * lat.to_radians().cos();
                let north = (next_lat - lat).to_radians();
                assert!(east * angle.sin() + north * angle.cos() > 0.99 * east.hypot(north));
                let json = serde_json::to_value(reading).unwrap();
                assert!(json["speedMmS"].is_number() && json["dischargeLS"].is_number());
                checked += 1;
            }
        }
        assert!(checked > 10);
    }

    #[test]
    fn amplitude_and_valley_stay_inside_half_a_cell() {
        let terrain = terrain_fixture();
        let cell = terrain.cell_size_m();
        for run in &terrain.rivers.runs {
            let amp = f64::from(run.amp_cap_m);
            let valley = f64::from(run.valley_m);
            let lambda = f64::from(run.lambda_m);
            assert!(amp + valley <= 0.5 * cell + 1e-6);
            assert!(amp * std::f64::consts::TAU / lambda <= MEANDER_SLOPE_LIMIT + 1e-9);
            assert!(lambda + 1e-6 >= MIN_MEANDER_M);
            assert!(lambda + 1e-6 >= 12.0 * f64::from(run.max_width_m));
        }
        let bytes = terrain.river_geometry_bytes();
        assert!(bytes < 8 * 1024 * 1024, "n=64 river geometry {bytes} bytes");
    }

    #[test]
    fn meander_holds_the_run_ends() {
        let terrain = terrain_fixture();
        for (index, run) in terrain.rivers.runs.iter().enumerate() {
            let length = f64::from(run.length_m);
            let start = terrain
                .rivers
                .displaced_direction(index, 0.0)
                .expect("start");
            let end = terrain
                .rivers
                .displaced_direction(index, length)
                .expect("end");
            let start_xyz = normalize(f64_3(terrain.rivers.xyz[run.start as usize]));
            let end_xyz = normalize(f64_3(
                terrain.rivers.xyz[(run.start + run.count - 1) as usize],
            ));
            assert!(
                great_circle(start, start_xyz, terrain.radius_m()) < 1.0,
                "run {index} start moved"
            );
            assert!(
                great_circle(end, end_xyz, terrain.radius_m()) < 1.0,
                "run {index} end moved"
            );
        }
    }

    #[test]
    fn analytic_samples_sit_on_the_carve_centre_line() {
        let terrain = terrain_fixture();
        let mut checked = 0usize;
        for (index, run) in terrain.rivers.runs.iter().enumerate() {
            if terrain.rivers.rivers[run.river as usize].order < 2 {
                continue;
            }
            let length = f64::from(run.length_m);
            let mut s = 0.0;
            while s <= length {
                let direction = terrain
                    .rivers
                    .displaced_direction(index, s)
                    .expect("sample");
                let cell = terrain.surface().cell_at_direction(direction);
                let distance = terrain.rivers.displaced_distance(direction, cell);
                let along = terrain.rivers.distance_along_run(direction, index);
                let listed = terrain.rivers.listed_segments(cell);
                let wet = terrain.surface().wet_lake(cell);
                let ocean = terrain.surface().ocean(cell);
                assert!(
                    distance < 1.0,
                    "run {index} s {s} indexed {distance} m along {along} m cell {cell} wet {wet} ocean {ocean} segs {listed}"
                );
                checked += 1;
                s += 250.0;
            }
        }
        assert!(checked > 20, "expected order >= 2 samples, got {checked}");
    }

    #[test]
    fn order_one_rivers_do_not_carve_at_zoom_5() {
        let terrain = terrain_fixture();
        let mut checked = 0usize;
        for (index, run) in terrain.rivers.runs.iter().enumerate() {
            if terrain.rivers.rivers[run.river as usize].order != 1 {
                continue;
            }
            let length = f64::from(run.length_m);
            let mut s = length * 0.5;
            if length > terrain.cell_size_m() {
                s = terrain.cell_size_m();
            }
            let Some(direction) = terrain.rivers.displaced_direction(index, s) else {
                continue;
            };
            let cell = terrain.surface().cell_at_direction(direction);
            if terrain.surface().wet_lake(cell) || terrain.surface().ocean(cell) {
                continue;
            }
            let (lat, _) = lonlat_of(direction);
            let ground = ground_metres_per_pixel(5, lat.to_radians(), terrain.radius_m());
            // A wider river in the same cell may still carve. Order 1 itself
            // is below both fade thresholds at every Web Mercator z5 pixel.
            if !terrain.rivers.cell_is_all_faded(cell, ground) {
                continue;
            }
            let carved = terrain.sample_pixel(direction, ground).0;
            let plain = terrain.detailed_elevation_uncarved(direction, ground);
            assert!(
                (carved - plain).abs() < 1e-4,
                "order-1 run {index} changed by {} m at z5",
                carved - plain
            );
            checked += 1;
        }
        assert!(checked > 0, "fixture has no order-1 river");
    }

    /// Where the valley is wider than 3 px (`V > 3 · ground`), the carved centre
    /// is at most both uncarved shoulders at `±V`, within 0.5 m.
    ///
    /// The sea + 1 m floor holds some thalwegs. A shoulder there can sit a few
    /// metres lower, and the cut does not go through that floor. Those samples
    /// are counted on their own.
    #[test]
    fn rivers_stay_in_valleys_at_high_zoom() {
        let terrain = terrain_fixture();
        let (max_segs, nonempty, listed) = terrain.rivers.segment_list_stats();
        let mean = if nonempty == 0 {
            0.0
        } else {
            listed as f64 / f64::from(nonempty)
        };
        println!("n=64 index max {max_segs} nonempty {nonempty} mean {mean:.2}");
        let sea_floor = terrain.sea_m + BED_ABOVE_SEA_M;
        let mut checked = 0usize;
        let mut failed = 0usize;
        let mut floor_bound = 0usize;
        let mut submerged = 0usize;
        let mut worst = 0.0f64;
        let mut worst_msg = String::new();
        for zoom in [10u32, 12] {
            for (index, run) in terrain.rivers.runs.iter().enumerate() {
                let order = terrain.rivers.rivers[run.river as usize].order;
                if order < 2 {
                    continue;
                }
                let length = f64::from(run.length_m);
                let mut s = 0.0;
                while s <= length {
                    let Some(frame) = terrain.rivers.frame_at(index, s) else {
                        s += 400.0;
                        continue;
                    };
                    let (lat, _) = lonlat_of(frame.position);
                    let ground =
                        ground_metres_per_pixel(zoom, lat.to_radians(), terrain.radius_m());
                    if frame.valley_m <= 3.0 * ground {
                        s += 400.0;
                        continue;
                    }
                    let centre_cell = terrain.surface().cell_at_direction(frame.position);
                    if terrain.surface().wet_lake(centre_cell)
                        || terrain.surface().ocean(centre_cell)
                    {
                        s += 400.0;
                        continue;
                    }
                    let plus = shift_metres(
                        frame.position,
                        frame.normal,
                        frame.valley_m,
                        terrain.radius_m(),
                    );
                    let minus = shift_metres(
                        frame.position,
                        frame.normal,
                        -frame.valley_m,
                        terrain.radius_m(),
                    );
                    if water_cell(terrain, plus) || water_cell(terrain, minus) {
                        s += 400.0;
                        continue;
                    }
                    let (plain, carved) = terrain.carve_pair(frame.position, ground);
                    assert!(
                        carved <= plain + 1e-3,
                        "carve raised z{zoom} order {order} s {s:.0} by {}",
                        carved - plain
                    );
                    // A shoreline can cross the nearest dry cell. On the
                    // submerged side the original bed must survive intact.
                    if terrain.classify(frame.position, plain).0 != super::super::TerrainCover::Land
                    {
                        assert_eq!(carved, plain, "trench beyond the shore");
                        submerged += 1;
                        s += 400.;
                        continue;
                    }
                    // Shoulders are the uncarved field. At `±V` this river's blend is
                    // already back to that field; a second river must not decide it.
                    let plus_h = terrain.carve_pair(plus, ground).0;
                    let minus_h = terrain.carve_pair(minus, ground).0;
                    // The two shoulders must also lie on dry land. The
                    // interpolated bank can cross a dry parent cell.
                    if [(plus, plus_h), (minus, minus_h)]
                        .into_iter()
                        .any(|(p, h)| terrain.classify(p, h).0 != super::super::TerrainCover::Land)
                    {
                        s += 400.;
                        continue;
                    }
                    checked += 1;
                    let over = (carved - plus_h).max(carved - minus_h);
                    if over > 0.5 {
                        let held = plain > sea_floor && carved <= sea_floor + 0.5;
                        if held {
                            floor_bound += 1;
                        } else {
                            failed += 1;
                        }
                        if over > worst {
                            worst = over;
                            worst_msg = format!(
                                "z{zoom} order {order} s {s:.0} carved {carved:.2} plain {plain:.2} +V {plus_h:.2} -V {minus_h:.2} over {over:.2} floor {held}"
                            );
                        }
                    }
                    s += 400.0;
                }
            }
        }
        let floor_rate = if checked == 0 {
            1.0
        } else {
            floor_bound as f64 / checked as f64
        };
        println!(
            "valley checks {checked} unbound failures {failed} sea-floor {floor_bound} ({floor_rate:.6}) worst {worst:.2} m {worst_msg}"
        );
        assert!(submerged > 0, "no submerged approaches checked");
        assert!(checked > 10, "valley checks {checked}");
        assert!(
            failed == 0,
            "valley failures {failed}/{checked} worst {worst_msg}"
        );
    }

    #[test]
    fn vector_line_matches_the_carve_centre_line() {
        let terrain = terrain_fixture();
        let vectors = TerrainVectors::new(terrain);
        let run = terrain
            .rivers
            .runs
            .iter()
            .enumerate()
            .filter(|(_, run)| terrain.rivers.rivers[run.river as usize].order >= 2)
            .max_by(|(_, a), (_, b)| a.length_m.total_cmp(&b.length_m))
            .map(|(index, _)| index)
            .expect("order >= 2 river");
        let length = f64::from(terrain.rivers.runs[run].length_m);
        let direction = terrain
            .rivers
            .displaced_direction(run, length * 0.5)
            .expect("midpoint");
        let (lon, lat) = lonlat_of(direction);
        let (x, y) = lon_lat_to_tile(lon, lat, 12);
        let bytes =
            render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Rivers, 12, x, y)
                .expect("tile");
        let features = serde_json::from_slice::<serde_json::Value>(&bytes).expect("json");
        let features = features["features"].as_array().expect("features");
        assert!(!features.is_empty(), "river tile {x}/{y} is empty");
        let mut checked = 0usize;
        for feature in features {
            let width = feature["properties"]["channel_width_m"].as_f64().unwrap();
            assert!(width > 0.0);
            let line = feature["geometry"]["coordinates"].as_array().unwrap();
            for pair in line.windows(2) {
                for t in [0.0, 0.5, 1.0] {
                    let lon = pair[0][0].as_f64().unwrap()
                        + t * (pair[1][0].as_f64().unwrap() - pair[0][0].as_f64().unwrap());
                    let lat = pair[0][1].as_f64().unwrap()
                        + t * (pair[1][1].as_f64().unwrap() - pair[0][1].as_f64().unwrap());
                    let direction = direction_from_degrees(lon, lat);
                    let cell = terrain.surface().cell_at_direction(direction);
                    let distance = terrain.rivers.displaced_distance(direction, cell);
                    let ground = ground_metres_per_pixel(12, lat.to_radians(), terrain.radius_m());
                    assert!(
                        distance <= 0.5 * ground + 2.0,
                        "vector point {lon},{lat} is {distance:.1} m off the centre-line (half pixel {:.1})",
                        0.5 * ground
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 4, "checked {checked} vector samples");
    }

    #[test]
    fn river_tiles_match_across_threads_and_seams() {
        use rayon::ThreadPoolBuilder;

        let terrain = terrain_fixture();
        let (lon, lat) = terrain
            .river_site(Some(2))
            .or_else(|| terrain.river_site(None))
            .expect("fixture has a river");
        let z = 11u32;
        let (x, y) = lon_lat_to_tile(lon, lat, z);
        let once = render_pixels(terrain, &relief_style(), z, x * 256, y * 256, 256, 256, 1);
        let pool = ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("pool");
        let serial = pool
            .install(|| render_pixels(terrain, &relief_style(), z, x * 256, y * 256, 256, 256, 1));
        assert_eq!(
            once, serial,
            "relief river tile depends on the thread count"
        );
        let geometry = &terrain.rivers;
        let serial_index = pool.install(|| {
            build_index(
                terrain.surface(),
                &geometry.xyz,
                &geometry.segs,
                &geometry.runs,
                geometry.cell_m,
                geometry.radius_m,
            )
        });
        assert_eq!(serial_index.ids, geometry.index.ids);
        assert_eq!(serial_index.offsets, geometry.index.offsets);
        let vector = || {
            render_terrain_vector_tile(
                terrain,
                &TerrainVectors::new(terrain),
                TerrainVectorLayer::Rivers,
                z,
                x,
                y,
            )
            .unwrap()
        };
        assert_eq!(vector(), pool.install(vector));
        let imagery = render_imagery_pixels(terrain, z, x * 256, y * 256, 256, 256, 1);
        let imagery_serial =
            pool.install(|| render_imagery_pixels(terrain, z, x * 256, y * 256, 256, 256, 1));
        assert_eq!(
            imagery, imagery_serial,
            "imagery river tile depends on the thread count"
        );

        let gx = x.saturating_sub(0) * 256;
        let gy = y * 256;
        let wide = render_pixels(terrain, &relief_style(), z, gx, gy, 512, 256, 1);
        let left = render_pixels(terrain, &relief_style(), z, gx, gy, 256, 256, 1);
        let right_x = gx + 256;
        let right = render_pixels(terrain, &relief_style(), z, right_x, gy, 256, 256, 1);
        for row in 0..256usize {
            let wide_row = row * 512 * 4;
            assert_eq!(
                &wide[wide_row..wide_row + 256 * 4],
                &left[row * 256 * 4..(row + 1) * 256 * 4]
            );
            assert_eq!(
                &wide[wide_row + 256 * 4..wide_row + 512 * 4],
                &right[row * 256 * 4..(row + 1) * 256 * 4]
            );
        }
    }

    fn relief_style() -> crate::style::AtlasStyle {
        crate::style::load_style(crate::style::RELIEF_STYLE_ID)
            .expect("relief")
            .0
    }

    fn lonlat_of(direction: [f64; 3]) -> (f64, f64) {
        let lonlat = direction_lonlat(direction);
        (lonlat[0], lonlat[1])
    }

    fn offset_direction(direction: [f64; 3], metres: f64, radius_m: f64) -> [f64; 3] {
        let axis = if direction[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let tangent = normalize(cross(direction, axis));
        let angle = metres / radius_m;
        normalize(add(
            scale(direction, angle.cos()),
            scale(tangent, angle.sin()),
        ))
    }

    fn direction_from_degrees(lon: f64, lat: f64) -> [f64; 3] {
        let lat = lat.to_radians();
        let lon = lon.to_radians();
        let cos_lat = lat.cos();
        [cos_lat * lon.cos(), cos_lat * lon.sin(), lat.sin()]
    }

    fn water_cell(terrain: &crate::terrain::AtlasTerrain, direction: [f64; 3]) -> bool {
        let cell = terrain.surface().cell_at_direction(direction);
        terrain.surface().wet_lake(cell) || terrain.surface().ocean(cell)
    }
}
