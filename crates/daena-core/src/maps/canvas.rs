use super::*;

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
