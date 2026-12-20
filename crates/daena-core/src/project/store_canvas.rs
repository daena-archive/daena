use super::*;
use crate::maps::{self, canvas};

fn canvas_name(name: &str) -> Result<&str, CoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(CoreError::Validation(
            "Use a name of 1–200 characters".into(),
        ));
    }
    Ok(name)
}

pub(super) struct CanvasImageAsset<'a> {
    image: &'a canvas::Image,
    hash: String,
    size: i64,
    path: String,
    name: String,
}

impl CanvasImageAsset<'_> {
    pub(super) fn insert(
        &self,
        tx: &rusqlite::Connection,
        map_id: &str,
        now: &str,
    ) -> Result<(), CoreError> {
        tx.execute(
            "INSERT INTO assets(id,entity_id,namespace,filename,content_hash,size,mime_type,path,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![self.image.id,map_id,maps::MAP_NAMESPACE,self.name,self.hash,self.size,self.image.mime_type,self.path,now],
        )?;
        Ok(())
    }
}

impl ProjectStore {
    pub(super) fn stage_canvas_images<'a>(
        &self,
        images: &'a [canvas::Image],
        descriptor: &serde_json::Value,
        affected: &mut Vec<String>,
        guard: &mut RuntimeAssetInstallGuard,
    ) -> Result<Vec<CanvasImageAsset<'a>>, CoreError> {
        if images.is_empty() {
            return Ok(vec![]);
        }
        let refs = descriptor["backgrounds"]
            .as_array()
            .ok_or_else(|| CoreError::Validation("Missing image backgrounds".into()))?;
        if descriptor["provider"]["id"] != maps::VECTOR_PROVIDER
            || refs.len() > maps::IMAGE_MAX_RASTER_LAYERS
            || images.len() > refs.len()
        {
            return Err(CoreError::Validation(
                "Invalid canvas image count or provider".into(),
            ));
        }
        let mut assets = Vec::new();
        for image in images {
            if !refs.iter().any(|bg| bg["assetId"] == image.id) {
                return Err(CoreError::Validation("Unreferenced canvas image".into()));
            }
            let bytes = image.decode()?;
            let hash = maps::image::content_hash(&bytes);
            if let Some(root) = self.root.as_deref() {
                let path = runtime_asset_path(root, &hash)?;
                let exists = path.exists();
                store_runtime_asset(root, bytes.as_slice(), Some(&hash))?;
                if !exists {
                    guard.track(path);
                }
            }
            let name = format!(
                "background.{}",
                maps::source_format_for_mime(&image.mime_type)?
            );
            let path = format!("assets/maps/{}-{name}", Uuid::new_v4());
            affected.push(path.clone());
            assets.push(CanvasImageAsset {
                image,
                hash,
                size: bytes.len() as i64,
                path,
                name,
            });
        }
        Ok(assets)
    }

    pub fn canvas_maps(&self) -> Result<Vec<canvas::MapSummary>, CoreError> {
        let mut placements = std::collections::HashMap::<String, Vec<String>>::new();
        let mut statement = self.connection.prepare(
            "SELECT json_extract(frame.value,'$.mapId'), e.name
             FROM entity_fields f JOIN entities e ON e.id=f.entity_id, json_each(f.value,'$.frames') frame
             WHERE f.namespace=?1 AND f.key=?2 AND e.deleted=0 ORDER BY e.name COLLATE NOCASE,e.id")?;
        let mut rows = statement.query([maps::MAP_NAMESPACE, canvas::FIELD])?;
        while let Some(row) = rows.next()? {
            placements.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        let mut statement = self.connection.prepare(&format!(
            "SELECT e.id,e.name,e.deleted,json_extract(f.value,'$.coordinateSpace') {}
             ORDER BY e.name COLLATE NOCASE,e.id",
            canvas::AUTHORED_MAPS
        ))?;
        let mut rows = statement.query([
            maps::MAP_NAMESPACE,
            maps::MAP_ENTITY_TYPE,
            maps::VECTOR_PROVIDER,
        ])?;
        let mut result = Vec::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            result.push(canvas::MapSummary {
                canvases: placements.remove(&id).unwrap_or_default(),
                archive_revision: if row.get::<_, bool>(2)? {
                    Some(self.revision_for_entity(&id)?)
                } else {
                    None
                },
                id,
                name: row.get(1)?,
                coordinate_space: serde_json::from_str(&row.get::<_, String>(3)?)
                    .map_err(|e| CoreError::Validation(e.to_string()))?,
            });
        }
        Ok(result)
    }

    /// Only new maps participate in the layout mutation. Existing maps retain
    /// their own editor, asset revisions and save transaction.
    pub fn save_map_canvas(
        &self,
        input: canvas::Save,
        request_id: Option<&str>,
    ) -> Result<FieldValue, CoreError> {
        let fingerprint = digest_bytes(
            &serde_json::to_vec(&input).map_err(|e| CoreError::Serialization(e.to_string()))?,
        );
        if let Some(saved) =
            self.committed_mutation_with_fingerprint::<FieldValue>(request_id, Some(&fingerprint))?
        {
            return Ok(saved);
        }
        canvas::check_id(&input.canvas_id)?;
        let mut targets = input.layout.check()?;
        if let Some(expected) = input.expected_revision.as_deref() {
            let field = self
                .list_fields_unchecked(input.canvas_id.clone())?
                .into_iter()
                .find(|f| f.namespace == maps::MAP_NAMESPACE && f.key == canvas::FIELD)
                .ok_or_else(|| CoreError::Conflict("Canvas layout is missing".into()))?;
            Self::ensure_expected_revision(
                Some(expected),
                self.revision_for_field(&field)?,
                "canvas",
            )?;
            let previous: canvas::Layout = serde_json::from_value(field.value)
                .map_err(|e| CoreError::Validation(e.to_string()))?;
            for frame in previous.frames {
                if input
                    .layout
                    .frames
                    .iter()
                    .any(|next| (next.id == frame.id) != (next.map_id == frame.map_id))
                {
                    return Err(CoreError::Validation(
                        "A frame cannot be reassigned to a different map".into(),
                    ));
                }
                targets.remove(frame.map_id.as_str());
            }
        }
        let mut field = FieldValue {
            entity_id: input.canvas_id.clone(),
            namespace: maps::MAP_NAMESPACE.into(),
            key: canvas::FIELD.into(),
            value: serde_json::to_value(&input.layout)
                .map_err(|e| CoreError::Serialization(e.to_string()))?,
            revision: String::new(),
        };
        field.revision = self.revision_for_field(&field)?;
        let mut affected = vec![format!("entities/{}/", input.canvas_id)];
        let mut ids = Vec::new();
        let mut guard = RuntimeAssetInstallGuard::default();
        let mut sources = Vec::new();
        for map in &input.new_maps {
            if !targets.remove(map.id.as_str())
                || map.descriptor["provider"]["id"] != maps::VECTOR_PROVIDER
                || !matches!(
                    map.descriptor["coordinateSpace"]["kind"].as_str(),
                    Some("world" | "image" | "geographic")
                )
                || !map.layers["layers"]
                    .as_array()
                    .is_some_and(|layers| layers.iter().all(|v| v["kind"] == "vector"))
            {
                return Err(CoreError::Validation(
                    "Expected a new vector map in a canvas frame".into(),
                ));
            }
            canvas_name(&map.name)?;
            let source = map.descriptor["sourceAssetId"].as_str().unwrap_or_default();
            canvas::check_id(source)?;
            let known = maps::vector::layer_ids_from_layers_field(&map.layers);
            if map.collection["features"]
                .as_array()
                .is_some_and(|features| {
                    features.iter().any(|f| {
                        !known.contains(
                            f["properties"]["daena"]["layerId"]
                                .as_str()
                                .unwrap_or_default(),
                        )
                    })
                })
            {
                return Err(CoreError::Validation(
                    "Shape is missing its drawing layer".into(),
                ));
            }
            let space = maps::vector::VectorSpace::from_descriptor_value(&map.descriptor);
            let canonical = maps::vector::canonicalize_committed_with_space(
                encode_field_value(&map.collection)?.as_bytes(),
                &known,
                &space,
            )?;
            let hash = format!("sha256:{:x}", Sha256::digest(&canonical));
            if let Some(root) = self.root.as_deref() {
                let path = runtime_asset_path(root, &hash)?;
                let exists = path.exists();
                store_runtime_asset(root, canonical.as_slice(), Some(&hash))?;
                if !exists {
                    guard.track(path);
                }
            }
            let path = format!("assets/maps/{}-map.geojson", Uuid::new_v4());
            affected.push(format!("entities/{}/", map.id));
            affected.push(path.clone());
            ids.push(map.id.clone());
            let images =
                self.stage_canvas_images(&map.images, &map.descriptor, &mut affected, &mut guard)?;
            sources.push((source, hash, canonical.len() as i64, path, images));
        }
        let request_id = self.request_id(request_id)?;
        let result =
            serde_json::to_value(&field).map_err(|e| CoreError::Serialization(e.to_string()))?;
        let tx = self.begin_mutation_with_fingerprint(
            &request_id,
            Some(&result),
            &affected,
            &fingerprint,
        )?;
        // Existing placements can survive archival. Check newly linked maps
        // in the write transaction without claiming their source revisions.
        for id in targets {
            let available: bool = tx.query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 {} AND e.id=?4 AND e.deleted=0)",
                    canvas::AUTHORED_MAPS
                ),
                [
                    maps::MAP_NAMESPACE,
                    maps::MAP_ENTITY_TYPE,
                    maps::VECTOR_PROVIDER,
                    id,
                ],
                |row| row.get(0),
            )?;
            if !available {
                return Err(CoreError::Validation(
                    "Only saved, active authored maps can be placed on a canvas".into(),
                ));
            }
        }
        let now = chrono_like_now();
        let insert = "INSERT INTO entities(id,name,entity_type,created_at,updated_at) VALUES (?1,?2,?3,?4,?4)";
        if input.expected_revision.is_none() {
            tx.execute(
                insert,
                params![
                    input.canvas_id,
                    canvas_name(&input.name)?,
                    canvas::ENTITY,
                    now
                ],
            )?;
        } else if tx.execute(
            "UPDATE entities SET updated_at=?2 WHERE id=?1 AND deleted=0",
            params![input.canvas_id, now],
        )? != 1
        {
            return Err(CoreError::Conflict("Canvas is unavailable".into()));
        }
        for (map, (source, hash, size, path, images)) in input.new_maps.iter().zip(sources) {
            tx.execute(
                insert,
                params![map.id, map.name.trim(), maps::MAP_ENTITY_TYPE, now],
            )?;
            tx.execute("INSERT INTO assets(id,entity_id,namespace,filename,content_hash,size,mime_type,path,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![source,map.id,maps::MAP_NAMESPACE,maps::VECTOR_FILENAME,hash,size,maps::VECTOR_MIME,path,now])?;
            for image in images {
                image.insert(&tx, &map.id, &now)?;
            }
            for (key, value) in [("map", &map.descriptor), ("layers", &map.layers)] {
                maps::validate_field(&tx, &map.id, key, value)?;
                tx.execute(
                    "INSERT INTO entity_fields(entity_id,namespace,key,value) VALUES (?1,?2,?3,?4)",
                    params![map.id, maps::MAP_NAMESPACE, key, encode_field_value(value)?],
                )?;
            }
        }
        maps::validate_field(&tx, &input.canvas_id, canvas::FIELD, &field.value)?;
        tx.execute(
            "INSERT INTO entity_fields(entity_id,namespace,key,value) VALUES (?1,?2,?3,?4)
            ON CONFLICT(entity_id,namespace,key) DO UPDATE SET value=excluded.value",
            params![
                input.canvas_id,
                maps::MAP_NAMESPACE,
                canvas::FIELD,
                encode_field_value(&field.value)?
            ],
        )?;
        tx.commit()?;
        guard.commit();
        self.refresh_maps_projection_for_entities(&ids)?;
        self.notify_export_worker()?;
        Ok(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn board() -> Value {
        let mut frames = vec![];
        let mut maps = vec![];
        for width in [500, 2000] {
            let id = Uuid::new_v4().to_string();
            let layer = Uuid::new_v4().to_string();
            frames.push(json!({"id":Uuid::new_v4().to_string(),"mapId":id,"x":width,"y":-10,"width":width,"height":500}));
            maps.push(json!({
                "id":id,"name":format!("Island {width}"),
                "descriptor":{"schemaVersion":1,"provider":{"id":"daena-openlayers","adapterVersion":1,"sourceFormat":"daena-geojson"},
                    "sourceAssetId":Uuid::new_v4().to_string(),"previewAssetId":null,
                    "coordinateSpace":{"kind":"world","extent":[0,0,width,500],"origin":"bottom-left","units":{"id":"world-unit","label":"World units","metresPerUnit":null},"wrapX":false},
                    "backgrounds":[],"defaultView":{"center":[width/2,250],"zoom":1,"rotation":0},"settings":{"snapEnabled":true,"grid":null}},
                "layers":{"schemaVersion":1,"layers":[{"id":layer,"kind":"vector","name":"Drawing","order":0,"defaultVisible":true,"locked":false,"opacity":1,"blendMode":"normal","selector":{},"style":{"fill":"#8f6fd1","fillOpacity":0.35,"stroke":"#5e4893","strokeWidth":1.5,"pointRadius":5}}]},
                "collection":{"type":"FeatureCollection","features":[{"type":"Feature","id":Uuid::new_v4().to_string(),
                    "properties":{"daena":{"layerId":layer,"semanticType":"region","name":"West","style":null,"label":null,"custom":{}}},
                    "geometry":{"type":"Polygon","coordinates":[[[4,4],[6,4],[6,6],[4,6],[4,4]]]}}]}
            }));
        }
        json!({"canvasId":Uuid::new_v4().to_string(),"name":"Atlas","expectedRevision":null,
            "layout":{"schemaVersion":1,"frames":frames},"newMaps":maps})
    }

    #[test]
    fn map_canvas_live_placement_survives_archive_and_rebuild() {
        let root = std::env::temp_dir().join(format!("daena-canvas-{}", Uuid::new_v4()));
        let store = ProjectStore::open_directory(&root).unwrap();
        let mut data = board();
        store
            .save_map_canvas(serde_json::from_value(data.clone()).unwrap(), None)
            .unwrap();
        let id = data["newMaps"][0]["id"].as_str().unwrap().to_owned();
        let source = data["newMaps"][0]["descriptor"]["sourceAssetId"]
            .as_str()
            .unwrap()
            .to_owned();
        let bytes = store.asset_bytes(source.clone()).unwrap();
        let original = store.get_entity(&id).unwrap().unwrap();
        data["canvasId"] = json!(Uuid::new_v4().to_string());
        data["name"] = json!("Detail");
        data["newMaps"] = json!([]);
        data["layout"]["frames"].as_array_mut().unwrap().pop();
        data["layout"]["frames"][0]["id"] = json!(Uuid::new_v4().to_string());
        let save = |value: &Value| {
            store.save_map_canvas(serde_json::from_value(value.clone()).unwrap(), None)
        };
        let mut missing = data.clone();
        missing["layout"]["frames"][0]["mapId"] = json!(Uuid::new_v4().to_string());
        assert!(save(&missing).is_err());
        let saved = save(&data).unwrap();
        assert_eq!(
            store.get_entity(&id).unwrap().unwrap().revision,
            original.revision
        );
        let listed = store.canvas_maps().unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(
            listed.iter().find(|m| m.id == id).unwrap().canvases,
            ["Atlas", "Detail"]
        );
        store.delete_entity(id.clone()).unwrap();
        let mut archived = data.clone();
        archived["canvasId"] = json!(Uuid::new_v4().to_string());
        assert!(save(&archived).is_err());
        data["expectedRevision"] = json!(saved.revision);
        data["layout"]["frames"][0]["x"] = json!(14);
        let moved = save(&data).unwrap();
        assert!(matches!(save(&data), Err(CoreError::Conflict(_))));
        store.flush_checkpoint("placements").unwrap();
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let store = ProjectStore::open_directory(&root).unwrap();
        let reopened = &store.list_fields(moved.entity_id).unwrap()[0];
        assert_eq!(reopened.value, moved.value);
        let archived = store
            .canvas_maps()
            .unwrap()
            .into_iter()
            .find(|m| m.id == id)
            .unwrap();
        let revision = archived.archive_revision.unwrap();
        store
            .restore_entity_with_options(id.clone(), Some(&revision), None)
            .unwrap();
        data["layout"]["frames"] = json!([]);
        data["expectedRevision"] = json!(reopened.revision);
        store
            .save_map_canvas(serde_json::from_value(data).unwrap(), None)
            .unwrap();
        assert_eq!(store.asset_bytes(source).unwrap(), bytes);
        assert_eq!(
            store
                .canvas_maps()
                .unwrap()
                .iter()
                .find(|m| m.id == id)
                .unwrap()
                .canvases,
            ["Atlas"]
        );
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn map_canvas_protects_dirty_layout_and_rejects_incomplete_checkpoint() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("daena-canvas-{}", Uuid::new_v4()));
        let mut store = ProjectStore::open_directory(&root).unwrap();
        let mut data = board();
        let saved = store
            .save_map_canvas(serde_json::from_value(data.clone()).unwrap(), None)
            .unwrap();
        store.flush_checkpoint("original").unwrap();
        let entities = root.join("entities");
        let canvas_file = entities.join(&saved.entity_id).join("entity.json");
        let target = entities.join(data["newMaps"][0]["id"].as_str().unwrap());
        let original = fs::read(&canvas_file).unwrap();
        store
            .export_worker
            .take()
            .unwrap()
            .stop_without_drain()
            .unwrap();
        store.suppress_sync.set(true);
        data["expectedRevision"] = json!(saved.revision);
        data["newMaps"] = json!([]);
        data["layout"]["frames"][0]["y"] = json!(771);
        let moved = store
            .save_map_canvas(serde_json::from_value(data).unwrap(), None)
            .unwrap();
        drop(store);
        let external = String::from_utf8(original.clone())
            .unwrap()
            .replace("Atlas", "External");
        assert_ne!(external.as_bytes(), original);
        fs::write(&canvas_file, &external).unwrap();
        let store = ProjectStore::open_directory(&root).unwrap();
        assert!(store.flush_checkpoint("external edit").is_err());
        assert_eq!(
            store.list_fields(saved.entity_id).unwrap()[0].value,
            moved.value
        );
        assert_eq!(fs::read_to_string(&canvas_file).unwrap(), external);
        fs::write(&canvas_file, original).unwrap();
        store.flush_checkpoint("retry").unwrap();
        drop(store);
        fs::remove_dir_all(root.join(".daena")).unwrap();
        let assets = target.join("assets.json");
        let bytes = fs::read(&assets).unwrap();
        let mut malformed: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(malformed["assets"][0]["path"].is_string());
        malformed["assets"][0]["path"] = json!("../outside.geojson");
        fs::write(&assets, serde_json::to_vec(&malformed).unwrap()).unwrap();
        assert!(ProjectStore::open_directory(&root).is_err());
        assert!(!root.join(".daena/index.sqlite").exists());
        fs::write(&assets, bytes).unwrap();
        fs::remove_dir_all(target).unwrap();
        assert!(ProjectStore::open_directory(&root).is_err());
        assert!(!root.join(".daena/index.sqlite").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn map_canvas_atomic_replay_revision_and_recovery() {
        let root = std::env::temp_dir().join(format!("daena-canvas-{}", Uuid::new_v4()));
        let store = ProjectStore::open_directory(&root).unwrap();
        let mut data = board();
        let save = |input: &Value, request| {
            store.save_map_canvas(
                serde_json::from_value(input.clone()).unwrap(),
                Some(request),
            )
        };
        let mut invalid = data.clone();
        invalid["newMaps"][1]["layers"]["layers"][0]["opacity"] = json!(9);
        assert!(save(&invalid, "00000000-0000-4000-8000-000000000001").is_err());
        assert_eq!(
            store
                .connection
                .query_row("SELECT count(*) FROM assets", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            std::fs::read_dir(root.join(".daena/assets"))
                .unwrap()
                .count(),
            0
        );
        let first = save(&data, "00000000-0000-4000-8000-000000000002").unwrap();
        assert_eq!(
            save(&data, "00000000-0000-4000-8000-000000000002")
                .unwrap()
                .revision,
            first.revision
        );
        let maps = data["newMaps"].take();
        let map = &maps[0];
        let id = map["id"].as_str().unwrap().to_owned();
        let fields = store.list_fields(id.clone()).unwrap();
        let descriptor = fields.iter().find(|f| f.key == "map").unwrap();
        let layers = fields.iter().find(|f| f.key == "layers").unwrap();
        let source = store
            .asset(map["descriptor"]["sourceAssetId"].as_str().unwrap().into())
            .unwrap();
        let place = store
            .create_entity(CreateEntity {
                name: "West".into(),
                entity_type: Some("daena.lore:place".into()),
            })
            .unwrap();
        let locations = json!({"schemaVersion":1,"locations":[{
            "id":Uuid::new_v4().to_string(),"mapEntityId":id,"role":"region","label":"West",
            "anchor":{"kind":"provider-feature","provider":maps::VECTOR_PROVIDER,"featureKind":"geojson-feature",
                "featureId":map["collection"]["features"][0]["id"],"fallbackPoint":[0.5,0.5]},
            "validity":{"from":null,"to":null}
        }]});
        let bytes = store.asset_bytes(source.id).unwrap();
        store
            .apply_map_edit(
                id.clone(),
                descriptor.value.clone(),
                layers.value.clone(),
                bytes,
                source.content_hash,
                &descriptor.revision,
                &layers.revision,
                &source.revision,
                vec![MapLinkMutation {
                    entity_id: place.id.clone(),
                    expected_locations_revision: String::new(),
                    locations: locations.clone(),
                }],
                None,
            )
            .unwrap();
        data["newMaps"] = json!([]);
        data["expectedRevision"] = json!(first.revision);
        data["layout"]["frames"][1]["width"] = json!(300);
        data["layout"]["frames"][0]["x"] = json!(-700);
        assert!(save(&data, "00000000-0000-4000-8000-000000000002").is_err());
        let moved = save(&data, "00000000-0000-4000-8000-000000000003").unwrap();
        assert!(matches!(
            save(&data, "00000000-0000-4000-8000-000000000004"),
            Err(CoreError::Conflict(_))
        ));
        data["expectedRevision"] = json!(moved.revision);
        data["layout"]["frames"][1]["mapId"] = data["layout"]["frames"][0]["mapId"].clone();
        assert!(save(&data, "00000000-0000-4000-8000-000000000005").is_err());
        store.flush_checkpoint("canvas").unwrap();
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&root).unwrap();
        let reopened = &rebuilt.list_fields(moved.entity_id).unwrap()[0];
        assert_eq!(reopened.value, moved.value);
        data["expectedRevision"] = json!(reopened.revision);
        assert_eq!(rebuilt.list_fields(place.id).unwrap()[0].value, locations);
        for map in maps.as_array().unwrap() {
            let fields = rebuilt
                .list_fields(map["id"].as_str().unwrap().into())
                .unwrap();
            assert_eq!(
                fields.iter().find(|f| f.key == "map").unwrap().value,
                map["descriptor"]
            );
            let source = map["descriptor"]["sourceAssetId"].as_str().unwrap();
            let bytes = rebuilt.asset_bytes(source.into()).unwrap();
            let geo: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(
                geo["features"][0]["id"],
                map["collection"]["features"][0]["id"]
            );
            assert_eq!(
                geo["features"][0]["geometry"]["coordinates"][0][2][0].as_f64(),
                Some(6.0)
            );
        }
        let other = maps[1]["id"].as_str().unwrap().to_owned();
        assert!(rebuilt
            .update_entity(other.clone(), None, Some("daena.lore:place".into()))
            .is_err());
        rebuilt.delete_entity(other.clone()).unwrap();
        assert!(rebuilt.purge_entity(other.clone()).is_err());
        data["layout"]["frames"].as_array_mut().unwrap().pop();
        rebuilt
            .save_map_canvas(serde_json::from_value(data).unwrap(), None)
            .unwrap();
        rebuilt.restore_entity(other.clone()).unwrap();
        assert!(rebuilt.get_entity(&other).unwrap().is_some());
        rebuilt.delete_entity(other.clone()).unwrap();
        rebuilt.purge_entity(other).unwrap();
        drop(rebuilt);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn map_canvas_mixed_geometry_and_rejected_imports() {
        let file = json!({"type":"FeatureCollection","features":[
            {"type":"Feature","id":1,"properties":{"name":"Coast","wet":true,"n":12,"note":null},
                "geometry":{"type":"Polygon","coordinates":[[[0,0],[80,0],[80,60],[0,60],[0,0]],[[10,10],[10,20],[20,20],[20,10],[10,10]]]}},
            {"type":"Feature","id":1,"properties":null,"geometry":{"type":"LineString","coordinates":[[1,1],[1000,20]]}},
            {"type":"Feature","id":"1","properties":{"tag":"port"},"geometry":{"type":"MultiPoint","coordinates":[[30,11],[21,32]]}}
        ]});
        let input = serde_json::to_vec(&file).unwrap();
        let first = maps::vector::import_editable(&input).unwrap();
        let second = maps::vector::import_editable(&input).unwrap();
        let features = first["features"].as_array().unwrap();
        assert_eq!(features.len(), 3);
        let layer = &features[0]["properties"]["daena"]["layerId"];
        assert_ne!(
            layer,
            &second["features"][0]["properties"]["daena"]["layerId"]
        );
        let mut keys = BTreeSet::new();
        for shape in features {
            assert_eq!(&shape["properties"]["daena"]["layerId"], layer);
            assert!(keys.insert(shape["id"].as_str().unwrap()));
        }
        let polygon = features
            .iter()
            .find(|f| f["geometry"]["type"] == "Polygon")
            .unwrap();
        assert_eq!(
            polygon["geometry"]["coordinates"].as_array().unwrap().len(),
            2
        );
        assert_eq!(polygon["properties"]["daena"]["name"], "Coast");
        assert_eq!(
            polygon["properties"]["daena"]["custom"],
            json!({"wet":true,"n":12,"note":null})
        );
        assert!(maps::vector::canonicalize_imported_base(&input).is_err());
        let mut bad = file;
        bad["features"][2]["properties"]["tag"] = json!({"nested":1});
        assert!(
            maps::vector::import_editable(&serde_json::to_vec(&bad).unwrap())
                .unwrap_err()
                .to_string()
                .contains("features[2].properties.tag")
        );
        bad["features"][2]["properties"] = json!({});
        bad["features"][2]["geometry"]["type"] = json!("GeometryCollection");
        assert!(maps::vector::import_editable(&serde_json::to_vec(&bad).unwrap()).is_err());
        let oversized = vec![b' '; maps::VECTOR_MAX_BYTES + 1];
        assert!(maps::vector::import_editable(&oversized).is_err());
    }

    #[test]
    fn map_canvas_images_and_vectors_publish_together_and_rebuild() {
        let root = std::env::temp_dir().join(format!("daena-canvas-import-{}", Uuid::new_v4()));
        let store = ProjectStore::open_directory(&root).unwrap();
        let scan = root.join("coast.png");
        let png = maps::encode_transparent_png(100, 80).unwrap();
        std::fs::write(&scan, &png).unwrap();
        let image = canvas::preview_file(&scan).unwrap()["image"].clone();
        let overlay = canvas::preview_file(&scan).unwrap()["image"].clone();
        std::fs::remove_file(scan).unwrap();
        let svg = root.join("bad.svg");
        std::fs::write(
            &svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" onload="x()"/>"#,
        )
        .unwrap();
        assert!(canvas::preview_file(&svg).is_err());
        std::fs::remove_file(svg).unwrap();
        let districts = root.join("districts.geojson");
        std::fs::write(&districts,r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[30,20]},"properties":{"name":"Port"}}]}"#).unwrap();
        let geo = canvas::preview_file(&districts).unwrap()["collection"].clone();
        std::fs::remove_file(districts).unwrap();
        let mut input = board();
        let first = &mut input["newMaps"][0];
        let id = first["id"].as_str().unwrap().to_string();
        first["descriptor"]["coordinateSpace"] =
            json!({"kind":"image","extent":[0,0,100,80],"units":"pixels","origin":"top-left"});
        first["descriptor"]["defaultView"]["center"] = json!([50, 40]);
        first["collection"] = geo.clone();
        first["layers"]["layers"][0]["id"] =
            geo["features"][0]["properties"]["daena"]["layerId"].clone();
        first["descriptor"]["backgrounds"] = json!([{"id":Uuid::new_v4().to_string(),"assetId":image["id"],"name":"Scan","order":0,"opacity":0.5,"locked":true,"visible":true,"extent":[0,0,100,80]}]);
        first["images"] = json!([image]);
        let mut invalid = input.clone();
        invalid["newMaps"][0]["images"][0]["data"] = json!("AAAA");
        let save = |data| store.save_map_canvas(serde_json::from_value(data).unwrap(), None);
        assert!(save(invalid).is_err());
        assert!(store.get_entity(&id).unwrap().is_none());
        let attempted = save(input.clone()).unwrap();
        assert_eq!(attempted.value, input["layout"]);
        let second = &input["newMaps"][1];
        let other = second["id"].as_str().unwrap().to_string();
        let fields = store.list_fields(other.clone()).unwrap();
        let layers = fields.iter().find(|f| f.key == "layers").unwrap();
        let map = fields.iter().find(|f| f.key == "map").unwrap();
        let source = store
            .asset(map.value["sourceAssetId"].as_str().unwrap().into())
            .unwrap();
        let mut descriptor = map.value.clone();
        descriptor["backgrounds"] = json!([{"id":Uuid::new_v4().to_string(),"assetId":overlay["id"],"name":"Detail","order":0,"opacity":0.7,"locked":false,"visible":true,"extent":[50,20,150,100]}]);
        let apply = |value| {
            store.apply_map_edit_with_images(
                other.clone(),
                value,
                layers.value.clone(),
                store.asset_bytes(source.id.clone()).unwrap(),
                source.content_hash.clone(),
                &map.revision,
                &layers.revision,
                &source.revision,
                vec![],
                vec![serde_json::from_value(overlay.clone()).unwrap()],
                None,
            )
        };
        let mut invalid = descriptor.clone();
        invalid["backgrounds"][0]["opacity"] = json!(5);
        assert!(apply(invalid).is_err());
        assert!(store.asset(overlay["id"].as_str().unwrap().into()).is_err());
        apply(descriptor.clone()).unwrap();
        store.flush_checkpoint("canvas imports").unwrap();
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&root).unwrap();
        for asset in [image, overlay] {
            assert_eq!(
                rebuilt
                    .asset_bytes(asset["id"].as_str().unwrap().into())
                    .unwrap(),
                png
            );
        }
        assert_eq!(
            rebuilt
                .list_fields(other)
                .unwrap()
                .iter()
                .find(|f| f.key == "map")
                .unwrap()
                .value,
            descriptor
        );
        let bytes = rebuilt
            .asset_bytes(
                input["newMaps"][0]["descriptor"]["sourceAssetId"]
                    .as_str()
                    .unwrap()
                    .into(),
            )
            .unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), geo);
        drop(rebuilt);
        std::fs::remove_dir_all(root).unwrap();
    }
}
