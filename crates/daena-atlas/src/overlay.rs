//! Vector overlays, graticule, frame, and style-only paper grain.

use daena_physical::engine::{TectonicView, ToolSurface};
use daena_physical::products::HazardField;
use daena_physical::products::HydrologyField;
use daena_physical::Grid;

use serde::{Deserialize, Serialize};

use crate::amplify::MountainFeature;
use crate::detail::domain_key;
use crate::drainage::DerivedTributary;
use crate::projection::ProjectedView;
use crate::request::AtlasRenderRequest;
use crate::style::AtlasStyle;

/// 0.1° interpolated paper cells. Independent per-pixel hashes look like TV static.
const PAPER_CELL_MICRO: i64 = 100_000;

const FRAME_PX: u32 = 8;
const FLOW_ARROW_MIN_MILLI: f32 = 80.0;

#[derive(Debug, Clone)]
pub struct OverlayDebug<'a> {
    pub grid: Grid,
    pub lattice_width: u32,
    pub lattice_height: u32,
    pub structure_residual_mm: &'a [i32],
    pub worked_residual_mm: &'a [i32],
    pub sediment_mm: &'a [i32],
    pub runoff_mm: &'a [i32],
    pub orometry: &'a [MountainFeature],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthoredPaint {
    pub stroke: [u8; 3],
    pub stroke_width_milli: u32,
    pub stroke_alpha: u8,
    pub fill_alpha: u8,
    pub holes: Vec<Vec<[i32; 2]>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthoredFeature {
    pub id: String,
    pub layer_id: String,
    pub kind: String,
    pub label: Option<String>,
    pub path: Vec<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    #[serde(default)]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<AuthoredPaint>,
}

#[must_use]
pub fn lon_to_x(lon_micro: i32, width: u32) -> i32 {
    crate::projection::ProjectedView {
        projection: crate::projection::AtlasProjection::Equirectangular,
        extent: crate::projection::AtlasExtent::world(),
        width,
        height: 1,
    }
    .project(lon_micro, 0)
    .map_or(0, |(x, _)| x)
}

#[must_use]
pub fn lat_to_y(lat_micro: i32, height: u32) -> i32 {
    crate::projection::ProjectedView {
        projection: crate::projection::AtlasProjection::Equirectangular,
        extent: crate::projection::AtlasExtent::world(),
        width: 1,
        height,
    }
    .project(0, lat_micro)
    .map_or(0, |(_, y)| y)
}

fn project_point(view: ProjectedView, lon_micro: i32, lat_micro: i32) -> Option<(i32, i32)> {
    view.project(lon_micro, lat_micro)
}

fn mix_channel(first: u8, second: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (f32::from(first) + (f32::from(second) - f32::from(first)) * t).round() as u8
}

pub(crate) fn wind_tint(east_milli: i32, north_milli: i32) -> [u8; 3] {
    let speed = (east_milli as f32).hypot(north_milli as f32).max(1.0);
    let u = east_milli as f32 / speed;
    let v = north_milli as f32 / speed;
    let easterly = [72_u8, 168, 232];
    let westerly = [232_u8, 156, 48];
    let northward = [64_u8, 196, 168];
    let southward = [196_u8, 96, 168];
    let zonal = [
        mix_channel(easterly[0], westerly[0], (u + 1.0) / 2.0),
        mix_channel(easterly[1], westerly[1], (u + 1.0) / 2.0),
        mix_channel(easterly[2], westerly[2], (u + 1.0) / 2.0),
    ];
    let meridional = if v >= 0.0 { northward } else { southward };
    let t = v.abs() * 0.7;
    [
        mix_channel(zonal[0], meridional[0], t),
        mix_channel(zonal[1], meridional[1], t),
        mix_channel(zonal[2], meridional[2], t),
    ]
}

fn arrow_step(size: u32) -> u32 {
    (size / 16).max(4).min(size.max(1))
}

pub(crate) fn draw_wind_arrows(
    buffer: &mut [u8],
    view: ProjectedView,
    grid: Grid,
    east: &[i32],
    north: &[i32],
) {
    draw_flow_arrows(buffer, view, grid, east, north, wind_tint);
}

fn draw_flow_arrows(
    buffer: &mut [u8],
    view: ProjectedView,
    grid: Grid,
    east: &[i32],
    north: &[i32],
    tint: fn(i32, i32) -> [u8; 3],
) {
    if east.len() != grid.sample_count() || north.len() != grid.sample_count() {
        return;
    }
    if view.width == 0 || view.height == 0 {
        return;
    }
    let step_x = arrow_step(view.width);
    let step_y = arrow_step(view.height);
    let mut y = step_y / 2;
    while y < view.height {
        let mut x = step_x / 2;
        while x < view.width {
            let jitter = x
                .wrapping_mul(0x9e37_79b9)
                .wrapping_add(y.wrapping_mul(0x85eb_ca6b));
            let ox = ((jitter % 7) as i32) - 3;
            let oy = (((jitter / 7) % 7) as i32) - 3;
            let px = (x as i32 + ox).clamp(0, view.width.saturating_sub(1) as i32) as u32;
            let py = (y as i32 + oy).clamp(0, view.height.saturating_sub(1) as i32) as u32;
            let (lon, lat) = view.pixel_center(px, py);
            let east_milli = crate::detail::sample_cell_field_mm(grid, east, lon, lat);
            let north_milli = crate::detail::sample_cell_field_mm(grid, north, lon, lat);
            let speed = (east_milli as f32).hypot(north_milli as f32);
            if speed >= FLOW_ARROW_MIN_MILLI {
                let length = 8.0 + (speed / 450.0).min(10.0);
                let angle = (-north_milli as f32).atan2(east_milli as f32);
                let ax = px as i32;
                let ay = py as i32;
                let dx = (angle.cos() * length).round() as i32;
                let dy = (angle.sin() * length).round() as i32;
                let rgb = tint(east_milli, north_milli);
                let alpha = 480_000 + ((speed / 2_000.0).min(1.0) * 440_000.0) as u32;
                draw_segment(
                    buffer,
                    view.width,
                    view.height,
                    ax - dx,
                    ay - dy,
                    ax + dx,
                    ay + dy,
                    rgb,
                    alpha,
                );
                let left = angle - 0.45;
                let right = angle + 0.45;
                draw_segment(
                    buffer,
                    view.width,
                    view.height,
                    ax + dx,
                    ay + dy,
                    ax + dx - (left.cos() * 4.5).round() as i32,
                    ay + dy - (left.sin() * 4.5).round() as i32,
                    rgb,
                    alpha,
                );
                draw_segment(
                    buffer,
                    view.width,
                    view.height,
                    ax + dx,
                    ay + dy,
                    ax + dx - (right.cos() * 4.5).round() as i32,
                    ay + dy - (right.sin() * 4.5).round() as i32,
                    rgb,
                    alpha,
                );
            }
            x = x.saturating_add(step_x);
            if step_x == 0 {
                break;
            }
        }
        y = y.saturating_add(step_y);
        if step_y == 0 {
            break;
        }
    }
}

#[must_use]
pub fn polygon_from_micro_rings(rings: &[Vec<[i32; 2]>]) -> Option<serde_json::Value> {
    let rings: Vec<Vec<Vec<f64>>> = rings
        .iter()
        .filter(|ring| ring.len() >= 3)
        .map(|ring| {
            let mut coords: Vec<Vec<f64>> = ring
                .iter()
                .map(|point| {
                    vec![
                        f64::from(point[0]) / 1_000_000.0,
                        f64::from(point[1]) / 1_000_000.0,
                    ]
                })
                .collect();
            if coords.first() != coords.last() {
                if let Some(first) = coords.first().cloned() {
                    coords.push(first);
                }
            }
            coords
        })
        .filter(|ring| ring.len() >= 4)
        .collect();
    match rings.as_slice() {
        [] => None,
        [ring] => Some(serde_json::json!({ "type": "Polygon", "coordinates": [ring] })),
        _ => {
            let polygons: Vec<Vec<Vec<Vec<f64>>>> =
                rings.into_iter().map(|ring| vec![ring]).collect();
            Some(serde_json::json!({ "type": "MultiPolygon", "coordinates": polygons }))
        }
    }
}

pub(crate) fn fill_closed_path(
    buffer: &mut [u8],
    view: ProjectedView,
    path: &[[i32; 2]],
    rgb: [u8; 3],
    alpha_ppm: u32,
) {
    let mut pts = Vec::new();
    for point in path {
        let Some(xy) = project_point(view, point[0], point[1]) else {
            continue;
        };
        if pts.last() != Some(&xy) {
            pts.push(xy);
        }
    }
    if pts.len() >= 2 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 3 {
        return;
    }
    let width = view.width;
    let height = view.height;
    let min_y = pts.iter().map(|point| point.1).min().unwrap_or(0).max(0);
    let max_y = pts
        .iter()
        .map(|point| point.1)
        .max()
        .unwrap_or(0)
        .min(height.saturating_sub(1) as i32);
    for y in min_y..=max_y {
        let mut xs = Vec::new();
        for index in 0..pts.len() {
            let (x0, y0) = pts[index];
            let (x1, y1) = pts[(index + 1) % pts.len()];
            if y0 == y1 {
                continue;
            }
            let crosses = (y0 <= y && y1 > y) || (y1 <= y && y0 > y);
            if !crosses {
                continue;
            }
            let dy = i64::from(y1) - i64::from(y0);
            xs.push(
                x0 + ((i64::from(x1) - i64::from(x0)) * (i64::from(y) - i64::from(y0)) / dy) as i32,
            );
        }
        xs.sort_unstable();
        for pair in xs.chunks(2) {
            if pair.len() < 2 {
                continue;
            }
            let start = pair[0].max(0);
            let end = pair[1].min(width.saturating_sub(1) as i32);
            for x in start..=end {
                put_pixel(buffer, width, height, x, y, rgb, alpha_ppm);
            }
        }
    }
}

pub(crate) fn put_pixel(
    buffer: &mut [u8],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    rgb: [u8; 3],
    alpha_ppm: u32,
) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let offset = (y as usize * width as usize + x as usize) * 4;
    let t = alpha_ppm.min(1_000_000);
    let inv = 1_000_000 - t;
    buffer[offset] = ((u32::from(buffer[offset]) * inv + u32::from(rgb[0]) * t) / 1_000_000) as u8;
    buffer[offset + 1] =
        ((u32::from(buffer[offset + 1]) * inv + u32::from(rgb[1]) * t) / 1_000_000) as u8;
    buffer[offset + 2] =
        ((u32::from(buffer[offset + 2]) * inv + u32::from(rgb[2]) * t) / 1_000_000) as u8;
}

#[allow(clippy::too_many_arguments)]
fn draw_segment(
    buffer: &mut [u8],
    width: u32,
    height: u32,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    rgb: [u8; 3],
    alpha_ppm: u32,
) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_pixel(buffer, width, height, x0, y0, rgb, alpha_ppm);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_geodesic_segment(
    buffer: &mut [u8],
    view: ProjectedView,
    a: [i32; 2],
    b: [i32; 2],
    rgb: [u8; 3],
    alpha_ppm: u32,
) {
    let Some((x0, y0)) = project_point(view, a[0], a[1]) else {
        return;
    };
    let Some((x1, y1)) = project_point(view, b[0], b[1]) else {
        return;
    };
    let width = view.width;
    let height = view.height;
    if (x1 - x0).abs() > width as i32 / 2 {
        let edge = if x0 < x1 { 0 } else { width as i32 };
        let other = if x0 < x1 { width as i32 } else { 0 };
        draw_segment(buffer, width, height, x0, y0, edge, y0, rgb, alpha_ppm);
        draw_segment(buffer, width, height, other, y1, x1, y1, rgb, alpha_ppm);
        return;
    }
    draw_segment(buffer, width, height, x0, y0, x1, y1, rgb, alpha_ppm);
}

#[allow(clippy::too_many_arguments)]
pub fn composite_overlays(
    buffer: &mut [u8],
    request: &AtlasRenderRequest,
    style: &AtlasStyle,
    hydrology: &HydrologyField,
    tectonics: &TectonicView,
    hazards: &HazardField,
    surface: &ToolSurface,
    identity: &[u8],
    overlays: &[AuthoredFeature],
    tributaries: &[DerivedTributary],
    winds: Option<(&[i32], &[i32])>,
    debug: Option<OverlayDebug<'_>>,
) {
    let view = request.view().unwrap_or(ProjectedView {
        projection: request.projection,
        extent: request.extent,
        width: request.width_px,
        height: request.height_px,
    });
    let width = view.width;
    let height = view.height;
    if request.layer_enabled("rivers") {
        for tributary in tributaries {
            let alpha = 520_000u32.saturating_add(tributary.width_mm.min(12_000) * 28);
            for window in tributary.path.windows(2) {
                draw_geodesic_segment(
                    buffer,
                    view,
                    window[0],
                    window[1],
                    style.river,
                    alpha.min(900_000),
                );
            }
        }
    }
    // Physical-grid coastline polylines are the simulation-cell edges.
    // Renderer 11 inks the reconstructed shore in `pixel_rgba` instead.
    if request.layer_enabled("contours") {
        for segment in &hydrology.bathymetry_contours {
            draw_geodesic_segment(
                buffer,
                view,
                segment.first,
                segment.second,
                style.contour,
                450_000,
            );
        }
    }
    if request.layer_enabled("watersheds") {
        for polygons in &hydrology.watershed_polygons {
            for ring in polygons {
                for window in ring.windows(2) {
                    draw_geodesic_segment(
                        buffer,
                        view,
                        window[0],
                        window[1],
                        style.contour,
                        280_000,
                    );
                }
            }
        }
    }
    if request.layer_enabled("tectonic-plates") || request.layer_enabled("tectonic-boundaries") {
        let alpha = if request.layer_enabled("tectonic-boundaries") {
            850_000
        } else {
            420_000
        };
        for boundary in &tectonics.boundaries {
            draw_geodesic_segment(
                buffer,
                view,
                boundary.first,
                boundary.second,
                style.political,
                alpha,
            );
        }
    }
    if request.layer_enabled("volcanic-centers") {
        for source in &hazards.volcanic_sources {
            let point = surface.center_microdegrees(source.cell);
            if let Some((x, y)) = project_point(view, point[0], point[1]) {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        put_pixel(
                            buffer,
                            width,
                            height,
                            x + dx,
                            y + dy,
                            style.political,
                            1_000_000,
                        );
                    }
                }
            }
        }
    }
    if request.layer_enabled("winds") {
        if let Some((east, north)) = winds {
            draw_wind_arrows(buffer, view, hydrology.grid, east, north);
        }
    }
    if request.layer_enabled("graticule") {
        draw_graticule(buffer, view, style.graticule);
    }
    let mut omitted_labels = 0_u32;
    for feature in overlays {
        if !request.layer_enabled(&feature.layer_id) && feature.kind != "semantic" {
            continue;
        }
        if feature.kind == "semantic"
            && !request
                .active_layer_ids
                .iter()
                .any(|id| id == &feature.layer_id)
        {
            continue;
        }
        let color = feature.fill.unwrap_or(if feature.kind == "semantic" {
            style.label_ink
        } else {
            style.political
        });
        if feature.closed && feature.path.len() >= 4 {
            fill_closed_path(buffer, view, &feature.path, color, 380_000);
        }
        match feature.path.len() {
            0 => {}
            1 => {
                if let Some((x, y)) = project_point(view, feature.path[0][0], feature.path[0][1]) {
                    put_pixel(buffer, width, height, x, y, color, 1_000_000);
                }
            }
            _ => {
                for window in feature.path.windows(2) {
                    draw_geodesic_segment(buffer, view, window[0], window[1], color, 900_000);
                }
            }
        }
    }
    let mut derived_labels = Vec::new();
    if request.layer_enabled("labels") {
        for tributary in tributaries.iter().take(32) {
            if let Some(first) = tributary.path.first() {
                derived_labels.push(AuthoredFeature {
                    paint: None,
                    id: tributary.id.clone(),
                    layer_id: "labels".into(),
                    kind: "derived-tributary".into(),
                    label: Some(format!("T{}", tributary.source_cell)),
                    path: vec![*first],
                    fill: None,
                    closed: false,
                });
            }
        }
        for claim in daena_physical::hydro_claim::overflowing_claims_canonical(surface)
            .into_iter()
            .take(32)
        {
            derived_labels.push(AuthoredFeature {
                paint: None,
                id: claim.id,
                layer_id: "labels".into(),
                kind: daena_physical::hydro_claim::KIND_DERIVED_FLOOD.into(),
                label: Some(claim.label),
                path: vec![[claim.lon_micro, claim.lat_micro]],
                fill: None,
                closed: false,
            });
        }
    }
    let mut label_source = overlays.to_vec();
    label_source.extend(derived_labels);
    if request.layer_enabled("labels") {
        omitted_labels = crate::labels::draw_labels(buffer, view, &label_source, style);
    }
    let _ = omitted_labels;
    if request.layer_enabled("frame") {
        for x in 0..width {
            for y in 0..FRAME_PX.min(height) {
                put_pixel(
                    buffer,
                    width,
                    height,
                    x as i32,
                    y as i32,
                    style.frame,
                    1_000_000,
                );
                put_pixel(
                    buffer,
                    width,
                    height,
                    x as i32,
                    height as i32 - 1 - y as i32,
                    style.frame,
                    1_000_000,
                );
            }
        }
        for y in 0..height {
            for x in 0..FRAME_PX.min(width) {
                put_pixel(
                    buffer,
                    width,
                    height,
                    x as i32,
                    y as i32,
                    style.frame,
                    1_000_000,
                );
                put_pixel(
                    buffer,
                    width,
                    height,
                    width as i32 - 1 - x as i32,
                    y as i32,
                    style.frame,
                    1_000_000,
                );
            }
        }
    }
    if let Some(debug) = debug.filter(|_| request.debug_layers_enabled()) {
        paint_debug_layers(buffer, view, request, hydrology, tributaries, debug);
    }
    if style.paper_grain_ppm > 0 {
        apply_paper_grain(buffer, request, style, identity);
    }
}

fn paint_debug_layers(
    buffer: &mut [u8],
    view: ProjectedView,
    request: &AtlasRenderRequest,
    hydrology: &HydrologyField,
    tributaries: &[DerivedTributary],
    debug: OverlayDebug<'_>,
) {
    let width = view.width;
    let height = view.height;
    let lattice = Grid {
        width: debug.lattice_width,
        height: debug.lattice_height,
        radius_metres: debug.grid.radius_metres,
    };
    let residual = request.layer_enabled("debug-residual");
    let erosion = request.layer_enabled("debug-erosion");
    let sediment = request.layer_enabled("debug-sediment");
    let runoff = request.layer_enabled("debug-runoff");
    let sea = request.layer_enabled("debug-sea-level");
    let ice = request.layer_enabled("debug-ice");
    if residual || erosion || sediment || runoff || sea || ice {
        for y in 0..height {
            for x in 0..width {
                let (lon, lat) = view.pixel_center(x, y);
                if residual && !debug.structure_residual_mm.is_empty() {
                    let value = crate::detail::sample_field_mm(
                        lattice,
                        debug.structure_residual_mm,
                        lon,
                        lat,
                    );
                    let t = ((value.saturating_add(80_000)).clamp(0, 160_000) as u64 * 1_000_000
                        / 160_000) as u32;
                    put_pixel(buffer, width, height, x as i32, y as i32, [180, 60, 180], t);
                }
                if erosion
                    && !debug.structure_residual_mm.is_empty()
                    && !debug.worked_residual_mm.is_empty()
                {
                    let structure = crate::detail::sample_field_mm(
                        lattice,
                        debug.structure_residual_mm,
                        lon,
                        lat,
                    );
                    let worked =
                        crate::detail::sample_field_mm(lattice, debug.worked_residual_mm, lon, lat);
                    let delta = worked.saturating_sub(structure);
                    if delta < 0 {
                        let t = ((-delta).clamp(0, 40_000) as u64 * 700_000 / 40_000) as u32;
                        put_pixel(buffer, width, height, x as i32, y as i32, [220, 90, 20], t);
                    }
                }
                if sediment && !debug.sediment_mm.is_empty() {
                    let value =
                        crate::detail::sample_field_mm(lattice, debug.sediment_mm, lon, lat).abs();
                    if value > 0 {
                        let t = (value.clamp(0, crate::erosion::DUNE_MAX_MM) as u64 * 700_000
                            / crate::erosion::DUNE_MAX_MM as u64)
                            as u32;
                        put_pixel(buffer, width, height, x as i32, y as i32, [220, 200, 40], t);
                    }
                }
                if runoff && !debug.runoff_mm.is_empty() {
                    let value =
                        crate::detail::sample_cell_field_mm(debug.grid, debug.runoff_mm, lon, lat)
                            .max(0);
                    let t = (value.clamp(0, 4_000) as u64 * 500_000 / 4_000) as u32;
                    put_pixel(buffer, width, height, x as i32, y as i32, [20, 160, 200], t);
                }
                if sea && hydrology.water_level_mm.len() == debug.grid.sample_count() {
                    let elev = crate::detail::sample_cell_field_mm(
                        debug.grid,
                        &hydrology.water_level_mm,
                        lon,
                        lat,
                    );
                    let band = (elev.abs_diff(hydrology.sea_level_mm) as i32).min(80_000);
                    if band < 12_000 {
                        put_pixel(
                            buffer,
                            width,
                            height,
                            x as i32,
                            y as i32,
                            [80, 40, 160],
                            450_000,
                        );
                    }
                }
                if ice {
                    let cell = crate::detail::nearest_cell(debug.grid, lon, lat);
                    if hydrology.ice_cells.get(cell).copied().unwrap_or(false) {
                        put_pixel(
                            buffer,
                            width,
                            height,
                            x as i32,
                            y as i32,
                            [210, 230, 255],
                            400_000,
                        );
                    }
                }
            }
        }
    }
    if request.layer_enabled("debug-drainage") {
        for path in &hydrology.river_coordinates {
            for window in path.windows(2) {
                draw_geodesic_segment(buffer, view, window[0], window[1], [40, 90, 255], 900_000);
            }
        }
        for tributary in tributaries {
            for window in tributary.path.windows(2) {
                draw_geodesic_segment(buffer, view, window[0], window[1], [80, 160, 255], 700_000);
            }
        }
    }
    if request.layer_enabled("debug-features") {
        for feature in debug.orometry.iter().take(256) {
            if let Some((x, y)) = project_point(view, feature.lon_micro, feature.lat_micro) {
                for dx in -2..=2 {
                    put_pixel(buffer, width, height, x + dx, y - 2, [40, 200, 70], 900_000);
                    put_pixel(buffer, width, height, x + dx, y + 2, [40, 200, 70], 900_000);
                }
                for dy in -2..=2 {
                    put_pixel(buffer, width, height, x - 2, y + dy, [40, 200, 70], 900_000);
                    put_pixel(buffer, width, height, x + 2, y + dy, [40, 200, 70], 900_000);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayHit {
    pub id: String,
    pub layer_id: String,
    pub kind: String,
    pub label: Option<String>,
    pub derived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasRiverSample {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ChannelSource>,
    pub width_mm: u64,
    pub mean_depth_mm: u64,
    pub speed_mm_s: u64,
    pub discharge_l_s: u64,
    /// Clockwise from geographic north, along the displayed channel.
    pub bearing_deg: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChannelSource {
    LakeOutlet,
    GlacierMelt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BasinSurface {
    OverflowingLake,
    ClosedLake,
    SaltFlat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasDrainageSample {
    pub basin_surface: Option<BasinSurface>,
    pub closed_basin: bool,
    pub runoff_um_day: Option<u32>,
    pub glacier_melt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasGeologySample {
    pub material: String,
    pub setting: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasSeasonSample {
    pub month: daena_physical::engine::OrbitalMonth,
    pub duration_milli_days: u32,
    pub temperature_centi_c: i32,
    pub land_snow_ppm: Option<u32>,
    pub land_precipitation_mm: Option<u32>,
    pub sea_ice_ppm: Option<u32>,
    pub sea_ice_thickness_mm: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasMarineSample {
    pub depth_mm: u32,
    pub setting: String,
    pub temperature_centi_c: Option<i32>,
    /// Interpolated east and north in micrometres per second. Preserve
    /// direction until the UI rounds the speed of a slow current.
    pub current_um_s: Option<[i32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasLandformSample {
    pub slope_ppm: u32,
    pub relief_m: u32,
    pub local_high: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasTerrainClimate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thematic: Option<crate::terrain::ThemeReading>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hazard_ppm: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landform: Option<AtlasLandformSample>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drainage: Option<AtlasDrainageSample>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marine: Option<AtlasMarineSample>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<AtlasSeasonSample>,
    pub warmest_month_centi_c: i32,
    pub coldest_month_centi_c: i32,
    pub elevation_adjustment_centi_c: i32,
    pub pet_mm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasSurfaceSample {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain_climate: Option<AtlasTerrainClimate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geology: Option<AtlasGeologySample>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub river: Option<AtlasRiverSample>,
    pub lon_micro: i32,
    pub lat_micro: i32,
    pub elevation_mm: i32,
    pub water_surface_mm: i32,
    pub temperature_centi_c: i32,
    pub temperature_nh_summer_centi_c: i32,
    pub temperature_nh_winter_centi_c: i32,
    pub seasonal_range_centi_c: u32,
    pub freeze: String,
    pub wind_east_milli: i32,
    pub wind_north_milli: i32,
    pub wind_east_nh_summer_milli: i32,
    pub wind_north_nh_summer_milli: i32,
    pub wind_east_nh_winter_milli: i32,
    pub wind_north_nh_winter_milli: i32,
    /// Horizontal wind divergence in 1e-9 s⁻¹; negative is convergence.
    pub wind_divergence_nano_per_s: i32,
    pub wind_divergence_nh_summer_nano_per_s: i32,
    pub wind_divergence_nh_winter_nano_per_s: i32,
    pub wind_band: String,
    pub wind_band_nh_summer: String,
    pub wind_band_nh_winter: String,
    pub precipitation_mm: i32,
    pub aridity_ppm: i32,
    pub precipitation_nh_summer_mm: i32,
    pub precipitation_nh_winter_mm: i32,
    pub climate: String,
    pub biome_reason: String,
    pub storm_suitability_ppm: i32,
    pub storm_track_ppm: i32,
    pub storm_intensity_ppm: i32,
    pub storm_reason: String,
    pub surface: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasInspectResult {
    pub hits: Vec<OverlayHit>,
    pub surface: AtlasSurfaceSample,
}

#[must_use]
pub fn hit_test_features(
    overlays: &[AuthoredFeature],
    lon_micro: i32,
    lat_micro: i32,
    radius_micro: i32,
    limit: usize,
) -> Vec<OverlayHit> {
    let radius = i64::from(radius_micro.max(1));
    let radius2 = radius.saturating_mul(radius);
    let mut hits = Vec::new();
    for feature in overlays {
        if hits.len() >= limit {
            break;
        }
        if feature_hits(feature, lon_micro, lat_micro, radius2) {
            hits.push(OverlayHit {
                id: feature.id.clone(),
                layer_id: feature.layer_id.clone(),
                kind: feature.kind.clone(),
                label: feature.label.clone(),
                derived: feature.kind == "derived-tributary" || feature.layer_id == "labels",
            });
        }
    }
    hits
}

fn feature_hits(feature: &AuthoredFeature, lon: i32, lat: i32, radius2: i64) -> bool {
    if feature.path.is_empty() {
        return false;
    }
    if feature
        .path
        .iter()
        .any(|point| distance2(point[0], point[1], lon, lat) <= radius2)
    {
        return true;
    }
    feature
        .path
        .windows(2)
        .any(|window| segment_hits(window[0], window[1], lon, lat, radius2))
}

fn wrap_dlon(a: i32, b: i32) -> i64 {
    let mut delta = i64::from(a) - i64::from(b);
    if delta > 180_000_000 {
        delta -= 360_000_000;
    } else if delta < -180_000_000 {
        delta += 360_000_000;
    }
    delta
}

fn distance2(lon_a: i32, lat_a: i32, lon_b: i32, lat_b: i32) -> i64 {
    let dlon = wrap_dlon(lon_a, lon_b);
    let dlat = i64::from(lat_a) - i64::from(lat_b);
    dlon.saturating_mul(dlon)
        .saturating_add(dlat.saturating_mul(dlat))
}

fn segment_hits(a: [i32; 2], b: [i32; 2], lon: i32, lat: i32, radius2: i64) -> bool {
    let dx = wrap_dlon(b[0], a[0]);
    let dy = i64::from(b[1]) - i64::from(a[1]);
    let len2 = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
    if len2 == 0 {
        return distance2(a[0], a[1], lon, lat) <= radius2;
    }
    let px = wrap_dlon(lon, a[0]);
    let py = i64::from(lat) - i64::from(a[1]);
    let mut t = (px.saturating_mul(dx).saturating_add(py.saturating_mul(dy))) * 1_000 / len2;
    t = t.clamp(0, 1_000);
    let qx = i64::from(a[0]) + dx * t / 1_000;
    let qy = i64::from(a[1]) + dy * t / 1_000;
    let qlon = crate::projection::wrap_lon_micro(qx);
    distance2(qlon, qy as i32, lon, lat) <= radius2
}

fn draw_graticule(buffer: &mut [u8], view: ProjectedView, rgb: [u8; 3]) {
    let width = view.width;
    let height = view.height;
    let mid_lat = view.extent.south_lat_micro + (view.extent.lat_span_micro() / 2) as i32;
    let mid_lon = view.extent.central_meridian_micro();
    for lon in (-180..=180).step_by(30) {
        let Some((x, _)) = project_point(view, lon * 1_000_000, mid_lat) else {
            continue;
        };
        draw_segment(
            buffer,
            width,
            height,
            x,
            0,
            x,
            height as i32 - 1,
            rgb,
            280_000,
        );
    }
    for lat in (-90..=90).step_by(30) {
        let Some((_, y)) = project_point(view, mid_lon, lat * 1_000_000) else {
            continue;
        };
        draw_segment(
            buffer,
            width,
            height,
            0,
            y,
            width as i32 - 1,
            y,
            rgb,
            280_000,
        );
    }
}

fn paper_unit_ppm(
    key: &[u8; 32],
    lon_micro: i32,
    lat_micro: i32,
    octave: u32,
    cell_micro: i64,
) -> i32 {
    crate::detail::interpolated_unit_ppm(key, lon_micro, lat_micro, octave, cell_micro)
}

fn paper_grain_delta(key: &[u8; 32], lon_micro: i32, lat_micro: i32, strength_ppm: u32) -> i32 {
    let fine = paper_unit_ppm(key, lon_micro, lat_micro, 0, PAPER_CELL_MICRO);
    let coarse = paper_unit_ppm(key, lon_micro, lat_micro, 1, PAPER_CELL_MICRO * 4);
    let unit = (fine * 6 + coarse * 4) / 10;
    let signed = i64::from(unit) - 500_000;
    (signed * i64::from(strength_ppm) * 255 / 1_000_000 / 1_000_000) as i32
}

fn apply_paper_grain(
    buffer: &mut [u8],
    request: &AtlasRenderRequest,
    style: &AtlasStyle,
    identity: &[u8],
) {
    let view = request.view().unwrap_or(ProjectedView {
        projection: request.projection,
        extent: request.extent,
        width: request.width_px,
        height: request.height_px,
    });
    let key = domain_key(
        identity,
        1,
        request.variant,
        &format!("paper-grain\0{}\0{}", style.id, style.version),
    );
    let width = request.width_px;
    let height = request.height_px;
    let strength = style.paper_grain_ppm;
    for y in 0..height {
        for x in 0..width {
            let (lon, lat) = view.pixel_center(x, y);
            let delta = paper_grain_delta(&key, lon, lat, strength);
            let offset = (y as usize * width as usize + x as usize) * 4;
            for channel in 0..3 {
                let value = i32::from(buffer[offset + channel]) + delta;
                buffer[offset + channel] = value.clamp(0, 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::domain_key;

    #[test]
    fn antique_paper_grain_stays_within_8bit_ppm() {
        let key = domain_key(b"fixture", 1, 0, "paper-grain\0daena-atlas-antique\0\x31");
        let strength = 90_000;
        let mut max_abs = 0i32;
        let mut nearby_jump = 0i32;
        for lon in (-150_000_000..=150_000_000).step_by(7_000_000) {
            for lat in (-70_000_000..=70_000_000).step_by(7_000_000) {
                let delta = paper_grain_delta(&key, lon, lat, strength);
                max_abs = max_abs.max(delta.abs());
                let neighbor = paper_grain_delta(&key, lon.saturating_add(20_000), lat, strength);
                nearby_jump = nearby_jump.max((delta - neighbor).abs());
            }
        }
        assert!(max_abs <= 12, "grain clipped into static: max {max_abs}");
        assert!(
            nearby_jump <= 4,
            "grain is per-sample hash, not paper: jump {nearby_jump}"
        );
    }

    #[test]
    fn easterly_wind_tint_is_blue() {
        let rgb = wind_tint(-1_500, 0);
        assert!(rgb[2] > rgb[0], "easterly should lean blue: {rgb:?}");
        let westerly = wind_tint(1_500, 0);
        assert!(
            westerly[0] > westerly[2],
            "westerly should lean amber: {westerly:?}"
        );
    }

    #[test]
    fn wind_arrows_paint_zoomed_views() {
        let grid = daena_physical::Grid::new(8, 4, 6_371_000).unwrap();
        let east = vec![-1_200; grid.sample_count()];
        let north = vec![0; grid.sample_count()];
        let view = ProjectedView {
            projection: crate::projection::AtlasProjection::Equirectangular,
            extent: crate::projection::AtlasExtent {
                west_lon_micro: 12_000_000,
                south_lat_micro: 8_000_000,
                east_lon_micro: 18_000_000,
                north_lat_micro: 12_000_000,
            },
            width: 64,
            height: 48,
        };
        let mut buffer = vec![0_u8; 64 * 48 * 4];
        draw_wind_arrows(&mut buffer, view, grid, &east, &north);
        let painted = buffer
            .chunks(4)
            .filter(|px| px[0] | px[1] | px[2] != 0)
            .count();
        assert!(
            painted > 20,
            "zoomed view should still receive arrows: {painted}"
        );
        let blueish = buffer
            .chunks(4)
            .filter(|px| px[2] > px[0] && px[2] > 40)
            .count();
        assert!(blueish > 10, "easterly arrows should be blue: {blueish}");
    }

    #[test]
    fn closed_overlay_fill_paints_interior() {
        let view = ProjectedView {
            projection: crate::projection::AtlasProjection::Equirectangular,
            extent: crate::projection::AtlasExtent::world(),
            width: 64,
            height: 32,
        };
        let mut buffer = vec![0_u8; 64 * 32 * 4];
        fill_closed_path(
            &mut buffer,
            view,
            &[
                [-60_000_000, -40_000_000],
                [60_000_000, -40_000_000],
                [60_000_000, 40_000_000],
                [-60_000_000, 40_000_000],
                [-60_000_000, -40_000_000],
            ],
            [200, 40, 40],
            1_000_000,
        );
        let painted = buffer
            .chunks(4)
            .filter(|px| px[0] > 100 && px[1] < 80)
            .count();
        assert!(
            painted > 40,
            "closed overlay should fill interior: {painted}"
        );
    }

    #[test]
    fn polygon_from_micro_rings_closes_and_scales() {
        let geometry =
            polygon_from_micro_rings(&[vec![[0, 0], [1_000_000, 0], [1_000_000, 1_000_000]]])
                .unwrap();
        assert_eq!(geometry["type"], "Polygon");
        let ring = geometry["coordinates"][0].as_array().unwrap();
        assert_eq!(ring.len(), 4);
        assert_eq!(ring[0], ring[3]);
        assert_eq!(ring[1], serde_json::json!([1.0, 0.0]));
    }

    #[test]
    fn polygon_from_micro_rings_emits_multipolygon_for_disjoint_rings() {
        let geometry = polygon_from_micro_rings(&[
            vec![[0, 0], [1_000_000, 0], [1_000_000, 1_000_000]],
            vec![[2_000_000, 0], [3_000_000, 0], [3_000_000, 1_000_000]],
        ])
        .unwrap();
        assert_eq!(geometry["type"], "MultiPolygon");
        assert_eq!(geometry["coordinates"].as_array().unwrap().len(), 2);
    }
}
