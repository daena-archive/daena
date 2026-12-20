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

impl ProjectStore {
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
                || map.descriptor["coordinateSpace"]["kind"] != "world"
                || !map.descriptor["backgrounds"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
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
            sources.push((source, hash, canonical.len() as i64, path));
        }
        if !targets.is_empty() {
            return Err(CoreError::Validation("Missing new map for frame".into()));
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
        for (map, (source, hash, size, path)) in input.new_maps.iter().zip(sources) {
            tx.execute(
                insert,
                params![map.id, map.name.trim(), maps::MAP_ENTITY_TYPE, now],
            )?;
            tx.execute("INSERT INTO assets(id,entity_id,namespace,filename,content_hash,size,mime_type,path,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![source,map.id,maps::MAP_NAMESPACE,maps::VECTOR_FILENAME,hash,size,maps::VECTOR_MIME,path,now])?;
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
}
