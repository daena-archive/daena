use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};

/// Lightweight picker and archive information. No geometry or images are read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSummary {
    pub id: String,
    pub name: String,
    pub archive_revision: Option<String>,
    pub coordinate_space: Value,
    pub canvases: Vec<String>,
}

pub(crate) const AUTHORED_MAPS: &str = "
    FROM entities e
    JOIN entity_fields f ON f.entity_id=e.id AND f.namespace=?1 AND f.key='map'
    JOIN entity_fields l ON l.entity_id=e.id AND l.namespace=?1 AND l.key='layers'
    JOIN assets a ON a.entity_id=e.id AND a.id=json_extract(f.value,'$.sourceAssetId')
    WHERE e.entity_type=?2 AND json_extract(f.value,'$.provider.id')=?3";

pub const ENTITY: &str = "daena.maps:canvas";
pub const FIELD: &str = "canvasLayout";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Layout {
    pub schema_version: u32,
    pub frames: Vec<Frame>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Frame {
    pub id: String,
    pub map_id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Save {
    pub canvas_id: String,
    pub name: String,
    pub expected_revision: Option<String>,
    pub layout: Layout,
    pub new_maps: Vec<NewMap>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewMap {
    pub id: String,
    pub name: String,
    pub descriptor: Value,
    pub layers: Value,
    pub collection: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Image {
    pub id: String,
    pub mime_type: String,
    pub data: String,
}

impl Image {
    pub(crate) fn decode(&self) -> Result<Vec<u8>, CoreError> {
        check_id(&self.id)?;
        if self.data.len() > IMAGE_MAX_ENCODED_BYTES.div_ceil(3) * 4 {
            return Err(invalid("image exceeds the encoded size limit"));
        }
        let bytes = STANDARD
            .decode(&self.data)
            .map_err(|_| invalid("invalid encoded image"))?;
        validate_image_source(&bytes, &self.mime_type)?;
        Ok(bytes)
    }
}

/// File selection and native drop both use this read-only path. Keep file
/// bytes in the editor until the corresponding document is committed.
pub fn preview_file(path: &Path) -> Result<Value, CoreError> {
    use std::io::Read;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid("invalid map filename"))?;
    let mime = match path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("json" | "geojson") => VECTOR_MIME,
        _ => return Err(invalid("Choose PNG, JPEG, passive SVG or GeoJSON")),
    };
    let limit = if mime == VECTOR_MIME {
        VECTOR_MAX_BYTES
    } else {
        IMAGE_MAX_ENCODED_BYTES
    };
    if !path.is_file() {
        return Err(invalid("Choose a regular map file"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take((limit + 1) as u64).read_to_end(&mut bytes))
        .map_err(|source| CoreError::Io {
            operation: "read canvas import",
            source,
        })?;
    if mime == VECTOR_MIME {
        let collection = vector::import_editable(&bytes)?;
        return Ok(serde_json::json!({"kind":"geojson","name":name,"collection":collection}));
    }
    let image = validate_image_source(&bytes, mime)?;
    Ok(
        serde_json::json!({"kind":"image","name":name,"width":image.width,"height":image.height,
        "image":{"id":Uuid::new_v4().to_string(),"mimeType":mime,"data":STANDARD.encode(bytes)}}),
    )
}

/// Revalidate the entire candidate after placement, including existing shapes
/// and accumulated resource limits, before recording an undoable edit.
pub fn validate_vectors(
    descriptor: Value,
    layers: Value,
    collection: Value,
) -> Result<Value, CoreError> {
    let space = vector::VectorSpace::from_descriptor_value(&descriptor);
    let known = vector::layer_ids_from_layers_field(&layers);
    if layers["layers"]
        .as_array()
        .is_none_or(|all| all.len() > VECTOR_MAX_LAYERS)
    {
        return Err(invalid("layers exceeds the map limit"));
    }
    let bytes = serde_json::to_vec(&collection).map_err(|e| invalid(e.to_string()))?;
    let canonical = vector::canonicalize_committed_with_space(&bytes, &known, &space)?;
    vector::parse_strict_json(&canonical)
}

pub(crate) fn check_id(id: &str) -> Result<(), CoreError> {
    if !Uuid::parse_str(id).is_ok_and(|uuid| !uuid.is_nil() && uuid.to_string() == id) {
        return Err(invalid("canvas identifiers must be canonical UUIDs"));
    }
    Ok(())
}

impl Layout {
    pub(crate) fn check(&self) -> Result<BTreeSet<&str>, CoreError> {
        if self.schema_version != 1 || self.frames.len() > 100 {
            return Err(invalid("expected canvas version 1 with at most 100 frames"));
        }
        let mut frames = BTreeSet::new();
        let mut maps = BTreeSet::new();
        for frame in &self.frames {
            check_id(&frame.id)?;
            check_id(&frame.map_id)?;
            if !frames.insert(&frame.id) || !maps.insert(frame.map_id.as_str()) {
                return Err(invalid("each frame and map must be unique within a canvas"));
            }
            if !(120..=8192).contains(&frame.width)
                || !(120..=8192).contains(&frame.height)
                || frame.x.unsigned_abs() > 10_000_000
                || frame.y.unsigned_abs() > 10_000_000
            {
                return Err(invalid("canvas frame size or position out of bounds"));
            }
        }
        Ok(maps)
    }
}

/// Archived maps keep their identity. Permanent deletion or a type change
/// would break the saved layout, including after a checkpoint rebuild.
pub(crate) fn ensure_unplaced(connection: &Connection, map_id: &str) -> Result<(), CoreError> {
    let owner: Option<String> = connection
        .query_row(
            "SELECT e.name FROM entity_fields f JOIN entities e ON e.id=f.entity_id,
         json_each(f.value,'$.frames') frame
         WHERE f.namespace=?1 AND f.key=?2 AND json_extract(frame.value,'$.mapId')=?3 LIMIT 1",
            [MAP_NAMESPACE, FIELD, map_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(name) = owner {
        return Err(invalid(format!(
            "Remove this map's frame from {name} and save the layout first."
        )));
    }
    Ok(())
}

pub(super) fn validate(connection: &Connection, value: &Value) -> Result<(), CoreError> {
    let layout: Layout =
        serde_json::from_value(value.clone()).map_err(|e| invalid(e.to_string()))?;
    for id in layout.check()? {
        let authored: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM entities e JOIN entity_fields f ON f.entity_id=e.id
             WHERE e.id=?1 AND e.entity_type=?2 AND f.namespace=?3 AND f.key='map'
             AND json_extract(f.value,'$.provider.id')=?4)",
            [id, MAP_ENTITY_TYPE, MAP_NAMESPACE, VECTOR_PROVIDER],
            |r| r.get(0),
        )?;
        if !authored {
            return Err(invalid(
                "canvas frame references a missing or unsupported map",
            ));
        }
    }
    Ok(())
}
