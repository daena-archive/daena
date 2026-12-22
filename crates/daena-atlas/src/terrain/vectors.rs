//! Per-tile GeoJSON for coastline, ice edge, lakes, rivers, streams, and contours.
//!
//! The lattice sits on the zoom's scale-1 pixel grid, one node every two
//! pixels, with one node of halo. Shared tile edges therefore sample `h(p)`
//! at the same directions. Rivers use the terrain's displaced centre-line,
//! the same curve carved into `h(p)`.

use std::collections::BTreeMap;

use rayon::prelude::*;

use super::render::{
    direction_from_lon_lat, ground_metres_per_pixel, mercator_longitude, mercator_world_px,
};
use super::rivers::{ExportedPiece as RiverPiece, ExportedRiver as PreparedRiver};
use super::streams::{self, StreamLine};
use super::{AtlasTerrain, TerrainCover};
use crate::projection::AtlasProjection;
use crate::AtlasError;

const TILE_PX: f64 = 256.0;
const LATTICE_STEP_PX: f64 = 2.0;
/// 129 nodes across the tile, plus one node of halo on each side.
const NODE_SPAN: usize = 131;
const HALO_PX: f64 = LATTICE_STEP_PX;
const FIELD_FLOOR_M: f64 = 0.01;
/// Keeps a simplified river inside half a pixel of the carved centre-line.
const RIVER_SIMPLIFY_PX: f64 = 0.35;
const COORD_SCALE: f64 = 1_000_000.0;

/// One vector layer of a terrain tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TerrainVectorLayer {
    Coastline,
    IceEdge,
    Wind,
    Currents,
    Lakes,
    Rivers,
    Contours,
    Streams,
}

impl TerrainVectorLayer {
    /// Parse a tile suffix: `coastline`, `ice-edge`, `wind`, `ocean-currents`, `lakes`, `rivers`, `streams`, or `contours`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "ice-edge" => Some(Self::IceEdge),
            "wind" => Some(Self::Wind),
            "ocean-currents" => Some(Self::Currents),
            "coastline" => Some(Self::Coastline),
            "lakes" => Some(Self::Lakes),
            "rivers" => Some(Self::Rivers),
            "contours" => Some(Self::Contours),
            "streams" => Some(Self::Streams),
            _ => None,
        }
    }

    /// Stable layer id used in the tile URL.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::IceEdge => "ice-edge",
            Self::Wind => "wind",
            Self::Currents => "ocean-currents",
            Self::Coastline => "coastline",
            Self::Lakes => "lakes",
            Self::Rivers => "rivers",
            Self::Contours => "contours",
            Self::Streams => "streams",
        }
    }
}

/// Smoothed canonical rivers for one [`AtlasTerrain`].
///
/// Retain only bounds and arc intervals. Tiles sample the original curves.
pub struct TerrainVectors {
    rivers: Vec<PreparedRiver>,
    first_river_zoom: Option<u32>,
    has_ocean: bool,
    has_land: bool,
    has_lakes: bool,
}

impl TerrainVectors {
    /// Clip geometry for the centre-lines already built on `terrain`.
    #[must_use]
    pub fn new(terrain: &AtlasTerrain) -> Self {
        let step = (terrain.cell_size_m() / 8.0).clamp(250.0, 2_000.0);
        let rivers = terrain.rivers.export_rivers(step);
        let max_order = rivers
            .iter()
            .filter(|river| !river.pieces.is_empty())
            .map(|river| river.order)
            .max();
        Self {
            rivers,
            first_river_zoom: max_order.and_then(first_river_zoom),
            has_ocean: terrain.ocean.contains(&1),
            has_land: terrain.ocean.contains(&0),
            has_lakes: terrain.wet.contains(&1),
        }
    }

    /// Earliest level at which the order filter admits a river in this epoch.
    #[must_use]
    pub fn first_river_zoom(&self) -> Option<u32> {
        self.first_river_zoom
    }

    /// Only report absences supported by the entire epoch. Ice and currents
    /// may also depend on the month or local conditions.
    #[must_use]
    pub fn empty_terrain_layers(&self) -> Vec<&'static str> {
        let mut empty = Vec::new();
        if !self.has_ocean {
            empty.extend(["sea-temperature", "ocean-currents"]);
        }
        if !self.has_ocean || !self.has_land {
            empty.push("coastlines");
        }
        if !self.has_land {
            empty.push("streams");
        }
        if !self.has_lakes {
            empty.push("lakes");
        }
        if self.first_river_zoom.is_none() {
            empty.push("rivers");
        }
        empty
    }

    /// Bytes retained by the smoothed polylines, including spare capacity.
    #[must_use]
    pub fn storage_bytes(&self) -> usize {
        let mut bytes = self.rivers.capacity() * std::mem::size_of::<PreparedRiver>();
        for river in &self.rivers {
            bytes += river.id.capacity();
            bytes += river.pieces.len() * std::mem::size_of::<RiverPiece>();
        }
        bytes
    }
}

struct Node {
    px: [f64; 2],
    height: f64,
    cover: TerrainCover,
    lake_shore: Option<f64>,
    ice: f64,
}

#[derive(Clone, Copy)]
pub(super) struct RiverChannel {
    pub(super) width_m: f64,
    pub(super) mean_depth_m: f64,
    pub(super) projected_width_m: f64,
    pub(super) bank_fraction: f32,
    pub(super) source: Option<crate::overlay::ChannelSource>,
}

#[derive(Clone)]
pub(super) enum Props {
    Flow {
        width_tenths: u8,
    },
    Empty,
    River {
        id: String,
        order: u16,
        channel: Option<RiverChannel>,
    },
    Contour {
        elevation_m: i32,
        index: bool,
    },
    Stream {
        id: String,
        order: u16,
        accumulation: u32,
        glacier_melt: bool,
    },
}

pub(super) struct Drawn {
    pub(super) props: Props,
    pub(super) ring: Vec<[f64; 2]>,
}

/// GeoJSON `FeatureCollection` for one layer of one Web Mercator tile.
///
/// Coordinates are longitude, latitude in degrees, rounded to 1e-6°.
/// The bytes do not depend on the Rayon thread count.
pub fn render_terrain_vector_tile(
    terrain: &AtlasTerrain,
    vectors: &TerrainVectors,
    layer: TerrainVectorLayer,
    z: u32,
    x: u32,
    y: u32,
) -> Result<Vec<u8>, AtlasError> {
    Ok(encode_collection(&draw_tile(
        terrain, vectors, layer, z, x, y,
    )?))
}

pub(super) fn draw_tile(
    terrain: &AtlasTerrain,
    vectors: &TerrainVectors,
    layer: TerrainVectorLayer,
    z: u32,
    x: u32,
    y: u32,
) -> Result<Vec<Drawn>, AtlasError> {
    validate_tile(z, x, y)?;
    let drawn = match layer {
        TerrainVectorLayer::Wind => flow_lines(terrain, z, x, y, false),
        TerrainVectorLayer::Currents => flow_lines(terrain, z, x, y, true),
        TerrainVectorLayer::IceEdge => ice_edge(terrain, z, x, y),
        TerrainVectorLayer::Coastline => coastline(terrain, z, x, y),
        TerrainVectorLayer::Lakes => lakes(terrain, z, x, y),
        TerrainVectorLayer::Rivers => rivers(terrain, vectors, z, x, y),
        TerrainVectorLayer::Contours => contours(terrain, z, x, y),
        TerrainVectorLayer::Streams => streams(terrain, z, x, y),
    };
    Ok(drawn)
}

fn validate_tile(z: u32, x: u32, y: u32) -> Result<(), AtlasError> {
    if z > super::TERRAIN_MAX_ZOOM {
        return Err(AtlasError::invalid("atlas terrain zoom exceeds 12"));
    }
    let n = 1u32
        .checked_shl(z)
        .ok_or_else(|| AtlasError::invalid("atlas terrain zoom exceeds 12"))?;
    if x >= n || y >= n {
        return Err(AtlasError::invalid(
            "atlas terrain tile is outside the zoom",
        ));
    }
    Ok(())
}

fn first_river_zoom(order: u16) -> Option<u32> {
    (0..=super::TERRAIN_MAX_ZOOM).find(|&zoom| order >= min_strahler_order(zoom))
}

/// Lowest Strahler order drawn at `z`.
///
/// Earthlike worlds at n=512 and n=1024 top out at order 5 (17 rivers). The
/// brief's order-6 band is empty, so the ladder starts at 5. Order 1 stays
/// off until z 11, where a tile is small enough for creeks.
pub(super) fn min_strahler_order(z: u32) -> u16 {
    match z {
        0..=2 => 5,
        3..=4 => 4,
        5..=6 => 3,
        7..=10 => 2,
        _ => 0,
    }
}

fn contour_interval_m(z: u32) -> i32 {
    match z {
        0..=6 => 500,
        7..=8 => 200,
        9..=10 => 100,
        _ => 50,
    }
}

fn node_gx(tile_x: u32, col: usize) -> f64 {
    f64::from(tile_x) * TILE_PX + LATTICE_STEP_PX * (col as f64 - 1.0)
}

fn node_gy(tile_y: u32, row: usize) -> f64 {
    f64::from(tile_y) * TILE_PX + LATTICE_STEP_PX * (row as f64 - 1.0)
}

fn sample_nodes(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Node> {
    let world = mercator_world_px(z);
    let radius = terrain.radius_m();
    let mut nodes = Vec::with_capacity(NODE_SPAN * NODE_SPAN);
    nodes.resize_with(NODE_SPAN * NODE_SPAN, || Node {
        px: [0.0, 0.0],
        height: 0.0,
        cover: TerrainCover::Land,
        lake_shore: None,
        ice: 0.,
    });
    nodes
        .par_chunks_mut(NODE_SPAN)
        .enumerate()
        .for_each(|(row, chunk)| {
            let gy = node_gy(y, row);
            let lat = terrain.projection.latitude(gy, world);
            let ground = ground_metres_per_pixel(z, lat, radius);
            for (col, node) in chunk.iter_mut().enumerate() {
                let gx = node_gx(x, col);
                let lon = mercator_longitude(gx, world);
                let direction = direction_from_lon_lat(lon, lat);
                let sample = terrain.sample_fields(direction, ground);
                *node = Node {
                    px: [gx, gy],
                    height: sample.height,
                    cover: sample.cover,
                    lake_shore: sample.lake.map(|b| b.shore()),
                    ice: sample.ice.extent,
                };
            }
        });
    nodes
}

fn any_lake_in_stencils(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> bool {
    let world = mercator_world_px(z);
    for row in 0..NODE_SPAN {
        let gy = node_gy(y, row);
        let lat = terrain.projection.latitude(gy, world);
        for col in 0..NODE_SPAN {
            let gx = node_gx(x, col);
            let lon = mercator_longitude(gx, world);
            let direction = direction_from_lon_lat(lon, lat);
            if terrain
                .surface()
                .bilinear_stencil(direction)
                .0
                .iter()
                .any(|&id| terrain.wet[id as usize] != 0)
            {
                return true;
            }
        }
    }
    false
}

fn signed_magnitude(height: f64, level: f64, inside: bool) -> f64 {
    let magnitude = (height - level).abs().max(FIELD_FLOOR_M);
    if inside {
        -magnitude
    } else {
        magnitude
    }
}

fn coastline(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    let nodes = sample_nodes(terrain, z, x, y);
    let sea = terrain.sea_level_m();
    let mut fields = Vec::with_capacity(nodes.len());
    let mut saw_ocean = false;
    let mut saw_other = false;
    for node in &nodes {
        if node.cover == TerrainCover::Ocean {
            saw_ocean = true;
        } else {
            saw_other = true;
        }
        fields.push(signed_magnitude(
            node.height,
            sea,
            node.cover == TerrainCover::Ocean,
        ));
    }
    if !saw_ocean || !saw_other {
        return Vec::new();
    }
    finish_lattice(
        terrain.projection,
        z,
        x,
        y,
        &march(&nodes, &fields),
        Props::Empty,
    )
}

/// Check the swept disc of a round stroke, including the cap beyond
/// the last vertex. Sample the same pixel centres as both Studio rasters.
/// The previous step already checked the disc at the shared endpoint.
fn open_stroke(
    a: [f64; 2],
    b: [f64; 2],
    radius: f64,
    previous_radius: f64,
    samples_per_pixel: f64,
    mut open: impl FnMut([f64; 2]) -> bool,
) -> bool {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    // A whole terrain cell can disappear between display samples at
    // overview zoom. Follow the centre at half-cell intervals as well.
    let n = (dx.hypot(dy) * samples_per_pixel - 1e-8).ceil().max(1.) as usize;
    for i in usize::from(previous_radius > 0.)..=n {
        let t = i as f64 / n as f64;
        if !open([a[0] + t * dx, a[1] + t * dy]) {
            return false;
        }
    }
    for scale in [1., 2.] {
        let range = |i: usize| {
            let lo = (a[i].min(b[i]) - radius) * scale - 0.5;
            let hi = (a[i].max(b[i]) + radius) * scale - 0.5;
            lo.ceil() as i32..=hi.floor() as i32
        };
        for y in range(1) {
            for x in range(0) {
                let p = [(f64::from(x) + 0.5) / scale, (f64::from(y) + 0.5) / scale];
                if (p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2) <= previous_radius.powi(2)
                    && previous_radius > 0.
                {
                    continue;
                }
                if point_segment_distance(p, a, b) <= radius && !open(p) {
                    return false;
                }
            }
        }
    }
    true
}

/// Use the same cover and seasonal ice decision as the raster. In deep
/// water we can rule out land before evaluating the terrain octaves.
fn open_water(
    terrain: &AtlasTerrain,
    direction: [f64; 3],
    ground: f64,
    row: &mut super::RowDetail,
) -> bool {
    if ground < terrain.cell_size_m {
        let p = super::unit(direction);
        let point = super::CubePoint::from(p);
        let (cells, weights) = terrain.surface.bilinear_stencil(point);
        if cells.iter().all(|&i| terrain.ocean[i as usize] != 0)
            && terrain.ocean[terrain.surface.cell_at_direction(p) as usize] != 0
        {
            // The first three octaves subtract a weighted average of
            // values in the same interval (span 2). Each later octave
            // is bounded by 1 + |RIDGED_NOISE_MEAN| < 2. The weights
            // 1, 1/2, ... sum to less than 2. Ocean has no land micro-
            // relief, and river carving and the ocean pull only lower it.
            let (height, amplitude) = terrain.base_fields(p, point);
            if height + 4. * amplitude < terrain.sea_m {
                return super::imagery::pack_ice(terrain, p, point, ground, cells, weights).extent
                    < 0.5;
            }
        }
    }
    let sample = terrain.row_fields(direction, ground, row);
    sample.cover == TerrainCover::Ocean && sample.ice.extent < 0.5
}

fn trace_flow(
    terrain: &AtlasTerrain,
    z: u32,
    rect: [f64; 4],
    ocean: bool,
    emit: impl FnMut(&[[f64; 2]], u8),
) {
    use crate::flow::{self, Field, Point};
    let world = mercator_world_px(z);
    let projection = terrain.projection;
    let field = if ocean { Field::Current } else { Field::Wind };
    let velocity = |lon, lat| {
        let p = direction_from_lon_lat(lon, lat);
        if ocean {
            terrain.surface().ocean_current_ms(p, terrain.month)
        } else {
            Some(terrain.surface().wind_ms(p, terrain.month))
        }
    };
    // Nearby samples often use the same coarse relief stencil. Reuse
    // the raster's scratch for each path, never across terrain identities.
    let clearance = || {
        let mut row = super::RowDetail::default();
        let mut previous = None;
        let samples = (2. * ground_metres_per_pixel(z, 0., terrain.radius_m())
            / terrain.surface().cell_size_m())
        .clamp(1., 64.);
        move |a: Point, b: Point, radius: f64| {
            if !ocean {
                return true;
            }
            let open = |[gx, gy]: Point| {
                let lat = projection.latitude(gy, world);
                let p =
                    direction_from_lon_lat(mercator_longitude(gx.rem_euclid(world), world), lat);
                open_water(
                    terrain,
                    p,
                    ground_metres_per_pixel(z, lat, terrain.radius_m()),
                    &mut row,
                )
            };
            let prior = previous.filter(|&(end, _)| end == a).map_or(0., |(_, r)| r);
            let clear = open_stroke(a, b, radius, prior, samples, open);
            previous = clear.then_some((b, radius));
            clear
        }
    };
    flow::trace(projection, world, rect, field, velocity, clearance, emit);
}

fn flow_lines(terrain: &AtlasTerrain, z: u32, x: u32, y: u32, ocean: bool) -> Vec<Drawn> {
    let world = mercator_world_px(z);
    let left = f64::from(x) * TILE_PX;
    let top = f64::from(y) * TILE_PX;
    let rect = [left, top, left + TILE_PX, top + TILE_PX];
    let projection = terrain.projection;
    let mut lines = Vec::new();
    trace_flow(terrain, z, rect, ocean, |points, width_tenths| {
        for clipped in clip_polyline(points, rect) {
            // Preserve +180 on the eastern edge. Wrapping it to -180
            // would draw a line across the entire map in GeoJSON.
            let ring = round_ring(
                &clipped
                    .iter()
                    .map(|&[gx, gy]| {
                        [
                            360. * gx / world - 180.,
                            projection.latitude(gy, world).to_degrees(),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            if ring.len() >= 2 {
                lines.push(Drawn {
                    ring,
                    props: Props::Flow { width_tenths },
                });
            }
        }
    });
    lines
}

fn ice_edge(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    let nodes = sample_nodes(terrain, z, x, y);
    // March treats negative values as inside. The raster includes exact ties.
    let fields: Vec<_> = nodes
        .iter()
        .map(|node| {
            if node.ice == 0.5 {
                -f64::EPSILON
            } else {
                0.5 - node.ice
            }
        })
        .collect();
    finish_lattice(
        terrain.projection,
        z,
        x,
        y,
        &march(&nodes, &fields),
        Props::Empty,
    )
}

fn lakes(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    if !any_lake_in_stencils(terrain, z, x, y) {
        return Vec::new();
    }
    let nodes = sample_nodes(terrain, z, x, y);
    let mut fields = Vec::with_capacity(nodes.len());
    let mut saw_lake = false;
    let mut saw_other = false;
    for node in &nodes {
        let inside = node.cover == TerrainCover::Lake;
        if inside {
            saw_lake = true;
        } else {
            saw_other = true;
        }
        let depth = node
            .lake_shore
            .unwrap_or(-super::LAKE_SUPPORT * terrain.cell_size_m() * super::LAKE_BANK_GRADE);
        fields.push(signed_magnitude(depth, 0., inside));
    }
    if !saw_lake || !saw_other {
        return Vec::new();
    }
    finish_lattice(
        terrain.projection,
        z,
        x,
        y,
        &march(&nodes, &fields),
        Props::Empty,
    )
}

fn contours(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    let nodes = sample_nodes(terrain, z, x, y);
    let sea = terrain.sea_level_m();
    let mut min_rel = f64::MAX;
    let mut max_rel = f64::MIN;
    let mut land = false;
    for node in &nodes {
        if node.cover != TerrainCover::Land {
            continue;
        }
        land = true;
        let relative = node.height - sea;
        min_rel = min_rel.min(relative);
        max_rel = max_rel.max(relative);
    }
    if !land {
        return Vec::new();
    }
    let interval = contour_interval_m(z);
    let mut drawn = Vec::new();
    for level in contour_levels(min_rel, max_rel, interval) {
        let mut fields = Vec::with_capacity(nodes.len());
        for node in &nodes {
            fields.push(node.height - sea - f64::from(level));
        }
        let lines = march_land(&nodes, &fields);
        let index = level.rem_euclid(interval.saturating_mul(5)) == 0;
        drawn.extend(finish_lattice(
            terrain.projection,
            z,
            x,
            y,
            &lines,
            Props::Contour {
                elevation_m: level,
                index,
            },
        ));
    }
    drawn
}

fn contour_levels(min_rel: f64, max_rel: f64, interval: i32) -> Vec<i32> {
    if interval <= 0 || !min_rel.is_finite() || !max_rel.is_finite() {
        return Vec::new();
    }
    let step = f64::from(interval);
    let start = (min_rel / step).ceil();
    let end = (max_rel / step).floor();
    if !start.is_finite() || !end.is_finite() || start > end {
        return Vec::new();
    }
    let mut levels = Vec::new();
    let mut k = start;
    while k <= end {
        let level = (k * step).round();
        if level >= f64::from(i32::MIN) && level <= f64::from(i32::MAX) {
            levels.push(level as i32);
        }
        k += 1.0;
        if levels.len() > 10_000 {
            break;
        }
    }
    levels
}

fn rivers(terrain: &AtlasTerrain, vectors: &TerrainVectors, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    let min_order = min_strahler_order(z);
    // The piece bounds already include both banks. Expand the final
    // pixel clip separately for each reach, even if its axis is off tile.
    let bounds = tile_lonlat_bounds(terrain.projection, z, x, y, HALO_PX);
    let world = mercator_world_px(z);
    let gy = (f64::from(y) + 0.5) * TILE_PX;
    let lat = if z == 0 && terrain.projection == AtlasProjection::Equirectangular {
        0.
    } else {
        terrain.projection.latitude(gy, world)
    };
    let ground = super::ground_metres_per_pixel(z, lat, terrain.radius_m()).max(1.0);
    let coarse = (terrain.cell_size_m() / 8.0).clamp(250.0, 2_000.0);
    let mut drawn: Vec<Drawn> = Vec::new();
    for river in &vectors.rivers {
        if river.order < min_order {
            continue;
        }
        // Pieces are emitted in run and arc order. Merge touching
        // intervals (including their sampling halo) in one pass.
        let mut hits = river
            .pieces
            .iter()
            .filter(|piece| piece_hits(piece, bounds))
            .peekable();
        while let Some(piece) = hits.next() {
            let (run, s0, mut s1) = (piece.run, piece.s0, piece.s1);
            while let Some(next) = hits.next_if(|p| p.run == run && p.s0 <= s1 + 2. * coarse) {
                s1 = next.s1;
            }
            let start = s0 - coarse;
            let end = s1 + coarse;
            let step = river_sample_step(ground, terrain.rivers.run_width(run));
            let mut overview = None;
            let mut draw = |a: f64, b: f64, channel: Option<RiverChannel>| {
                if b <= a {
                    return;
                }
                let half = channel.map_or(0., |c| {
                    c.projected_width_m * 0.5 * world / WEB_MERCATOR_CIRCUMFERENCE
                });
                let expanded = expanded_rect(x, y, HALO_PX + half);
                let lonlat = terrain.rivers.sample_run_span(run, step, a, b);
                clip_river(
                    terrain.projection,
                    &mut drawn,
                    river,
                    channel,
                    &lonlat,
                    expanded,
                    z,
                    x,
                );
            };
            for (reach, latitude) in
                terrain
                    .rivers
                    .section_spans(terrain.surface(), run, start, end)
            {
                let projection = match terrain.projection {
                    AtlasProjection::WebMercator => {
                        projected_width(1., latitude, terrain.radius_m())
                    }
                    AtlasProjection::Equirectangular => {
                        // Hairlines use the same minimum stroke in either direction.
                        let cos = latitude.cos().abs().max(1e-6);
                        let upper = reach.max_width() * world
                            / (std::f64::consts::TAU * terrain.radius_m() * cos);
                        let tangent = if upper > 0.35 {
                            terrain.rivers.reach_tangent(run, &reach)
                        } else {
                            None
                        };
                        equirectangular_width_scale(
                            cos,
                            terrain.radius_m(),
                            tangent.unwrap_or([1., 0.]),
                        )
                    }
                };
                let metres_per_pixel = WEB_MERCATOR_CIRCUMFERENCE / (projection * world);
                let width = reach.section.width_m();
                let pixels = width / metres_per_pixel;
                let mut a = start.max(reach.start);
                let mut b = end.min(reach.end);
                if b <= a {
                    continue;
                }
                let mut shore_end = None;
                if (reach.to_water || reach.from_lake) && reach.end - reach.start > metres_per_pixel
                {
                    let shore = terrain.rivers.shore(terrain, run, &reach, z);
                    // Leave a little overlap so the rounded end meets both
                    // banks on oblique shores, without a line across the water.
                    let exposed = if reach.from_lake {
                        reach.end - shore
                    } else {
                        shore - reach.start
                    };
                    let inset = (reach.at(shore).width_m() * 0.25).min(exposed * 0.25);
                    let endpoint = if reach.from_lake {
                        a = a.max(shore + inset);
                        shore + inset
                    } else {
                        b = b.min(shore - inset);
                        shore - inset
                    };
                    shore_end = Some(endpoint);
                }
                if b <= a {
                    continue;
                }
                if reach.source.is_none()
                    && z <= 8
                    && pixels < 0.5
                    && reach.max_width() < 1.5 * metres_per_pixel
                {
                    overview.get_or_insert((a, b)).1 = b;
                    continue;
                }
                if let Some((lo, hi)) = overview.take() {
                    draw(lo, hi, None);
                }
                draw_reach(
                    &reach,
                    a,
                    b,
                    shore_end,
                    projection,
                    metres_per_pixel,
                    &mut draw,
                );
            }
            if let Some((lo, hi)) = overview {
                draw(lo, hi, None);
            }
        }
    }
    drawn
}

/// Approximate a varying channel with short overlapping round strokes only
/// where its width is resolved. The subdivision belongs to the full reach,
/// so clipping from either adjacent tile returns identical dimensions.
fn draw_reach(
    reach: &super::rivers::Reach,
    a: f64,
    b: f64,
    shore_end: Option<f64>,
    projection: f64,
    metres_per_pixel: f64,
    draw: &mut impl FnMut(f64, f64, Option<RiverChannel>),
) {
    let width = reach.section.width_m();
    let steps = |s| {
        let contact = reach.at(s);
        let delta = (width - contact.width_m()).abs() / metres_per_pixel;
        if width.max(contact.width_m()) < 1.5 * metres_per_pixel {
            return 0;
        }
        // Limit bank movement to about one pixel per stroke. If only
        // depth changes, resolve visible changes in the imagery colour.
        let tint = |d: f64| d / (d + 3.);
        let shade = (tint(contact.mean_depth_m()) - tint(reach.section.mean_depth_m())).abs();
        if delta < 0.5 && shade < 0.1 {
            return 0;
        }
        (0.8 * delta).max(10. * shade).ceil().clamp(3., 56.) as usize
    };
    // The mouth and outlet lose their pale margin as the banks end.
    // Keep the full width of water, including the overlap at the shore.
    let start = if reach.from_lake {
        shore_end.unwrap_or(reach.start)
    } else {
        reach.start
    };
    let end = if reach.to_water {
        shore_end.unwrap_or(reach.end)
    } else {
        reach.end
    };
    let bank_end = shore_end.filter(|&s| reach.at(s).width_m() >= 3. * metres_per_pixel);
    let fade = (1.5 * width).min((end - start) * 0.35);
    let opening = reach.from_lake && bank_end.is_some();
    let closing = reach.to_water && bank_end.is_some();
    let up = steps(reach.start);
    let down = steps(reach.end);
    let lo = if opening {
        start + fade
    } else if up > 0 {
        reach.start + reach.taper()
    } else {
        start
    };
    let hi = if closing {
        end - fade
    } else if down > 0 {
        reach.end - reach.taper()
    } else {
        end
    };
    let lo = lo.min(end);
    let hi = hi.clamp(lo, end);
    for (start, end, count) in [
        (start, lo, if opening { 4 } else { up }),
        (lo, hi, 1),
        (hi, end, if closing { 4 } else { down }),
    ] {
        if count == 0 || end <= start || end <= a || start >= b {
            continue;
        }
        let ds = (end - start) / count as f64;
        let mut left = start;
        for j in 1..=count {
            let right = if j == count {
                end
            } else {
                start + j as f64 * ds
            };
            if left < b && right > a {
                let section = reach.at((left + right) * 0.5);
                let bank_fraction = bank_end.map_or(1., |shore| {
                    let distance = (left - shore).abs().min((right - shore).abs());
                    super::smoothstep(0., fade, distance) as f32
                });
                draw(
                    left.max(a),
                    right.min(b),
                    Some(RiverChannel {
                        width_m: section.width_m(),
                        mean_depth_m: section.mean_depth_m(),
                        projected_width_m: section.width_m() * projection,
                        bank_fraction,
                        source: reach.source,
                    }),
                );
            }
            left = right;
        }
    }
}

// Tapers produce many short strokes. Borrow the common unbroken
// piece on both sides of projection instead of copying every vertex.
fn river_parts(line: &[[f64; 2]]) -> impl Iterator<Item = std::borrow::Cow<'_, [[f64; 2]]>> {
    use std::borrow::Cow;
    let crosses = line.windows(2).any(|p| (p[0][0] - p[1][0]).abs() > 180.);
    let plain = (!crosses && line.len() >= 2).then_some(Cow::Borrowed(line));
    let split = crosses.then(|| split_dateline(line));
    plain
        .into_iter()
        .chain(split.into_iter().flatten().map(Cow::Owned))
}

#[allow(clippy::too_many_arguments)]
fn clip_river(
    projection: AtlasProjection,
    drawn: &mut Vec<Drawn>,
    river: &PreparedRiver,
    channel: Option<RiverChannel>,
    lonlat: &[[f64; 2]],
    expanded: [f64; 4],
    z: u32,
    x: u32,
) {
    for part in river_parts(lonlat) {
        let pixels = part
            .iter()
            .map(|point| lonlat_to_px(projection, point[0], point[1], z, x))
            .collect::<Vec<_>>();
        let paths = if pixels.iter().all(|p| out_code(*p, expanded) == 0) {
            vec![pixels]
        } else {
            clip_polyline(&pixels, expanded)
        };
        for clipped in paths {
            let simplified = douglas_peucker(&clipped, RIVER_SIMPLIFY_PX);
            let lonlat = simplified
                .iter()
                .map(|px| px_to_lonlat(projection, z, px[0], px[1]))
                .collect::<Vec<_>>();
            for ring in river_parts(&lonlat) {
                let ring = round_ring(&ring);
                if ring.len() < 2 {
                    continue;
                }
                if channel.is_none() && join_overview(drawn, &river.id, &ring) {
                    continue;
                }
                drawn.push(Drawn {
                    props: Props::River {
                        id: river.id.clone(),
                        order: river.order,
                        channel,
                    },
                    ring,
                });
            }
        }
    }
}

fn join_overview(drawn: &mut [Drawn], river_id: &str, ring: &[[f64; 2]]) -> bool {
    let Some(last) = drawn.last_mut() else {
        return false;
    };
    if matches!(&last.props, Props::River {id, channel: None,..} if id == river_id)
        && last.ring.last() == ring.first()
    {
        last.ring.extend_from_slice(&ring[1..]);
        return true;
    }
    false
}

pub(super) const WEB_MERCATOR_CIRCUMFERENCE: f64 = std::f64::consts::TAU * 6_378_137.0;

// For a unit reach tangent (east, north), the scale perpendicular to
// its projected path is the area scale divided by the tangent scale.
// In equirectangular space only the east axis stretches with latitude.
fn equirectangular_width_scale(cos_lat: f64, radius_m: f64, [east, north]: [f64; 2]) -> f64 {
    6_378_137. / (radius_m * east.hypot(north * cos_lat).max(1e-6))
}

// OpenLayers uses the EPSG:3857 equatorial radius even on other planets.
// Project at the full reach midpoint so adjoining tiles get identical widths.
fn projected_width(width: f64, latitude_rad: f64, radius_m: f64) -> f64 {
    width * 6_378_137.0 / (radius_m * latitude_rad.cos().max(85.05112878_f64.to_radians().cos()))
}

/// Land cells whose region can meet the tile. Below zoom 8 the tile is empty.
///
/// Streams are clipped to the strict tile rectangle, the same way a shared
/// coastline edge is, so both tiles cut a crossing at the same point.
fn streams(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<Drawn> {
    if streams::stream_threshold(z, 1, false).is_none() {
        return Vec::new();
    }
    let cells = cells_touching(terrain, z, x, y);
    let trees: Vec<_> = cells
        .par_iter()
        .map(|cell| streams::drawable_tree(terrain, *cell).map(|tree| (*cell, tree)))
        .collect();
    let strict = strict_rect(x, y);
    let mut drawn = Vec::new();
    for entry in trees.into_iter().flatten() {
        let (cell, tree) = entry;
        for line in tree.lines(cell, z) {
            drawn.extend(draw_stream(
                terrain.projection,
                z,
                x,
                &line,
                strict,
                terrain.surface().glacier_melt(cell),
            ));
        }
    }
    drawn
}

fn cells_touching(terrain: &AtlasTerrain, z: u32, x: u32, y: u32) -> Vec<u32> {
    let (lon0, lat0, lon1, lat1) = tile_lonlat_bounds(terrain.projection, z, x, y, HALO_PX);
    let cell_deg = (terrain.cell_size_m() / terrain.radius_m()).to_degrees();
    let margin = cell_deg * 0.75;
    let step = (cell_deg * 0.45).max(1e-4);
    let limit = terrain.projection.latitude(0., 1.).to_degrees();
    let lat_start = (lat0 - margin).max(-limit);
    let lat_end = (lat1 + margin).min(limit);
    let lon_start = lon0 - margin;
    let lon_end = lon1 + margin;
    let mut cells = Vec::new();
    let mut lat = lat_start;
    while lat <= lat_end + step * 0.1 {
        let mut lon = lon_start;
        while lon <= lon_end + step * 0.1 {
            let dir = direction_from_lon_lat(lon.to_radians(), lat.to_radians());
            let cell = terrain.surface().cell_at_direction(dir);
            cells.push(cell);
            for neighbor in terrain.surface().neighbors(cell) {
                if neighbor != daena_physical::engine::TOOL_SURFACE_NONE {
                    cells.push(neighbor);
                }
            }
            lon += step;
        }
        lat += step;
    }
    cells.sort_unstable();
    cells.dedup();
    cells
}

fn draw_stream(
    projection: AtlasProjection,
    z: u32,
    x: u32,
    line: &StreamLine,
    rect: [f64; 4],
    glacier_melt: bool,
) -> Vec<Drawn> {
    let mut drawn = Vec::new();
    for part in split_dateline(&line.lonlat) {
        let pixels = part
            .iter()
            .map(|point| lonlat_to_px(projection, point[0], point[1], z, x))
            .collect::<Vec<_>>();
        for clipped in clip_polyline(&pixels, rect) {
            let simplified = douglas_peucker(&clipped, RIVER_SIMPLIFY_PX);
            let lonlat = simplified
                .iter()
                .map(|px| px_to_lonlat(projection, z, px[0], px[1]))
                .collect::<Vec<_>>();
            for ring in split_dateline(&lonlat) {
                let ring = round_ring(&ring);
                if ring.len() < 2 {
                    continue;
                }
                drawn.push(Drawn {
                    props: Props::Stream {
                        id: line.id.clone(),
                        order: line.order,
                        accumulation: line.accumulation,
                        glacier_melt,
                    },
                    ring,
                });
            }
        }
    }
    drawn
}

/// Dense enough that a chord stays inside half a pixel, and never coarser than
/// a fraction of the meander wavelength.
fn river_sample_step(ground_m: f64, width_m: f64) -> f64 {
    let lambda = (12.0 * width_m).max(1_000.0);
    let pixel = (ground_m * 0.45).max(1.0);
    pixel.min(lambda / 8.0)
}

fn finish_lattice(
    projection: AtlasProjection,
    z: u32,
    x: u32,
    y: u32,
    lines: &[Vec<[f64; 2]>],
    props: Props,
) -> Vec<Drawn> {
    let strict = strict_rect(x, y);
    let mut drawn = Vec::new();
    for line in lines {
        for part in split_on_rect(line, strict) {
            let lonlat = part
                .iter()
                .map(|px| px_to_lonlat(projection, z, px[0], px[1]))
                .collect::<Vec<_>>();
            for ring in split_dateline(&lonlat) {
                let ring = round_ring(&ring);
                if ring.len() < 2 {
                    continue;
                }
                drawn.push(Drawn {
                    props: props.clone(),
                    ring,
                });
            }
        }
    }
    drawn
}

fn march(nodes: &[Node], fields: &[f64]) -> Vec<Vec<[f64; 2]>> {
    let mut segments = Vec::new();
    for row in 0..NODE_SPAN - 1 {
        for col in 0..NODE_SPAN - 1 {
            push_cell_segments(&mut segments, nodes, fields, col, row, |_| true);
        }
    }
    chain_segments(segments)
}

fn march_land(nodes: &[Node], fields: &[f64]) -> Vec<Vec<[f64; 2]>> {
    let mut segments = Vec::new();
    for row in 0..NODE_SPAN - 1 {
        for col in 0..NODE_SPAN - 1 {
            push_cell_segments(&mut segments, nodes, fields, col, row, |cover| {
                cover == TerrainCover::Land
            });
        }
    }
    chain_segments(segments)
}

fn push_cell_segments(
    segments: &mut Vec<([f64; 2], [f64; 2])>,
    nodes: &[Node],
    fields: &[f64],
    col: usize,
    row: usize,
    keep: impl Fn(TerrainCover) -> bool,
) {
    let corners = [
        row * NODE_SPAN + col,
        row * NODE_SPAN + col + 1,
        (row + 1) * NODE_SPAN + col + 1,
        (row + 1) * NODE_SPAN + col,
    ];
    if !corners.iter().all(|index| keep(nodes[*index].cover)) {
        return;
    }
    let values = [
        fields[corners[0]],
        fields[corners[1]],
        fields[corners[2]],
        fields[corners[3]],
    ];
    let mut mask = 0u8;
    for (bit, value) in values.iter().enumerate() {
        if *value < 0.0 {
            mask |= 1 << bit;
        }
    }
    let centre = (values[0] + values[1] + values[2] + values[3]) * 0.25;
    for (left, right) in edge_pairs(mask, centre < 0.0) {
        if left > 3 {
            continue;
        }
        let a = edge_point(left, &corners, nodes, &values);
        let b = edge_point(right, &corners, nodes, &values);
        if (a[0] - b[0]).abs() <= 1e-9 && (a[1] - b[1]).abs() <= 1e-9 {
            continue;
        }
        segments.push((a, b));
    }
}

/// Edge pairs for one marching-squares cell.
///
/// Corners are NW, NE, SE, SW. Bit 0 is NW. A set bit is the negative side.
/// Masks 5 and 10 are saddles: a negative centre joins the negative corners.
fn edge_pairs(mask: u8, centre_negative: bool) -> [(u8, u8); 2] {
    const NONE: (u8, u8) = (255, 255);
    match mask {
        0 | 15 => [NONE, NONE],
        1 => [(3, 0), NONE],
        2 => [(0, 1), NONE],
        3 => [(3, 1), NONE],
        4 => [(1, 2), NONE],
        5 => {
            if centre_negative {
                [(0, 1), (2, 3)]
            } else {
                [(3, 0), (1, 2)]
            }
        }
        6 => [(0, 2), NONE],
        7 => [(2, 3), NONE],
        8 => [(2, 3), NONE],
        9 => [(2, 0), NONE],
        10 => {
            if centre_negative {
                [(3, 0), (1, 2)]
            } else {
                [(0, 1), (2, 3)]
            }
        }
        11 => [(1, 2), NONE],
        12 => [(1, 3), NONE],
        13 => [(0, 1), NONE],
        14 => [(3, 0), NONE],
        _ => [NONE, NONE],
    }
}

fn edge_point(edge: u8, corners: &[usize; 4], nodes: &[Node], values: &[f64; 4]) -> [f64; 2] {
    let (from, to) = match edge {
        0 => (0, 1),
        1 => (1, 2),
        2 => (2, 3),
        _ => (3, 0),
    };
    let start = nodes[corners[from]].px;
    let end = nodes[corners[to]].px;
    let v0 = values[from];
    let v1 = values[to];
    let denom = v0 - v1;
    let t = if denom.abs() < 1e-15 {
        0.5
    } else {
        (v0 / denom).clamp(0.0, 1.0)
    };
    [
        start[0] + t * (end[0] - start[0]),
        start[1] + t * (end[1] - start[1]),
    ]
}

fn chain_segments(segments: Vec<([f64; 2], [f64; 2])>) -> Vec<Vec<[f64; 2]>> {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    struct Key(i64, i64);
    fn key(point: [f64; 2]) -> Key {
        Key(
            (point[0] * COORD_SCALE).round() as i64,
            (point[1] * COORD_SCALE).round() as i64,
        )
    }
    struct Seg {
        a: Key,
        b: Key,
        pa: [f64; 2],
        pb: [f64; 2],
    }
    let segs = segments
        .into_iter()
        .filter_map(|(pa, pb)| {
            let a = key(pa);
            let b = key(pb);
            if a == b {
                None
            } else {
                Some(Seg { a, b, pa, pb })
            }
        })
        .collect::<Vec<_>>();
    if segs.is_empty() {
        return Vec::new();
    }
    let mut adjacent: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for (index, seg) in segs.iter().enumerate() {
        adjacent.entry(seg.a).or_default().push(index);
        adjacent.entry(seg.b).or_default().push(index);
    }
    let mut used = vec![false; segs.len()];
    let mut lines = Vec::new();
    let odd_keys = adjacent
        .iter()
        .filter(|(_, edges)| edges.len() % 2 == 1)
        .map(|(key, _)| *key)
        .collect::<Vec<_>>();
    let all_keys = adjacent.keys().copied().collect::<Vec<_>>();
    for starts in [odd_keys, all_keys] {
        for start in starts {
            while adjacent
                .get(&start)
                .is_some_and(|edges| edges.iter().any(|index| !used[*index]))
            {
                let mut line = Vec::new();
                let mut current = start;
                for _ in 0..=segs.len() {
                    let Some(next) = adjacent
                        .get(&current)
                        .and_then(|edges| edges.iter().copied().find(|index| !used[*index]))
                    else {
                        break;
                    };
                    used[next] = true;
                    let seg = &segs[next];
                    let (here, next_key, there) = if seg.a == current {
                        (seg.pa, seg.b, seg.pb)
                    } else {
                        (seg.pb, seg.a, seg.pa)
                    };
                    if line.is_empty() {
                        line.push(here);
                    }
                    line.push(there);
                    if next_key == start {
                        break;
                    }
                    current = next_key;
                }
                if line.len() >= 2 {
                    lines.push(line);
                }
            }
        }
    }
    lines
}

fn strict_rect(x: u32, y: u32) -> [f64; 4] {
    let min_x = f64::from(x) * TILE_PX;
    let min_y = f64::from(y) * TILE_PX;
    [min_x, min_y, min_x + TILE_PX, min_y + TILE_PX]
}

fn expanded_rect(x: u32, y: u32, halo: f64) -> [f64; 4] {
    let strict = strict_rect(x, y);
    [
        strict[0] - halo,
        strict[1] - halo,
        strict[2] + halo,
        strict[3] + halo,
    ]
}

fn inside_rect(point: [f64; 2], rect: [f64; 4], eps: f64) -> bool {
    point[0] >= rect[0] - eps
        && point[0] <= rect[2] + eps
        && point[1] >= rect[1] - eps
        && point[1] <= rect[3] + eps
}

fn on_boundary(point: [f64; 2], rect: [f64; 4]) -> bool {
    const EPS: f64 = 1e-6;
    if !inside_rect(point, rect, EPS) {
        return false;
    }
    (point[0] - rect[0]).abs() <= EPS
        || (point[0] - rect[2]).abs() <= EPS
        || (point[1] - rect[1]).abs() <= EPS
        || (point[1] - rect[3]).abs() <= EPS
}

fn points_close(left: [f64; 2], right: [f64; 2]) -> bool {
    (left[0] - right[0]).abs() <= 1e-9 && (left[1] - right[1]).abs() <= 1e-9
}

fn push_distinct(line: &mut Vec<[f64; 2]>, point: [f64; 2]) {
    if line.last().is_none_or(|last| !points_close(*last, point)) {
        line.push(point);
    }
}

/// Break a polyline where it crosses the strict tile rectangle.
///
/// Both the interior and the one-cell halo are kept, so a shared edge becomes
/// a linestring endpoint in each tile.
fn split_on_rect(line: &[[f64; 2]], rect: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    if line.len() < 2 {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut current = vec![line[0]];
    for pair in line.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let a_in = inside_rect(a, rect, 1e-6);
        let b_in = inside_rect(b, rect, 1e-6);
        if a_in == b_in {
            push_distinct(&mut current, b);
            continue;
        }
        let hit = if a_in && on_boundary(a, rect) {
            a
        } else if b_in && on_boundary(b, rect) {
            b
        } else {
            boundary_cross(a, b, rect).unwrap_or(if a_in { b } else { a })
        };
        push_distinct(&mut current, hit);
        if current.len() >= 2 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.clear();
        }
        current.push(hit);
        push_distinct(&mut current, b);
    }
    if current.len() >= 2 {
        parts.push(current);
    }
    parts
}

fn boundary_cross(a: [f64; 2], b: [f64; 2], rect: [f64; 4]) -> Option<[f64; 2]> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let planes = [
        (dx, rect[0] - a[0]),
        (dx, rect[2] - a[0]),
        (dy, rect[1] - a[1]),
        (dy, rect[3] - a[1]),
    ];
    let mut best: Option<(f64, [f64; 2])> = None;
    for (delta, offset) in planes {
        if delta.abs() < 1e-15 {
            continue;
        }
        let t = offset / delta;
        if !(1e-9..=1.0 - 1e-9).contains(&t) {
            continue;
        }
        let point = [a[0] + t * dx, a[1] + t * dy];
        if !inside_rect(point, rect, 1e-5) {
            continue;
        }
        let replace = match best {
            None => true,
            Some((best_t, _)) => t < best_t,
        };
        if replace {
            best = Some((t, point));
        }
    }
    best.map(|(_, point)| point)
}

fn px_to_lonlat(projection: AtlasProjection, z: u32, gx: f64, gy: f64) -> [f64; 2] {
    let world = mercator_world_px(z);
    let lon = wrap_lon(180.0 * (2.0 * gx / world - 1.0));
    let lat = projection.latitude(gy, world).to_degrees();
    [lon, lat]
}

fn lonlat_to_px(projection: AtlasProjection, lon: f64, lat: f64, z: u32, tile_x: u32) -> [f64; 2] {
    let world = mercator_world_px(z);
    let mut gx = (lon + 180.0) / 360.0 * world;
    // Wrap relative to the tile centre. Using its left edge folds
    // the eastern hemisphere out of the single zoom-zero tile.
    let tile_gx = (f64::from(tile_x) + 0.5) * TILE_PX;
    if gx - tile_gx > world * 0.5 {
        gx -= world;
    } else if tile_gx - gx > world * 0.5 {
        gx += world;
    }
    if projection == AtlasProjection::Equirectangular {
        return [gx, projection.y_fraction(lat) * world];
    }
    let lat = lat.clamp(-85.051_128_78, 85.051_128_78);
    let mercator_y = lat.to_radians().tan().asinh();
    let gy = (std::f64::consts::PI - mercator_y) / std::f64::consts::TAU * world;
    [gx, gy]
}

fn wrap_lon(lon: f64) -> f64 {
    if !lon.is_finite() {
        return 0.0;
    }
    if (-180.0..=180.0).contains(&lon) {
        return if lon == 0.0 { 0.0 } else { lon };
    }
    let wrapped = (lon + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        180.0
    } else {
        wrapped
    }
}

fn split_dateline(line: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    if line.len() < 2 {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut current = vec![line[0]];
    for pair in line.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if (a[0] - b[0]).abs() <= 180.0 {
            current.push(b);
            continue;
        }
        let (end_lon, start_lon) = if a[0] > b[0] {
            (180.0, -180.0)
        } else {
            (-180.0, 180.0)
        };
        let span = (end_lon - a[0]).abs() + (b[0] - start_lon).abs();
        let t = if span < 1e-12 {
            0.5
        } else {
            (end_lon - a[0]).abs() / span
        };
        let lat = a[1] + t * (b[1] - a[1]);
        current.push([end_lon, lat]);
        if current.len() >= 2 {
            parts.push(std::mem::take(&mut current));
        }
        current = vec![[start_lon, lat], b];
    }
    if current.len() >= 2 {
        parts.push(current);
    }
    parts
}

fn round_ring(line: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut rounded = Vec::with_capacity(line.len());
    for point in line {
        let next = [round_1e6(point[0]), round_1e6(point[1])];
        if rounded.last().is_none_or(|last: &[f64; 2]| *last != next) {
            rounded.push(next);
        }
    }
    rounded
}

fn round_1e6(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value * COORD_SCALE).round() / COORD_SCALE
}

fn tile_lonlat_bounds(
    projection: AtlasProjection,
    z: u32,
    x: u32,
    y: u32,
    halo_px: f64,
) -> (f64, f64, f64, f64) {
    let world = mercator_world_px(z);
    let gx0 = f64::from(x) * TILE_PX - halo_px;
    let gx1 = (f64::from(x) + 1.0) * TILE_PX + halo_px;
    let gy0 = f64::from(y) * TILE_PX - halo_px;
    let gy1 = (f64::from(y) + 1.0) * TILE_PX + halo_px;
    let lon0 = 180.0 * (2.0 * gx0 / world - 1.0);
    let lon1 = 180.0 * (2.0 * gx1 / world - 1.0);
    let lat_north = projection.latitude(gy0, world).to_degrees();
    let lat_south = projection.latitude(gy1, world).to_degrees();
    (
        lon0,
        lat_south.min(lat_north),
        lon1,
        lat_south.max(lat_north),
    )
}

fn piece_hits(piece: &RiverPiece, bounds: (f64, f64, f64, f64)) -> bool {
    let (min_lon, min_lat, max_lon, max_lat) = bounds;
    if piece.max_lat < min_lat || piece.min_lat > max_lat {
        return false;
    }
    lon_ranges_overlap(piece.min_lon, piece.max_lon, min_lon, max_lon)
}

fn lon_ranges_overlap(a0: f64, a1: f64, b0: f64, b1: f64) -> bool {
    // Both intervals are padded from positions in [-180, 180].
    // A neighbouring copy suffices even at the antimeridian.
    (a0 <= b1 && a1 >= b0)
        || (a0 <= b1 + 360. && a1 >= b0 + 360.)
        || (a0 <= b1 - 360. && a1 >= b0 - 360.)
}

fn douglas_peucker(points: &[[f64; 2]], epsilon: f64) -> Vec<[f64; 2]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0usize, points.len() - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let mut max_distance = 0.0;
        let mut max_index = start;
        for index in start + 1..end {
            let distance = point_segment_distance(points[index], points[start], points[end]);
            if distance > max_distance {
                max_distance = distance;
                max_index = index;
            }
        }
        if max_distance > epsilon {
            keep[max_index] = true;
            stack.push((start, max_index));
            stack.push((max_index, end));
        }
    }
    points
        .iter()
        .enumerate()
        .filter(|(index, _)| keep[*index])
        .map(|(_, point)| *point)
        .collect()
}

fn point_segment_distance(point: [f64; 2], start: [f64; 2], end: [f64; 2]) -> f64 {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-18 {
        let ex = point[0] - start[0];
        let ey = point[1] - start[1];
        return (ex * ex + ey * ey).sqrt();
    }
    let t = (((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / len2).clamp(0.0, 1.0);
    let qx = start[0] + t * dx;
    let qy = start[1] + t * dy;
    let ex = point[0] - qx;
    let ey = point[1] - qy;
    (ex * ex + ey * ey).sqrt()
}

fn clip_polyline(points: &[[f64; 2]], rect: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let mut lines = Vec::new();
    let mut current = Vec::new();
    for pair in points.windows(2) {
        if let Some((start, end)) = clip_segment(pair[0], pair[1], rect) {
            let continues = current
                .last()
                .is_some_and(|last| points_close(*last, start));
            if !continues {
                if current.len() >= 2 {
                    lines.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                current.push(start);
            }
            push_distinct(&mut current, end);
        } else if current.len() >= 2 {
            lines.push(std::mem::take(&mut current));
        } else {
            current.clear();
        }
    }
    if current.len() >= 2 {
        lines.push(current);
    }
    lines
}

fn clip_segment(mut a: [f64; 2], mut b: [f64; 2], rect: [f64; 4]) -> Option<([f64; 2], [f64; 2])> {
    let mut code_a = out_code(a, rect);
    let mut code_b = out_code(b, rect);
    for _ in 0..8 {
        if code_a | code_b == 0 {
            return Some((a, b));
        }
        if code_a & code_b != 0 {
            return None;
        }
        let code = if code_a != 0 { code_a } else { code_b };
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let point = if code & 8 != 0 {
            let t = if dy.abs() < 1e-15 {
                0.0
            } else {
                (rect[3] - a[1]) / dy
            };
            [a[0] + t * dx, rect[3]]
        } else if code & 4 != 0 {
            let t = if dy.abs() < 1e-15 {
                0.0
            } else {
                (rect[1] - a[1]) / dy
            };
            [a[0] + t * dx, rect[1]]
        } else if code & 2 != 0 {
            let t = if dx.abs() < 1e-15 {
                0.0
            } else {
                (rect[2] - a[0]) / dx
            };
            [rect[2], a[1] + t * dy]
        } else {
            let t = if dx.abs() < 1e-15 {
                0.0
            } else {
                (rect[0] - a[0]) / dx
            };
            [rect[0], a[1] + t * dy]
        };
        if code == code_a {
            a = point;
            code_a = out_code(a, rect);
        } else {
            b = point;
            code_b = out_code(b, rect);
        }
    }
    None
}

fn out_code(point: [f64; 2], rect: [f64; 4]) -> u8 {
    let mut code = 0u8;
    if point[0] < rect[0] {
        code |= 1;
    } else if point[0] > rect[2] {
        code |= 2;
    }
    if point[1] < rect[1] {
        code |= 4;
    } else if point[1] > rect[3] {
        code |= 8;
    }
    code
}

fn encode_collection(features: &[Drawn]) -> Vec<u8> {
    let mut out = String::from("{\"type\":\"FeatureCollection\",\"features\":[");
    for (index, feature) in features.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"type\":\"Feature\",\"properties\":");
        match &feature.props {
            Props::Empty => out.push_str("{}"),
            Props::Flow { width_tenths } => {
                out.push_str(r#"{"width_tenths":"#);
                out.push_str(&width_tenths.to_string());
                out.push('}');
            }
            Props::River { id, order, channel } => {
                out.push_str("{\"id\":");
                push_json_string(&mut out, id);
                out.push_str(",\"strahler_order\":");
                out.push_str(&order.to_string());
                if let Some(channel) = channel {
                    match channel.source {
                        Some(crate::overlay::ChannelSource::LakeOutlet) => {
                            out.push_str(",\"source\":\"lake-outlet\"")
                        }
                        Some(crate::overlay::ChannelSource::GlacierMelt) => {
                            out.push_str(",\"source\":\"glacier-melt\"")
                        }
                        None => {}
                    }
                    out.push_str(",\"channel_width_m\":");
                    push_metres(&mut out, channel.width_m);
                    out.push_str(",\"mean_depth_m\":");
                    push_metres(&mut out, channel.mean_depth_m);
                    out.push_str(",\"projected_width_m\":");
                    push_metres(&mut out, channel.projected_width_m);
                    if channel.bank_fraction < 1. {
                        out.push_str(",\"bank_fraction\":");
                        out.push_str(&channel.bank_fraction.to_string());
                    }
                }
                out.push('}');
            }
            Props::Contour { elevation_m, index } => {
                out.push_str("{\"elevation_m\":");
                out.push_str(&elevation_m.to_string());
                out.push_str(",\"index\":");
                out.push_str(if *index { "true" } else { "false" });
                out.push('}');
            }
            Props::Stream {
                id,
                order,
                accumulation,
                glacier_melt,
            } => {
                out.push_str("{\"id\":");
                push_json_string(&mut out, id);
                out.push_str(",\"order\":");
                out.push_str(&order.to_string());
                out.push_str(",\"accumulation\":");
                out.push_str(&accumulation.to_string());
                if *glacier_melt {
                    out.push_str(",\"source\":\"glacier-melt\"");
                }
                out.push('}');
            }
        }
        out.push_str(",\"geometry\":{\"type\":\"LineString\",\"coordinates\":[");
        for (coord_index, point) in feature.ring.iter().enumerate() {
            if coord_index > 0 {
                out.push(',');
            }
            out.push('[');
            push_coord(&mut out, point[0]);
            out.push(',');
            push_coord(&mut out, point[1]);
            out.push(']');
        }
        out.push_str("]}}");
    }
    out.push_str("]}");
    out.into_bytes()
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_metres(out: &mut String, metres: f64) {
    out.push_str(&((metres * 1000.).round() / 1000.).to_string());
}

fn push_coord(out: &mut String, value: f64) {
    let micros = round_1e6(value);
    let scaled = (micros * COORD_SCALE).round() as i64;
    let negative = scaled < 0;
    let scaled = scaled.unsigned_abs();
    let whole = scaled / 1_000_000;
    let frac = scaled % 1_000_000;
    if negative {
        out.push('-');
    }
    out.push_str(&whole.to_string());
    if frac == 0 {
        return;
    }
    let mut digits = format!("{frac:06}");
    while digits.ends_with('0') {
        digits.pop();
    }
    out.push('.');
    out.push_str(&digits);
}

#[cfg(test)]
mod tests {
    use super::super::render::mercator_latitude;
    use super::*;
    use crate::terrain::terrain_fixture as fixture;

    fn collection(bytes: &[u8]) -> serde_json::Value {
        serde_json::from_slice(bytes).expect("geojson")
    }

    fn feature_list(bytes: &[u8]) -> Vec<serde_json::Value> {
        collection(bytes)["features"]
            .as_array()
            .expect("features")
            .clone()
    }

    fn vectors() -> TerrainVectors {
        TerrainVectors::new(fixture())
    }

    #[test]
    fn terrain_layer_availability_matches_water_and_river_order() {
        let mut layers = TerrainVectors {
            rivers: vec![],
            first_river_zoom: None,
            has_ocean: false,
            has_land: true,
            has_lakes: false,
        };
        assert_eq!(
            layers.empty_terrain_layers(),
            [
                "sea-temperature",
                "ocean-currents",
                "coastlines",
                "lakes",
                "rivers"
            ]
        );
        layers.has_land = false;
        layers.has_ocean = true;
        assert_eq!(
            layers.empty_terrain_layers(),
            ["coastlines", "streams", "lakes", "rivers"]
        );
        layers.has_land = true;
        layers.has_lakes = true;
        for (order, zoom) in [(1, 11), (2, 7), (3, 5), (4, 3), (5, 0)] {
            layers.first_river_zoom = first_river_zoom(order);
            assert_eq!(layers.first_river_zoom(), Some(zoom));
            assert!(layers.empty_terrain_layers().is_empty());
        }
    }

    #[test]
    fn vector_tiles_are_deterministic_geojson() {
        let terrain = fixture();
        let vectors = vectors();
        let z = 2u32;
        let (x, y) = (1u32, 1u32);
        for layer in [
            TerrainVectorLayer::Coastline,
            TerrainVectorLayer::IceEdge,
            TerrainVectorLayer::Wind,
            TerrainVectorLayer::Currents,
            TerrainVectorLayer::Lakes,
            TerrainVectorLayer::Rivers,
            TerrainVectorLayer::Contours,
            TerrainVectorLayer::Streams,
        ] {
            let once = render_terrain_vector_tile(terrain, &vectors, layer, z, x, y).unwrap();
            let twice = render_terrain_vector_tile(terrain, &vectors, layer, z, x, y).unwrap();
            assert_eq!(once, twice, "{}", layer.id());
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(1)
                .build()
                .expect("pool");
            let serial = pool
                .install(|| render_terrain_vector_tile(terrain, &vectors, layer, z, x, y).unwrap());
            assert_eq!(once, serial, "{}", layer.id());
            let value = collection(&once);
            assert_eq!(value["type"], "FeatureCollection");
            assert!(value["features"].is_array());
        }
    }

    fn shared_edge_lon(z: u32, x: u32) -> f64 {
        let world = mercator_world_px(z);
        wrap_lon(180.0 * (2.0 * (f64::from(x) + 1.0) * TILE_PX / world - 1.0))
    }

    fn lon_close(left: f64, right: f64) -> bool {
        let mut delta = (left - right).abs() % 360.0;
        if delta > 180.0 {
            delta = 360.0 - delta;
        }
        delta <= 1e-6
    }

    fn endpoints_on_edge(bytes: &[u8], edge_lon: f64) -> Vec<[f64; 2]> {
        let mut found = Vec::new();
        for feature in feature_list(bytes) {
            let coords = feature["geometry"]["coordinates"]
                .as_array()
                .expect("coordinates");
            if coords.len() < 2 {
                continue;
            }
            for index in [0, coords.len() - 1] {
                let lon = coords[index][0].as_f64().unwrap();
                let lat = coords[index][1].as_f64().unwrap();
                if lon_close(lon, edge_lon) {
                    found.push([lon, lat]);
                }
            }
        }
        found
    }

    #[test]
    fn coastline_endpoints_meet_across_horizontal_seams() {
        check_edge_joins(TerrainVectorLayer::Coastline);
    }

    #[test]
    fn ice_edge_endpoints_meet_across_tile_seams() {
        check_edge_joins(TerrainVectorLayer::IceEdge);
    }

    fn check_edge_joins(layer: TerrainVectorLayer) {
        let terrain = fixture();
        let vectors = vectors();
        let z = 2u32;
        let n = 1u32 << z;
        let (mut vertical, mut dateline, mut horizontal) = (0, 0, 0);
        let mut views = vec![terrain.for_month(None)];
        if layer == TerrainVectorLayer::IceEdge {
            views.push(terrain.for_month(Some(4.try_into().unwrap())));
            views.push(terrain.for_month(Some(10.try_into().unwrap())));
            // This seed's pack misses the dateline. Ensure a crossing there
            // independently of the simulated ice extent.
            let mut cap = AtlasTerrain::new(terrain.surface.clone(), b"seam");
            let data = std::sync::Arc::get_mut(&mut cap.data).unwrap();
            for (i, v) in data.ice.iter_mut().enumerate() {
                *v = u8::from(data.surface.direction_of(i as u32)[2].abs() > 0.7);
            }
            views.push(cap);
        }
        for terrain in &views {
            // Reuse each tile for all four joins, including the wrap at ±180°.
            let tiles: Vec<_> = (0..n * n)
                .map(|i| {
                    render_terrain_vector_tile(terrain, &vectors, layer, z, i % n, i / n).unwrap()
                })
                .collect();
            let tile = |x: u32, y: u32| &tiles[(y * n + x) as usize];
            let check = |a: Vec<[f64; 2]>, b: Vec<[f64; 2]>| {
                assert_eq!(a.len(), b.len(), "{layer:?} endpoint counts");
                for (ends, other) in [(&a, &b), (&b, &a)] {
                    for end in ends {
                        assert!(
                            other
                                .iter()
                                .any(|p| lon_close(end[0], p[0]) && (end[1] - p[1]).abs() <= 1e-6),
                            "{layer:?} unmatched endpoint {end:?}"
                        );
                    }
                }
                a.len()
            };
            for y in 0..n {
                for x in 0..n {
                    let edge = shared_edge_lon(z, x);
                    let joins = check(
                        endpoints_on_edge(tile(x, y), edge),
                        endpoints_on_edge(tile((x + 1) % n, y), edge),
                    );
                    if x + 1 == n {
                        dateline += joins;
                    } else {
                        horizontal += joins;
                    }
                    if y + 1 < n {
                        let lat = shared_edge_lat(z, y);
                        vertical += check(
                            endpoints_on_lat(tile(x, y), lat),
                            endpoints_on_lat(tile(x, y + 1), lat),
                        );
                    }
                }
            }
        }
        assert!(
            vertical > 0 && horizontal > 0 && dateline > 0,
            "{layer:?}: vertical {vertical}, horizontal {horizontal}, dateline {dateline}"
        );
    }

    #[test]
    fn flow_lines_meet_across_tile_seams() {
        check_edge_joins(TerrainVectorLayer::Wind);
        check_edge_joins(TerrainVectorLayer::Currents);
    }

    #[test]
    fn streamline_mask_matches_raster_across_depths_seasons_and_cube_faces() {
        for month in [
            None,
            Some(4.try_into().unwrap()),
            Some(10.try_into().unwrap()),
        ] {
            let terrain = fixture().for_month(month);
            let mut row = super::super::RowDetail::default();
            let mut open = 0;
            let mut blocked = 0;
            for z in [0, 5, 12] {
                for lat in (-90..=90).step_by(3) {
                    let lat = f64::from(lat).to_radians();
                    let ground = ground_metres_per_pixel(z, lat, terrain.radius_m());
                    for lon in (-180..=180).step_by(3) {
                        let p = direction_from_lon_lat(f64::from(lon).to_radians(), lat);
                        let (_, cover, ice) = terrain.sample_pixel(p, ground);
                        let actual = open_water(&terrain, p, ground, &mut row);
                        assert_eq!(actual, cover == TerrainCover::Ocean && !ice, "{p:?} z={z}");
                        if actual {
                            open += 1;
                        } else {
                            blocked += 1;
                        }
                    }
                }
            }
            assert!(open > 0 && blocked > 0);
        }
    }

    #[test]
    fn streamline_water_mask_checks_round_caps_both_scales_and_subpixel_land() {
        let clear = |blocked| open_stroke([0., 0.], [2., 0.], 2.4, 0., 8., |p| p != blocked);
        assert!(!clear([3.5, 1.5])); // scale 1, beyond the last vertex
        assert!(!clear([4.25, -0.25])); // scale 2, near the tip
        assert!(!clear([0.375, 0.])); // narrower than a display pixel
        assert!(clear([4.25, 1.25])); // outside the disc

        // A wider mark still has to check the ring outside the last cap.
        assert!(!open_stroke([2., 0.], [4., 0.], 2.4, 0.8, 1., |p| p != [0.5, -0.5]));
    }

    #[test]
    fn streamline_crops_match_continuous_geometry_at_poles_and_wrap() {
        use AtlasProjection::{Equirectangular, WebMercator};
        for projection in [WebMercator, Equirectangular] {
            let mut terrain = fixture().for_month(Some(4.try_into().unwrap()));
            terrain.projection = projection;
            let height = if projection == WebMercator {
                1024.
            } else {
                512.
            };
            for ocean in [false, true] {
                let mut total = 0;
                for top in [0., height * 0.5 - 55., height - 110.] {
                    let whole = [907., top, 1141., top + 110.];
                    let render = |window, crop, shift: f64| {
                        let mut segments = Vec::new();
                        trace_flow(&terrain, 2, window, ocean, |points, width| {
                            for pair in points.windows(2) {
                                let shift_x = |p: [f64; 2]| [p[0] + shift, p[1]];
                                if let Some((a, b)) =
                                    clip_segment(shift_x(pair[0]), shift_x(pair[1]), crop)
                                {
                                    let key = |p: [f64; 2]| p.map(|x| (x * 1e6).round() as i64);
                                    if key(a) != key(b) {
                                        segments.push((key(a), key(b), width));
                                    }
                                }
                            }
                        });
                        segments
                    };
                    // Request the eastern crop first, at its wrapped address.
                    for (x, shift) in [(1024., 1024.), (987., 0.)] {
                        let crop = [x, top, x + 37., top + 110.];
                        let window = [x - shift, top, x - shift + 37., top + 110.];
                        let actual = render(window, crop, shift);
                        let expected = render(whole, crop, 0.);
                        assert_eq!(actual, expected, "{projection:?} ocean={ocean} at {crop:?}");
                        total += actual.len();
                    }
                }
                assert!(total > 0, "empty {projection:?} ocean={ocean}");
            }
        }
    }

    #[test]
    fn streamlines_follow_inspected_flow_and_stop_at_land_and_ice() {
        for month in [
            None,
            Some(4.try_into().unwrap()),
            Some(10.try_into().unwrap()),
        ] {
            let terrain = fixture().for_month(month);
            for ocean in [false, true] {
                let mut count = 0;
                for x in [0, 7] {
                    for line in flow_lines(&terrain, 3, x, 3, ocean) {
                        assert!(matches!(
                            line.props,
                            Props::Flow {
                                width_tenths: 6..=48
                            }
                        ));
                        for pair in line.ring.windows(2) {
                            let [[a, b], [c, d]] = [pair[0], pair[1]];
                            assert!((a - c).abs() < 1.);
                            let [px, py] = lonlat_to_px(terrain.projection, a, b, 3, x);
                            let [qx, qy] = lonlat_to_px(terrain.projection, c, d, 3, x);
                            let (dx, dy) = (qx - px, qy - py);
                            let len = dx.hypot(dy);
                            assert!(len < 2.001);
                            if len < 0.25 {
                                continue;
                            }
                            let [lon, lat] =
                                px_to_lonlat(terrain.projection, 3, (px + qx) / 2., (py + qy) / 2.)
                                    .map(f64::to_radians);
                            let p = direction_from_lon_lat(lon, lat);
                            let [east, north] = if ocean {
                                let (_, cover, ice) = terrain.sample_pixel(
                                    p,
                                    ground_metres_per_pixel(3, lat, terrain.radius_m()),
                                );
                                assert!(cover == TerrainCover::Ocean && !ice);
                                terrain.surface().ocean_current_ms(p, month).unwrap()
                            } else {
                                terrain.surface().wind_ms(p, month)
                            };
                            let cos = (dx * east - dy * north) / (len * east.hypot(north));
                            assert!(cos > 0.98, "alignment {cos} at {lon},{lat}");
                            count += 1;
                        }
                    }
                }
                assert!(count > 0);
            }
        }
    }

    #[test]
    fn ice_and_lake_vectors_follow_raster_transitions() {
        let terrain = fixture();
        let vectors = vectors();
        let z = 5;
        let lake = terrain.wet.iter().position(|&v| v != 0).expect("wet lake");
        let (lat, lon) = terrain.surface().cell_lat_lon_degrees(lake as u32);
        let (lx, ly) = super::super::lon_lat_to_tile(lon, lat, z);
        let ice = super::super::seasonal_pack_site(terrain);
        let (lat, lon) = terrain.surface().cell_lat_lon_degrees(ice);
        let (ix, iy) = super::super::lon_lat_to_tile(lon, lat, 3);
        let seasonal = terrain.for_month(Some(4.try_into().unwrap()));
        for (terrain, layer, z, x, y) in [
            (terrain, TerrainVectorLayer::IceEdge, z, 1, 20),
            (terrain, TerrainVectorLayer::Lakes, z, lx, ly),
            (&seasonal, TerrainVectorLayer::IceEdge, 3, ix, iy),
        ] {
            let world = mercator_world_px(z);
            let bytes = render_terrain_vector_tile(terrain, &vectors, layer, z, x, y).unwrap();
            let inside = |col, row| {
                let lat = mercator_latitude(node_gy(y, row), world);
                let lon = mercator_longitude(node_gx(x, col), world);
                let ground = ground_metres_per_pixel(z, lat, terrain.radius_m());
                let (_, cover, ice) =
                    terrain.sample_pixel(direction_from_lon_lat(lon, lat), ground);
                if layer == TerrainVectorLayer::IceEdge {
                    ice
                } else {
                    cover == TerrainCover::Lake
                }
            };
            let mut checked = 0;
            for feature in feature_list(&bytes) {
                let points: Vec<_> = feature["geometry"]["coordinates"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        lonlat_to_px(
                            AtlasProjection::WebMercator,
                            p[0].as_f64().unwrap(),
                            p[1].as_f64().unwrap(),
                            z,
                            x,
                        )
                    })
                    .collect();
                for pair in points.windows(2) {
                    let mid = [
                        (pair[0][0] + pair[1][0]) / 2.,
                        (pair[0][1] + pair[1][1]) / 2.,
                    ];
                    if let Some((col, row)) = cell_of(x, y, mid) {
                        let a = inside(col, row);
                        assert!(
                            [
                                inside(col + 1, row),
                                inside(col, row + 1),
                                inside(col + 1, row + 1)
                            ]
                            .iter()
                            .any(|&b| a != b),
                            "{layer:?} in uniform cell {col},{row}"
                        );
                        checked += 1;
                    }
                }
            }
            assert!(checked > 0, "{layer:?}");
        }
    }

    #[test]
    fn coastline_skips_uniform_lattice_cells() {
        let terrain = fixture();
        let vectors = vectors();
        let z = 3u32;
        let (x, y) = coast_tile(terrain, &vectors, z).expect("a coastal tile");
        let bytes =
            render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Coastline, z, x, y)
                .unwrap();
        let nodes = sample_nodes(terrain, z, x, y);
        for feature in feature_list(&bytes) {
            let coords = feature["geometry"]["coordinates"].as_array().unwrap();
            let pixels = coords
                .iter()
                .map(|pair| {
                    lonlat_to_px(
                        AtlasProjection::WebMercator,
                        pair[0].as_f64().unwrap(),
                        pair[1].as_f64().unwrap(),
                        z,
                        x,
                    )
                })
                .collect::<Vec<_>>();
            for pair in pixels.windows(2) {
                let mid = [
                    (pair[0][0] + pair[1][0]) * 0.5,
                    (pair[0][1] + pair[1][1]) * 0.5,
                ];
                if let Some((col, row)) = cell_of(x, y, mid) {
                    let covers = cell_covers(&nodes, col, row);
                    assert!(
                        covers.iter().any(|cover| *cover != covers[0]),
                        "uniform cell {col},{row} contains a coastline segment"
                    );
                }
            }
        }
    }

    fn cell_of(tile_x: u32, tile_y: u32, px: [f64; 2]) -> Option<(usize, usize)> {
        let origin_x = f64::from(tile_x) * TILE_PX - LATTICE_STEP_PX;
        let origin_y = f64::from(tile_y) * TILE_PX - LATTICE_STEP_PX;
        let col_f = (px[0] - origin_x) / LATTICE_STEP_PX;
        let row_f = (px[1] - origin_y) / LATTICE_STEP_PX;
        let col_near = (col_f - col_f.round()).abs() < 1e-4;
        let row_near = (row_f - row_f.round()).abs() < 1e-4;
        if col_near || row_near {
            return None;
        }
        let col = col_f.floor() as isize;
        let row = row_f.floor() as isize;
        if col < 0 || row < 0 || col as usize + 1 >= NODE_SPAN || row as usize + 1 >= NODE_SPAN {
            return None;
        }
        Some((col as usize, row as usize))
    }

    fn cell_covers(nodes: &[Node], col: usize, row: usize) -> [TerrainCover; 4] {
        [
            nodes[row * NODE_SPAN + col].cover,
            nodes[row * NODE_SPAN + col + 1].cover,
            nodes[(row + 1) * NODE_SPAN + col + 1].cover,
            nodes[(row + 1) * NODE_SPAN + col].cover,
        ]
    }

    fn coast_tile(terrain: &AtlasTerrain, vectors: &TerrainVectors, z: u32) -> Option<(u32, u32)> {
        let surface = terrain.surface();
        let none = daena_physical::engine::TOOL_SURFACE_NONE;
        for cell in 0..surface.cell_count() as u32 {
            if !surface.ocean(cell) {
                continue;
            }
            if !surface
                .neighbors(cell)
                .iter()
                .any(|neighbor| *neighbor != none && !surface.ocean(*neighbor))
            {
                continue;
            }
            let (lat, lon) = surface.cell_lat_lon_degrees(cell);
            let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
            let bytes = render_terrain_vector_tile(
                terrain,
                vectors,
                TerrainVectorLayer::Coastline,
                z,
                x,
                y,
            )
            .unwrap();
            if feature_list(&bytes).is_empty() {
                continue;
            }
            return Some((x, y));
        }
        None
    }

    #[test]
    fn river_overview_preserves_both_hemispheres_and_wraps_at_the_dateline() {
        let river = PreparedRiver {
            id: "river:c8".into(),
            order: 5,
            pieces: Box::default(),
        };
        let mut lines = vec![];
        clip_river(
            AtlasProjection::WebMercator,
            &mut lines,
            &river,
            None,
            &[[140., 3.], [170., 4.], [-170., 6.]],
            expanded_rect(0, 0, HALO_PX),
            0,
            0,
        );
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].ring.first().unwrap()[0], 140.);
        assert_eq!(lines[0].ring.last().unwrap(), &[180., 5.]);
        assert_eq!(lines[1].ring.first().unwrap(), &[-180., 5.]);
        assert_eq!(lines[1].ring.last().unwrap()[0], -170.);
        assert!(lon_ranges_overlap(179.9, 180.1, -180., -179.));
        assert!(!lon_ranges_overlap(165., 178., -180., -179.));
    }

    #[test]
    fn river_projection_accounts_for_orientation_on_equirectangular_prints() {
        for radius in [1_000_000., 6_378_137., 20_000_000.] {
            let w =
                |tangent| equirectangular_width_scale(0.5, radius, tangent) * radius / 6_378_137.;
            assert!((w([1., 0.]) - 1.).abs() < 1e-12);
            assert!((w([0., 1.]) - 2.).abs() < 1e-12);
            assert!((w([-0.6, 0.8]) - 1. / 0.52_f64.sqrt()).abs() < 1e-12);
        }
    }

    #[test]
    fn river_projection_uses_planet_radius_and_latitude() {
        let earth = 6_378_137.;
        let width = 120.;
        for (radius, latitude, expected) in [
            (earth, 0., 120.),
            (earth, 60., 240.),
            (earth / 2., -60., 480.),
            (earth * 2., 0., 60.),
        ] {
            assert!(
                (projected_width(width, f64::to_radians(latitude), radius) - expected).abs() < 1e-9
            );
        }
    }

    #[test]
    fn river_taper_stays_continuous_when_clipped() {
        let terrain = fixture();
        let v = vectors();
        let reach = v
            .rivers
            .iter()
            .flat_map(|river| &river.pieces)
            .flat_map(|piece| {
                terrain
                    .rivers
                    .section_spans(terrain.surface(), piece.run, piece.s0, piece.s1)
            })
            .map(|(r, _)| r)
            .find(|r| r.at(r.start).width_m() < 0.9 * r.section.width_m())
            .expect("fixture includes a widening reach");
        let start = reach.start;
        let end = start + reach.taper();
        let cut = start + 0.41 * reach.taper();
        let widths = |a, b| {
            let mut values = Vec::new();
            draw_reach(
                &reach,
                a,
                b,
                None,
                1.,
                reach.section.width_m() / 50.,
                &mut |_, _, channel| {
                    values.push(channel.unwrap().width_m);
                },
            );
            values
        };
        let full = widths(start, end);
        assert!(full.len() >= 5 && full.windows(2).all(|pair| pair[0] < pair[1]));
        let left = widths(start, cut);
        let right = widths(cut, end);
        assert!(full.starts_with(&left) && full.ends_with(&right));
        assert_eq!(left.last(), right.first());
    }

    #[test]
    fn river_filter_clip_and_edge_crossing_hold() {
        let terrain = fixture();
        let vectors = vectors();
        assert!(!vectors.rivers.is_empty(), "fixture has no rivers");
        for z in [0u32, 2, 4, 6, 8, 10, 12] {
            let min_order = min_strahler_order(z);
            let (x, y) = river_tile(terrain, &vectors, z, min_order).unwrap_or((0, 0));
            let bytes =
                render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Rivers, z, x, y)
                    .unwrap();
            for feature in feature_list(&bytes) {
                let order = feature["properties"]["strahler_order"].as_u64().unwrap() as u16;
                assert!(order >= min_order, "z{z} emitted order {order}");
                let id = feature["properties"]["id"].as_str().unwrap();
                assert!(id.starts_with("river:c"), "{id}");
                for pair in feature["geometry"]["coordinates"].as_array().unwrap() {
                    let lon = pair[0].as_f64().unwrap();
                    let lat = pair[1].as_f64().unwrap();
                    let px = lonlat_to_px(AtlasProjection::WebMercator, lon, lat, z, x);
                    assert!(
                        inside_rect(
                            px,
                            expanded_rect(
                                x,
                                y,
                                HALO_PX
                                    + feature["properties"]["projected_width_m"]
                                        .as_f64()
                                        .unwrap_or(0.)
                                        * 0.5
                                        * mercator_world_px(z)
                                        / WEB_MERCATOR_CIRCUMFERENCE
                            ),
                            0.05
                        ),
                        "z{z} river coordinate outside the halo: {lon},{lat}"
                    );
                }
            }
        }
        let cutoff = min_strahler_order(2);
        let river = vectors
            .rivers
            .iter()
            .filter(|river| river.order < cutoff && !river.pieces.is_empty())
            .max_by_key(|river| river.order)
            .expect("fixture has a river below the z2 cutoff");
        if let Some((x, y)) = piece_tile(terrain, &river.pieces[0], 2) {
            let low =
                render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Rivers, 2, x, y)
                    .unwrap();
            assert!(
                feature_list(&low).iter().all(|feature| {
                    feature["properties"]["id"].as_str() != Some(river.id.as_str())
                }),
                "order {} river {} passed the z2 filter",
                river.order,
                river.id
            );
        }
        let high_zoom = 12u32;
        if let Some((x, y)) = piece_tile(terrain, &river.pieces[0], high_zoom) {
            let high = render_terrain_vector_tile(
                terrain,
                &vectors,
                TerrainVectorLayer::Rivers,
                high_zoom,
                x,
                y,
            )
            .unwrap();
            assert!(
                feature_list(&high).iter().any(|feature| {
                    feature["properties"]["id"].as_str() == Some(river.id.as_str())
                }),
                "order {} river {} missing at z12",
                river.order,
                river.id
            );
        }
        let crossing = vectors
            .rivers
            .iter()
            .filter(|river| river.order >= min_strahler_order(8))
            .find_map(|river| {
                crossing_tiles(terrain, river, 8).map(|tiles| (river.id.as_str(), tiles))
            });
        if let Some((id, ((x0, y0), (x1, y1)))) = crossing {
            for (x, y) in [(x0, y0), (x1, y1)] {
                let bytes = render_terrain_vector_tile(
                    terrain,
                    &vectors,
                    TerrainVectorLayer::Rivers,
                    8,
                    x,
                    y,
                )
                .unwrap();
                assert!(
                    feature_list(&bytes)
                        .iter()
                        .any(|feature| feature["properties"]["id"].as_str() == Some(id)),
                    "{id} missing from {x}/{y} at z8"
                );
            }
        }
    }

    fn river_tile(
        terrain: &AtlasTerrain,
        vectors: &TerrainVectors,
        z: u32,
        min_order: u16,
    ) -> Option<(u32, u32)> {
        let river = vectors
            .rivers
            .iter()
            .find(|river| river.order >= min_order && !river.pieces.is_empty())?;
        piece_tile(terrain, &river.pieces[0], z)
    }

    fn piece_tile(terrain: &AtlasTerrain, piece: &RiverPiece, z: u32) -> Option<(u32, u32)> {
        let line = terrain
            .rivers
            .sample_run_span(piece.run, f64::MAX, piece.s0, piece.s1);
        let point = line.first()?;
        Some(super::super::lon_lat_to_tile(point[0], point[1], z))
    }

    fn crossing_tiles(
        terrain: &AtlasTerrain,
        river: &PreparedRiver,
        z: u32,
    ) -> Option<((u32, u32), (u32, u32))> {
        let n = 1u32 << z;
        for piece in &river.pieces {
            let pixels = terrain
                .rivers
                .sample_run_span(piece.run, 1000., piece.s0, piece.s1)
                .windows(2)
                .flat_map(|pair| {
                    let a =
                        lonlat_to_px(AtlasProjection::WebMercator, pair[0][0], pair[0][1], z, 0);
                    let b =
                        lonlat_to_px(AtlasProjection::WebMercator, pair[1][0], pair[1][1], z, 0);
                    let steps = ((a[0] - b[0]).abs().max((a[1] - b[1]).abs()) / 32.0)
                        .ceil()
                        .max(1.0) as usize;
                    (0..=steps).map(move |step| {
                        let t = step as f64 / steps as f64;
                        [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
                    })
                })
                .collect::<Vec<_>>();
            let mut previous = None;
            for px in pixels {
                let tile = tile_of_px(px, z, n);
                if let Some(prev) = previous {
                    if prev != tile && tiles_share_edge(prev, tile, n) {
                        return Some((prev, tile));
                    }
                }
                previous = Some(tile);
            }
        }
        None
    }

    fn tile_of_px(px: [f64; 2], z: u32, n: u32) -> (u32, u32) {
        let world = mercator_world_px(z);
        let gx = px[0].rem_euclid(world);
        let gy = px[1].clamp(0.0, world - 1e-6);
        let x = (gx / TILE_PX).floor() as u32;
        let y = (gy / TILE_PX).floor() as u32;
        (x.min(n - 1), y.min(n - 1))
    }

    fn tiles_share_edge(a: (u32, u32), b: (u32, u32), n: u32) -> bool {
        let dx = a.0.abs_diff(b.0).min(n - a.0.abs_diff(b.0));
        let dy = a.1.abs_diff(b.1);
        (dx == 1 && dy == 0) || (dx == 0 && dy == 1)
    }

    #[test]
    fn contour_intervals_follow_zoom() {
        let terrain = fixture();
        let vectors = vectors();
        let (lat, lon) = terrain
            .surface()
            .cell_lat_lon_degrees(highest_land(terrain));
        for z in [6u32, 8, 10, 12] {
            let interval = contour_interval_m(z);
            let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
            let bytes = render_terrain_vector_tile(
                terrain,
                &vectors,
                TerrainVectorLayer::Contours,
                z,
                x,
                y,
            )
            .unwrap();
            let features = feature_list(&bytes);
            assert!(!features.is_empty(), "z{z} contour tile is empty");
            for feature in features {
                let elevation = feature["properties"]["elevation_m"].as_i64().unwrap() as i32;
                assert_eq!(
                    elevation.rem_euclid(interval),
                    0,
                    "z{z} elevation {elevation}"
                );
                let index = feature["properties"]["index"].as_bool().unwrap();
                let expected = elevation.rem_euclid(interval.saturating_mul(5)) == 0;
                assert_eq!(index, expected, "z{z} index of {elevation}");
            }
        }
    }

    fn highest_land(terrain: &AtlasTerrain) -> u32 {
        let surface = terrain.surface();
        let mut best = 0u32;
        let mut best_height = f64::MIN;
        for cell in 0..surface.cell_count() as u32 {
            if surface.ocean(cell) {
                continue;
            }
            let height = f64::from(terrain.elevation_m()[cell as usize]);
            if height > best_height {
                best_height = height;
                best = cell;
            }
        }
        best
    }

    #[test]
    fn vector_tiles_reject_bad_indexes() {
        let terrain = fixture();
        let vectors = vectors();
        for (z, x, y) in [(13u32, 0, 0), (2, 4, 0), (0, 0, 1), (1, 0, 2)] {
            let error =
                render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Rivers, z, x, y)
                    .unwrap_err();
            assert_eq!(error.code, crate::CODE_REQUEST_INVALID);
        }
    }

    #[test]
    fn layer_ids_round_trip() {
        for layer in [
            TerrainVectorLayer::Coastline,
            TerrainVectorLayer::IceEdge,
            TerrainVectorLayer::Wind,
            TerrainVectorLayer::Currents,
            TerrainVectorLayer::Lakes,
            TerrainVectorLayer::Rivers,
            TerrainVectorLayer::Contours,
            TerrainVectorLayer::Streams,
        ] {
            assert_eq!(TerrainVectorLayer::from_id(layer.id()), Some(layer));
        }
        assert_eq!(TerrainVectorLayer::from_id("foo"), None);
    }

    #[test]
    fn streams_are_empty_below_zoom_8() {
        let terrain = fixture();
        let vectors = vectors();
        let (lat, lon) = terrain
            .surface()
            .cell_lat_lon_degrees(highest_land(terrain));
        let (x, y) = super::super::lon_lat_to_tile(lon, lat, 7);
        let bytes =
            render_terrain_vector_tile(terrain, &vectors, TerrainVectorLayer::Streams, 7, x, y)
                .unwrap();
        assert_eq!(bytes, br#"{"type":"FeatureCollection","features":[]}"#,);
    }

    #[test]
    fn stream_endpoints_meet_across_a_shared_edge() {
        let terrain = fixture();
        let vectors = vectors();
        let surface = terrain.surface();
        let z = 11u32;
        let n = 1u32 << z;
        let mut matched = 0usize;
        let mut tried = 0usize;
        for cell in 0..surface.cell_count() as u32 {
            if !streams::is_stream_cell(terrain, cell)
                || f64::from(terrain.cell_moisture(cell as usize)) < 0.3
            {
                continue;
            }
            tried += 1;
            if tried > 24 {
                break;
            }
            let (lat, lon) = surface.cell_lat_lon_degrees(cell);
            let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
            let before = matched;
            for (dx, dy) in [(1i32, 0), (0, 1)] {
                let east = (x as i32 + dx).rem_euclid(n as i32) as u32;
                let north = (y as i32 + dy).clamp(0, n as i32 - 1) as u32;
                if dy != 0 && north == y {
                    continue;
                }
                let left = render_terrain_vector_tile(
                    terrain,
                    &vectors,
                    TerrainVectorLayer::Streams,
                    z,
                    x,
                    y,
                )
                .unwrap();
                let right = render_terrain_vector_tile(
                    terrain,
                    &vectors,
                    TerrainVectorLayer::Streams,
                    z,
                    east,
                    north,
                )
                .unwrap();
                if dx != 0 {
                    let edge = shared_edge_lon(z, x);
                    let left_ends = endpoints_on_edge(&left, edge);
                    let right_ends = endpoints_on_edge(&right, edge);
                    for end in &left_ends {
                        assert!(
                            right_ends.iter().any(|other| lon_close(end[0], other[0])
                                && (end[1] - other[1]).abs() <= 1e-6),
                            "stream endpoint {end:?} missing across {x}/{y}"
                        );
                        matched += 1;
                    }
                    for end in &right_ends {
                        assert!(
                            left_ends.iter().any(|other| lon_close(end[0], other[0])
                                && (end[1] - other[1]).abs() <= 1e-6),
                            "stream endpoint {end:?} missing from the western tile"
                        );
                    }
                }
                if dy != 0 {
                    let edge_lat = shared_edge_lat(z, y);
                    let left_ends = endpoints_on_lat(&left, edge_lat);
                    let right_ends = endpoints_on_lat(&right, edge_lat);
                    for end in &left_ends {
                        assert!(
                            right_ends
                                .iter()
                                .any(|other| (end[0] - other[0]).abs() <= 1e-6
                                    && (end[1] - other[1]).abs() <= 1e-6),
                            "stream endpoint {end:?} missing across the southern edge"
                        );
                        matched += 1;
                    }
                    for end in &right_ends {
                        assert!(
                            left_ends
                                .iter()
                                .any(|other| (end[0] - other[0]).abs() <= 1e-6
                                    && (end[1] - other[1]).abs() <= 1e-6),
                            "stream endpoint {end:?} missing from the northern tile"
                        );
                    }
                }
            }
            if matched > before {
                break;
            }
        }
        assert!(
            matched > 0,
            "no stream endpoint landed on a shared edge in {tried} cells"
        );
    }

    fn shared_edge_lat(z: u32, y: u32) -> f64 {
        let world = mercator_world_px(z);
        mercator_latitude((f64::from(y) + 1.0) * TILE_PX, world).to_degrees()
    }

    fn endpoints_on_lat(bytes: &[u8], edge_lat: f64) -> Vec<[f64; 2]> {
        let mut found = Vec::new();
        for feature in feature_list(bytes) {
            let coords = feature["geometry"]["coordinates"]
                .as_array()
                .expect("coordinates");
            if coords.len() < 2 {
                continue;
            }
            for index in [0, coords.len() - 1] {
                let lon = coords[index][0].as_f64().unwrap();
                let lat = coords[index][1].as_f64().unwrap();
                if (lat - edge_lat).abs() <= 1e-6 {
                    found.push([lon, lat]);
                }
            }
        }
        found
    }

    #[test]
    #[ignore]
    fn vector_tile_timing_n512() {
        use std::sync::Arc;
        use std::time::Instant;

        use daena_physical::engine::{self, Settings, WorldPreset};
        use daena_physical::{NoopProgress, DEFAULT_RADIUS_METRES};

        fn build(resolution: u32) -> (AtlasTerrain, TerrainVectors, f64) {
            let settings = Settings::from_parts(
                831_429,
                WorldPreset::Earthlike,
                resolution,
                DEFAULT_RADIUS_METRES,
                0,
                daena_physical::planetary::PlanetaryConfiguration::earth_like(),
            );
            let started = Instant::now();
            let products = engine::generate(settings, &mut NoopProgress).expect("world");
            let world_ms = started.elapsed().as_secs_f64() * 1000.0;
            let decoded = engine::decode_source(products.source()).expect("decode");
            let surface = decoded
                .derive_tool_surface_present(&mut NoopProgress)
                .expect("surface");
            let identity = crate::spike_identity_from_source(products.source());
            let terrain = AtlasTerrain::new(Arc::new(surface), &identity);
            let started = Instant::now();
            let vectors = TerrainVectors::new(&terrain);
            let build_ms = started.elapsed().as_secs_f64() * 1000.0;
            println!(
                "TerrainVectors::new n={resolution} {build_ms:.3} ms storage {} bytes geometry {} bytes (world gen {world_ms:.0} ms, rivers {})",
                vectors.storage_bytes(),
                terrain.river_geometry_bytes(),
                vectors.rivers.len()
            );
            if resolution >= 1024 {
                let bytes = terrain.river_geometry_bytes();
                assert!(
                    bytes <= 64 * 1024 * 1024,
                    "river geometry n={resolution} is {bytes} bytes"
                );
            }
            let mut counts = BTreeMap::<u16, usize>::new();
            for river in &vectors.rivers {
                *counts.entry(river.order).or_default() += 1;
            }
            println!("river orders n={resolution} {counts:?}");
            (terrain, vectors, build_ms)
        }

        let (terrain, vectors, _) = build(512);
        let _ =
            render_terrain_vector_tile(&terrain, &vectors, TerrainVectorLayer::Coastline, 12, 0, 0);
        let n = 1u32 << 12;
        // The auto site is lowland; the highest land cell is the contour worst case.
        for (site, cell) in [
            ("auto", terrain.auto_site_cell()),
            ("highest", highest_land(&terrain)),
        ] {
            let (lat, lon) = terrain.surface().cell_lat_lon_degrees(cell);
            let (x, y) = super::super::lon_lat_to_tile(lon, lat, 12);
            for layer in [
                TerrainVectorLayer::Coastline,
                TerrainVectorLayer::Lakes,
                TerrainVectorLayer::Rivers,
                TerrainVectorLayer::Contours,
            ] {
                let mut times = Vec::with_capacity(9);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let tile_x = (x as i32 + dx).rem_euclid(n as i32) as u32;
                        let tile_y = (y as i32 + dy).clamp(0, n as i32 - 1) as u32;
                        let started = Instant::now();
                        let _bytes = render_terrain_vector_tile(
                            &terrain, &vectors, layer, 12, tile_x, tile_y,
                        )
                        .unwrap();
                        times.push(started.elapsed().as_secs_f64() * 1000.0);
                    }
                }
                times.sort_by(f64::total_cmp);
                let median = times[4];
                let worst = times[8];
                println!(
                    "vector {site} {} z12 median {median:.3} ms worst {worst:.3} ms",
                    layer.id()
                );
                assert!(
                    median <= 15.0,
                    "{site} {} z12 median {median:.3} ms worst {worst:.3} ms",
                    layer.id()
                );
            }
            for z in [8u32, 12] {
                let n_z = 1u32 << z;
                let (x, y) = super::super::lon_lat_to_tile(lon, lat, z);
                let mut times = Vec::with_capacity(9);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let tile_x = (x as i32 + dx).rem_euclid(n_z as i32) as u32;
                        let tile_y = (y as i32 + dy).clamp(0, n_z as i32 - 1) as u32;
                        streams::clear_cache(&terrain);
                        let started = Instant::now();
                        let _bytes = render_terrain_vector_tile(
                            &terrain,
                            &vectors,
                            TerrainVectorLayer::Streams,
                            z,
                            tile_x,
                            tile_y,
                        )
                        .unwrap();
                        times.push(started.elapsed().as_secs_f64() * 1000.0);
                    }
                }
                times.sort_by(f64::total_cmp);
                let median = times[4];
                let worst = times[8];
                println!(
                    "vector {site} streams z{z} cold median {median:.3} ms worst {worst:.3} ms"
                );
                assert!(
                    median <= 15.0,
                    "{site} streams z{z} cold median {median:.3} ms worst {worst:.3} ms"
                );
            }
        }
        drop(terrain);
        drop(vectors);

        let (terrain, vectors, build_ms) = build(1024);
        assert!(
            build_ms <= 200.0,
            "TerrainVectors::new n=1024 took {build_ms:.3} ms"
        );
        let (max_segs, nonempty, listed) = terrain.rivers.segment_list_stats();
        let mean = if nonempty == 0 {
            0.0
        } else {
            listed as f64 / f64::from(nonempty)
        };
        println!("n=1024 index max {max_segs} nonempty {nonempty} mean {mean:.2}");
        let (lon, lat) = terrain
            .river_site(None)
            .expect("world has no river of order 4 or higher");
        let (x, y) = super::super::lon_lat_to_tile(lon, lat, 12);
        let mut times = Vec::with_capacity(9);
        for _ in 0..9 {
            let started = Instant::now();
            let bytes = render_terrain_vector_tile(
                &terrain,
                &vectors,
                TerrainVectorLayer::Rivers,
                12,
                x,
                y,
            )
            .expect("river tile");
            assert!(!bytes.is_empty());
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let median = times[4];
        let worst = times[8];
        println!(
            "vector n=1024 river-site rivers z12 median {median:.3} ms worst {worst:.3} ms at {lon:.4},{lat:.4} tile {x}/{y}"
        );
        assert!(
            median <= 15.0,
            "n=1024 river-site rivers z12 median {median:.3} ms worst {worst:.3} ms"
        );
        let mut imagery = Vec::with_capacity(9);
        for _ in 0..9 {
            let started = Instant::now();
            let _pixels =
                super::super::render_imagery_pixels(&terrain, 12, x * 256, y * 256, 256, 256, 2);
            imagery.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        imagery.sort_by(f64::total_cmp);
        println!(
            "imagery n=1024 river-site z12 median {:.3} ms worst {:.3} ms",
            imagery[4], imagery[8]
        );
    }
}
