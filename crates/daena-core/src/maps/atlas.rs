//! Atlas capability reporting and immutable snapshot capture.

use daena_atlas::request::{
    atlas_layer_default_visible, physical_layer_role, validate_terrain_layers, AtlasRenderRequest,
    DetailLevel, ResourceEstimate, ATLAS_DEFAULT_VISIBLE_LAYER_IDS, ATLAS_LAYER_ROLES,
    TERRAIN_LAYER_ROLES, TERRAIN_SELECTION_VERSION,
};
use daena_atlas::studio::{
    AtlasStudioSceneRequestV1, ATLAS_STUDIO_SESSION_SCHEMA_VERSION, CODE_STUDIO_REQUEST_INVALID,
    CODE_STUDIO_UNSUPPORTED, STUDIO_MAX_ZOOM, STUDIO_PROJECTION_ID, STUDIO_TILE_SIZE,
};
use daena_atlas::style::{bundled_style_ids, RELIEF_STYLE_ID};
use daena_atlas::AtlasError;
use daena_physical::history::{
    ForcingComponent, HistoricalForcingParameters, FORCING_COMPONENT_COUNT,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::calendar::{
    physical_offset_for_authored_year, year_in_interval, PhysicalCalendarBinding,
    PHYSICAL_CALENDAR_BINDING_KEY,
};
use super::{
    HistoricalForcingSettings, MapDescriptor, MapGenerationSettings, PHYSICAL_ADAPTER_VERSION,
    PHYSICAL_PROVIDER, PHYSICAL_SOURCE_FORMAT,
};
use crate::error::CoreError;
use crate::project::ProjectStore;
use daena_atlas::constraint::{AtlasConstraint, AtlasConstraintKind, MAX_CONSTRAINTS};
use daena_atlas::overlay::{AuthoredFeature, AuthoredPaint};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const CODE_PROVIDER_UNSUPPORTED: &str = daena_atlas::CODE_PROVIDER_UNSUPPORTED;
pub const CODE_REQUEST_INVALID: &str = daena_atlas::CODE_REQUEST_INVALID;
pub const CODE_SNAPSHOT_CHANGED: &str = "atlas.snapshot.changed";
pub const ATLAS_PRESETS_KEY: &str = "atlasPresets";
pub const ATLAS_CACHE_RELATIVE: &str = ".daena/cache/atlas";
const MAX_PRESETS: usize = 32;
const MAX_OVERLAY_FEATURES: usize = 2_048;

#[must_use]
pub fn atlas_cache_dir(project_root: &Path) -> PathBuf {
    project_root.join(ATLAS_CACHE_RELATIVE)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AtlasRenderCapabilities {
    pub supported: bool,
    pub time_modes: Vec<String>,
    pub projections: Vec<String>,
    pub formats: Vec<String>,
    pub styles: Vec<String>,
    pub terrain_styles: Vec<TerrainStyleCapability>,
    pub layers: Vec<AtlasLayerChoice>,
    pub max_width_px: u32,
    pub max_height_px: u32,
    pub max_pixel_count: u64,
    pub supports_authored_layers: bool,
    pub supports_semantic_layers: bool,
    pub supports_studio: bool,
    pub studio_max_zoom: u32,
    pub studio_tile_size: u32,
    pub calendar_binding: Option<PhysicalCalendarBinding>,
    pub presets: Vec<AtlasPresetSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AtlasStudioSessionRequestV1 {
    pub schema_version: u32,
    pub map_entity_id: String,
    pub offset_years: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_month: Option<daena_physical::engine::OrbitalMonth>,
    pub algorithm_version: u32,
    pub level: DetailLevel,
    pub variant: u32,
    pub style_id: String,
    pub active_layer_ids: Vec<String>,
    pub projection: String,
    pub time_kind: String,
    pub authored_year: Option<i64>,
}

impl AtlasStudioSessionRequestV1 {
    pub fn iteration_1(map_entity_id: impl Into<String>) -> Self {
        Self {
            schema_version: ATLAS_STUDIO_SESSION_SCHEMA_VERSION,
            map_entity_id: map_entity_id.into(),
            offset_years: 0,
            season_month: None,
            algorithm_version: daena_atlas::ATLAS_DETAIL_ALGORITHM_VERSION,
            level: DetailLevel::Standard,
            variant: 0,
            style_id: RELIEF_STYLE_ID.to_string(),
            active_layer_ids: ATLAS_DEFAULT_VISIBLE_LAYER_IDS
                .iter()
                .map(|id| (*id).to_string())
                .collect(),
            projection: STUDIO_PROJECTION_ID.to_string(),
            time_kind: "physical-offset-year".into(),
            authored_year: None,
        }
    }

    pub fn normalize(self) -> Result<Self, CoreError> {
        if !matches!(
            self.schema_version,
            ATLAS_STUDIO_SESSION_SCHEMA_VERSION | TERRAIN_SELECTION_VERSION
        ) {
            return Err(studio_invalid("unsupported atlas studio session schema"));
        }
        if self.algorithm_version != daena_atlas::ATLAS_DETAIL_ALGORITHM_VERSION {
            return Err(studio_invalid("unsupported atlas detail algorithm"));
        }
        if self.level == DetailLevel::Print {
            return Err(studio_invalid("atlas studio does not build print"));
        }
        if self.variant != 0 {
            return Err(studio_invalid("atlas studio requires variant 0"));
        }
        if self.projection != STUDIO_PROJECTION_ID {
            return Err(studio_invalid("atlas studio requires web-mercator"));
        }
        if bundled_style_ids()
            .iter()
            .all(|id| *id != self.style_id.as_str())
            && self.style_id != daena_atlas::SPIKE_STYLE_ID
        {
            return Err(studio_invalid("atlas studio style is not bundled"));
        }
        if Uuid::parse_str(&self.map_entity_id).is_err() {
            return Err(studio_invalid("atlas studio map entity ID must be a UUID"));
        }
        match self.time_kind.as_str() {
            "physical-offset-year" => {
                if self.authored_year.is_some() {
                    return Err(studio_invalid(
                        "physical-offset-year studio sessions cannot include authoredYear",
                    ));
                }
                if !(-daena_physical::history::MAX_HISTORICAL_OFFSET_YEARS
                    ..=daena_physical::history::MAX_HISTORICAL_OFFSET_YEARS)
                    .contains(&self.offset_years)
                {
                    return Err(studio_invalid("atlas studio epoch is out of range"));
                }
            }
            "calendar-year" => {
                if self.authored_year.is_none() {
                    return Err(studio_invalid(
                        "calendar-year studio sessions require authoredYear",
                    ));
                }
            }
            _ => return Err(studio_invalid("unsupported atlas studio time kind")),
        }
        if self.season_month.is_some() && self.schema_version != TERRAIN_SELECTION_VERSION {
            return Err(studio_invalid("season selection requires terrain layers"));
        }
        let mut layers = self.active_layer_ids.clone();
        if self.schema_version == TERRAIN_SELECTION_VERSION {
            validate_terrain_layers(&self.style_id, &layers)
                .map_err(|err| studio_invalid(err.message))?;
        } else if daena_atlas::terrain::Theme::for_id(&self.style_id)
            .is_some_and(|t| t.terrain_only())
        {
            return Err(studio_invalid("this style requires terrain layers"));
        } else if layers.is_empty() {
            layers = ATLAS_DEFAULT_VISIBLE_LAYER_IDS
                .iter()
                .map(|id| (*id).to_string())
                .collect();
        }
        layers.sort();
        layers.dedup();
        Ok(Self {
            schema_version: self.schema_version,
            map_entity_id: self.map_entity_id,
            offset_years: self.offset_years,
            season_month: if self.schema_version == TERRAIN_SELECTION_VERSION {
                daena_atlas::terrain::Theme::for_id(&self.style_id)
                    .and_then(|t| t.fixed_month())
                    .or(self.season_month)
            } else {
                None
            },
            algorithm_version: daena_atlas::ATLAS_DETAIL_ALGORITHM_VERSION,
            level: self.level,
            variant: 0,
            style_id: self.style_id,
            active_layer_ids: layers,
            projection: STUDIO_PROJECTION_ID.to_string(),
            time_kind: self.time_kind,
            authored_year: self.authored_year,
        })
    }

    pub fn as_render_request(&self) -> Result<AtlasRenderRequest, CoreError> {
        self.scene_request()
            .as_render_request(STUDIO_TILE_SIZE)
            .and_then(|mut request| {
                request.time_kind = self.time_kind.clone();
                request.authored_year = self.authored_year;
                request.offset_years = self.offset_years;
                request.normalize()
            })
            .map_err(|error| CoreError::Validation(format!("{}: {}", error.code, error.message)))
    }

    #[must_use]
    pub fn scene_request(&self) -> AtlasStudioSceneRequestV1 {
        AtlasStudioSceneRequestV1 {
            schema_version: self.schema_version,
            offset_years: self.offset_years,
            season_month: self.season_month,
            algorithm_version: self.algorithm_version,
            level: self.level,
            variant: self.variant,
            style_id: self.style_id.clone(),
            active_layer_ids: self
                .active_layer_ids
                .iter()
                .filter(|id| id.as_str() != "frame")
                .cloned()
                .collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AtlasStudioCapture {
    pub session: AtlasStudioSessionRequestV1,
    pub scene: AtlasStudioSceneRequestV1,
    pub snapshot: AtlasRenderSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AtlasCacheRegenerateResult {
    pub deleted_entries: u32,
}

fn studio_invalid(message: impl Into<String>) -> CoreError {
    CoreError::Validation(format!(
        "{}: {}",
        CODE_STUDIO_REQUEST_INVALID,
        message.into()
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AtlasPresetSummary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AtlasLayerChoice {
    pub id: String,
    pub name: String,
    pub role: String,
    pub default_visible: bool,
}

#[derive(Debug, Clone)]
pub struct AtlasRenderSnapshot {
    pub request: AtlasRenderRequest,
    pub estimate: ResourceEstimate,
    pub identity: String,
    pub source_bytes: Vec<u8>,
    pub source_sha256: String,
    pub forcing: HistoricalForcingParameters,
    pub content_generation: i64,
    pub database_epoch: String,
    pub map_entity_id: String,
    pub overlays: Vec<AuthoredFeature>,
    overlay_error: Option<AtlasError>,
    pub constraints: Vec<AtlasConstraint>,
    pub diagnostics: Vec<String>,
    pub binding_revision: Option<String>,
}

impl AtlasRenderSnapshot {
    pub fn render(
        &self,
        cache: Option<&daena_atlas::cache::AtlasDiskCache>,
        terrain: Option<(
            &daena_atlas::terrain::AtlasTerrain,
            &daena_atlas::terrain::TerrainVectors,
        )>,
        progress: &mut dyn daena_atlas::AtlasProgress,
    ) -> Result<daena_atlas::RenderedAtlas, AtlasError> {
        // Studio can still open and diagnose incomplete overlays. Never save a partial print.
        if self.request.uses_terrain() {
            if let Some(error) = &self.overlay_error {
                return Err(error.clone());
            }
        }
        daena_atlas::render_captured(
            &self.source_bytes,
            self.identity.as_bytes(),
            &self.request,
            None,
            Some(self.forcing),
            &self.overlays,
            cache,
            Some(daena_atlas::RenderCapture {
                content_generation: self.content_generation,
                terrain,
            }),
            progress,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainStyleCapability {
    pub style_id: String,
    pub max_zoom: u32,
    pub layers: Vec<AtlasLayerChoice>,
    pub legend: Option<daena_atlas::terrain::ThemeLegend>,
    pub monthly_legend: Option<daena_atlas::terrain::ThemeLegend>,
    pub fixed_month: Option<daena_physical::engine::OrbitalMonth>,
    pub terrain_only: bool,
}

fn terrain_capability(style_id: &str) -> Option<TerrainStyleCapability> {
    use daena_atlas::terrain::{terrain_style_for, TerrainStyle, TERRAIN_MAX_ZOOM};
    let style = terrain_style_for(style_id)?;
    let layers = TERRAIN_LAYER_ROLES
        .into_iter()
        .filter(|role| !matches!(*role, "no-ice" | "no-hillshade") || style.theme().is_none())
        .filter(|role| *role != "sea-temperature" || style == TerrainStyle::Imagery)
        .map(|role| AtlasLayerChoice {
            id: role.into(),
            role: role.into(),
            name: match role {
                "no-hillshade" => "Hillshade".into(),
                "no-ice" => "Ice tint".into(),
                "ice-edge" => "Ice edge".into(),
                "wind" => "Wind".into(),
                "ocean-currents" => "Ocean currents".into(),
                "sea-temperature" => "Sea temperature".into(),
                "streams" => "Streams".into(),
                "coastlines" => "Coastline".into(),
                "contours" => "Contours".into(),
                _ => role_name(role),
            },
            default_visible: match style.theme() {
                Some(daena_atlas::terrain::Theme::Hydrology) => {
                    matches!(role, "coastlines" | "lakes" | "rivers" | "streams")
                }
                Some(_) => role == "coastlines",
                None => {
                    matches!(role, "rivers" | "streams")
                        || (style == TerrainStyle::Relief
                            && matches!(role, "coastlines" | "lakes" | "contours"))
                }
            },
        })
        .collect();
    Some(TerrainStyleCapability {
        style_id: style_id.into(),
        max_zoom: TERRAIN_MAX_ZOOM,
        legend: style.theme().map(|t| t.legend(false)),
        monthly_legend: style.theme().and_then(|t| {
            let monthly = t.legend(true);
            (monthly != t.legend(false)).then_some(monthly)
        }),
        fixed_month: style.theme().and_then(|t| t.fixed_month()),
        terrain_only: style.theme().is_some_and(|t| t.terrain_only()),
        layers,
    })
}

pub fn capabilities_for_descriptor(descriptor: &Value, layers: &Value) -> AtlasRenderCapabilities {
    let supported = descriptor
        .get("provider")
        .and_then(|provider| provider.get("id"))
        .and_then(Value::as_str)
        == Some(PHYSICAL_PROVIDER)
        && descriptor
            .get("provider")
            .and_then(|provider| provider.get("sourceFormat"))
            .and_then(Value::as_str)
            == Some(PHYSICAL_SOURCE_FORMAT)
        && descriptor
            .get("provider")
            .and_then(|provider| provider.get("adapterVersion"))
            .and_then(Value::as_u64)
            == Some(u64::from(PHYSICAL_ADAPTER_VERSION));
    let mut choices = ATLAS_LAYER_ROLES
        .iter()
        .map(|role| AtlasLayerChoice {
            id: (*role).to_string(),
            name: role_name(role),
            role: (*role).to_string(),
            default_visible: atlas_layer_default_visible(role),
        })
        .collect::<Vec<_>>();
    if let Some(stored) = layers.get("layers").and_then(Value::as_array) {
        for layer in stored {
            let Some(id) = layer.get("id").and_then(Value::as_str) else {
                continue;
            };
            if let Some(role) = physical_layer_role(id) {
                if let Some(choice) = choices.iter_mut().find(|choice| choice.role == role) {
                    if let Some(name) = layer.get("name").and_then(Value::as_str) {
                        if role == id || (role == "coastlines" && id == "islands") {
                            choice.name = name.to_string();
                        }
                    }
                }
            }
        }
    }
    AtlasRenderCapabilities {
        supported,
        time_modes: if supported {
            vec!["physical-offset-year".into()]
        } else {
            Vec::new()
        },
        projections: if supported {
            vec!["equirectangular".into(), "web-mercator".into()]
        } else {
            Vec::new()
        },
        formats: if supported {
            vec!["png".into(), "svg".into(), "pdf".into()]
        } else {
            Vec::new()
        },
        styles: if supported {
            bundled_style_ids()
                .iter()
                .map(|id| (*id).to_string())
                .collect()
        } else {
            Vec::new()
        },
        terrain_styles: if supported {
            bundled_style_ids()
                .iter()
                .filter_map(|id| terrain_capability(id))
                .collect()
        } else {
            Vec::new()
        },
        layers: if supported { choices } else { Vec::new() },
        max_width_px: daena_atlas::request::PREVIEW_MAX_WIDTH * 4,
        max_height_px: daena_atlas::request::PREVIEW_MAX_HEIGHT * 4,
        max_pixel_count: daena_atlas::request::MAX_PIXEL_COUNT,
        supports_authored_layers: false,
        supports_semantic_layers: false,
        supports_studio: supported,
        studio_max_zoom: if supported { STUDIO_MAX_ZOOM } else { 0 },
        studio_tile_size: if supported { STUDIO_TILE_SIZE } else { 0 },
        calendar_binding: None,
        presets: Vec::new(),
    }
}

fn role_name(role: &str) -> String {
    match role {
        "ocean" => "Ocean".into(),
        "relief" => "Relief".into(),
        "ice" => "Ice".into(),
        "winds" => "Winds".into(),
        "lakes" => "Lakes".into(),
        "rivers" => "Rivers".into(),
        "coastlines" => "Islands".into(),
        "contours" => "Bathymetric contours".into(),
        "graticule" => "Graticule".into(),
        "frame" => "Frame".into(),
        "labels" => "Labels".into(),
        "tectonic-plates" => "Tectonic plates".into(),
        "tectonic-boundaries" => "Plate boundaries".into(),
        "volcanic-centers" => "Volcanic centers".into(),
        "watersheds" => "Watersheds".into(),
        "debug-residual" => "Debug residual".into(),
        "debug-erosion" => "Debug erosion".into(),
        "debug-sediment" => "Debug sediment".into(),
        "debug-runoff" => "Debug runoff".into(),
        "debug-drainage" => "Debug drainage".into(),
        "debug-sea-level" => "Debug sea level".into(),
        "debug-ice" => "Debug ice".into(),
        "debug-features" => "Debug features".into(),
        other => other.to_string(),
    }
}

pub fn validate_calendar_binding(value: &Value) -> Result<(), CoreError> {
    let binding: PhysicalCalendarBinding =
        serde_json::from_value(value.clone()).map_err(|error| {
            CoreError::Validation(format!("invalid physical calendar binding: {error}"))
        })?;
    binding.validate()
}

pub fn validate_presets(value: &Value) -> Result<(), CoreError> {
    let object = value
        .as_object()
        .ok_or_else(|| CoreError::Validation("atlasPresets must be an object".into()))?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "schemaVersion" | "presets"))
        || object.get("schemaVersion").and_then(Value::as_u64) != Some(1)
    {
        return Err(CoreError::Validation(
            "atlasPresets must contain schemaVersion 1 and presets only".into(),
        ));
    }
    let presets = object
        .get("presets")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::Validation("atlasPresets.presets must be an array".into()))?;
    if presets.len() > MAX_PRESETS {
        return Err(CoreError::Validation(
            "atlas preset count exceeds the budget of 32".into(),
        ));
    }
    let mut ids = std::collections::BTreeSet::new();
    for preset in presets {
        let object = preset
            .as_object()
            .ok_or_else(|| CoreError::Validation("atlas preset must be an object".into()))?;
        for forbidden in ["path", "destination", "jobId", "bytes", "png", "cacheKey"] {
            if object.contains_key(forbidden) {
                return Err(CoreError::Validation(
                    "atlas presets cannot store output paths or generated bytes".into(),
                ));
            }
        }
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::Validation("atlas preset id must be a UUID".into()))?;
        Uuid::parse_str(id)
            .map_err(|_| CoreError::Validation("atlas preset id must be a UUID".into()))?;
        if !ids.insert(id.to_string()) {
            return Err(CoreError::Validation(
                "atlas preset IDs must be unique".into(),
            ));
        }
        let name = object.get("name").and_then(Value::as_str).unwrap_or("");
        if name.is_empty() || name.len() > 128 {
            return Err(CoreError::Validation(
                "atlas preset name must be 1..=128 characters".into(),
            ));
        }
        let time = object
            .get("time")
            .and_then(Value::as_object)
            .ok_or_else(|| CoreError::Validation("atlas preset time is required".into()))?;
        match time.get("kind").and_then(Value::as_str) {
            Some("physical-offset-year") => {
                if time.get("offsetYears").and_then(Value::as_i64).is_none() {
                    return Err(CoreError::Validation(
                        "physical-offset-year presets require offsetYears".into(),
                    ));
                }
            }
            Some("calendar-year") => {
                if time.get("authoredYear").and_then(Value::as_i64).is_none() {
                    return Err(CoreError::Validation(
                        "calendar-year presets require authoredYear".into(),
                    ));
                }
            }
            _ => {
                return Err(CoreError::Validation(
                    "unsupported atlas preset time kind".into(),
                ));
            }
        }
        if let Some(month) = object.get("seasonMonth") {
            if !object.contains_key("layerSelectionVersion")
                || !matches!(month.as_u64(), Some(1..=12))
            {
                return Err(CoreError::Validation(
                    "terrain presets require an orbital month from 1 to 12".into(),
                ));
            }
        }
        let style = preset
            .pointer("/style/id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(version) = object.get("layerSelectionVersion") {
            if version.as_u64() != Some(u64::from(TERRAIN_SELECTION_VERSION)) {
                return Err(CoreError::Validation(
                    "unsupported atlas layer selection version".into(),
                ));
            }
            let roles: Vec<String> = serde_json::from_value(preset["activeLayerIds"].clone())
                .map_err(|_| {
                    CoreError::Validation("terrain presets require activeLayerIds".into())
                })?;
            validate_terrain_layers(style, &roles)
                .map_err(|err| CoreError::Validation(err.message))?;
        } else if daena_atlas::terrain::Theme::for_id(style).is_some_and(|t| t.terrain_only()) {
            return Err(CoreError::Validation(
                "this style requires terrain layers".into(),
            ));
        }
        if preset.pointer("/viewport/kind").and_then(Value::as_str) == Some("region") {
            use daena_atlas::projection::AtlasProjection;
            let projection = match preset
                .pointer("/viewport/projection")
                .and_then(Value::as_str)
            {
                Some("web-mercator") => AtlasProjection::WebMercator,
                Some("equirectangular") => AtlasProjection::Equirectangular,
                _ => return Err(CoreError::Validation("unknown regional projection".into())),
            };
            let extent: daena_atlas::projection::AtlasExtent =
                serde_json::from_value(preset["viewport"]["extent"].clone()).map_err(|_| {
                    CoreError::Validation("regional atlas preset requires an extent".into())
                })?;
            extent
                .validate(projection)
                .map_err(|error| CoreError::Validation(error.message))?;
        }
        let output = object
            .get("output")
            .and_then(Value::as_object)
            .ok_or_else(|| CoreError::Validation("atlas preset output is required".into()))?;
        match output.get("format").and_then(Value::as_str) {
            Some("png" | "svg" | "pdf") => {}
            _ => {
                return Err(CoreError::Validation(
                    "atlas presets support png, svg, or pdf".into(),
                ));
            }
        }
    }
    Ok(())
}

pub fn capabilities_for_map(
    project: &ProjectStore,
    map_entity_id: &str,
) -> Result<AtlasRenderCapabilities, CoreError> {
    let fields = project.list_fields(map_entity_id.to_string())?;
    let descriptor = field_value(&fields, "map")
        .ok_or_else(|| CoreError::Validation("maps:map descriptor is missing".into()))?;
    let layers = field_value(&fields, "layers")
        .unwrap_or_else(|| serde_json::json!({"schemaVersion": 1, "layers": []}));
    let mut capabilities = capabilities_for_descriptor(&descriptor, &layers);
    if !capabilities.supported {
        return Ok(capabilities);
    }
    capabilities.supports_authored_layers = true;
    capabilities.supports_semantic_layers = true;
    if let Some(binding_value) = field_value(&fields, PHYSICAL_CALENDAR_BINDING_KEY) {
        if let Ok(binding) = serde_json::from_value::<PhysicalCalendarBinding>(binding_value) {
            if binding.validate().is_ok() {
                capabilities.calendar_binding = Some(binding);
                capabilities.time_modes.push("calendar-year".into());
            }
        }
    }
    if let Some(presets_value) = field_value(&fields, ATLAS_PRESETS_KEY) {
        if let Some(presets) = presets_value.get("presets").and_then(Value::as_array) {
            for preset in presets {
                if let (Some(id), Some(name)) = (
                    preset.get("id").and_then(Value::as_str),
                    preset.get("name").and_then(Value::as_str),
                ) {
                    capabilities.presets.push(AtlasPresetSummary {
                        id: id.to_string(),
                        name: name.to_string(),
                    });
                }
            }
        }
    }
    if let Some(stored) = layers.get("layers").and_then(Value::as_array) {
        for layer in stored {
            let Some(id) = layer.get("id").and_then(Value::as_str) else {
                continue;
            };
            if super::physical::is_reserved_layer_id(id) || physical_layer_role(id).is_some() {
                continue;
            }
            let kind = layer
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("vector");
            capabilities.layers.push(AtlasLayerChoice {
                id: id.to_string(),
                name: layer
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_string(),
                role: kind.to_string(),
                default_visible: layer
                    .get("defaultVisible")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            });
        }
    }
    Ok(capabilities)
}

fn field_value(fields: &[crate::FieldValue], key: &str) -> Option<Value> {
    fields
        .iter()
        .find(|field| field.namespace == super::MAP_NAMESPACE && field.key == key)
        .map(|field| field.value.clone())
}

pub fn capture_snapshot(
    project: &ProjectStore,
    map_entity_id: &str,
    mut request: AtlasRenderRequest,
) -> Result<AtlasRenderSnapshot, CoreError> {
    let fields = project.list_fields(map_entity_id.to_string())?;
    let descriptor_value = field_value(&fields, "map")
        .ok_or_else(|| CoreError::Validation("maps:map descriptor is missing".into()))?;
    let layers_value = field_value(&fields, "layers")
        .unwrap_or_else(|| serde_json::json!({"schemaVersion": 1, "layers": []}));
    let capabilities = capabilities_for_descriptor(&descriptor_value, &layers_value);
    if !capabilities.supported {
        return Err(CoreError::Validation(format!(
            "{CODE_PROVIDER_UNSUPPORTED}: map provider does not support atlas rendering"
        )));
    }
    let mut diagnostics = Vec::new();
    let mut binding_revision = None;
    if request.time_kind == "calendar-year" {
        let Some(authored_year) = request.authored_year else {
            return Err(CoreError::Validation(
                "calendar-year renders require authoredYear".into(),
            ));
        };
        let binding_field = fields.iter().find(|field| {
            field.namespace == super::MAP_NAMESPACE && field.key == PHYSICAL_CALENDAR_BINDING_KEY
        });
        let Some(binding_field) = binding_field else {
            return Err(CoreError::Validation(
                "calendar-year renders require physicalCalendarBinding".into(),
            ));
        };
        let binding: PhysicalCalendarBinding = serde_json::from_value(binding_field.value.clone())?;
        request.offset_years = physical_offset_for_authored_year(authored_year, &binding)?;
        binding_revision = Some(binding_field.revision.clone());
        request.binding_revision = binding_revision.clone();
    }
    let mut request = request
        .normalize()
        .map_err(|error| CoreError::Validation(format!("{}: {}", error.code, error.message)))?;
    let known_ids = capabilities_for_map(project, map_entity_id)?
        .layers
        .into_iter()
        .map(|layer| layer.id)
        .collect::<std::collections::BTreeSet<_>>();
    for id in &request.active_layer_ids {
        if request.schema_version == TERRAIN_SELECTION_VERSION
            && TERRAIN_LAYER_ROLES.contains(&id.as_str())
        {
            continue;
        }
        if !known_ids.contains(id) {
            diagnostics.push(format!("missing layer {id}"));
        }
    }
    let descriptor: MapDescriptor = serde_json::from_value(descriptor_value.clone())?;
    let source_id = descriptor
        .source_asset_id
        .clone()
        .ok_or_else(|| CoreError::Validation("maps: sourceAssetId is missing".into()))?;
    let generation = descriptor_value
        .get("generation")
        .cloned()
        .ok_or_else(|| CoreError::Validation("maps: physical generation is missing".into()))?;
    let source_bytes = project.asset_bytes(source_id)?;
    let validated = super::physical::validate_source(&source_bytes, &generation)?;
    let forcing = forcing_from_generation(&generation)?;
    let source_sha256 = {
        use sha2::{Digest, Sha256};
        format!("sha256:{:x}", Sha256::digest(&source_bytes))
    };
    let (mut overlays, overlay_error) = collect_overlays(
        project,
        &descriptor,
        &layers_value,
        &fields,
        &request,
        &mut diagnostics,
    );
    if request.uses_terrain() && request.layer_enabled("labels") {
        // Capture names with the same generation as authored geometry.
        for pin in project.map_location_projection(map_entity_id.to_owned())? {
            if let Some(label) = map_label(&pin, &request) {
                if overlays.len() >= MAX_OVERLAY_FEATURES {
                    return Err(CoreError::Validation(
                        "Atlas label and overlay limit exceeded".into(),
                    ));
                }
                overlays.push(label);
            }
        }
    }
    let constraints = collect_constraints(project, &descriptor, &mut diagnostics)?;
    request.constraints = constraints.clone();
    Ok(AtlasRenderSnapshot {
        estimate: request.estimate(),
        request,
        identity: validated.identity,
        source_bytes,
        source_sha256,
        forcing,
        content_generation: project.content_generation()?,
        database_epoch: project.database_epoch().to_string(),
        map_entity_id: map_entity_id.to_string(),
        overlays,
        overlay_error,
        constraints,
        diagnostics,
        binding_revision,
    })
}

pub fn capture_studio_session(
    project: &ProjectStore,
    request: AtlasStudioSessionRequestV1,
) -> Result<AtlasStudioCapture, CoreError> {
    let capabilities = capabilities_for_map(project, &request.map_entity_id)?;
    if !capabilities.supported || !capabilities.supports_studio {
        return Err(CoreError::Validation(format!(
            "{CODE_STUDIO_UNSUPPORTED}: map provider does not support atlas studio"
        )));
    }
    let session = request.normalize()?;
    let render = session.as_render_request()?;
    let snapshot = capture_snapshot(project, &session.map_entity_id, render)?;
    let mut session = session;
    session.offset_years = snapshot.request.offset_years;
    session.authored_year = snapshot.request.authored_year;
    session.time_kind = snapshot.request.time_kind.clone();
    let scene = session.scene_request();
    Ok(AtlasStudioCapture {
        session,
        scene,
        snapshot,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasCacheRegenScope {
    World,
    Epoch,
    Visible,
    Feature,
}

impl AtlasCacheRegenScope {
    pub fn parse(value: &str) -> Result<Self, CoreError> {
        match value {
            "world" | "" => Ok(Self::World),
            "epoch" => Ok(Self::Epoch),
            "visible" => Ok(Self::Visible),
            "feature" => Ok(Self::Feature),
            other => Err(CoreError::Validation(format!(
                "atlas.studio.request.invalid: unsupported atlas cache regen scope {other}"
            ))),
        }
    }
}

pub fn regenerate_atlas_cache(
    project: &ProjectStore,
) -> Result<AtlasCacheRegenerateResult, CoreError> {
    regenerate_atlas_cache_scoped(project, AtlasCacheRegenScope::World)
}

pub fn regenerate_atlas_cache_scoped(
    project: &ProjectStore,
    scope: AtlasCacheRegenScope,
) -> Result<AtlasCacheRegenerateResult, CoreError> {
    if matches!(scope, AtlasCacheRegenScope::Visible) {
        return Ok(AtlasCacheRegenerateResult { deleted_entries: 0 });
    }
    if matches!(
        scope,
        AtlasCacheRegenScope::Epoch | AtlasCacheRegenScope::Feature
    ) {
        let root = project.info().ok_or(CoreError::ProjectNotOpen)?.root;
        let cache_dir = atlas_cache_dir(Path::new(&root));
        if !cache_dir.exists() {
            return Ok(AtlasCacheRegenerateResult { deleted_entries: 0 });
        }
        let cache = daena_atlas::cache::AtlasDiskCache::open(&cache_dir)
            .map_err(|error| CoreError::Validation(format!("{}: {}", error.code, error.message)))?;
        let kinds = if matches!(scope, AtlasCacheRegenScope::Feature) {
            vec![daena_atlas::cache::KIND_DRAINAGE]
        } else {
            vec![
                daena_atlas::cache::KIND_DRAINAGE,
                daena_atlas::cache::KIND_ARTIFACT,
            ]
        };
        let deleted = cache
            .delete_kinds(&kinds)
            .map_err(|error| CoreError::Validation(format!("{}: {}", error.code, error.message)))?;
        return Ok(AtlasCacheRegenerateResult {
            deleted_entries: deleted,
        });
    }
    let root = project.info().ok_or(CoreError::ProjectNotOpen)?.root;
    let cache = atlas_cache_dir(Path::new(&root));
    if !cache.exists() {
        return Ok(AtlasCacheRegenerateResult { deleted_entries: 0 });
    }
    let meta = fs::symlink_metadata(&cache).map_err(|source| CoreError::Io {
        operation: "atlas cache regenerate",
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::Validation(
            "atlas.studio.request.invalid: atlas cache root must not be a symlink".into(),
        ));
    }
    if !meta.is_dir() {
        return Err(CoreError::Validation(
            "atlas.studio.request.invalid: atlas cache root must be a directory".into(),
        ));
    }
    let expected = atlas_cache_dir(Path::new(&root));
    if cache != expected {
        return Err(CoreError::Validation(
            "atlas.studio.request.invalid: refused to regenerate a foreign cache".into(),
        ));
    }
    let mut deleted = 0_u32;
    for entry in fs::read_dir(&cache).map_err(|source| CoreError::Io {
        operation: "atlas cache regenerate",
        source,
    })? {
        let entry = entry.map_err(|source| CoreError::Io {
            operation: "atlas cache regenerate",
            source,
        })?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|source| CoreError::Io {
            operation: "atlas cache regenerate",
            source,
        })?;
        if meta.file_type().is_symlink() {
            return Err(CoreError::Validation(
                "atlas.studio.request.invalid: atlas cache refused a symlink".into(),
            ));
        }
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !is_atlas_cache_entry_name(&name) {
            continue;
        }
        fs::remove_file(&path).map_err(|source| CoreError::Io {
            operation: "atlas cache regenerate",
            source,
        })?;
        deleted = deleted.saturating_add(1);
    }
    Ok(AtlasCacheRegenerateResult {
        deleted_entries: deleted,
    })
}

fn is_atlas_cache_entry_name(name: &str) -> bool {
    name == "index.json"
        || name == "index.json.part"
        || name.ends_with(".bin")
        || name.ends_with(".bin.part")
        || name.ends_with(".json.part")
}

fn collect_constraints(
    project: &ProjectStore,
    descriptor: &MapDescriptor,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<AtlasConstraint>, CoreError> {
    let mut constraints = Vec::new();
    let Some(authored_id) = descriptor.authored_source_asset_id.as_deref() else {
        return Ok(constraints);
    };
    let Ok(bytes) = project.asset_bytes(authored_id.to_string()) else {
        return Ok(constraints);
    };
    let Ok(collection) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(constraints);
    };
    let Some(features) = collection.get("features").and_then(Value::as_array) else {
        return Ok(constraints);
    };
    for feature in features {
        let Some(kind) = feature
            .pointer("/properties/daena/constraintKind")
            .and_then(Value::as_str)
        else {
            continue;
        };
        let Ok(kind) = AtlasConstraintKind::parse(kind) else {
            diagnostics.push(format!("unsupported atlas constraint kind {kind}"));
            continue;
        };
        let mut path = Vec::new();
        collect_coordinates(feature.get("geometry"), &mut path);
        if path.is_empty() {
            continue;
        }
        let id = constraint_feature_id(feature, kind, &path);
        if path.len() > daena_atlas::constraint::MAX_CONSTRAINT_PATH {
            diagnostics.push(format!("atlas constraint {id} path exceeded budget"));
            continue;
        }
        let geometry_type = feature
            .pointer("/geometry/type")
            .and_then(Value::as_str)
            .unwrap_or("");
        constraints.push(AtlasConstraint {
            id,
            kind,
            path,
            closed: matches!(geometry_type, "Polygon" | "MultiPolygon"),
            revision: constraint_revision(feature),
        });
        if constraints.len() >= MAX_CONSTRAINTS {
            diagnostics.push("authored constraint count exceeded the snapshot budget".into());
            break;
        }
    }
    Ok(constraints)
}

fn constraint_feature_id(feature: &Value, kind: AtlasConstraintKind, path: &[[i32; 2]]) -> String {
    feature
        .get("id")
        .and_then(Value::as_str)
        .or_else(|| feature.pointer("/properties/id").and_then(Value::as_str))
        .or_else(|| {
            feature
                .pointer("/properties/daena/id")
                .and_then(Value::as_str)
        })
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            let mut hasher = Sha256::new();
            hasher.update(kind.as_str().as_bytes());
            hasher.update([u8::from(
                feature
                    .pointer("/geometry/type")
                    .and_then(Value::as_str)
                    .is_some_and(|geometry| matches!(geometry, "Polygon" | "MultiPolygon")),
            )]);
            hasher.update((path.len() as u32).to_le_bytes());
            for point in path {
                hasher.update(point[0].to_le_bytes());
                hasher.update(point[1].to_le_bytes());
            }
            let digest = hasher.finalize();
            format!(
                "constraint-{}-{:02x}{:02x}{:02x}{:02x}",
                kind.as_str(),
                digest[0],
                digest[1],
                digest[2],
                digest[3]
            )
        })
}

fn constraint_revision(feature: &Value) -> Option<String> {
    feature
        .pointer("/properties/daena/revision")
        .or_else(|| feature.pointer("/properties/revision"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn collect_overlays(
    project: &ProjectStore,
    descriptor: &MapDescriptor,
    layers_value: &Value,
    fields: &[crate::FieldValue],
    request: &AtlasRenderRequest,
    diagnostics: &mut Vec<String>,
) -> (Vec<AuthoredFeature>, Option<AtlasError>) {
    let mut overlays = Vec::new();
    let mut error = None;
    if let Some(authored_id) = descriptor.authored_source_asset_id.as_deref() {
        let result = match project.asset_bytes(authored_id.to_string()) {
            Ok(bytes) => parse_geojson_overlays(&bytes, layers_value, request, &mut overlays),
            Err(_) => Err(AtlasError::new(
                daena_atlas::CODE_SOURCE_INVALID,
                "authored source asset is missing",
            )),
        };
        if let Err(issue) = result {
            diagnostics.push(issue.message.clone());
            if request
                .active_layer_ids
                .iter()
                .any(|id| !TERRAIN_LAYER_ROLES.contains(&id.as_str()))
            {
                error = Some(issue);
            }
        }
    }
    if let Some(locations) = field_value(fields, "locations") {
        collect_semantic_overlays(
            &locations,
            layers_value,
            request,
            &mut overlays,
            diagnostics,
        );
    }
    if overlays.len() > MAX_OVERLAY_FEATURES {
        overlays.truncate(MAX_OVERLAY_FEATURES);
        let issue = AtlasError::limit(format!(
            "Selected overlays exceed the snapshot limit of {MAX_OVERLAY_FEATURES} parts"
        ));
        diagnostics.push(issue.message.clone());
        error = Some(issue);
    }
    (overlays, error)
}

fn parse_geojson_overlays(
    bytes: &[u8],
    layers_value: &Value,
    request: &AtlasRenderRequest,
    overlays: &mut Vec<AuthoredFeature>,
) -> Result<(), AtlasError> {
    let collection = serde_json::from_slice::<Value>(bytes).map_err(|_| {
        AtlasError::new(
            daena_atlas::CODE_SOURCE_INVALID,
            "authored source is not valid JSON",
        )
    })?;
    let features = collection
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            AtlasError::new(
                daena_atlas::CODE_SOURCE_INVALID,
                "authored source has no feature collection",
            )
        })?;
    // Keep one extra part so the caller can distinguish an exact fit from overflow.
    let limit = MAX_OVERLAY_FEATURES + 1;
    'features: for feature in features {
        let layer_id = feature
            .pointer("/properties/daena/layerId")
            .or_else(|| feature.pointer("/properties/daenaLayerId"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if feature
            .pointer("/properties/daena/constraintKind")
            .and_then(Value::as_str)
            .is_some()
        {
            continue;
        }
        if layer_id.is_empty() || !request.layer_enabled(&layer_id) {
            continue;
        }
        let id = feature
            .get("id")
            .and_then(|value| value.as_str().map(ToOwned::to_owned))
            .or_else(|| {
                feature
                    .pointer("/properties/id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| format!("feature-{}", overlays.len()));
        let label = feature
            .pointer("/properties/daena/name")
            .or_else(|| feature.pointer("/properties/name"))
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let geometry = &feature["geometry"];
        let kind = geometry["type"].as_str().unwrap_or_default();
        let closed = matches!(kind, "Polygon" | "MultiPolygon");
        let mut add = |path: Vec<[i32; 2]>, paint| {
            if !path.is_empty() {
                overlays.push(AuthoredFeature {
                    id: id.clone(),
                    layer_id: layer_id.clone(),
                    kind: "vector".into(),
                    label: label.clone(),
                    path,
                    fill: overlay_fill(layers_value, &layer_id, feature),
                    closed,
                    paint,
                });
            }
            overlays.len() >= limit
        };
        if request.uses_terrain() {
            let paint = authored_paint(layers_value, &layer_id, feature);
            let coords = &geometry["coordinates"];
            let parts = if matches!(kind, "MultiPolygon" | "MultiLineString" | "MultiPoint") {
                coords.as_array().map(Vec::as_slice).unwrap_or_default()
            } else {
                std::slice::from_ref(coords)
            };
            for part in parts {
                let mut paint = paint.clone();
                let path = if closed {
                    let Some(rings) = part.as_array() else {
                        continue;
                    };
                    let Some(outer) = rings.first() else { continue };
                    paint.holes = rings.iter().skip(1).map(positions).collect();
                    positions(outer)
                } else if matches!(kind, "Point" | "MultiPoint") {
                    let mut path = Vec::new();
                    push_position(Some(part), &mut path);
                    path
                } else {
                    positions(part)
                };
                if add(path, Some(paint)) {
                    break 'features;
                }
            }
        } else {
            let mut path = Vec::new();
            collect_coordinates(Some(geometry), &mut path);
            if add(path, None) {
                break;
            }
        }
    }
    if request.uses_terrain() {
        // Paint the top of Studio's layer book last. Keep source order within a layer.
        let layers = layers_value["layers"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        overlays.sort_by_cached_key(|f| {
            let order = layers
                .iter()
                .find(|layer| layer["id"] == f.layer_id)
                .and_then(|layer| layer["order"].as_i64())
                .unwrap_or_default();
            (order, std::cmp::Reverse(f.layer_id.clone()))
        });
    }
    Ok(())
}

fn positions(value: &Value) -> Vec<[i32; 2]> {
    let mut path = Vec::new();
    if let Some(coords) = value.as_array() {
        for position in coords {
            push_position(Some(position), &mut path);
        }
    }
    path
}

fn authored_paint(layers: &Value, id: &str, feature: &Value) -> AuthoredPaint {
    let layer = layers["layers"]
        .as_array()
        .and_then(|items| items.iter().find(|layer| layer["id"] == id))
        .unwrap_or(&Value::Null);
    let property = |key: &str| {
        feature["properties"]["daena"]["style"]
            .get(key)
            .unwrap_or(&layer["style"][key])
    };
    let alpha = |opacity: f64| (opacity.clamp(0., 1.) * 255.).round() as u8;
    AuthoredPaint {
        stroke: property("stroke")
            .as_str()
            .and_then(parse_hex_rgb)
            .unwrap_or([94, 72, 147]),
        stroke_width_milli: (property("strokeWidth").as_f64().unwrap_or(1.5) * 1000.).round()
            as u32,
        stroke_alpha: alpha(property("strokeOpacity").as_f64().unwrap_or(1.)),
        fill_alpha: alpha(
            layer["opacity"].as_f64().unwrap_or(1.)
                * property("fillOpacity").as_f64().unwrap_or(0.35),
        ),
        holes: Vec::new(),
    }
}

fn map_label(pin: &Value, request: &AtlasRenderRequest) -> Option<AuthoredFeature> {
    if !daena_atlas::studio::lore_bindable_feature_kind(pin["featureKind"].as_str()?) {
        return None;
    }
    if let Some(year) = request
        .authored_year
        .filter(|_| request.time_kind == "calendar-year")
    {
        // map_location_projection stores each calendar date as JSON text.
        // Decode only the two dates for this pin, preserving structured inputs.
        let date = |path: &str| -> Option<Value> {
            let v = pin.pointer(path)?;
            match v.as_str() {
                Some(s) => serde_json::from_str(s).ok(),
                None => Some(v.clone()),
            }
        };
        if !year_in_interval(
            year,
            date("/validity/from").as_ref(),
            date("/validity/to").as_ref(),
            true,
        ) {
            return None;
        }
    }
    let anchor = pin
        .pointer("/anchor/fallbackPoint")
        .filter(|v| v.is_array())
        .unwrap_or(&pin["bounds"]);
    let x = anchor[0].as_f64()?;
    let y = anchor[1].as_f64()?;
    if !(0.0..=1.).contains(&x) || !(0.0..=1.).contains(&y) {
        return None;
    }
    let text = pin["label"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| pin["role"].as_str())?;
    Some(AuthoredFeature {
        id: pin["featureId"].as_str()?.to_owned(),
        kind: "map-label".into(),
        layer_id: "labels".into(),
        label: Some(text.to_owned()),
        path: vec![[
            ((x - 0.5) * 360e6).round() as i32,
            ((0.5 - y) * 180e6).round() as i32,
        ]],
        closed: false,
        fill: None,
        paint: None,
    })
}

fn collect_semantic_overlays(
    locations: &Value,
    layers_value: &Value,
    request: &AtlasRenderRequest,
    overlays: &mut Vec<AuthoredFeature>,
    diagnostics: &mut Vec<String>,
) {
    let Some(items) = locations.get("locations").and_then(Value::as_array) else {
        return;
    };
    let semantic_layers = layers_value
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let has_year_zero = request.time_kind != "calendar-year" || request.authored_year.is_some();
    let authored_year = request.authored_year.unwrap_or(0);
    for location in items {
        let Some(id) = location.get("id").and_then(Value::as_str) else {
            continue;
        };
        let role = location.get("role").and_then(Value::as_str).unwrap_or("");
        let matching_layer = semantic_layers.iter().find(|layer| {
            layer.get("kind").and_then(Value::as_str) == Some("semantic")
                && layer
                    .pointer("/selector/roles")
                    .and_then(Value::as_array)
                    .is_some_and(|roles| roles.iter().any(|value| value.as_str() == Some(role)))
        });
        let Some(layer) = matching_layer else {
            diagnostics.push(format!("unresolved semantic location {id}"));
            continue;
        };
        let layer_id = layer.get("id").and_then(Value::as_str).unwrap_or(id);
        if !request.layer_enabled(layer_id) {
            continue;
        }
        if request.time_kind == "calendar-year" {
            let from = location.pointer("/validity/from");
            let to = location.pointer("/validity/to");
            if !year_in_interval(authored_year, from, to, has_year_zero) {
                diagnostics.push(format!("filtered time content {id}"));
                continue;
            }
        }
        let Some(point) = location.pointer("/anchor/point").and_then(Value::as_array) else {
            diagnostics.push(format!("unresolved anchor {id}"));
            continue;
        };
        if point.len() != 2 {
            continue;
        }
        let Some(x) = point[0].as_f64() else { continue };
        let Some(y) = point[1].as_f64() else { continue };
        let lon = ((x * 360.0) - 180.0) * 1_000_000.0;
        let lat = (90.0 - (y * 180.0)) * 1_000_000.0;
        overlays.push(AuthoredFeature {
            paint: None,
            id: id.to_string(),
            layer_id: layer_id.to_string(),
            kind: "semantic".into(),
            label: location
                .get("label")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            path: vec![[lon as i32, lat as i32]],
            fill: None,
            closed: false,
        });
    }
}

fn overlay_fill(layers_value: &Value, layer_id: &str, feature: &Value) -> Option<[u8; 3]> {
    if let Some(rgb) = feature
        .pointer("/properties/daena/style/fill")
        .and_then(Value::as_str)
        .and_then(parse_hex_rgb)
    {
        return Some(rgb);
    }
    layers_value
        .get("layers")
        .and_then(Value::as_array)?
        .iter()
        .find(|layer| layer.get("id").and_then(Value::as_str) == Some(layer_id))
        .and_then(|layer| layer.pointer("/style/fill").and_then(Value::as_str))
        .and_then(parse_hex_rgb)
}

fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([
        ((n >> 16) & 0xff) as u8,
        ((n >> 8) & 0xff) as u8,
        (n & 0xff) as u8,
    ])
}

fn collect_coordinates(geometry: Option<&Value>, path: &mut Vec<[i32; 2]>) {
    let Some(geometry) = geometry else {
        return;
    };
    match geometry.get("type").and_then(Value::as_str) {
        Some("Point") => push_position(geometry.get("coordinates"), path),
        Some("LineString") => {
            if let Some(coords) = geometry.get("coordinates").and_then(Value::as_array) {
                for position in coords {
                    push_position(Some(position), path);
                }
            }
        }
        Some("Polygon") => {
            if let Some(rings) = geometry.get("coordinates").and_then(Value::as_array) {
                if let Some(ring) = rings.first().and_then(Value::as_array) {
                    for position in ring {
                        push_position(Some(position), path);
                    }
                }
            }
        }
        Some("MultiPolygon") => {
            if let Some(polygons) = geometry.get("coordinates").and_then(Value::as_array) {
                if let Some(ring) = polygons
                    .first()
                    .and_then(Value::as_array)
                    .and_then(|rings| rings.first())
                    .and_then(Value::as_array)
                {
                    for position in ring {
                        push_position(Some(position), path);
                    }
                }
            }
        }
        Some("MultiLineString" | "GeometryCollection") => {
            if let Some(geometries) = geometry.get("geometries").and_then(Value::as_array) {
                for child in geometries {
                    collect_coordinates(Some(child), path);
                }
            }
            if let Some(coords) = geometry.get("coordinates").and_then(Value::as_array) {
                for item in coords {
                    if item
                        .as_array()
                        .and_then(|values| values.first())
                        .and_then(Value::as_f64)
                        .is_some()
                    {
                        push_position(Some(item), path);
                    } else if let Some(nested) = item.as_array() {
                        for position in nested {
                            push_position(Some(position), path);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn push_position(value: Option<&Value>, path: &mut Vec<[i32; 2]>) {
    let Some(values) = value.and_then(Value::as_array) else {
        return;
    };
    if values.len() < 2 {
        return;
    }
    let Some(lon) = values[0].as_f64() else {
        return;
    };
    let Some(lat) = values[1].as_f64() else {
        return;
    };
    path.push([(lon * 1_000_000.0) as i32, (lat * 1_000_000.0) as i32]);
}

fn forcing_from_generation(generation: &Value) -> Result<HistoricalForcingParameters, CoreError> {
    let settings = generation
        .get("settings")
        .cloned()
        .ok_or_else(|| CoreError::Validation("physical generation settings are missing".into()))?;
    match serde_json::from_value::<MapGenerationSettings>(settings)? {
        MapGenerationSettings::Physical(physical) => forcing_params(&physical.historical_forcing),
        MapGenerationSettings::Vector(_) => Err(CoreError::Validation(format!(
            "{CODE_PROVIDER_UNSUPPORTED}: map provider does not support atlas rendering"
        ))),
    }
}

fn forcing_params(
    settings: &HistoricalForcingSettings,
) -> Result<HistoricalForcingParameters, CoreError> {
    if settings.components.len() != FORCING_COMPONENT_COUNT {
        return Err(CoreError::Validation(
            "historicalForcing.components must contain three independent terms".into(),
        ));
    }
    Ok(HistoricalForcingParameters {
        version: settings.version,
        components: [
            component(&settings.components[0]),
            component(&settings.components[1]),
            component(&settings.components[2]),
        ],
        sensitivity_ppm: settings.sensitivity_ppm,
        land_ice_amplitude_ppm: settings.land_ice_amplitude_ppm,
        ice_response_years: settings.ice_response_years,
        ice_midpoint_centi_c: settings.ice_midpoint_centi_c,
        ice_transition_width_centi_c: settings.ice_transition_width_centi_c,
        thermal_expansion_ppm_per_degree_c: settings.thermal_expansion_ppm_per_degree_c,
    })
}

fn component(value: &super::HistoricalForcingComponentSettings) -> ForcingComponent {
    ForcingComponent {
        amplitude_centi_c: value.amplitude_centi_c,
        period_years: value.period_years,
        phase_offset_years: value.phase_offset_years,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_imagery_uses_layer_order_and_per_feature_paint() {
        use serde_json::json;
        let mut request = AtlasRenderRequest::spike_png(256, 128).unwrap();
        request.schema_version = TERRAIN_SELECTION_VERSION;
        request.projection = daena_atlas::projection::AtlasProjection::WebMercator;
        request.style_id = daena_atlas::style::IMAGERY_STYLE_ID.into();
        request.active_layer_ids = vec!["bottom".into(), "top".into()];
        let layers = json!({"layers":[
            {"id":"top","order":15,"opacity":0.5,"style":{"fill":"#112233","stroke":"#123456"}},
            {"id":"bottom","order":1,"style":{"fill":"#abcdef"}}
        ]});
        let polygon = |id: &str, layer: &str| {
            json!({
                "id":id, "properties":{"daena":{"layerId":layer,"style":{"fillOpacity":0.5}}},
                "geometry":{"type":"Polygon","coordinates":[
                    [[0,0],[5,0],[5,5],[0,5],[0,0]], [[1,1],[1,2],[2,2],[2,1],[1,1]]
                ]}
            })
        };
        let mut first = polygon("a", "top");
        first["properties"]["daena"]["style"]["fill"] = json!("#ff0080");
        let bytes = serde_json::to_vec(
            &json!({"features":[first, polygon("b","bottom"), polygon("c","top")]}),
        )
        .unwrap();
        let mut overlays = vec![];
        parse_geojson_overlays(&bytes, &layers, &request, &mut overlays).unwrap();
        assert_eq!(
            overlays.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            ["b", "a", "c"]
        );
        assert_eq!(overlays[1].fill, Some([255, 0, 128]));
        assert_eq!(overlays[2].fill, Some([17, 34, 51]));
        let paint = overlays[1].paint.as_ref().unwrap();
        assert_eq!(paint.stroke, [18, 52, 86]);
        assert_eq!(paint.fill_alpha, 64);
        assert_eq!(paint.holes.len(), 1);
    }

    #[test]
    fn cartography_pins_and_multipart_overlays_keep_identity_on_world_prints() {
        use serde_json::json;
        let mut r = AtlasRenderRequest::spike_png(512, 256).unwrap();
        r.schema_version = TERRAIN_SELECTION_VERSION;
        r.active_layer_ids = vec!["places".into(), "labels".into()];
        let pin = json!({"featureId":"river:c7","featureKind":"physical-river","anchor":{"fallbackPoint":[0.25,0.25]},"label":"North Fork"});
        let label = map_label(&pin, &r).unwrap();
        assert_eq!(label.path, vec![[-90_000_000, 45_000_000]]);
        assert_eq!(label.id, "river:c7");
        let mut pin = pin;
        pin["validity"] = json!({"from":json!({"era":"BCE","year":12}).to_string(),"to":json!({"year":7}).to_string()});
        r.time_kind = "calendar-year".into();
        for (year, visible) in [(-13, false), (-12, true), (7, true), (8, false)] {
            r.authored_year = Some(year);
            assert_eq!(map_label(&pin, &r).is_some(), visible);
        }
        let bytes=serde_json::to_vec(&json!({"features":[
          {"id":"a","properties":{"daena":{"layerId":"places","name":"Sites"}},"geometry":{"type":"MultiPoint","coordinates":[[0,1],[2,3]]}},
          {"id":"b","properties":{"daena":{"layerId":"places"}},"geometry":{"type":"MultiLineString","coordinates":[[[1,2],[3,4]],[[5,6],[7,8]]]}}
        ]})).unwrap();
        let mut overlays = vec![];
        parse_geojson_overlays(&bytes, &json!({"layers":[]}), &r, &mut overlays).unwrap();
        assert_eq!(
            overlays
                .iter()
                .map(|f| (f.id.as_str(), f.path.len()))
                .collect::<Vec<_>>(),
            [("a", 1), ("a", 1), ("b", 2), ("b", 2)]
        );
        assert!(overlays.iter().all(|f| !f.closed && f.paint.is_some()));
    }

    #[test]
    fn atlas_cache_lives_under_disposable_daena_cache() {
        let root = std::path::Path::new("/tmp/example-project");
        assert_eq!(
            atlas_cache_dir(root),
            std::path::Path::new("/tmp/example-project/.daena/cache/atlas")
        );
        assert!(ATLAS_CACHE_RELATIVE.starts_with(".daena/cache/"));
    }

    #[test]
    fn feature_regen_drops_drainage_and_keeps_residual_and_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-feature-regen-{}",
            uuid::Uuid::new_v4()
        ));
        let store = ProjectStore::open_directory(&root).unwrap();
        let cache_dir = atlas_cache_dir(&root);
        let cache = daena_atlas::cache::AtlasDiskCache::open(&cache_dir)
            .unwrap()
            .with_limits(10_000, 1_000, 8);
        let residual = daena_atlas::cache::cache_key(&[b"residual"]);
        let drainage = daena_atlas::cache::cache_key(&[b"drainage"]);
        let artifact = daena_atlas::cache::cache_key(&[b"artifact"]);
        cache
            .put(daena_atlas::cache::KIND_RESIDUAL, &residual, &[1; 32])
            .unwrap();
        cache
            .put(daena_atlas::cache::KIND_DRAINAGE, &drainage, &[2; 32])
            .unwrap();
        cache
            .put(daena_atlas::cache::KIND_ARTIFACT, &artifact, &[3; 32])
            .unwrap();
        let feature = regenerate_atlas_cache_scoped(&store, AtlasCacheRegenScope::Feature).unwrap();
        assert_eq!(feature.deleted_entries, 1);
        match cache.get(daena_atlas::cache::KIND_RESIDUAL, &residual) {
            daena_atlas::cache::CacheLookupResult::Hit(_) => {}
            daena_atlas::cache::CacheLookupResult::Miss => {
                panic!("residual must survive feature regen")
            }
        }
        match cache.get(daena_atlas::cache::KIND_ARTIFACT, &artifact) {
            daena_atlas::cache::CacheLookupResult::Hit(_) => {}
            daena_atlas::cache::CacheLookupResult::Miss => {
                panic!("artifact must survive feature regen")
            }
        }
        match cache.get(daena_atlas::cache::KIND_DRAINAGE, &drainage) {
            daena_atlas::cache::CacheLookupResult::Miss => {}
            daena_atlas::cache::CacheLookupResult::Hit(_) => {
                panic!("drainage must drop on feature regen")
            }
        }
        cache
            .put(daena_atlas::cache::KIND_DRAINAGE, &drainage, &[2; 32])
            .unwrap();
        let epoch = regenerate_atlas_cache_scoped(&store, AtlasCacheRegenScope::Epoch).unwrap();
        assert_eq!(epoch.deleted_entries, 2);
        match cache.get(daena_atlas::cache::KIND_RESIDUAL, &residual) {
            daena_atlas::cache::CacheLookupResult::Hit(_) => {}
            daena_atlas::cache::CacheLookupResult::Miss => {
                panic!("residual must survive epoch regen")
            }
        }
        match cache.get(daena_atlas::cache::KIND_ARTIFACT, &artifact) {
            daena_atlas::cache::CacheLookupResult::Miss => {}
            daena_atlas::cache::CacheLookupResult::Hit(_) => {
                panic!("artifact must drop on epoch regen")
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unsupported_providers_are_reported_not_inferred_from_names() {
        let unsupported_adapter = super::PHYSICAL_ADAPTER_VERSION.wrapping_add(1);
        let descriptor = serde_json::json!({
            "schemaVersion": 1,
            "provider": {"id": "daena-openlayers", "adapterVersion": unsupported_adapter, "sourceFormat": "daena-geojson"}
        });
        let capabilities =
            capabilities_for_descriptor(&descriptor, &serde_json::json!({"layers": []}));
        assert!(!capabilities.supported);
        assert!(capabilities.formats.is_empty());
        let physical = serde_json::json!({
            "schemaVersion": 1,
            "provider": {
                "id": "daena-physical",
                "adapterVersion": super::PHYSICAL_ADAPTER_VERSION,
                "sourceFormat": super::PHYSICAL_SOURCE_FORMAT
            }
        });
        let supported = capabilities_for_descriptor(&physical, &serde_json::json!({"layers": []}));
        assert!(supported.supported);
        assert_eq!(supported.formats, vec!["png", "svg", "pdf"]);
        assert!(supported.styles.contains(&"daena-atlas-relief".into()));
        assert!(supported.styles.contains(&"daena-atlas-political".into()));
        assert!(supported.styles.contains(&"daena-atlas-biome".into()));
        assert!(supported.styles.contains(&"daena-atlas-temperature".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-temperature-nh-summer".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-temperature-nh-winter".into()));
        assert!(supported.styles.contains(&"daena-atlas-freeze".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-precipitation".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-precipitation-nh-summer".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-precipitation-nh-winter".into()));
        assert!(!supported.styles.contains(&"daena-atlas-humidity".into()));
        assert!(supported.styles.contains(&"daena-atlas-aridity".into()));
        assert!(supported.styles.contains(&"daena-atlas-storms".into()));
        assert!(supported
            .styles
            .contains(&"daena-atlas-storm-tracks".into()));
        assert!(supported.styles.contains(&"daena-atlas-bathymetry".into()));
        assert!(supported.styles.contains(&"daena-atlas-hydrology".into()));
        assert!(supported.supports_studio);
        assert_eq!(supported.studio_max_zoom, 8);
        assert_eq!(supported.terrain_styles.len(), 20);
        for style in &supported.terrain_styles {
            assert_eq!(style.max_zoom, 12);
            let defaults = style
                .layers
                .iter()
                .filter(|l| l.default_visible)
                .map(|l| l.id.as_str())
                .collect::<Vec<_>>();
            if let Some(legend) = &style.legend {
                assert!(!legend.classes.is_empty() || !legend.stops.is_empty());
                if style.style_id == daena_atlas::style::HYDROLOGY_STYLE_ID {
                    assert_eq!(defaults, ["rivers", "streams", "coastlines", "lakes"]);
                } else {
                    assert_eq!(defaults, ["coastlines"]);
                }
            } else if style.style_id == RELIEF_STYLE_ID {
                assert_eq!(
                    defaults,
                    ["rivers", "streams", "coastlines", "lakes", "contours"]
                );
            } else {
                assert_eq!(defaults, ["rivers", "streams"]);
            }
        }
        assert_eq!(supported.studio_tile_size, 256);
        assert!(!capabilities.supports_studio);
    }

    #[test]
    fn atlas_presets_reject_output_paths_and_require_png() {
        assert!(validate_presets(&serde_json::json!({
            "schemaVersion": 1,
            "presets": [{
                "id": "00000000-0000-4000-8000-000000000001",
                "name": "Bad",
                "time": {"kind": "physical-offset-year", "offsetYears": 0},
                "output": {"format": "png"},
                "path": "/tmp/out.png"
            }]
        }))
        .is_err());
        assert!(validate_presets(&serde_json::json!({
            "schemaVersion": 1,
            "presets": [{
                "id": "00000000-0000-4000-8000-000000000001",
                "name": "Ok",
                "time": {"kind": "calendar-year", "authoredYear": 42},
                "output": {"format": "png"}
            }]
        }))
        .is_ok());
    }

    #[test]
    fn snapshot_captures_identity_forcing_and_generation_without_mutating() {
        let engine_settings = daena_physical::engine::Settings::from_parts(
            831_429,
            daena_physical::engine::WorldPreset::Earthlike,
            32,
            daena_physical::DEFAULT_RADIUS_METRES,
            290_000,
            daena_physical::planetary::PlanetaryConfiguration::earth_like(),
        );
        let products =
            daena_physical::engine::generate(engine_settings, &mut daena_physical::NoopProgress)
                .unwrap();
        let source = products.source().to_vec();
        let generation = products.generation().unwrap().clone();
        let root = std::env::temp_dir().join(format!("daena-atlas-snap-{}", uuid::Uuid::new_v4()));
        let store = ProjectStore::open_directory(&root).unwrap();
        let accepted = store
            .accept_physical_map(
                "Atlas snapshot".into(),
                source,
                generation,
                Some("00000000-0000-4000-8000-0000000000aa"),
            )
            .unwrap();
        let before = store.content_generation().unwrap();
        let snapshot = capture_snapshot(
            &store,
            &accepted.entity.id,
            AtlasRenderRequest::spike_png(64, 32).unwrap(),
        )
        .unwrap();
        assert_eq!(store.content_generation().unwrap(), before);
        assert_eq!(snapshot.content_generation, before);
        assert_eq!(snapshot.identity, accepted.physical_identity);
        assert_eq!(
            snapshot.forcing.version,
            daena_physical::history::HISTORICAL_DERIVATION_VERSION
        );
        assert_eq!(
            snapshot.forcing.land_ice_amplitude_ppm,
            daena_physical::history::HistoricalForcingParameters::default_for(831_429, 0)
                .land_ice_amplitude_ppm
        );
        store
            .update_entity(accepted.entity.id.clone(), Some("Renamed".into()), None)
            .unwrap();
        let after = store.content_generation().unwrap();
        assert!(after > snapshot.content_generation);
        let studio = capture_studio_session(
            &store,
            AtlasStudioSessionRequestV1::iteration_1(&accepted.entity.id),
        )
        .unwrap();
        assert_eq!(studio.session.offset_years, 0);
        assert_eq!(studio.scene.style_id, "daena-atlas-relief");
        let mut seasonal = studio.session;
        seasonal.schema_version = TERRAIN_SELECTION_VERSION;
        seasonal.active_layer_ids = vec!["ice-edge".into(), "wind".into()];
        seasonal.season_month = Some(10.try_into().unwrap());
        seasonal.offset_years = -21_000;
        let historical = capture_studio_session(&store, seasonal.clone()).unwrap();
        assert_eq!(historical.scene.season_month, seasonal.season_month);
        assert_eq!(
            historical.snapshot.request.season_month,
            seasonal.season_month
        );
        assert_eq!(historical.scene.offset_years, seasonal.offset_years);
        assert_eq!(store.content_generation().unwrap(), after);
        let mut foreign = AtlasStudioSessionRequestV1::iteration_1(&accepted.entity.id);
        foreign.style_id = "daena-atlas-antique".into();
        assert!(foreign.normalize().is_ok());
        foreign = AtlasStudioSessionRequestV1::iteration_1(&accepted.entity.id);
        foreign.offset_years = 42;
        assert_eq!(foreign.normalize().unwrap().offset_years, 42);
        foreign = AtlasStudioSessionRequestV1::iteration_1(&accepted.entity.id);
        foreign.time_kind = "calendar-year".into();
        foreign.authored_year = Some(0);
        assert!(foreign.normalize().is_ok());
        let cache = atlas_cache_dir(&root);
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("index.json"), b"{}").unwrap();
        std::fs::write(cache.join("aa.bin"), b"payload").unwrap();
        std::fs::write(cache.join("keep-me.txt"), b"no").unwrap();
        let regenerated = regenerate_atlas_cache(&store).unwrap();
        assert_eq!(regenerated.deleted_entries, 2);
        assert!(!cache.join("index.json").exists());
        assert!(cache.join("keep-me.txt").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn terrain_selection_presets_survive_checkpoint_rebuild() {
        let settings = daena_physical::engine::Settings::from_parts(
            831_429,
            daena_physical::engine::WorldPreset::Earthlike,
            32,
            daena_physical::DEFAULT_RADIUS_METRES,
            290_000,
            daena_physical::planetary::PlanetaryConfiguration::earth_like(),
        );
        let products =
            daena_physical::engine::generate(settings, &mut daena_physical::NoopProgress).unwrap();
        let root = std::env::temp_dir().join(format!("daena-terrain-presets-{}", Uuid::new_v4()));
        let store = ProjectStore::open_directory(&root).unwrap();
        let accepted = store
            .accept_physical_map(
                "Terrain presets".into(),
                products.source().to_vec(),
                products.generation().unwrap().clone(),
                None,
            )
            .unwrap();
        let map_id = accepted.entity.id;
        let capabilities = capabilities_for_map(&store, &map_id).unwrap();
        assert!(!capabilities
            .layers
            .iter()
            .any(|choice| choice.id == "currents"));
        let preset = |layers: Vec<&str>| {
            serde_json::json!({
                "id": Uuid::new_v4().to_string(), "name": "Terrain",
                "style": {"id": "daena-atlas-imagery", "version": 1},
                "time": {"kind": "physical-offset-year", "offsetYears": 0},
                "layerSelectionVersion": 2, "activeLayerIds": layers,
                "viewport": {"kind":"region", "projection":"web-mercator", "extent": daena_atlas::studio::xyz_extent(10, 126, 609).unwrap()},
                "output": {"format": "png"}
            })
        };
        let mut value = serde_json::json!({"schemaVersion": 1, "presets": [
            preset(vec![]), preset(vec!["contours","ice-edge","wind","ocean-currents","sea-temperature", "rivers", "00000000-0000-4000-8000-000000000002"]),
        ]});
        value["presets"][0]["style"]["id"] = serde_json::json!("daena-atlas-geology");
        let mut legacy = value.clone();
        legacy["presets"][0]
            .as_object_mut()
            .unwrap()
            .remove("layerSelectionVersion");
        assert!(validate_presets(&legacy).is_err());
        value["presets"][1]["seasonMonth"] = serde_json::json!(10);
        for bad in [
            serde_json::json!(0),
            serde_json::json!(13),
            serde_json::json!(1.5),
        ] {
            let mut invalid = value.clone();
            invalid["presets"][1]["seasonMonth"] = bad;
            assert!(validate_presets(&invalid).is_err());
        }
        let mut invalid = value.clone();
        invalid["presets"][0]["viewport"]["extent"]["northLatMicro"] =
            serde_json::json!(90_000_000);
        assert!(validate_presets(&invalid).is_err());
        invalid = value.clone();
        for id in ["coastline", "winds", "../overlay"] {
            invalid["presets"][0]["activeLayerIds"] = serde_json::json!([id]);
            assert!(validate_presets(&invalid).is_err());
        }
        invalid["presets"][0]
            .as_object_mut()
            .unwrap()
            .remove("activeLayerIds");
        assert!(validate_presets(&invalid).is_err());
        store
            .set_field(crate::FieldValue {
                entity_id: map_id.clone(),
                namespace: "maps".into(),
                key: ATLAS_PRESETS_KEY.into(),
                value: value.clone(),
                revision: String::new(),
            })
            .unwrap();
        store
            .flush_checkpoint("Atlas terrain layer selections")
            .unwrap();
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&root).unwrap();
        assert_eq!(
            capabilities_for_map(&rebuilt, &map_id)
                .unwrap()
                .presets
                .len(),
            2
        );
        assert_eq!(
            field_value(&rebuilt.list_fields(map_id).unwrap(), ATLAS_PRESETS_KEY),
            Some(value)
        );
        drop(rebuilt);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn terrain_selection_round_trips_through_studio_and_render() {
        let overlay = "00000000-0000-4000-8000-000000000002";
        let mut session =
            AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        session.style_id = "daena-atlas-imagery".into();
        session.active_layer_ids.clear();
        assert!(!session
            .clone()
            .normalize()
            .unwrap()
            .active_layer_ids
            .is_empty());
        let mut geology = session.clone();
        geology.style_id = daena_atlas::style::GEOLOGY_STYLE_ID.into();
        assert!(geology.clone().normalize().is_err());
        geology.schema_version = TERRAIN_SELECTION_VERSION;
        assert!(geology.normalize().is_ok());
        session.season_month = Some(4.try_into().unwrap());
        assert!(session.clone().normalize().is_err());
        session.schema_version = 2;
        for roles in [
            vec!["contours", "rivers", overlay],
            vec![],
            vec![
                "streams",
                "coastlines",
                "graticule",
                "ice-edge",
                "wind",
                "ocean-currents",
                "sea-temperature",
            ],
        ] {
            session.active_layer_ids = roles.iter().map(|id| id.to_string()).collect();
            let normalized = session.clone().normalize().unwrap();
            let render = normalized.as_render_request().unwrap();
            assert_eq!(render.season_month, session.season_month);
            assert_eq!(render.active_layer_ids, normalized.active_layer_ids);
            assert_eq!(render.active_layer_ids.len(), roles.len());
            assert!(render.layer_enabled("relief"));
            for role in [
                "lakes",
                "streams",
                "contours",
                "rivers",
                "coastlines",
                "graticule",
                "ice-edge",
                "wind",
                "sea-temperature",
                "ocean-currents",
                overlay,
            ] {
                assert_eq!(render.layer_enabled(role), roles.contains(&role));
            }
            assert_eq!(render.clone().normalize().unwrap(), render);
        }
        session.style_id = "daena-atlas-relief".into();
        session.active_layer_ids = vec!["ocean-currents".into()];
        assert!(session.clone().normalize().is_ok());
        session.active_layer_ids.push("sea-temperature".into());
        assert!(session.clone().normalize().is_err());
        session.active_layer_ids = vec!["winds".into()];
        assert!(session.clone().normalize().is_err());
        session.style_id = "daena-atlas-biome".into();
        session.active_layer_ids.clear();
        assert!(session.clone().normalize().is_ok());
        session.style_id = daena_atlas::style::TEMPERATURE_NH_WINTER_STYLE_ID.into();
        assert_eq!(
            session
                .clone()
                .normalize()
                .unwrap()
                .season_month
                .unwrap()
                .index(),
            9
        );
        session.style_id = "daena-atlas-antique".into();
        assert!(session.normalize().is_ok());
    }

    #[test]
    fn studio_session_rejects_unknown_projection_and_keeps_web_mercator() {
        let mut request =
            AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        request.projection = "equirectangular".into();
        assert!(request.normalize().is_err());
        request = AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        request.style_id = "not-a-style".into();
        assert!(request.normalize().is_err());
        request = AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        request.level = DetailLevel::Print;
        assert!(request.normalize().is_err());
        request = AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        request.level = DetailLevel::Detailed;
        assert_eq!(request.normalize().unwrap().level, DetailLevel::Detailed);
        request = AtlasStudioSessionRequestV1::iteration_1("00000000-0000-4000-8000-000000000001");
        assert_eq!(request.normalize().unwrap().level, DetailLevel::Standard);
    }

    #[test]
    fn constraint_ids_are_content_stable_without_feature_id() {
        let feature = serde_json::json!({
            "properties": {
                "daena": { "constraintKind": "force-lake", "revision": "3" }
            },
            "geometry": { "type": "Polygon" }
        });
        let path = [[0, 0], [1_000_000, 0], [1_000_000, 1_000_000]];
        let first = constraint_feature_id(&feature, AtlasConstraintKind::ForceLake, &path);
        let second = constraint_feature_id(&feature, AtlasConstraintKind::ForceLake, &path);
        assert_eq!(first, second);
        assert!(first.starts_with("constraint-force-lake-"));
        assert_eq!(constraint_revision(&feature).as_deref(), Some("3"));
        let with_id = serde_json::json!({ "id": "lake-a", "properties": {} });
        assert_eq!(
            constraint_feature_id(&with_id, AtlasConstraintKind::ForceLake, &path),
            "lake-a"
        );
    }
}
