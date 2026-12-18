//! Interactive Atlas Studio tile math and per-pixel XYZ rendering.
//!
//! This module does not open a project, speak Tauri, or change the static
//! export renderer. Tile rows are north-origin Web Mercator XYZ.

use serde::{Deserialize, Serialize};

use crate::chunk::DetailChunk;
use crate::overlay::AuthoredFeature;
use crate::projection::{
    mercator_x_to_lon_micro, mercator_y_to_lat_micro, wrap_lon_micro, AtlasExtent, AtlasProjection,
    WEB_MERCATOR_MAX_LAT_MICRO,
};
#[cfg(test)]
use crate::render::{pixel_rgba, pixel_rgba_with_options};
use crate::render::{pixel_rgba_with_shade, studio_shade_ppm, RasterOptions};
use crate::request::ATLAS_DEFAULT_VISIBLE_LAYER_IDS;
use crate::request::{AtlasFormat, AtlasRenderRequest, DetailLevel, TERRAIN_SELECTION_VERSION};
use crate::{
    AtlasError, AtlasPhase, AtlasPreparedScene, AtlasProgress, ATLAS_DETAIL_ALGORITHM_VERSION,
    ATLAS_REQUEST_SCHEMA_VERSION,
};

pub const ATLAS_STUDIO_SESSION_SCHEMA_VERSION: u32 = 1;
pub const ATLAS_STUDIO_TILE_SCHEMA_VERSION: u32 = 1;
pub const STUDIO_TILE_SIZE: u32 = 256;
pub const STUDIO_MAX_ZOOM: u32 = 8;
pub const STUDIO_MAX_DEVICE_SCALE: u32 = 2;
pub const STUDIO_TILE_HALO: u32 = 16;
pub const STUDIO_PROJECTION_ID: &str = crate::projection::WEB_MERCATOR_ID;

pub const CODE_STUDIO_REQUEST_INVALID: &str = "atlas.studio.request.invalid";
pub const CODE_STUDIO_TILE_INVALID: &str = "atlas.studio.tile.invalid";
pub const CODE_STUDIO_RESOURCE_LIMIT: &str = "atlas.studio.resource-limit";
pub const CODE_STUDIO_CANCELLED: &str = "atlas.studio.cancelled";
pub const CODE_STUDIO_UNSUPPORTED: &str = "atlas.studio.unsupported";
pub const CODE_STUDIO_STALE: &str = "atlas.studio.stale";
pub const CODE_STUDIO_EXPIRED: &str = "atlas.studio.expired";
pub const CODE_STUDIO_TILE_FAILED: &str = "atlas.studio.tile.failed";
pub const CODE_STUDIO_PROTOCOL_DENIED: &str = "atlas.studio.protocol.denied";

pub const STUDIO_SPIKE_LAYER_IDS: [&str; 4] = ["ocean", "relief", "ice", "lakes"];
pub const STUDIO_CURRENT_VIEW_EXPORT_WIDTH: u32 = 2048;
pub const STUDIO_CURRENT_VIEW_EXPORT_MIN_HEIGHT: u32 = 1;
pub const STUDIO_CURRENT_VIEW_EXPORT_MAX_HEIGHT: u32 = crate::request::PREVIEW_MAX_HEIGHT * 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioDiagnostic {
    pub code: &'static str,
    pub title: &'static str,
    pub action: &'static str,
}

#[must_use]
pub fn explain_studio_code(code: &str) -> StudioDiagnostic {
    match code {
        CODE_STUDIO_REQUEST_INVALID => StudioDiagnostic {
            code: CODE_STUDIO_REQUEST_INVALID,
            title: "This Atlas Studio request is not valid.",
            action: "Refresh Atlas and use a supported style, epoch, and layer set.",
        },
        CODE_STUDIO_TILE_INVALID => StudioDiagnostic {
            code: CODE_STUDIO_TILE_INVALID,
            title: "That map tile request is not valid.",
            action: "Pan or zoom back into the supported range, then retry.",
        },
        CODE_STUDIO_RESOURCE_LIMIT => StudioDiagnostic {
            code: CODE_STUDIO_RESOURCE_LIMIT,
            title: "Atlas Studio is busy or at a resource limit.",
            action: "Wait for visible tiles; a full queue is retryable and is not a sticky error.",
        },
        CODE_STUDIO_CANCELLED => StudioDiagnostic {
            code: CODE_STUDIO_CANCELLED,
            title: "Atlas work was cancelled.",
            action: "Refresh Atlas if the map is still open.",
        },
        CODE_STUDIO_UNSUPPORTED => StudioDiagnostic {
            code: CODE_STUDIO_UNSUPPORTED,
            title: "Atlas Studio is not available for this map.",
            action: "Enable Maps and open an accepted physical map.",
        },
        CODE_STUDIO_STALE => StudioDiagnostic {
            code: CODE_STUDIO_STALE,
            title: "The project changed after this Atlas session.",
            action: "Refresh Atlas to capture the current generation.",
        },
        CODE_STUDIO_EXPIRED => StudioDiagnostic {
            code: CODE_STUDIO_EXPIRED,
            title: "This Atlas session expired.",
            action: "Refresh Atlas to open a new session.",
        },
        CODE_STUDIO_TILE_FAILED => StudioDiagnostic {
            code: CODE_STUDIO_TILE_FAILED,
            title: "Atlas Studio failed to draw a tile.",
            action: "Retry. If it continues, regenerate the disposable cache.",
        },
        CODE_STUDIO_PROTOCOL_DENIED => StudioDiagnostic {
            code: CODE_STUDIO_PROTOCOL_DENIED,
            title: "Atlas Studio refused that tile request.",
            action: "Refresh Atlas. Do not paste file paths into the map.",
        },
        _ => StudioDiagnostic {
            code: "atlas.studio.failed",
            title: "Atlas Studio could not complete that action.",
            action: "Retry. If it continues, Refresh Atlas or regenerate the disposable cache.",
        },
    }
}

#[must_use]
pub fn parse_studio_error(raw: &str) -> StudioDiagnostic {
    let code = raw
        .split_once(':')
        .map_or(raw.trim(), |(code, _)| code.trim());
    explain_studio_code(code)
}

#[must_use]
pub fn derived_feature_explanation(kind: &str, derived: bool) -> &'static str {
    if kind == "derived-tributary" {
        "Atlas-only derived drainage. It is not canonical Physical Map data and cannot be edited or promoted from Studio."
    } else if kind == daena_physical::hydro_claim::KIND_DERIVED_FLOOD {
        "Overflowing basin at this epoch. Timeline can materialize a flood event; this overlay is not a Physical Map edit."
    } else if kind == crate::amplify::KIND_OROMETRY {
        "Coarse-stable Atlas orometry. Naming creates a Place on the feature ID; the geometry stays derived."
    } else if derived {
        "Presentation overlay from the captured Atlas snapshot. It is not a Physical Map edit."
    } else {
        "Authored or semantic map feature from the captured project snapshot."
    }
}

#[must_use]
pub fn lore_bindable_feature_kind(kind: &str) -> bool {
    matches!(
        kind,
        daena_physical::hydro_claim::KIND_LAKE
            | daena_physical::hydro_claim::KIND_RIVER
            | daena_physical::landmass_claim::KIND_LANDMASS
            | crate::amplify::KIND_OROMETRY
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasStudioSceneRequestV1 {
    pub schema_version: u32,
    pub offset_years: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_month: Option<daena_physical::engine::OrbitalMonth>,
    pub algorithm_version: u32,
    pub level: DetailLevel,
    pub variant: u32,
    pub style_id: String,
    #[serde(default)]
    pub active_layer_ids: Vec<String>,
}

impl AtlasStudioSceneRequestV1 {
    /// Schema 1 thematic presets can contain legacy diagnostics, plate
    /// layers and labels. Those layers must not disappear on reopen.
    pub fn terrain_style(&self) -> Option<crate::terrain::TerrainStyle> {
        let style = crate::terrain::terrain_style_for(&self.style_id)?;
        if self.schema_version != TERRAIN_SELECTION_VERSION
            && !matches!(
                style,
                crate::terrain::TerrainStyle::Imagery | crate::terrain::TerrainStyle::Relief
            )
        {
            return None;
        }
        Some(style)
    }
    #[must_use]
    pub fn spike() -> Self {
        Self {
            schema_version: ATLAS_STUDIO_SESSION_SCHEMA_VERSION,
            offset_years: 0,
            season_month: None,
            algorithm_version: ATLAS_DETAIL_ALGORITHM_VERSION,
            level: DetailLevel::Standard,
            variant: 0,
            style_id: crate::style::RELIEF_STYLE_ID.to_string(),
            active_layer_ids: STUDIO_SPIKE_LAYER_IDS
                .iter()
                .map(|id| (*id).to_string())
                .collect(),
        }
    }

    pub fn normalize(self) -> Result<Self, AtlasError> {
        if !matches!(
            self.schema_version,
            ATLAS_STUDIO_SESSION_SCHEMA_VERSION | TERRAIN_SELECTION_VERSION
        ) {
            return Err(studio_invalid("unsupported atlas studio session schema"));
        }
        if self.algorithm_version != ATLAS_DETAIL_ALGORITHM_VERSION {
            return Err(studio_invalid("unsupported atlas detail algorithm"));
        }
        if self.level == DetailLevel::Print {
            return Err(studio_invalid("atlas studio does not build print"));
        }
        let mut request = self.as_render_request(STUDIO_TILE_SIZE)?;
        request = request.normalize().map_err(map_studio_error)?;
        Ok(Self {
            schema_version: self.schema_version,
            offset_years: request.offset_years,
            season_month: request.season_month,
            algorithm_version: request.algorithm_version,
            level: request.level,
            variant: request.variant,
            style_id: request.style_id,
            active_layer_ids: request.active_layer_ids,
        })
    }

    pub fn as_render_request(&self, output_px: u32) -> Result<AtlasRenderRequest, AtlasError> {
        let mut layers = self.active_layer_ids.clone();
        if self.schema_version == ATLAS_STUDIO_SESSION_SCHEMA_VERSION && layers.is_empty() {
            layers = ATLAS_DEFAULT_VISIBLE_LAYER_IDS
                .iter()
                .map(|id| (*id).to_string())
                .collect();
        }
        if self.schema_version == ATLAS_STUDIO_SESSION_SCHEMA_VERSION {
            layers.retain(|id| id != "frame");
        }
        layers.sort();
        layers.dedup();
        Ok(AtlasRenderRequest {
            schema_version: if self.schema_version == TERRAIN_SELECTION_VERSION {
                TERRAIN_SELECTION_VERSION
            } else {
                ATLAS_REQUEST_SCHEMA_VERSION
            },
            offset_years: self.offset_years,
            season_month: self.season_month,
            algorithm_version: self.algorithm_version,
            level: self.level,
            variant: self.variant,
            style_id: self.style_id.clone(),
            width_px: output_px,
            height_px: output_px,
            dpi: 72,
            format: AtlasFormat::Png,
            projection: AtlasProjection::WebMercator,
            extent: xyz_extent(0, 0, 0)?,
            unlock_aspect: false,
            active_layer_ids: layers,
            time_kind: "physical-offset-year".into(),
            authored_year: None,
            binding_revision: None,
            constraints: Vec::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasStudioTileRequestV1 {
    pub schema_version: u32,
    pub z: u32,
    pub x: u32,
    pub y: u32,
    pub tile_size: u32,
    pub device_scale: u32,
    pub request_id: String,
}

impl AtlasStudioTileRequestV1 {
    #[must_use]
    pub fn new(z: u32, x: u32, y: u32) -> Self {
        Self {
            schema_version: ATLAS_STUDIO_TILE_SCHEMA_VERSION,
            z,
            x,
            y,
            tile_size: STUDIO_TILE_SIZE,
            device_scale: 1,
            request_id: String::new(),
        }
    }

    pub fn normalize(self) -> Result<Self, AtlasError> {
        if self.schema_version != ATLAS_STUDIO_TILE_SCHEMA_VERSION {
            return Err(studio_tile_invalid("unsupported atlas studio tile schema"));
        }
        if self.device_scale == 0 || self.device_scale > STUDIO_MAX_DEVICE_SCALE {
            return Err(studio_tile_invalid(
                "atlas studio device scale must be 1 or 2",
            ));
        }
        let output = self.output_px()?;
        if output == 0 {
            return Err(AtlasError::new(
                CODE_STUDIO_RESOURCE_LIMIT,
                "atlas studio tile output overflowed",
            ));
        }
        if self.tile_size != STUDIO_TILE_SIZE {
            return Err(studio_tile_invalid("atlas studio tile size must be 256"));
        }
        let n = tile_count(self.z)?;
        if self.x >= n || self.y >= n {
            return Err(studio_tile_invalid(
                "atlas studio tile coordinate is out of range",
            ));
        }
        Ok(self)
    }

    pub fn output_px(&self) -> Result<u32, AtlasError> {
        self.tile_size
            .checked_mul(self.device_scale)
            .ok_or_else(|| {
                AtlasError::new(
                    CODE_STUDIO_RESOURCE_LIMIT,
                    "atlas studio tile output overflowed",
                )
            })
    }
}

#[derive(Debug, Clone)]
pub struct RenderedStudioTile {
    pub z: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub png: Vec<u8>,
}

fn studio_invalid(message: impl Into<String>) -> AtlasError {
    AtlasError::new(CODE_STUDIO_REQUEST_INVALID, message)
}

fn studio_tile_invalid(message: impl Into<String>) -> AtlasError {
    AtlasError::new(CODE_STUDIO_TILE_INVALID, message)
}

fn map_studio_error(error: AtlasError) -> AtlasError {
    if error.code == crate::CODE_RESOURCE_LIMIT {
        AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, error.message)
    } else if error.code == crate::CODE_RENDER_CANCELLED {
        AtlasError::new(CODE_STUDIO_CANCELLED, error.message)
    } else {
        AtlasError::new(CODE_STUDIO_REQUEST_INVALID, error.message)
    }
}

pub fn tile_count(z: u32) -> Result<u32, AtlasError> {
    if z > STUDIO_MAX_ZOOM {
        return Err(studio_tile_invalid(
            "atlas studio zoom exceeds the locked maximum",
        ));
    }
    1u32.checked_shl(z).ok_or_else(|| {
        AtlasError::new(
            CODE_STUDIO_RESOURCE_LIMIT,
            "atlas studio zoom overflowed the tile grid",
        )
    })
}

pub fn xyz_extent(z: u32, x: u32, y: u32) -> Result<AtlasExtent, AtlasError> {
    // Extent math is also used for terrain exports at zooms 9–12. The
    // legacy tile renderer enforces its own lower cap in tile_count.
    if z > crate::terrain::TERRAIN_MAX_ZOOM {
        return Err(studio_tile_invalid(
            "atlas tile zoom exceeds terrain maximum",
        ));
    }
    let n = 1u32 << z;
    if x >= n || y >= n {
        return Err(studio_tile_invalid(
            "atlas studio tile coordinate is out of range",
        ));
    }
    let longitude = |column: u32| {
        (i64::from(column) * 360_000_000 + i64::from(n) / 2) / i64::from(n) - 180_000_000
    };
    let west = longitude(x);
    let east = longitude(x + 1) as i32;
    let north_y = std::f64::consts::PI * (1.0 - 2.0 * f64::from(y) / f64::from(n));
    let south_y = std::f64::consts::PI * (1.0 - 2.0 * f64::from(y + 1) / f64::from(n));
    let north = mercator_y_to_lat_micro(north_y)
        .clamp(-WEB_MERCATOR_MAX_LAT_MICRO, WEB_MERCATOR_MAX_LAT_MICRO);
    let south = mercator_y_to_lat_micro(south_y)
        .clamp(-WEB_MERCATOR_MAX_LAT_MICRO, WEB_MERCATOR_MAX_LAT_MICRO);
    let extent = AtlasExtent {
        west_lon_micro: wrap_lon_micro(west),
        south_lat_micro: south.min(north - 1),
        east_lon_micro: east,
        north_lat_micro: north.max(south + 1),
    };
    extent
        .validate(AtlasProjection::WebMercator)
        .map_err(map_studio_error)?;
    Ok(extent)
}

#[must_use]
pub fn current_view_export_height(extent: AtlasExtent, width_px: u32) -> u32 {
    let y = |lat| crate::projection::mercator_y(lat).unwrap_or_default();
    let dy = y(extent.north_lat_micro) - y(extent.south_lat_micro);
    let dx = (extent.lon_span_micro() as f64 / 1e6).to_radians();
    let rounded = (f64::from(width_px) * dy / dx).round() as u32;
    rounded.clamp(
        STUDIO_CURRENT_VIEW_EXPORT_MIN_HEIGHT,
        STUDIO_CURRENT_VIEW_EXPORT_MAX_HEIGHT,
    )
}

pub fn current_view_export_request(
    scene: &AtlasStudioSceneRequestV1,
    extent: AtlasExtent,
    width_px: u32,
) -> Result<AtlasRenderRequest, AtlasError> {
    let scene = scene.clone().normalize()?;
    let height_px = current_view_export_height(extent, width_px);
    let mut request = scene.as_render_request(width_px.max(1))?;
    request.width_px = width_px.max(1);
    request.height_px = height_px;
    request.extent = extent;
    request.unlock_aspect = true;
    request.projection = AtlasProjection::WebMercator;
    request.format = AtlasFormat::Png;
    request.normalize().map_err(map_studio_error)
}

pub fn xyz_pixel_center(
    z: u32,
    x: u32,
    y: u32,
    px: u32,
    py: u32,
    output_px: u32,
) -> Result<(i32, i32), AtlasError> {
    let n = tile_count(z)?;
    if x >= n || y >= n || px >= output_px || py >= output_px {
        return Err(studio_tile_invalid("atlas studio sample is out of range"));
    }
    let world_px = u64::from(n)
        .checked_mul(u64::from(output_px))
        .ok_or_else(|| {
            AtlasError::new(
                CODE_STUDIO_RESOURCE_LIMIT,
                "atlas studio world pixel overflowed",
            )
        })?;
    let gx = u64::from(x)
        .checked_mul(u64::from(output_px))
        .and_then(|base| base.checked_add(u64::from(px)))
        .ok_or_else(|| {
            AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "atlas studio sample overflowed")
        })?;
    let gy = u64::from(y)
        .checked_mul(u64::from(output_px))
        .and_then(|base| base.checked_add(u64::from(py)))
        .ok_or_else(|| {
            AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "atlas studio sample overflowed")
        })?;
    let mx = std::f64::consts::PI * (2.0 * (gx as f64 + 0.5) / world_px as f64 - 1.0);
    let my = std::f64::consts::PI * (1.0 - 2.0 * (gy as f64 + 0.5) / world_px as f64);
    let lon = mercator_x_to_lon_micro(mx, 0);
    let lat =
        mercator_y_to_lat_micro(my).clamp(-WEB_MERCATOR_MAX_LAT_MICRO, WEB_MERCATOR_MAX_LAT_MICRO);
    Ok((lon, lat))
}

pub fn xyz_world_pixel_center(
    z: u32,
    tile_x: u32,
    tile_y: u32,
    px: i32,
    py: i32,
    output_px: u32,
) -> Result<(i32, i32), AtlasError> {
    let n = tile_count(z)?;
    let world = u64::from(n)
        .checked_mul(u64::from(output_px))
        .ok_or_else(|| {
            AtlasError::new(
                CODE_STUDIO_RESOURCE_LIMIT,
                "atlas studio world pixel overflowed",
            )
        })?;
    if world == 0 {
        return Err(studio_tile_invalid("atlas studio sample is out of range"));
    }
    let gx = (i64::from(tile_x)
        .saturating_mul(i64::from(output_px))
        .saturating_add(i64::from(px)))
    .rem_euclid(world as i64) as u64;
    let gy = (i64::from(tile_y)
        .saturating_mul(i64::from(output_px))
        .saturating_add(i64::from(py)))
    .clamp(0, world as i64 - 1) as u64;
    let mx = std::f64::consts::PI * (2.0 * (gx as f64 + 0.5) / world as f64 - 1.0);
    let my = std::f64::consts::PI * (1.0 - 2.0 * (gy as f64 + 0.5) / world as f64);
    let lon = mercator_x_to_lon_micro(mx, 0);
    let lat =
        mercator_y_to_lat_micro(my).clamp(-WEB_MERCATOR_MAX_LAT_MICRO, WEB_MERCATOR_MAX_LAT_MICRO);
    Ok((lon, lat))
}

fn studio_halo(request: &AtlasRenderRequest, overlays: &[AuthoredFeature]) -> u32 {
    let relief_only = overlays.is_empty()
        && request
            .active_layer_ids
            .iter()
            .all(|id| matches!(id.as_str(), "ocean" | "relief" | "ice" | "lakes"));
    if relief_only {
        0
    } else {
        STUDIO_TILE_HALO
    }
}

pub fn flip_rgba_vertical(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AtlasError> {
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "tile row overflowed"))?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "tile buffer overflowed"))?;
    if rgba.len() != expected {
        return Err(studio_tile_invalid(
            "RGBA length does not match tile dimensions",
        ));
    }
    let mut flipped = vec![0_u8; expected];
    for y in 0..height as usize {
        let src = y * row_bytes;
        let dst = (height as usize - 1 - y) * row_bytes;
        flipped[dst..dst + row_bytes].copy_from_slice(&rgba[src..src + row_bytes]);
    }
    Ok(flipped)
}

pub fn render_studio_tile(
    scene: &AtlasPreparedScene,
    scene_request: &AtlasStudioSceneRequestV1,
    tile: &AtlasStudioTileRequestV1,
    progress: &mut dyn AtlasProgress,
) -> Result<RenderedStudioTile, AtlasError> {
    render_studio_tile_with_overlays(scene, scene_request, tile, &[], progress)
}

pub fn render_studio_tile_with_overlays(
    scene: &AtlasPreparedScene,
    scene_request: &AtlasStudioSceneRequestV1,
    tile: &AtlasStudioTileRequestV1,
    overlays: &[AuthoredFeature],
    progress: &mut dyn AtlasProgress,
) -> Result<RenderedStudioTile, AtlasError> {
    render_studio_tile_with_style_overlays(
        scene,
        scene_request,
        &scene.style,
        &scene.style_hash,
        tile,
        overlays,
        progress,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_studio_tile_with_style_overlays(
    scene: &AtlasPreparedScene,
    scene_request: &AtlasStudioSceneRequestV1,
    style: &crate::style::AtlasStyle,
    style_hash: &str,
    tile: &AtlasStudioTileRequestV1,
    overlays: &[AuthoredFeature],
    progress: &mut dyn AtlasProgress,
) -> Result<RenderedStudioTile, AtlasError> {
    let tile = tile.clone().normalize()?;
    let scene_request = scene_request.clone().normalize()?;
    let output = tile.output_px()?;
    let mut request = scene_request
        .as_render_request(output)
        .and_then(super::request::AtlasRenderRequest::normalize)
        .map_err(map_studio_error)?;
    request.extent = xyz_extent(tile.z, tile.x, tile.y)?;
    let halo = studio_halo(&request, overlays);
    let expanded = output
        .checked_add(halo.saturating_mul(2))
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "studio halo overflowed"))?;
    let halo_i = halo as i32;
    let mut buffer = render_studio_raster(
        scene, style, &request, tile.z, tile.x, tile.y, -halo_i, -halo_i, expanded, expanded,
        output, progress,
    )?;
    let vector_layers = request
        .active_layer_ids
        .iter()
        .any(|id| !matches!(id.as_str(), "ocean" | "relief" | "ice" | "lakes"));
    if halo > 0 || !overlays.is_empty() || vector_layers {
        let (west, north) =
            xyz_world_pixel_center(tile.z, tile.x, tile.y, -halo_i, -halo_i, output)?;
        let (east, south) = xyz_world_pixel_center(
            tile.z,
            tile.x,
            tile.y,
            output as i32 + halo_i - 1,
            output as i32 + halo_i - 1,
            output,
        )?;
        let mut overlay_request = request.clone();
        overlay_request.width_px = expanded;
        overlay_request.height_px = expanded;
        overlay_request.extent = AtlasExtent {
            west_lon_micro: west,
            south_lat_micro: south.min(north - 1),
            east_lon_micro: east,
            north_lat_micro: north.max(south + 1),
        };
        overlay_request
            .active_layer_ids
            .retain(|id| id != "frame" && id != "labels");
        crate::overlay::composite_overlays(
            &mut buffer,
            &overlay_request,
            style,
            &scene.hydrology,
            &scene.tectonics,
            &scene.hazards,
            &scene.surface,
            &scene.identity,
            overlays,
            &scene.drainage.tributaries,
            Some((&scene.wind_east_milli, &scene.wind_north_milli)),
            overlay_request
                .debug_layers_enabled()
                .then(|| crate::overlay::OverlayDebug {
                    grid: scene.model.grid,
                    lattice_width: scene.model.lattice_width,
                    lattice_height: scene.model.lattice_height,
                    structure_residual_mm: &scene.structure_residual_mm,
                    worked_residual_mm: &scene.model.residual_mm,
                    sediment_mm: &scene.sediment_mm,
                    runoff_mm: &scene.runoff_mm,
                    orometry: &scene.orometry,
                }),
        );
        if request.layer_enabled("labels") {
            let n = tile_count(tile.z)?;
            let world_px = n.saturating_mul(output);
            let mut label_source = overlays.to_vec();
            for tributary in scene.drainage.tributaries.iter().take(32) {
                if let Some(first) = tributary.path.first() {
                    label_source.push(AuthoredFeature {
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
            let origin_x = i64::from(tile.x)
                .saturating_mul(i64::from(output))
                .saturating_sub(i64::from(halo)) as i32;
            let origin_y = i64::from(tile.y)
                .saturating_mul(i64::from(output))
                .saturating_sub(i64::from(halo)) as i32;
            crate::labels::draw_labels_xyz(
                &mut buffer,
                &label_source,
                style,
                world_px,
                origin_x,
                origin_y,
                expanded,
                expanded,
            );
        }
    }
    if halo > 0 {
        buffer = crop_halo(&buffer, expanded, output, halo)?;
        request.width_px = output;
        request.height_px = output;
        request.extent = xyz_extent(tile.z, tile.x, tile.y)?;
    }
    let png = crate::encode::encode_png(
        &request,
        &buffer,
        &scene.export_provenance(&request, style_hash),
        progress,
    )
    .map_err(map_studio_error)?;
    Ok(RenderedStudioTile {
        z: tile.z,
        x: tile.x,
        y: tile.y,
        width: output,
        height: output,
        rgba: buffer,
        png,
    })
}

const STUDIO_SHADE_STEP: u32 = 2;

struct CoordinateTables {
    lon: Vec<i32>,
    lat: Vec<i32>,
}

#[allow(clippy::too_many_arguments)]
fn coordinate_tables(
    z: u32,
    tile_x: u32,
    tile_y: u32,
    start_x: i32,
    start_y: i32,
    width: u32,
    height: u32,
    output_px: u32,
) -> Result<CoordinateTables, AtlasError> {
    let mut lon = Vec::with_capacity(width as usize);
    for x in 0..width {
        lon.push(
            xyz_world_pixel_center(z, tile_x, tile_y, start_x + x as i32, start_y, output_px)?.0,
        );
    }
    let mut lat = Vec::with_capacity(height as usize);
    for y in 0..height {
        lat.push(
            xyz_world_pixel_center(z, tile_x, tile_y, start_x, start_y + y as i32, output_px)?.1,
        );
    }
    Ok(CoordinateTables { lon, lat })
}

struct StudioShadeField {
    width: usize,
    values: Vec<u32>,
}

impl StudioShadeField {
    fn sample(&self, x: u32, y: u32) -> u32 {
        let sx = (x / STUDIO_SHADE_STEP) as usize;
        let sy = (y / STUDIO_SHADE_STEP) as usize;
        let a = self.values[sy * self.width + sx];
        let b = self.values[sy * self.width + sx + 1];
        let c = self.values[(sy + 1) * self.width + sx];
        let d = self.values[(sy + 1) * self.width + sx + 1];
        let top = if x.is_multiple_of(STUDIO_SHADE_STEP) {
            a
        } else {
            u64::midpoint(u64::from(a), u64::from(b)) as u32
        };
        let bottom = if x.is_multiple_of(STUDIO_SHADE_STEP) {
            c
        } else {
            u64::midpoint(u64::from(c), u64::from(d)) as u32
        };
        if y.is_multiple_of(STUDIO_SHADE_STEP) {
            top
        } else {
            u64::midpoint(u64::from(top), u64::from(bottom)) as u32
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn studio_shade_field(
    scene: &AtlasPreparedScene,
    options: RasterOptions,
    extra: Option<&DetailChunk>,
    z: u32,
    tile_x: u32,
    tile_y: u32,
    start_x: i32,
    start_y: i32,
    width: u32,
    height: u32,
    output_px: u32,
) -> Result<StudioShadeField, AtlasError> {
    let shade_width = width.div_ceil(STUDIO_SHADE_STEP).saturating_add(1);
    let shade_height = height.div_ceil(STUDIO_SHADE_STEP).saturating_add(1);
    let mut lon = Vec::with_capacity(shade_width as usize);
    for x in 0..shade_width {
        lon.push(
            xyz_world_pixel_center(
                z,
                tile_x,
                tile_y,
                start_x + (x * STUDIO_SHADE_STEP) as i32,
                start_y,
                output_px,
            )?
            .0,
        );
    }
    let mut lat = Vec::with_capacity(shade_height as usize);
    for y in 0..shade_height {
        lat.push(
            xyz_world_pixel_center(
                z,
                tile_x,
                tile_y,
                start_x,
                start_y + (y * STUDIO_SHADE_STEP) as i32,
                output_px,
            )?
            .1,
        );
    }
    let count = (shade_width as usize)
        .checked_mul(shade_height as usize)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "shade field overflowed"))?;
    let mut values = Vec::with_capacity(count);
    for &lat in &lat {
        for &lon in &lon {
            values.push(studio_shade_ppm(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                options,
                lon,
                lat,
                extra,
            ));
        }
    }
    Ok(StudioShadeField {
        width: shade_width as usize,
        values,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_studio_raster(
    scene: &AtlasPreparedScene,
    style: &crate::style::AtlasStyle,
    request: &AtlasRenderRequest,
    z: u32,
    tile_x: u32,
    tile_y: u32,
    start_x: i32,
    start_y: i32,
    width: u32,
    height: u32,
    output_px: u32,
    progress: &mut dyn AtlasProgress,
) -> Result<Vec<u8>, AtlasError> {
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| {
            AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "studio RGBA buffer overflowed")
        })?;
    let coordinates = coordinate_tables(
        z, tile_x, tile_y, start_x, start_y, width, height, output_px,
    )?;
    let west = coordinates.lon.first().copied().unwrap_or(0);
    let east = coordinates.lon.last().copied().unwrap_or(west);
    let north = coordinates.lat.first().copied().unwrap_or(0);
    let south = coordinates.lat.last().copied().unwrap_or(north);
    let extra = DetailChunk::cover(
        scene,
        z,
        west,
        east,
        south.min(north),
        north.max(south),
        &request.constraints,
    )?;
    let extra_ref = extra.as_ref();
    let options = RasterOptions::for_studio(style, request, &scene.identity);
    let shade = studio_shade_field(
        scene, options, extra_ref, z, tile_x, tile_y, start_x, start_y, width, height, output_px,
    )?;
    let mut buffer = vec![0_u8; pixels];
    for py in 0..height {
        progress
            .report(AtlasPhase::Rendering, py, height)
            .map_err(map_studio_error)?;
        progress.check_cancelled().map_err(map_studio_error)?;
        let lat = coordinates.lat[py as usize];
        for px in 0..width {
            let lon = coordinates.lon[px as usize];
            let rgba = pixel_rgba_with_shade(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                style,
                options,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
                shade.sample(px, py),
                extra_ref,
            );
            let offset = (py as usize * width as usize + px as usize) * 4;
            buffer[offset..offset + 4].copy_from_slice(&rgba);
        }
    }
    progress.report(AtlasPhase::Rendering, height, height)?;
    Ok(buffer)
}

fn crop_halo(rgba: &[u8], expanded: u32, output: u32, halo: u32) -> Result<Vec<u8>, AtlasError> {
    let src_row = (expanded as usize)
        .checked_mul(4)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "tile row overflowed"))?;
    let dst_row = (output as usize)
        .checked_mul(4)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "tile row overflowed"))?;
    let mut cropped = vec![
        0_u8;
        dst_row
            .checked_mul(output as usize)
            .ok_or_else(|| AtlasError::new(
                CODE_STUDIO_RESOURCE_LIMIT,
                "tile buffer overflowed"
            ))?
    ];
    for y in 0..output as usize {
        let src = ((y + halo as usize) * src_row) + halo as usize * 4;
        let dst = y * dst_row;
        cropped[dst..dst + dst_row].copy_from_slice(&rgba[src..src + dst_row]);
    }
    Ok(cropped)
}

#[allow(clippy::too_many_arguments)]
pub fn render_xyz_region(
    scene: &AtlasPreparedScene,
    scene_request: &AtlasStudioSceneRequestV1,
    z: u32,
    origin_x: u32,
    origin_y: u32,
    tiles_x: u32,
    tiles_y: u32,
    output_px: u32,
    wrap_x: bool,
    progress: &mut dyn AtlasProgress,
) -> Result<Vec<u8>, AtlasError> {
    let n = tile_count(z)?;
    let width = tiles_x
        .checked_mul(output_px)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "region width overflowed"))?;
    let height = tiles_y
        .checked_mul(output_px)
        .ok_or_else(|| AtlasError::new(CODE_STUDIO_RESOURCE_LIMIT, "region height overflowed"))?;
    let request = scene_request
        .clone()
        .normalize()?
        .as_render_request(output_px)
        .and_then(super::request::AtlasRenderRequest::normalize)
        .map_err(map_studio_error)?;
    let end_x = origin_x
        .checked_add(tiles_x)
        .ok_or_else(|| studio_tile_invalid("region tile x overflowed"))?;
    let end_y = origin_y
        .checked_add(tiles_y)
        .ok_or_else(|| studio_tile_invalid("region tile y overflowed"))?;
    if end_y > n || (!wrap_x && end_x > n) {
        return Err(studio_tile_invalid("region tile is out of range"));
    }
    render_studio_raster(
        scene,
        &scene.style,
        &request,
        z,
        origin_x % n,
        origin_y,
        0,
        0,
        width,
        height,
        output_px,
        progress,
    )
}

impl AtlasPreparedScene {
    fn export_provenance(
        &self,
        request: &AtlasRenderRequest,
        style_hash: &str,
    ) -> crate::provenance::AtlasRenderProvenanceV1 {
        let mut provenance = crate::provenance::AtlasRenderProvenanceV1::for_request(
            request,
            &self.identity,
            &self.source_sha256,
            style_hash,
        );
        provenance.derived_drainage_version = crate::ATLAS_DERIVED_DRAINAGE_VERSION;
        provenance.tributary_count = self.drainage.tributaries.len() as u32;
        provenance
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{mercator_y, ProjectedView};
    use crate::{
        golden_world, prepare_from_source, prepare_from_source_with_structure,
        spike_identity_from_source, NoopProgress,
    };

    fn prepared() -> (AtlasPreparedScene, AtlasStudioSceneRequestV1) {
        let world = golden_world();
        let identity = spike_identity_from_source(&world.source);
        let scene_request = AtlasStudioSceneRequestV1::spike().normalize().unwrap();
        let request = scene_request.as_render_request(STUDIO_TILE_SIZE).unwrap();
        let scene = prepare_from_source(
            &world.source,
            &identity,
            &request.normalize().unwrap(),
            None,
            None,
            &mut NoopProgress,
        )
        .unwrap();
        (scene, scene_request)
    }

    /// Optional matched Studio PNG measurements for the thematic migration.
    #[test]
    #[ignore = "release thematic rendering measurements"]
    fn thematic_render_profile() {
        use crate::terrain::{
            render_terrain_tile_png, terrain_style_for, AtlasTerrain, TerrainVectors,
        };
        use daena_physical::engine::{generate, Settings, WorldPreset};
        use std::time::Instant;
        let n = std::env::var("ATLAS_N").map_or(512, |v| v.parse().unwrap());
        let preset = std::env::var("ATLAS_PRESET").unwrap_or_else(|_| "earthlike".into());
        let planet = daena_physical::planetary::PlanetaryConfiguration::earth_like();
        let settings = Settings::from_parts(
            831429,
            WorldPreset::parse(&preset).unwrap(),
            n,
            planet.radius_metres,
            0,
            planet,
        );
        let source = generate(settings, &mut daena_physical::NoopProgress)
            .unwrap()
            .source()
            .to_vec();
        let mut req = AtlasStudioSceneRequestV1::spike();
        req.style_id = crate::style::BIOME_STYLE_ID.into();
        req.offset_years = std::env::var("ATLAS_EPOCH").map_or(0, |s| s.parse().unwrap());
        req.active_layer_ids = vec![
            "ocean".into(),
            "relief".into(),
            "ice".into(),
            "lakes".into(),
        ];
        let start = Instant::now();
        let legacy = std::env::var_os("ATLAS_LEGACY").is_some();
        let terrain = (!legacy).then(|| {
            let t = AtlasTerrain::from_source(&source, Some(req.offset_years)).unwrap();
            let v = TerrainVectors::new(&t);
            (t, v)
        });
        let scene = terrain.is_none().then(|| {
            prepare_from_source(
                &source,
                &spike_identity_from_source(&source),
                &req.as_render_request(STUDIO_TILE_SIZE)
                    .unwrap()
                    .normalize()
                    .unwrap(),
                None,
                None,
                &mut NoopProgress,
            )
            .unwrap()
        });
        println!("prepare={:.2}", start.elapsed().as_secs_f64() * 1000.);
        let s = if let Some((t, _)) = &terrain {
            t.surface()
        } else {
            &scene.as_ref().unwrap().surface
        };
        let site = |coast: bool, z| {
            let c = (0..s.cell_count() as u32)
                .step_by(83)
                .find(|&c| {
                    !s.ocean(c)
                        && !s.is_lake(c)
                        && !s.ice(c)
                        && s.runoff_um_day(c) > 0
                        && s.cell_lat_lon_degrees(c).0.abs() < 60.
                        && s.neighbors(c).iter().any(|&j| s.ocean(j)) == coast
                })
                .unwrap();
            let (lat, lon) = s.cell_lat_lon_degrees(c);
            let (x, y) = crate::terrain::lon_lat_to_tile(lon, lat, z);
            println!("cell={c} z={z} x={x} y={y}");
            (z, x, y)
        };
        let sites = [(2, 2, 1), site(true, 5), site(false, 8), site(false, 12)];
        for id in crate::style::bundled_style_ids() {
            if legacy && crate::terrain::Theme::for_id(id).is_some_and(|t| t.terrain_only()) {
                continue;
            }
            if matches!(
                id,
                crate::style::POLITICAL_STYLE_ID
                    | crate::style::ANTIQUE_STYLE_ID
                    | crate::style::RELIEF_STYLE_ID
                    | crate::style::IMAGERY_STYLE_ID
            ) {
                continue;
            }
            req.style_id = id.into();
            let (style, raw) = crate::style::load_style(id).unwrap();
            let hash = style.content_hash(raw);
            for (z, x, y) in sites {
                if legacy && z > STUDIO_MAX_ZOOM {
                    continue;
                }
                for scale in [1, 2] {
                    let mut tile = AtlasStudioTileRequestV1::new(z, x, y);
                    tile.device_scale = scale;
                    let start = Instant::now();
                    let png = if let Some((t, _)) = &terrain {
                        render_terrain_tile_png(t, terrain_style_for(id).unwrap(), z, x, y, scale)
                            .unwrap()
                    } else {
                        render_studio_tile_with_style_overlays(
                            scene.as_ref().unwrap(),
                            &req,
                            &style,
                            &hash,
                            &tile,
                            &[],
                            &mut NoopProgress,
                        )
                        .unwrap()
                        .png
                    };
                    println!(
                        "{id} z={z} scale={scale} ms={:.3} bytes={}",
                        start.elapsed().as_secs_f64() * 1000.,
                        png.len()
                    );
                    if let Ok(dir) = std::env::var("ATLAS_REVIEW_DIR") {
                        std::fs::write(format!("{dir}/{id}-{z}-{scale}.png"), png).unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn thematic_sessions_preserve_legacy_diagnostics() {
        let mut req = AtlasStudioSceneRequestV1::spike();
        req.style_id = crate::style::BIOME_STYLE_ID.into();
        req.active_layer_ids = vec!["debug-drainage".into()];
        let old = req.clone().normalize().unwrap();
        assert_eq!(old.terrain_style(), None);
        assert_eq!(old.active_layer_ids, req.active_layer_ids);
        let mut unsupported = req.clone();
        unsupported.style_id = crate::style::GEOLOGY_STYLE_ID.into();
        assert!(unsupported.normalize().is_err());
        req.schema_version = TERRAIN_SELECTION_VERSION;
        assert!(req.clone().normalize().is_err());
        req.active_layer_ids.clear();
        assert_eq!(
            req.normalize().unwrap().terrain_style().unwrap().theme(),
            Some(crate::terrain::Theme::Biome)
        );
    }

    #[test]
    fn rejects_unknown_versions_zoom_and_coordinates() {
        let mut tile = AtlasStudioTileRequestV1::new(0, 0, 0);
        tile.schema_version = ATLAS_STUDIO_TILE_SCHEMA_VERSION + 1;
        assert_eq!(tile.normalize().unwrap_err().code, CODE_STUDIO_TILE_INVALID);
        assert_eq!(
            AtlasStudioTileRequestV1::new(STUDIO_MAX_ZOOM + 1, 0, 0)
                .normalize()
                .unwrap_err()
                .code,
            CODE_STUDIO_TILE_INVALID
        );
        assert_eq!(
            AtlasStudioTileRequestV1::new(1, 2, 0)
                .normalize()
                .unwrap_err()
                .code,
            CODE_STUDIO_TILE_INVALID
        );
        let mut scale = AtlasStudioTileRequestV1::new(0, 0, 0);
        scale.device_scale = 3;
        assert_eq!(
            scale.normalize().unwrap_err().code,
            CODE_STUDIO_TILE_INVALID
        );
        let mut scene = AtlasStudioSceneRequestV1::spike();
        scene.schema_version = 9;
        assert_eq!(
            scene.normalize().unwrap_err().code,
            CODE_STUDIO_REQUEST_INVALID
        );
        let mut size = AtlasStudioTileRequestV1::new(0, 0, 0);
        size.tile_size = 512;
        assert_eq!(size.normalize().unwrap_err().code, CODE_STUDIO_TILE_INVALID);
        let mut overflow = AtlasStudioTileRequestV1::new(0, 0, 0);
        overflow.tile_size = u32::MAX;
        overflow.device_scale = 2;
        assert_eq!(
            overflow.normalize().unwrap_err().code,
            CODE_STUDIO_RESOURCE_LIMIT
        );
        let mut empty = AtlasStudioTileRequestV1::new(0, 0, 0);
        empty.tile_size = 0;
        assert_eq!(
            empty.normalize().unwrap_err().code,
            CODE_STUDIO_RESOURCE_LIMIT
        );
    }

    #[test]
    fn xyz_y_zero_is_north_and_antimeridian_belongs_to_x_zero() {
        let (north_lon, north_lat) = xyz_pixel_center(1, 0, 0, 128, 0, 256).unwrap();
        let (_, south_lat) = xyz_pixel_center(1, 0, 0, 128, 255, 256).unwrap();
        assert!(north_lat > south_lat);
        assert!(north_lat > 80_000_000);
        assert!(south_lat.abs() < 1_000_000);
        let west = xyz_extent(1, 0, 0).unwrap();
        assert_eq!(west.west_lon_micro, -180_000_000);
        let east = xyz_extent(1, 1, 0).unwrap();
        assert_eq!(east.east_lon_micro, 180_000_000);
        let (lon_west, _) = xyz_pixel_center(1, 0, 0, 0, 128, 256).unwrap();
        let (lon_east, _) = xyz_pixel_center(1, 1, 0, 255, 128, 256).unwrap();
        assert!(lon_west < -170_000_000);
        assert!(lon_east > 170_000_000);
        assert_eq!(wrap_lon_micro(i64::from(lon_west)), lon_west);
        let _ = north_lon;
        assert!(mercator_y(WEB_MERCATOR_MAX_LAT_MICRO).is_some());
    }

    #[test]
    fn adjacent_tiles_match_concatenated_region_including_antimeridian() {
        let (scene, scene_request) = prepared();
        let left = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(1, 0, 0),
            &mut NoopProgress,
        )
        .unwrap();
        let right = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(1, 1, 0),
            &mut NoopProgress,
        )
        .unwrap();
        let joined = render_xyz_region(
            &scene,
            &scene_request,
            1,
            0,
            0,
            2,
            1,
            256,
            false,
            &mut NoopProgress,
        )
        .unwrap();
        let mut concat = Vec::with_capacity(joined.len());
        for row in 0..256usize {
            let start = row * 256 * 4;
            concat.extend_from_slice(&left.rgba[start..start + 256 * 4]);
            concat.extend_from_slice(&right.rgba[start..start + 256 * 4]);
        }
        assert_eq!(concat, joined);

        let wrap_left = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(2, 3, 1),
            &mut NoopProgress,
        )
        .unwrap();
        let wrap_right = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(2, 0, 1),
            &mut NoopProgress,
        )
        .unwrap();
        let wrapped = render_xyz_region(
            &scene,
            &scene_request,
            2,
            3,
            1,
            2,
            1,
            256,
            true,
            &mut NoopProgress,
        )
        .unwrap();
        let mut wrap_concat = Vec::new();
        for row in 0..256usize {
            let start = row * 256 * 4;
            wrap_concat.extend_from_slice(&wrap_left.rgba[start..start + 256 * 4]);
            wrap_concat.extend_from_slice(&wrap_right.rgba[start..start + 256 * 4]);
        }
        assert_eq!(wrap_concat, wrapped);
    }

    #[test]
    fn north_origin_tile_matches_export_rows() {
        let (scene, scene_request) = prepared();
        let tile = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(1, 0, 1),
            &mut NoopProgress,
        )
        .unwrap();
        let mut export_request = scene_request.as_render_request(256).unwrap();
        export_request.extent = xyz_extent(1, 0, 1).unwrap();
        export_request = export_request.normalize().unwrap();
        let view =
            ProjectedView::new(export_request.projection, export_request.extent, 256, 256).unwrap();
        let mut export_rows = vec![0_u8; 256 * 256 * 4];
        for y in 0..256u32 {
            for x in 0..256u32 {
                let (lon, lat) = view.pixel_center(x, y);
                let rgba = pixel_rgba(
                    &scene.model,
                    &scene.hydrology,
                    &scene.sdf,
                    &scene.style,
                    &export_request,
                    &scene.identity,
                    &scene.visible_water,
                    scene.paint_fields(),
                    lon,
                    lat,
                );
                let offset = (y as usize * 256 + x as usize) * 4;
                export_rows[offset..offset + 4].copy_from_slice(&rgba);
            }
        }
        let (center_lon, center_lat) = xyz_world_pixel_center(1, 0, 1, 128, 128, 256).unwrap();
        let center = pixel_rgba(
            &scene.model,
            &scene.hydrology,
            &scene.sdf,
            &scene.style,
            &export_request,
            &scene.identity,
            &scene.visible_water,
            scene.paint_fields(),
            center_lon,
            center_lat,
        );
        let offset = (128usize * 256 + 128) * 4;
        assert_eq!(&tile.rgba[offset..offset + 4], &center);
        assert_eq!(&export_rows[offset..offset + 4], &center);
        assert_eq!(export_rows.len(), tile.rgba.len());
        assert_eq!(STUDIO_TILE_HALO, 16);
        assert_eq!(tile.png[0..8], [137, 80, 78, 71, 13, 10, 26, 10]);
        let (_, north_lat) = xyz_world_pixel_center(1, 0, 1, 128, 0, 256).unwrap();
        let (_, south_lat) = xyz_world_pixel_center(1, 0, 1, 128, 255, 256).unwrap();
        assert!(north_lat > south_lat);
    }

    #[test]
    fn repeated_shuffled_and_parallel_tiles_match() {
        let (scene, scene_request) = prepared();
        let request = AtlasStudioTileRequestV1::new(2, 1, 2);
        let first =
            render_studio_tile(&scene, &scene_request, &request, &mut NoopProgress).unwrap();
        let second =
            render_studio_tile(&scene, &scene_request, &request, &mut NoopProgress).unwrap();
        assert_eq!(first.png, second.png);
        let mut scaled = request.clone();
        scaled.device_scale = 2;
        let hi = render_studio_tile(&scene, &scene_request, &scaled, &mut NoopProgress).unwrap();
        let (lon_a, lat_a) = xyz_pixel_center(2, 1, 2, 10, 20, 256).unwrap();
        let sample_a = pixel_rgba(
            &scene.model,
            &scene.hydrology,
            &scene.sdf,
            &scene.style,
            &scene_request
                .as_render_request(256)
                .unwrap()
                .normalize()
                .unwrap(),
            &scene.identity,
            &scene.visible_water,
            scene.paint_fields(),
            lon_a,
            lat_a,
        );
        let sample_b = pixel_rgba(
            &scene.model,
            &scene.hydrology,
            &scene.sdf,
            &scene.style,
            &scene_request
                .as_render_request(512)
                .unwrap()
                .normalize()
                .unwrap(),
            &scene.identity,
            &scene.visible_water,
            scene.paint_fields(),
            lon_a,
            lat_a,
        );
        assert_eq!(sample_a, sample_b);
        assert_eq!(hi.width, 512);
        assert_eq!(hi.rgba.len(), 512 * 512 * 4);

        let scene = std::sync::Arc::new(scene);
        let scene_request = std::sync::Arc::new(scene_request);
        let handles: Vec<_> = (0..4)
            .map(|seed| {
                let scene = scene.clone();
                let scene_request = scene_request.clone();
                std::thread::spawn(move || {
                    let order = [2u32, 0, 3, 1];
                    let tile = AtlasStudioTileRequestV1::new(2, order[seed % 4], 1);
                    render_studio_tile(&scene, &scene_request, &tile, &mut NoopProgress)
                        .unwrap()
                        .png
                })
            })
            .collect();
        let parallel: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        let serial = [
            render_studio_tile(
                &scene,
                &scene_request,
                &AtlasStudioTileRequestV1::new(2, 2, 1),
                &mut NoopProgress,
            )
            .unwrap()
            .png,
            render_studio_tile(
                &scene,
                &scene_request,
                &AtlasStudioTileRequestV1::new(2, 0, 1),
                &mut NoopProgress,
            )
            .unwrap()
            .png,
            render_studio_tile(
                &scene,
                &scene_request,
                &AtlasStudioTileRequestV1::new(2, 3, 1),
                &mut NoopProgress,
            )
            .unwrap()
            .png,
            render_studio_tile(
                &scene,
                &scene_request,
                &AtlasStudioTileRequestV1::new(2, 1, 1),
                &mut NoopProgress,
            )
            .unwrap()
            .png,
        ];
        assert_eq!(parallel, serial);
    }

    #[test]
    fn cancellation_stops_a_tile() {
        let (scene, scene_request) = prepared();
        let flag = crate::CancelFlag::default();
        flag.cancel();
        let error = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(0, 0, 0),
            &mut crate::FlagProgress { flag: &flag },
        )
        .unwrap_err();
        assert_eq!(error.code, CODE_STUDIO_CANCELLED);
    }

    #[test]
    fn residual_and_drainage_cache_hits_keep_tile_bytes() {
        let world = golden_world();
        let identity = spike_identity_from_source(&world.source);
        let scene_request = AtlasStudioSceneRequestV1::spike().normalize().unwrap();
        let request = scene_request
            .as_render_request(STUDIO_TILE_SIZE)
            .unwrap()
            .normalize()
            .unwrap();
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-studio-cache-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = crate::cache::AtlasDiskCache::open(&root).unwrap();
        let cold = prepare_from_source(
            &world.source,
            &identity,
            &request,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(cold.residual_cache, crate::cache::CacheLookup::Miss);
        assert_eq!(cold.drainage_cache, crate::cache::CacheLookup::Miss);
        let tile = AtlasStudioTileRequestV1::new(3, 2, 1);
        let cold_tile =
            render_studio_tile(&cold, &scene_request, &tile, &mut NoopProgress).unwrap();
        let warm = prepare_from_source(
            &world.source,
            &identity,
            &request,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(warm.residual_cache, crate::cache::CacheLookup::Hit);
        assert_eq!(warm.drainage_cache, crate::cache::CacheLookup::Hit);
        let warm_tile =
            render_studio_tile(&warm, &scene_request, &tile, &mut NoopProgress).unwrap();
        assert_eq!(cold_tile.png, warm_tile.png);
        let cache_bytes: u64 = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|entry| entry.ok()?.metadata().ok())
            .map(|meta| meta.len())
            .sum();
        assert!(cache_bytes > 0);
        let _ = std::fs::remove_dir_all(&root);
        let rebuilt = prepare_from_source(
            &world.source,
            &identity,
            &request,
            None,
            None,
            &mut NoopProgress,
        )
        .unwrap();
        let rebuilt_tile =
            render_studio_tile(&rebuilt, &scene_request, &tile, &mut NoopProgress).unwrap();
        assert_eq!(cold_tile.png, rebuilt_tile.png);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn studio_prepares_standard_and_rejects_print() {
        let scene = AtlasStudioSceneRequestV1::spike().normalize().unwrap();
        assert_eq!(scene.level, DetailLevel::Standard);
        let request = scene
            .as_render_request(STUDIO_TILE_SIZE)
            .unwrap()
            .normalize()
            .unwrap();
        assert_eq!(request.level.lattice_factor(), 4);
        assert_ne!(request.level, DetailLevel::Print);
        let mut print = AtlasStudioSceneRequestV1::spike();
        print.level = DetailLevel::Print;
        assert_eq!(
            print.normalize().unwrap_err().code,
            CODE_STUDIO_REQUEST_INVALID
        );
        let mut detailed = AtlasStudioSceneRequestV1::spike();
        detailed.level = DetailLevel::Detailed;
        assert_eq!(detailed.normalize().unwrap().level, DetailLevel::Detailed);
    }

    #[test]
    fn nested_standard_stack_reuses_for_detailed_prepare() {
        let world = golden_world();
        let identity = spike_identity_from_source(&world.source);
        let mut standard = AtlasStudioSceneRequestV1::spike()
            .as_render_request(STUDIO_TILE_SIZE)
            .unwrap();
        standard.level = DetailLevel::Standard;
        let standard = standard.normalize().unwrap();
        let mut detailed = standard.clone();
        detailed.level = DetailLevel::Detailed;
        let detailed = detailed.normalize().unwrap();
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-studio-stack-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = crate::cache::AtlasDiskCache::open(&root).unwrap();
        let seeded = prepare_from_source(
            &world.source,
            &identity,
            &standard,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(seeded.residual_cache, crate::cache::CacheLookup::Miss);
        assert_eq!(seeded.model.level, DetailLevel::Standard);
        let from_stack = prepare_from_source(
            &world.source,
            &identity,
            &detailed,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(from_stack.residual_cache, crate::cache::CacheLookup::Miss);
        assert_eq!(from_stack.model.level, DetailLevel::Detailed);
        let cold = prepare_from_source(
            &world.source,
            &identity,
            &detailed,
            None,
            None,
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(from_stack.model.residual_mm, cold.model.residual_mm);
        let warm = prepare_from_source(
            &world.source,
            &identity,
            &detailed,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(warm.residual_cache, crate::cache::CacheLookup::Hit);
        assert_eq!(warm.model.residual_mm, cold.model.residual_mm);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn studio_residual_hits_when_only_epoch_changes() {
        let world = golden_world();
        let identity = spike_identity_from_source(&world.source);
        let scene_request = AtlasStudioSceneRequestV1::spike().normalize().unwrap();
        let present = scene_request
            .as_render_request(STUDIO_TILE_SIZE)
            .unwrap()
            .normalize()
            .unwrap();
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-studio-epoch-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = crate::cache::AtlasDiskCache::open(&root).unwrap();
        let cold = prepare_from_source(
            &world.source,
            &identity,
            &present,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(cold.residual_cache, crate::cache::CacheLookup::Miss);
        let mut epoch = present.clone();
        epoch.offset_years = -8_000;
        let epoch = epoch.normalize().unwrap();
        let warm = prepare_from_source(
            &world.source,
            &identity,
            &epoch,
            None,
            Some(&cache),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(warm.residual_cache, crate::cache::CacheLookup::Hit);
        assert_eq!(warm.drainage_cache, crate::cache::CacheLookup::Miss);
        let (present_scene, structure) = prepare_from_source_with_structure(
            &world.source,
            &identity,
            &present,
            None,
            None,
            None,
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(present_scene.residual_cache, crate::cache::CacheLookup::Off);
        let (reused, _) = prepare_from_source_with_structure(
            &world.source,
            &identity,
            &epoch,
            None,
            None,
            Some(&structure),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(reused.residual_cache, crate::cache::CacheLookup::Hit);
        assert_eq!(reused.drainage_cache, crate::cache::CacheLookup::Off);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn prepared_geography_can_be_restyled_without_rederiving() {
        let (scene, relief_request) = prepared();
        let tile = AtlasStudioTileRequestV1::new(0, 0, 0);
        let relief = render_studio_tile(&scene, &relief_request, &tile, &mut NoopProgress).unwrap();
        let mut biome_request = relief_request.clone();
        biome_request.style_id = crate::style::BIOME_STYLE_ID.into();
        let (biome_style, biome_raw) = crate::style::load_style(&biome_request.style_id).unwrap();
        let biome_hash = biome_style.content_hash(biome_raw);
        let biome = render_studio_tile_with_style_overlays(
            &scene,
            &biome_request,
            &biome_style,
            &biome_hash,
            &tile,
            &[],
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(scene.style.id, crate::style::RELIEF_STYLE_ID);
        assert_ne!(relief.rgba, biome.rgba);
    }

    #[test]
    fn vector_layers_change_tile_bytes_and_labels_are_stable() {
        let (scene, mut scene_request) = prepared();
        let tile = AtlasStudioTileRequestV1::new(2, 1, 1);
        let relief = render_studio_tile(&scene, &scene_request, &tile, &mut NoopProgress).unwrap();
        scene_request.active_layer_ids = ["ocean", "relief", "ice", "lakes", "rivers", "labels"]
            .iter()
            .map(|id| (*id).to_string())
            .collect();
        let overlay = AuthoredFeature {
            paint: None,
            id: "00000000-0000-4000-8000-0000000000ff".into(),
            layer_id: "labels".into(),
            kind: "point".into(),
            label: Some("PORT".into()),
            path: vec![[0, 20_000_000]],
            fill: None,
            closed: false,
        };
        let with_vectors = render_studio_tile_with_overlays(
            &scene,
            &scene_request,
            &tile,
            std::slice::from_ref(&overlay),
            &mut NoopProgress,
        )
        .unwrap();
        assert_ne!(relief.png, with_vectors.png);
        let again = render_studio_tile_with_overlays(
            &scene,
            &scene_request,
            &tile,
            std::slice::from_ref(&overlay),
            &mut NoopProgress,
        )
        .unwrap();
        assert_eq!(with_vectors.png, again.png);
        let hits = crate::overlay::hit_test_features(
            std::slice::from_ref(&overlay),
            0,
            20_000_000,
            50_000,
            8,
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, overlay.id);
    }

    #[test]
    fn diagnostics_cover_locked_studio_codes() {
        for code in [
            CODE_STUDIO_REQUEST_INVALID,
            CODE_STUDIO_TILE_INVALID,
            CODE_STUDIO_RESOURCE_LIMIT,
            CODE_STUDIO_CANCELLED,
            CODE_STUDIO_UNSUPPORTED,
            CODE_STUDIO_STALE,
            CODE_STUDIO_EXPIRED,
            CODE_STUDIO_TILE_FAILED,
            CODE_STUDIO_PROTOCOL_DENIED,
        ] {
            let explained = explain_studio_code(code);
            assert_eq!(explained.code, code);
            assert!(!explained.title.is_empty());
            assert!(!explained.action.contains('/'));
            assert!(!explained.action.to_lowercase().contains("sql"));
            let parsed = parse_studio_error(&format!("{code}: extra detail"));
            assert_eq!(parsed.code, code);
        }
        assert!(derived_feature_explanation("derived-tributary", true)
            .contains("canonical Physical Map"));
        assert!(
            derived_feature_explanation(daena_physical::hydro_claim::KIND_DERIVED_FLOOD, true)
                .contains("Timeline")
        );
        assert!(derived_feature_explanation(crate::amplify::KIND_OROMETRY, true).contains("Place"));
        assert!(derived_feature_explanation("point", false).contains("Authored"));
        assert!(lore_bindable_feature_kind(crate::amplify::KIND_OROMETRY));
        assert!(lore_bindable_feature_kind(
            daena_physical::hydro_claim::KIND_RIVER
        ));
        assert!(!lore_bindable_feature_kind("derived-tributary"));
        assert!(!lore_bindable_feature_kind(
            daena_physical::hydro_claim::KIND_DERIVED_FLOOD
        ));
        assert!(!lore_bindable_feature_kind("orometry-peak"));
    }

    #[test]
    fn golden_relief_tiles_and_current_view_export_share_world_samples() {
        let (scene, scene_request) = prepared();
        let z0 = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(0, 0, 0),
            &mut NoopProgress,
        )
        .unwrap();
        let z8 = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(8, 120, 90),
            &mut NoopProgress,
        )
        .unwrap();
        assert!(!z0.png.is_empty());
        assert!(!z8.png.is_empty());

        let tile = AtlasStudioTileRequestV1::new(1, 0, 1);
        let rendered =
            render_studio_tile(&scene, &scene_request, &tile, &mut NoopProgress).unwrap();
        let extent = xyz_extent(1, 0, 1).unwrap();
        let export = current_view_export_request(&scene_request, extent, 256).unwrap();
        assert!(export.unlock_aspect);
        assert_eq!(export.projection, AtlasProjection::WebMercator);
        assert_eq!(export.algorithm_version, ATLAS_DETAIL_ALGORITHM_VERSION);
        assert_eq!(export.width_px, 256);
        assert_eq!(export.height_px, current_view_export_height(extent, 256));
        let (lon, lat) = xyz_pixel_center(1, 0, 1, 128, 128, 256).unwrap();
        let studio_sample = pixel_rgba(
            &scene.model,
            &scene.hydrology,
            &scene.sdf,
            &scene.style,
            &scene_request
                .as_render_request(256)
                .unwrap()
                .normalize()
                .unwrap(),
            &scene.identity,
            &scene.visible_water,
            scene.paint_fields(),
            lon,
            lat,
        );
        let export_sample = pixel_rgba(
            &scene.model,
            &scene.hydrology,
            &scene.sdf,
            &scene.style,
            &export,
            &scene.identity,
            &scene.visible_water,
            scene.paint_fields(),
            lon,
            lat,
        );
        assert_eq!(studio_sample, export_sample);
        assert_eq!(rendered.width, 256);
        assert_eq!(
            current_view_export_request(&scene_request, extent, STUDIO_CURRENT_VIEW_EXPORT_WIDTH)
                .unwrap()
                .width_px,
            STUDIO_CURRENT_VIEW_EXPORT_WIDTH
        );
    }

    #[test]
    fn biome_style_paints_climate_on_land() {
        let (scene, scene_request) = prepared();
        let request = scene_request
            .as_render_request(256)
            .unwrap()
            .normalize()
            .unwrap();
        let (biome_style, _) = crate::style::load_style(crate::style::BIOME_STYLE_ID).unwrap();
        let (temperature_style, _) =
            crate::style::load_style(crate::style::TEMPERATURE_STYLE_ID).unwrap();
        let (precip_style, _) =
            crate::style::load_style(crate::style::PRECIPITATION_STYLE_ID).unwrap();
        let sea = scene.hydrology.sea_level_mm;
        let grid = scene.model.grid;
        let mut found = false;
        for cell in 0..grid.sample_count() {
            if scene.model.elevations_mm[cell] < sea {
                continue;
            }
            if scene
                .hydrology
                .ice_cells
                .get(cell)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            if scene
                .visible_water
                .inland
                .get(cell)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            let (row, col) = grid.row_col(cell);
            let lon = crate::detail::cell_center_lon_micro(col, grid.width);
            let lat = crate::detail::cell_center_lat_micro(row, grid.height);
            let sdf_ppm = crate::detail::sample_sdf_ppm(grid, &scene.sdf, lon, lat);
            if scene.model.refined_at(lon, lat, sea, sdf_ppm) < sea {
                continue;
            }
            let relief = pixel_rgba(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                &scene.style,
                &request,
                &scene.identity,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
            );
            let biome = pixel_rgba(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                &biome_style,
                &request,
                &scene.identity,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
            );
            let temperature = pixel_rgba(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                &temperature_style,
                &request,
                &scene.identity,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
            );
            let rainfall = pixel_rgba(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                &precip_style,
                &request,
                &scene.identity,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
            );
            assert_ne!(relief, biome);
            assert_ne!(relief, temperature);
            assert_ne!(relief, rainfall);
            found = true;
            break;
        }
        assert!(found, "golden fixture had no land sample for biome paint");
    }

    #[test]
    fn vegetation_tint_moves_biome_land_not_ocean_ice_or_lakes() {
        let (scene, scene_request) = prepared();
        let request = scene_request
            .as_render_request(256)
            .unwrap()
            .normalize()
            .unwrap();
        let (biome_style, _) = crate::style::load_style(crate::style::BIOME_STYLE_ID).unwrap();
        let a = RasterOptions::new(&biome_style, &request, &scene.identity);
        let b = RasterOptions::new(&biome_style, &request, b"other-identity");
        let relief_a = RasterOptions::new(&scene.style, &request, &scene.identity);
        let relief_b = RasterOptions::new(&scene.style, &request, b"other-identity");
        let sea = scene.hydrology.sea_level_mm;
        let grid = scene.model.grid;
        let sample = |style: &crate::style::AtlasStyle, options, lon, lat| {
            pixel_rgba_with_options(
                &scene.model,
                &scene.hydrology,
                &scene.sdf,
                style,
                options,
                &scene.visible_water,
                scene.paint_fields(),
                lon,
                lat,
            )
        };
        let mut found_land = false;
        let mut found_ocean = false;
        let mut found_ice = false;
        let mut found_lake = false;
        for cell in 0..grid.sample_count() {
            let (row, col) = grid.row_col(cell);
            let lon = crate::detail::cell_center_lon_micro(col, grid.width);
            let lat = crate::detail::cell_center_lat_micro(row, grid.height);
            let sdf_ppm = crate::detail::sample_sdf_ppm(grid, &scene.sdf, lon, lat);
            let elevation = scene.model.refined_at(lon, lat, sea, sdf_ppm);
            let pa = sample(&biome_style, a, lon, lat);
            let pb = sample(&biome_style, b, lon, lat);
            if crate::detail::sample_mask_ppm(grid, &scene.hydrology.ice_cells, lon, lat) >= 500_000
            {
                assert_eq!(pa, pb);
                found_ice = true;
                continue;
            }
            if crate::detail::sample_mask_ppm(grid, &scene.visible_water.inland, lon, lat)
                >= 500_000
            {
                assert_eq!(pa, pb);
                found_lake = true;
                continue;
            }
            if elevation >= sea {
                if pa != pb {
                    found_land = true;
                    assert_eq!(
                        sample(&scene.style, relief_a, lon, lat),
                        sample(&scene.style, relief_b, lon, lat)
                    );
                }
            } else {
                assert_eq!(pa, pb);
                found_ocean = true;
            }
            if found_land && found_ocean && found_ice && found_lake {
                break;
            }
        }
        assert!(
            found_land,
            "golden fixture had no biome land for vegetation"
        );
        assert!(found_ocean, "golden fixture had no ocean for vegetation");
        assert!(found_ice, "golden fixture had no ice for vegetation skip");
        assert!(found_lake, "golden fixture had no lake for vegetation skip");
    }

    #[test]
    fn biome_studio_tile_matches_export_vegetation_land() {
        let (scene, scene_request) = prepared();
        let mut biome_request = scene_request.clone();
        biome_request.style_id = crate::style::BIOME_STYLE_ID.into();
        let (biome_style, biome_raw) = crate::style::load_style(&biome_request.style_id).unwrap();
        let biome_hash = biome_style.content_hash(biome_raw);
        let tile = render_studio_tile_with_style_overlays(
            &scene,
            &biome_request,
            &biome_style,
            &biome_hash,
            &AtlasStudioTileRequestV1::new(1, 0, 1),
            &[],
            &mut NoopProgress,
        )
        .unwrap();
        let request = biome_request
            .as_render_request(256)
            .unwrap()
            .normalize()
            .unwrap();
        let mut found = false;
        for y in 0..256u32 {
            for x in 0..256u32 {
                let (lon, lat) = xyz_pixel_center(1, 0, 1, x, y, 256).unwrap();
                let sdf_ppm = crate::detail::sample_sdf_ppm(scene.model.grid, &scene.sdf, lon, lat);
                if scene
                    .model
                    .refined_at(lon, lat, scene.hydrology.sea_level_mm, sdf_ppm)
                    < scene.hydrology.sea_level_mm
                {
                    continue;
                }
                if crate::detail::sample_mask_ppm(
                    scene.model.grid,
                    &scene.hydrology.ice_cells,
                    lon,
                    lat,
                ) >= 500_000
                    || crate::detail::sample_mask_ppm(
                        scene.model.grid,
                        &scene.visible_water.inland,
                        lon,
                        lat,
                    ) >= 500_000
                {
                    continue;
                }
                let expected = pixel_rgba(
                    &scene.model,
                    &scene.hydrology,
                    &scene.sdf,
                    &biome_style,
                    &request,
                    &scene.identity,
                    &scene.visible_water,
                    scene.paint_fields(),
                    lon,
                    lat,
                );
                let relief = pixel_rgba(
                    &scene.model,
                    &scene.hydrology,
                    &scene.sdf,
                    &scene.style,
                    &request,
                    &scene.identity,
                    &scene.visible_water,
                    scene.paint_fields(),
                    lon,
                    lat,
                );
                if expected == relief {
                    continue;
                }
                let offset = (y as usize * 256 + x as usize) * 4;
                assert_eq!(&tile.rgba[offset..offset + 4], &expected);
                found = true;
                break;
            }
            if found {
                break;
            }
        }
        assert!(found, "biome tile 1/0/1 had no vegetated land sample");
    }

    #[test]
    fn high_zoom_tiles_add_nested_octaves_and_seam() {
        let (scene, scene_request) = prepared();
        let sea = scene.hydrology.sea_level_mm;
        let (lon, lat) = scene
            .model
            .elevations_mm
            .iter()
            .enumerate()
            .find_map(|(index, elevation)| {
                (*elevation >= sea).then(|| {
                    let (row, col) = scene.model.grid.row_col(index);
                    (
                        crate::detail::cell_center_lon_micro(col, scene.model.grid.width),
                        crate::detail::cell_center_lat_micro(row, scene.model.grid.height),
                    )
                })
            })
            .expect("golden world has land");
        let chunk = DetailChunk::cover(
            &scene,
            5,
            lon.saturating_sub(4_000_000),
            lon.saturating_add(4_000_000),
            lat.saturating_sub(4_000_000),
            lat.saturating_add(4_000_000),
            &[],
        )
        .unwrap()
        .expect("high zoom should build a nested octave chunk");
        assert!(chunk.has_nonzero_extra());
        let left = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(5, 8, 8),
            &mut NoopProgress,
        )
        .unwrap();
        let right = render_studio_tile(
            &scene,
            &scene_request,
            &AtlasStudioTileRequestV1::new(5, 9, 8),
            &mut NoopProgress,
        )
        .unwrap();
        let joined = render_xyz_region(
            &scene,
            &scene_request,
            5,
            8,
            8,
            2,
            1,
            256,
            false,
            &mut NoopProgress,
        )
        .unwrap();
        let mut concat = Vec::with_capacity(joined.len());
        for row in 0..256usize {
            let start = row * 256 * 4;
            concat.extend_from_slice(&left.rgba[start..start + 256 * 4]);
            concat.extend_from_slice(&right.rgba[start..start + 256 * 4]);
        }
        assert_eq!(concat, joined);
    }

    #[test]
    fn high_zoom_keeps_prepared_shore_at_nested_samples() {
        let (scene, _) = prepared();
        let sea = scene.hydrology.sea_level_mm;
        let (lon, lat) = scene
            .sdf
            .iter()
            .enumerate()
            .find_map(|(index, sdf)| {
                (sdf.unsigned_abs() <= crate::detail::COASTAL_ENVELOPE_PPM).then(|| {
                    let (row, col) = scene.model.grid.row_col(index);
                    (
                        crate::detail::cell_center_lon_micro(col, scene.model.grid.width),
                        crate::detail::cell_center_lat_micro(row, scene.model.grid.height),
                    )
                })
            })
            .expect("golden world has a coastal cell");
        let chunk = DetailChunk::cover(
            &scene,
            5,
            lon.saturating_sub(6_000_000),
            lon.saturating_add(6_000_000),
            lat.saturating_sub(6_000_000),
            lat.saturating_add(6_000_000),
            &[],
        )
        .unwrap()
        .expect("coastal high zoom should build a chunk");
        let prepared_factor = scene.model.level.lattice_factor();
        let ratio = (chunk.factor / prepared_factor).max(1);
        let mut checked = 0_u32;
        for local_j in 0..chunk.height {
            let world_j = chunk.origin_j + local_j;
            if !world_j.is_multiple_of(ratio) {
                continue;
            }
            for local_i in 0..chunk.width {
                let world_i = (chunk.origin_i + local_i) % chunk.lattice_width;
                if !world_i.is_multiple_of(ratio) {
                    continue;
                }
                let sample_lon = crate::detail::lattice_lon_micro(world_i, chunk.lattice_width);
                let sample_lat = crate::detail::lattice_lat_micro(world_j, chunk.lattice_height);
                let sdf_ppm = crate::detail::sample_sdf_ppm(
                    scene.model.grid,
                    &scene.sdf,
                    sample_lon,
                    sample_lat,
                );
                if sdf_ppm.unsigned_abs() > crate::detail::COASTAL_ENVELOPE_PPM {
                    continue;
                }
                let prepared = scene.model.refined_at(sample_lon, sample_lat, sea, sdf_ppm);
                let extra = chunk.extra_at(sample_lon, sample_lat);
                let zoomed = scene
                    .model
                    .refined_at_with_extra(sample_lon, sample_lat, sea, sdf_ppm, extra);
                assert_eq!(
                    prepared >= sea,
                    zoomed >= sea,
                    "nested even sample flipped shoreline"
                );
                assert!(extra.unsigned_abs() <= crate::detail::COASTAL_RAMP_MM as u32);
                checked += 1;
            }
        }
        assert!(checked > 0, "expected nested even coastal samples");
        for local_j in 0..chunk.height {
            let world_j = chunk.origin_j + local_j;
            for local_i in 0..chunk.width {
                let world_i = (chunk.origin_i + local_i) % chunk.lattice_width;
                let sample_lon = crate::detail::lattice_lon_micro(world_i, chunk.lattice_width);
                let sample_lat = crate::detail::lattice_lat_micro(world_j, chunk.lattice_height);
                let sdf_ppm = crate::detail::sample_sdf_ppm(
                    scene.model.grid,
                    &scene.sdf,
                    sample_lon,
                    sample_lat,
                );
                if sdf_ppm.unsigned_abs() > crate::detail::COASTAL_ENVELOPE_PPM {
                    continue;
                }
                let prepared = scene.model.refined_at(sample_lon, sample_lat, sea, sdf_ppm);
                let extra = chunk.extra_at(sample_lon, sample_lat);
                let zoomed = scene
                    .model
                    .refined_at_with_extra(sample_lon, sample_lat, sea, sdf_ppm, extra);
                assert!(extra.unsigned_abs() <= crate::detail::COASTAL_RAMP_MM as u32);
                if (prepared >= sea) != (zoomed >= sea) {
                    assert!(
                        prepared.saturating_sub(sea).unsigned_abs()
                            <= crate::detail::COASTAL_RAMP_MM as u32
                    );
                }
            }
        }
    }
}
