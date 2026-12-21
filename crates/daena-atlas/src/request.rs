use serde::{Deserialize, Serialize};

use crate::projection::{AtlasExtent, AtlasProjection, ProjectedView};
use crate::style::{bundled_style_ids, load_style, resolve_style_id};
use crate::{
    AtlasError, ATLAS_DETAIL_ALGORITHM_VERSION, ATLAS_REQUEST_SCHEMA_VERSION, SPIKE_STYLE_ID,
};

pub const PREVIEW_MAX_WIDTH: u32 = 2048;
pub const PREVIEW_MAX_HEIGHT: u32 = 1024;
pub const MAX_PIXEL_COUNT: u64 = 33_554_432;
pub const TILE_SIZE: u32 = 512;
pub const TILE_HALO: u32 = 0;

/// V2 lists optional roles, base paint opt-outs and authored layer UUIDs.
/// The base terrain is always present, even with an explicit empty list.
pub const TERRAIN_SELECTION_VERSION: u32 = 2;
pub const TERRAIN_LAYER_ROLES: [&str; 13] = [
    "rivers",
    "streams",
    "coastlines",
    "lakes",
    "contours",
    "graticule",
    "ice-edge",
    "wind",
    "ocean-currents",
    "sea-temperature",
    "no-hillshade",
    "no-ice",
    "labels",
];

pub fn validate_terrain_layers(style_id: &str, ids: &[String]) -> Result<(), AtlasError> {
    if crate::terrain::terrain_style_for(style_id).is_none() {
        return Err(AtlasError::invalid(
            "terrain selection requires a terrain style",
        ));
    }
    for id in ids {
        if matches!(id.as_str(), "no-hillshade" | "no-ice")
            && crate::terrain::Theme::for_id(style_id).is_some()
        {
            return Err(AtlasError::invalid(
                "this thematic map has no relief or ice tint",
            ));
        }
        if id == "sea-temperature" && style_id != crate::style::IMAGERY_STYLE_ID {
            return Err(AtlasError::invalid("sea temperature requires Imagery"));
        }
        if !TERRAIN_LAYER_ROLES.contains(&id.as_str()) && !looks_like_uuid(id) {
            return Err(AtlasError::invalid(format!(
                "unsupported terrain layer: {id}"
            )));
        }
    }
    Ok(())
}

pub const ATLAS_LAYER_ROLES: [&str; 23] = [
    "ocean",
    "relief",
    "ice",
    "lakes",
    "rivers",
    "winds",
    "coastlines",
    "contours",
    "tectonic-plates",
    "tectonic-boundaries",
    "volcanic-centers",
    "watersheds",
    "graticule",
    "frame",
    "labels",
    "debug-residual",
    "debug-erosion",
    "debug-sediment",
    "debug-runoff",
    "debug-drainage",
    "debug-sea-level",
    "debug-ice",
    "debug-features",
];

pub const ATLAS_DEFAULT_VISIBLE_LAYER_IDS: [&str; 5] =
    ["ocean", "relief", "ice", "lakes", "graticule"];

#[must_use]
pub fn atlas_layer_default_visible(role: &str) -> bool {
    ATLAS_DEFAULT_VISIBLE_LAYER_IDS.contains(&role)
}

fn default_time_kind() -> String {
    "physical-offset-year".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DetailLevel {
    Standard,
    Detailed,
    Print,
}

impl DetailLevel {
    pub fn parse(value: &str) -> Result<Self, AtlasError> {
        match value {
            "standard" => Ok(Self::Standard),
            "detailed" => Ok(Self::Detailed),
            "print" => Ok(Self::Print),
            _ => Err(AtlasError::invalid(format!(
                "unsupported atlas detail level: {value}"
            ))),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Detailed => "detailed",
            Self::Print => "print",
        }
    }

    #[must_use]
    pub const fn lattice_factor(self) -> u32 {
        match self {
            Self::Standard => 4,
            Self::Detailed => 8,
            Self::Print => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AtlasFormat {
    Png,
    Svg,
    Pdf,
}

impl AtlasFormat {
    pub fn parse(value: &str) -> Result<Self, AtlasError> {
        match value {
            "png" => Ok(Self::Png),
            "svg" => Ok(Self::Svg),
            "pdf" => Ok(Self::Pdf),
            other => Err(AtlasError::invalid(format!(
                "unsupported atlas format: {other}"
            ))),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Pdf => "pdf",
        }
    }

    #[must_use]
    pub const fn encoder_id(self) -> &'static str {
        match self {
            Self::Png => "png-0.17-fast-nofilter",
            Self::Svg => "svg-1-embedded-png",
            Self::Pdf => "pdf-1.4-flate-rgb",
        }
    }
}

fn default_projection() -> AtlasProjection {
    AtlasProjection::Equirectangular
}

fn default_extent() -> AtlasExtent {
    AtlasExtent::world()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtlasRenderRequest {
    pub schema_version: u32,
    pub offset_years: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_month: Option<daena_physical::engine::OrbitalMonth>,
    pub algorithm_version: u32,
    pub level: DetailLevel,
    pub variant: u32,
    pub style_id: String,
    pub width_px: u32,
    pub height_px: u32,
    pub dpi: u32,
    pub format: AtlasFormat,
    #[serde(default = "default_projection")]
    pub projection: AtlasProjection,
    #[serde(default = "default_extent")]
    pub extent: AtlasExtent,
    #[serde(default)]
    pub unlock_aspect: bool,
    #[serde(default)]
    pub active_layer_ids: Vec<String>,
    #[serde(default = "default_time_kind")]
    pub time_kind: String,
    #[serde(default)]
    pub authored_year: Option<i64>,
    #[serde(default)]
    pub binding_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<crate::constraint::AtlasConstraint>,
}

impl AtlasRenderRequest {
    // Studio accepts these selections in a terrain session. The legacy
    // renderer cannot honour them or claim them in export provenance.
    pub(crate) fn requires_terrain_renderer(&self) -> bool {
        crate::terrain::Theme::for_id(&self.style_id).is_some_and(|t| t.terrain_only())
            || self.season_month.is_some()
            || self.active_layer_ids.iter().any(|id| {
                matches!(
                    id.as_str(),
                    "ocean-currents" | "sea-temperature" | "wind" | "ice-edge"
                )
            })
    }

    /// All explicit Studio selections share the same terrain across print formats.
    #[must_use]
    pub fn uses_terrain(&self) -> bool {
        self.schema_version == TERRAIN_SELECTION_VERSION
    }

    pub fn spike_png(width_px: u32, height_px: u32) -> Result<Self, AtlasError> {
        Self::normalize(Self {
            schema_version: ATLAS_REQUEST_SCHEMA_VERSION,
            offset_years: 0,
            season_month: None,
            algorithm_version: ATLAS_DETAIL_ALGORITHM_VERSION,
            level: DetailLevel::Detailed,
            variant: 0,
            style_id: SPIKE_STYLE_ID.to_string(),
            width_px,
            height_px,
            dpi: 300,
            format: AtlasFormat::Png,
            projection: default_projection(),
            extent: default_extent(),
            unlock_aspect: false,
            active_layer_ids: Vec::new(),
            time_kind: default_time_kind(),
            authored_year: None,
            binding_revision: None,
            constraints: Vec::new(),
        })
    }

    #[must_use]
    pub fn layer_enabled(&self, role: &str) -> bool {
        (self.schema_version == TERRAIN_SELECTION_VERSION
            && (matches!(role, "ocean" | "relief")
                || (role == "ice" && !self.active_layer_ids.iter().any(|id| id == "no-ice"))))
            || self.active_layer_ids.iter().any(|id| id == role)
    }

    #[must_use]
    pub fn debug_layers_enabled(&self) -> bool {
        self.active_layer_ids
            .iter()
            .any(|id| id.starts_with("debug-"))
    }

    pub fn view(&self) -> Result<ProjectedView, AtlasError> {
        ProjectedView::new(self.projection, self.extent, self.width_px, self.height_px)
    }

    pub fn normalize(mut self) -> Result<Self, AtlasError> {
        if !matches!(
            self.schema_version,
            ATLAS_REQUEST_SCHEMA_VERSION | TERRAIN_SELECTION_VERSION
        ) {
            return Err(AtlasError::invalid("unsupported atlas request schema"));
        }
        if self.algorithm_version != ATLAS_DETAIL_ALGORITHM_VERSION {
            return Err(AtlasError::invalid("unsupported atlas detail algorithm"));
        }
        if self.season_month.is_some() && self.schema_version != TERRAIN_SELECTION_VERSION {
            return Err(AtlasError::invalid(
                "season selection requires terrain layers",
            ));
        }
        let canonical = resolve_style_id(&self.style_id)?;
        self.style_id = canonical.to_string();
        let (style, _) = load_style(&self.style_id)?;
        if self.schema_version == TERRAIN_SELECTION_VERSION {
            validate_terrain_layers(&self.style_id, &self.active_layer_ids)?;
            if let Some(month) =
                crate::terrain::Theme::for_id(&self.style_id).and_then(|t| t.fixed_month())
            {
                self.season_month = Some(month);
            }
        } else {
            if crate::terrain::Theme::for_id(canonical).is_some_and(|t| t.terrain_only()) {
                return Err(AtlasError::invalid("this style requires terrain layers"));
            }
            if self.active_layer_ids.is_empty() {
                self.active_layer_ids = style.default_layer_ids.clone();
            }
            for id in &mut self.active_layer_ids {
                if !looks_like_uuid(id) {
                    *id = physical_layer_role(id)
                        .ok_or_else(|| {
                            AtlasError::invalid(format!("unsupported atlas layer role: {id}"))
                        })?
                        .to_string();
                }
            }
        }
        self.active_layer_ids.sort();
        self.active_layer_ids.dedup();
        if self.uses_terrain() && !self.constraints.is_empty() {
            return Err(AtlasError::invalid("Stored Atlas constraints require legacy layers. Choose a compatible legacy style to use them."));
        }
        if self.constraints.len() > crate::constraint::MAX_CONSTRAINTS {
            return Err(AtlasError::limit("atlas constraint count exceeded budget"));
        }
        for constraint in &self.constraints {
            if constraint.id.is_empty() {
                return Err(AtlasError::invalid("atlas constraint id is required"));
            }
            if constraint.path.is_empty()
                || constraint.path.len() > crate::constraint::MAX_CONSTRAINT_PATH
            {
                return Err(AtlasError::invalid(format!(
                    "atlas constraint {} path is empty or over budget",
                    constraint.id
                )));
            }
        }
        if !matches!(
            self.time_kind.as_str(),
            "physical-offset-year" | "calendar-year"
        ) {
            return Err(AtlasError::invalid("unsupported atlas time kind"));
        }
        if self.width_px == 0 || self.height_px == 0 {
            return Err(AtlasError::invalid("output dimensions must be positive"));
        }
        let pixels = u64::from(self.width_px)
            .checked_mul(u64::from(self.height_px))
            .ok_or_else(|| AtlasError::limit("output pixel count overflowed"))?;
        if pixels > MAX_PIXEL_COUNT {
            return Err(AtlasError::limit("output exceeds the atlas pixel budget"));
        }
        self.extent.validate(self.projection)?;
        let view = ProjectedView::new(self.projection, self.extent, self.width_px, self.height_px)?;
        if !self.unlock_aspect {
            let (num, den) = view.aspect_num_den();
            let expected_width = ((u128::from(self.height_px) * num + den / 2) / den.max(1)) as u32;
            let expected_height = ((u128::from(self.width_px) * den + num / 2) / num.max(1)) as u32;
            if self.width_px.abs_diff(expected_width) > 1
                && self.height_px.abs_diff(expected_height) > 1
            {
                return Err(AtlasError::invalid(
                    "output aspect must match the projected extent unless unlockAspect is set",
                ));
            }
        }
        if self.dpi == 0 || self.dpi > 2_400 {
            return Err(AtlasError::invalid("DPI must be between 1 and 2400"));
        }
        if !(-daena_physical::history::MAX_HISTORICAL_OFFSET_YEARS
            ..=daena_physical::history::MAX_HISTORICAL_OFFSET_YEARS)
            .contains(&self.offset_years)
        {
            return Err(AtlasError::invalid("physical offset year is out of range"));
        }
        let _ = bundled_style_ids();
        Ok(self)
    }

    #[must_use]
    pub fn tile_count(&self) -> u32 {
        let tiles_x = self.width_px.div_ceil(TILE_SIZE);
        let tiles_y = self.height_px.div_ceil(TILE_SIZE);
        tiles_x.saturating_mul(tiles_y)
    }

    #[must_use]
    pub fn estimate(&self) -> ResourceEstimate {
        let pixels = u64::from(self.width_px) * u64::from(self.height_px);
        ResourceEstimate {
            pixel_count: pixels,
            rgba_bytes: pixels.saturating_mul(4),
            estimated_png_bytes: pixels.saturating_mul(4),
            tile_count: u64::from(self.tile_count()),
            print_width_inches_milli: u64::from(self.width_px) * 1000 / u64::from(self.dpi.max(1)),
            print_height_inches_milli: u64::from(self.height_px) * 1000
                / u64::from(self.dpi.max(1)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEstimate {
    pub pixel_count: u64,
    pub rgba_bytes: u64,
    pub estimated_png_bytes: u64,
    pub tile_count: u64,
    pub print_width_inches_milli: u64,
    pub print_height_inches_milli: u64,
}

#[must_use]
pub fn physical_layer_role(layer_id: &str) -> Option<&'static str> {
    match layer_id {
        "ocean" | "bathymetry" | "shelves" => Some("ocean"),
        "land" | "base" => Some("relief"),
        "ice" => Some("ice"),
        "winds" => Some("winds"),
        "lakes" => Some("lakes"),
        "rivers" => Some("rivers"),
        "bathymetric-contours" => Some("contours"),
        "islands" => Some("coastlines"),
        "tectonic-plates" => Some("tectonic-plates"),
        "tectonic-boundaries" => Some("tectonic-boundaries"),
        "volcanic-centers" => Some("volcanic-centers"),
        "watersheds" => Some("watersheds"),
        other => ATLAS_LAYER_ROLES
            .iter()
            .copied()
            .find(|role| *role == other),
    }
}

fn looks_like_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes[8] == b'-'
        && bytes[13] == b'-'
        && bytes[18] == b'-'
        && bytes[23] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 8 | 13 | 18 | 23) || byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_constraints_require_an_explicit_legacy_selection() {
        use crate::constraint::{AtlasConstraint, AtlasConstraintKind};
        for kind in [
            AtlasConstraintKind::ForceLake,
            AtlasConstraintKind::FreezeErosion,
            AtlasConstraintKind::LockPath,
            AtlasConstraintKind::PinShoreline,
        ] {
            let mut request = AtlasRenderRequest::spike_png(256, 128).unwrap();
            request.constraints.push(AtlasConstraint {
                id: "saved".into(),
                kind,
                path: vec![[0, 0], [20, 10], [10, 20]],
                closed: true,
                revision: None,
            });
            request = request.normalize().unwrap();
            assert_eq!(request.constraints[0].kind, kind);
            request.schema_version = TERRAIN_SELECTION_VERSION;
            request.active_layer_ids.clear();
            assert!(request
                .normalize()
                .unwrap_err()
                .message
                .contains("legacy layers"));
        }
    }

    #[test]
    fn orbital_month_is_optional_and_validated_on_input() {
        let mut value =
            serde_json::to_value(AtlasRenderRequest::spike_png(64, 32).unwrap()).unwrap();
        assert!(value.get("seasonMonth").is_none());
        for n in [0, 13, 255] {
            value["seasonMonth"] = serde_json::json!(n);
            assert!(serde_json::from_value::<AtlasRenderRequest>(value.clone()).is_err());
        }
        value["seasonMonth"] = serde_json::json!(12);
        let legacy = serde_json::from_value::<AtlasRenderRequest>(value).unwrap();
        assert_eq!(legacy.season_month.unwrap().index(), 11);
        assert!(legacy.normalize().is_err());
    }

    #[test]
    fn rejects_non_two_to_one_and_over_budget_dimensions() {
        let mut request = AtlasRenderRequest::spike_png(64, 32).unwrap();
        request.width_px = 80;
        assert_eq!(
            request.normalize().unwrap_err().code,
            crate::CODE_REQUEST_INVALID
        );
        request = AtlasRenderRequest::spike_png(64, 32).unwrap();
        request.extent.west_lon_micro = 0;
        request.extent.east_lon_micro = 10_000_000;
        request.extent.south_lat_micro = 0;
        request.extent.north_lat_micro = 10_000_000;
        assert_eq!(
            request.clone().normalize().unwrap_err().code,
            crate::CODE_REQUEST_INVALID
        );
        request.width_px = 32;
        request.height_px = 32;
        request.normalize().unwrap();
        request = AtlasRenderRequest::spike_png(64, 32).unwrap();
        request.width_px = 16_384;
        request.height_px = 8_192;
        assert_eq!(
            request.normalize().unwrap_err().code,
            crate::CODE_RESOURCE_LIMIT
        );
    }

    #[test]
    fn spike_alias_normalizes_to_relief_style() {
        let request = AtlasRenderRequest::spike_png(64, 32).unwrap();
        assert_eq!(request.style_id, crate::style::RELIEF_STYLE_ID);
        assert!(request.layer_enabled("relief"));
        assert!(request.estimate().pixel_count == 64 * 32);
    }

    #[test]
    fn physical_diagnostic_layer_ids_normalize() {
        let mut request = AtlasRenderRequest::spike_png(64, 32).unwrap();
        request.active_layer_ids = vec![
            "tectonic-boundaries".into(),
            "tectonic-plates".into(),
            "volcanic-centers".into(),
            "watersheds".into(),
            "land".into(),
        ];
        let request = request.normalize().unwrap();
        assert!(request.layer_enabled("tectonic-boundaries"));
        assert!(request.layer_enabled("tectonic-plates"));
        assert!(request.layer_enabled("volcanic-centers"));
        assert!(request.layer_enabled("watersheds"));
        assert!(request.layer_enabled("relief"));
    }
}
