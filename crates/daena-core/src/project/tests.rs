use super::*;
use crate::{
    ImportDiagnostic, ImportDiagnosticSeverity, ImportSource, ImportSourceKind,
    ImportValidationIssue, ImportValidationSeverity, ImporterIdentity, StagedDocument, StagedLink,
    UnsupportedSourceData, ValidatedImportAsset, ValidatedImportField, ValidatedImportObject,
    ValidatedImportRelationship, ValidatedImportSourceContext,
};
use daena_plugin_api::{MetadataFieldDefinition, RelationshipConstraints, RelationshipUniqueness};
use std::collections::BTreeMap;

fn canonical_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visit(root: &Path, current: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(current).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.file_name().and_then(|name| name.to_str()) == Some(".daena") {
                continue;
            }
            if path.is_dir() {
                visit(root, &path, files);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if relative == "project.json"
                    || relative.starts_with("entities/")
                    || relative.starts_with("plugins/")
                    || relative.starts_with("assets/")
                {
                    files.insert(relative, std::fs::read(path).unwrap());
                }
            }
        }
    }

    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

#[test]
fn directory_session_lock_rejects_second_writer_and_reclaims_dead_owner() {
    let root = std::env::temp_dir().join(format!("daena-lock-{}", Uuid::new_v4()));
    let first = ProjectStore::open_directory(&root).unwrap();
    assert!(matches!(
        ProjectStore::open_directory(&root),
        Err(CoreError::Conflict(message)) if message.contains("already open")
    ));
    drop(first);
    std::fs::write(root.join(".daena/project.lock"), b"").unwrap();
    assert!(matches!(
        ProjectStore::open_directory(&root),
        Err(CoreError::Conflict(message)) if message.contains("already open")
    ));
    std::fs::remove_file(root.join(".daena/project.lock")).unwrap();
    std::fs::write(
        root.join(".daena/project.lock"),
        format!("{}\ndead-owner\n", i32::MAX),
    )
    .unwrap();
    let reclaimed = ProjectStore::open_directory(&root).unwrap();
    drop(reclaimed);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn update_relationship_metadata_validates_and_roundtrips() {
    let root = std::env::temp_dir().join(format!("daena-relationship-metadata-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let source = store
        .create_entity(CreateEntity {
            name: "Artifact".into(),
            entity_type: Some("daena.lore:artifact".into()),
        })
        .unwrap();
    let target = store
        .create_entity(CreateEntity {
            name: "Owner".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    store
        .set_relationship_metadata_schemas(BTreeMap::from([(
            "owned_by".into(),
            vec![
                MetadataFieldDefinition {
                    key: "validFrom".into(),
                    label: "Valid from".into(),
                    field_type: "date".into(),
                    required: Some(true),
                    options: None,
                    one_of: None,
                },
                MetadataFieldDefinition {
                    key: "status".into(),
                    label: "Status".into(),
                    field_type: "enum".into(),
                    required: None,
                    options: Some(vec!["active".into(), "ended".into()]),
                    one_of: None,
                },
            ],
        )]))
        .unwrap();

    let relationship = store
        .create_relationship(RelationshipInput {
            source_id: source.id.clone(),
            target_id: target.id,
            relationship_type: "owned_by".into(),
            metadata: Some(
                serde_json::json!({
                    "validFrom": "2024-01-01",
                    "unknown": "preserved"
                })
                .to_string(),
            ),
        })
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&relationship.metadata).unwrap(),
        serde_json::json!({"validFrom": "2024-01-01", "unknown": "preserved"})
    );

    let replacement_target = store
        .create_entity(CreateEntity {
            name: "Replacement owner".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let original_revision = relationship.revision.clone();
    let update = RelationshipUpdate {
        id: relationship.id.clone(),
        metadata: Some(
            serde_json::json!({
                    "validFrom": "2025-01-01",
                    "status": "active",
                    "unknown": "preserved"
            })
            .to_string(),
        ),
        target_id: Some(replacement_target.id.clone()),
    };
    let request_id = Uuid::new_v4().to_string();
    let updated = store
        .update_relationship_with_options(
            update.clone(),
            Some(&original_revision),
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(updated.id, relationship.id);
    assert_eq!(updated.target_id, replacement_target.id);
    assert_ne!(updated.revision, original_revision);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&updated.metadata).unwrap(),
        serde_json::json!({"validFrom": "2025-01-01", "status": "active", "unknown": "preserved"})
    );

    let repeated = store
        .update_relationship_with_options(update, Some(&original_revision), Some(&request_id))
        .unwrap();
    assert_eq!(repeated.id, updated.id);
    assert_eq!(repeated.revision, updated.revision);

    let stale = store.update_relationship_with_options(
        RelationshipUpdate {
            id: relationship.id.clone(),
            metadata: Some("{}".into()),
            target_id: None,
        },
        Some(&original_revision),
        None,
    );
    assert!(
        matches!(stale, Err(CoreError::Conflict(message)) if message.contains("relationship revision conflict"))
    );

    let invalid_update = store.update_relationship_with_options(
        RelationshipUpdate {
            id: relationship.id.clone(),
            metadata: Some(serde_json::json!({"validFrom": "not-a-date"}).to_string()),
            target_id: None,
        },
        Some(&updated.revision),
        None,
    );
    assert!(
        matches!(invalid_update, Err(CoreError::Validation(message)) if message.contains("validFrom"))
    );

    let missing_required = store.create_relationship(RelationshipInput {
        source_id: source.id.clone(),
        target_id: relationship.target_id.clone(),
        relationship_type: "owned_by".into(),
        metadata: Some("{}".into()),
    });
    assert!(
        matches!(missing_required, Err(CoreError::Validation(message)) if message.contains("validFrom"))
    );

    let invalid_date = store.create_relationship(RelationshipInput {
        source_id: source.id.clone(),
        target_id: relationship.target_id.clone(),
        relationship_type: "owned_by".into(),
        metadata: Some(serde_json::json!({"validFrom": "not-a-date"}).to_string()),
    });
    assert!(
        matches!(invalid_date, Err(CoreError::Validation(message)) if message.contains("validFrom"))
    );

    store
        .flush_checkpoint("relationship metadata test")
        .unwrap();
    let before_recovery = canonical_files(&root);
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    rebuilt
        .flush_checkpoint("relationship metadata recovery test")
        .unwrap();
    assert_eq!(before_recovery, canonical_files(&root));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn relationship_constraints_and_batch_reads() {
    let root =
        std::env::temp_dir().join(format!("daena-relationship-constraints-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let a = store
        .create_entity(CreateEntity {
            name: "A".into(),
            entity_type: Some("person".into()),
        })
        .unwrap();
    let b = store
        .create_entity(CreateEntity {
            name: "B".into(),
            entity_type: Some("person".into()),
        })
        .unwrap();
    let c = store
        .create_entity(CreateEntity {
            name: "C".into(),
            entity_type: Some("person".into()),
        })
        .unwrap();

    store
        .set_relationship_constraints(BTreeMap::from([(
            "parent_of".into(),
            RelationshipConstraints {
                allow_self: false,
                acyclic: true,
                unique: RelationshipUniqueness::Directed,
            },
        )]))
        .unwrap();

    let self_target = store.create_relationship(RelationshipInput {
        source_id: a.id.clone(),
        target_id: a.id.clone(),
        relationship_type: "parent_of".into(),
        metadata: None,
    });
    assert!(matches!(
        self_target,
        Err(CoreError::Broker { code, .. }) if code == "relationship.self"
    ));

    let first = store
        .create_relationship(RelationshipInput {
            source_id: a.id.clone(),
            target_id: b.id.clone(),
            relationship_type: "parent_of".into(),
            metadata: None,
        })
        .unwrap();
    let duplicate = store.create_relationship(RelationshipInput {
        source_id: a.id.clone(),
        target_id: b.id.clone(),
        relationship_type: "parent_of".into(),
        metadata: None,
    });
    assert!(matches!(
        duplicate,
        Err(CoreError::Broker { code, .. }) if code == "relationship.duplicate"
    ));

    store
        .create_relationship(RelationshipInput {
            source_id: b.id.clone(),
            target_id: c.id.clone(),
            relationship_type: "parent_of".into(),
            metadata: None,
        })
        .unwrap();
    let cycle = store.create_relationship(RelationshipInput {
        source_id: c.id.clone(),
        target_id: a.id.clone(),
        relationship_type: "parent_of".into(),
        metadata: None,
    });
    assert!(matches!(
        cycle,
        Err(CoreError::Broker { code, .. }) if code == "relationship.cycle"
    ));

    store
        .set_relationship_constraints(BTreeMap::from([(
            "married_to".into(),
            RelationshipConstraints {
                allow_self: false,
                acyclic: false,
                unique: RelationshipUniqueness::Undirected,
            },
        )]))
        .unwrap();
    let married = store
        .create_relationship(RelationshipInput {
            source_id: b.id.clone(),
            target_id: a.id.clone(),
            relationship_type: "married_to".into(),
            metadata: None,
        })
        .unwrap();
    if Uuid::parse_str(&a.id).unwrap().as_bytes() <= Uuid::parse_str(&b.id).unwrap().as_bytes() {
        assert_eq!(married.source_id, a.id);
        assert_eq!(married.target_id, b.id);
    } else {
        assert_eq!(married.source_id, b.id);
        assert_eq!(married.target_id, a.id);
    }
    let reverse = store.create_relationship(RelationshipInput {
        source_id: a.id.clone(),
        target_id: b.id.clone(),
        relationship_type: "married_to".into(),
        metadata: None,
    });
    assert!(matches!(
        reverse,
        Err(CoreError::Broker { code, .. }) if code == "relationship.duplicate"
    ));

    let retargeted = store
        .update_relationship(RelationshipUpdate {
            id: married.id.clone(),
            metadata: None,
            target_id: Some(c.id.clone()),
        })
        .unwrap();
    if Uuid::parse_str(&married.source_id).unwrap().as_bytes()
        <= Uuid::parse_str(&c.id).unwrap().as_bytes()
    {
        assert_eq!(retargeted.source_id, married.source_id);
        assert_eq!(retargeted.target_id, c.id);
    } else {
        assert_eq!(retargeted.source_id, c.id);
        assert_eq!(retargeted.target_id, married.source_id);
    }

    let missing = Uuid::new_v4().to_string();
    let entities = store
        .get_entities(&[c.id.clone(), missing, a.id.clone()])
        .unwrap();
    assert_eq!(
        entities
            .iter()
            .map(|entity| entity.id.as_str())
            .collect::<Vec<_>>(),
        vec![c.id.as_str(), a.id.as_str()]
    );

    let page = store
        .query_relationships(RelationshipQuery {
            entity_ids: vec![a.id.clone()],
            relationship_types: vec!["parent_of".into()],
            direction: RelationshipQueryDirection::Outgoing,
            offset: Some(0),
            limit: Some(10),
        })
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].id, first.id);

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn physical_map_acceptance_is_atomic_and_request_idempotent() {
    let engine_settings = daena_physical::engine::Settings::from_parts(
        831_429,
        daena_physical::engine::WorldPreset::Earthlike,
        32,
        daena_physical::DEFAULT_RADIUS_METRES,
        290_000,
        daena_physical::planetary::PlanetaryConfiguration::earth_like(),
    );
    let mut progress = daena_physical::NoopProgress;
    let products = daena_physical::engine::generate(engine_settings, &mut progress).unwrap();
    let source = products.source().to_vec();
    let generation = products.generation().unwrap().clone();
    let root = std::env::temp_dir().join(format!("daena-physical-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let request = "00000000-0000-4000-8000-000000000001";
    assert!(store
        .replay_accepted_physical_map(Some(request))
        .unwrap()
        .is_none());
    let accepted = store
        .accept_physical_map(
            "Physical test".into(),
            source.clone(),
            generation.clone(),
            Some("00000000-0000-4000-8000-000000000001"),
        )
        .unwrap();
    let expected_identity = crate::maps::physical::validate_source(&source, &generation)
        .unwrap()
        .identity;
    assert_eq!(accepted.physical_identity, expected_identity);
    let receipt = store
        .replay_accepted_physical_map(Some(request))
        .unwrap()
        .unwrap();
    assert_eq!(receipt.entity.id, accepted.entity.id);
    assert_eq!(receipt.physical_identity, expected_identity);
    let replayed = store
        .accept_physical_map(
            "Physical test".into(),
            source.clone(),
            generation.clone(),
            Some("00000000-0000-4000-8000-000000000001"),
        )
        .unwrap();
    assert_eq!(accepted.entity.id, replayed.entity.id);
    assert_eq!(accepted.physical_identity, replayed.physical_identity);
    assert_eq!(store.list_entities().unwrap().len(), 1);
    assert_eq!(
        store.asset_bytes(accepted.source.id.clone()).unwrap(),
        source
    );
    let descriptor = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        crate::maps::physical::validate_source(&source, &descriptor.value["generation"])
            .unwrap()
            .identity,
        accepted.physical_identity
    );
    store
        .update_entity(
            accepted.entity.id.clone(),
            Some("Renamed presentation".into()),
            None,
        )
        .unwrap();
    let mut presentation = descriptor.clone();
    presentation.value["defaultView"]["zoom"] = serde_json::json!(2);
    store.set_field(presentation).unwrap();
    let presentation_descriptor = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        crate::maps::physical::validate_source(
            &source,
            &presentation_descriptor.value["generation"],
        )
        .unwrap()
        .identity,
        accepted.physical_identity
    );
    let mut identity_change = presentation_descriptor.clone();
    identity_change.value["generation"]["settings"]["targetLandFractionPpm"] =
        serde_json::json!(300_000);
    // A changed identity field no longer matches the stored source, so the
    // edit is rejected by source validation before the immutability check.
    assert!(matches!(
        store.set_field(identity_change),
        Err(CoreError::Validation(message))
            if message.contains("source provenance mismatch")
    ));
    assert_eq!(
        descriptor.value["provider"]["id"],
        crate::maps::PHYSICAL_PROVIDER
    );
    assert_eq!(descriptor.value["sourceAssetId"], accepted.source.id);
    let authored_source_id = descriptor.value["authoredSourceAssetId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(authored_source_id, accepted.source.id);
    assert_eq!(
        store.asset_bytes(authored_source_id.clone()).unwrap(),
        crate::maps::vector::empty_canonical_bytes()
    );
    let layers = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    for layer_id in ["base", "land", "ocean", "lakes", "rivers", "islands", "ice"] {
        assert_eq!(
            layers.value["layers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|layer| layer["id"] == layer_id)
                .and_then(|layer| layer["locked"].as_bool()),
            Some(true)
        );
    }
    assert!(matches!(
        store.update_map_layer(
            accepted.entity.id.clone(),
            "land".into(),
            RasterLayerUpdate {
                name: Some("tampered".into()),
                order: None,
                default_visible: None,
                opacity: None,
                locked: None,
                style: None,
                selector: None,
            },
            &layers.revision,
            None,
        ),
        Err(CoreError::Validation(message)) if message.contains("physical layers are immutable")
    ));
    let mut tampered_layers = layers.clone();
    tampered_layers.value["layers"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|layer| layer["id"] == "land")
        .unwrap()["name"] = serde_json::json!("tampered");
    assert!(matches!(
        store.set_field(tampered_layers),
        Err(CoreError::Validation(message)) if message.contains("physical layer definitions are immutable")
    ));
    let authored_base_feature = serde_json::to_vec(&serde_json::json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "id": "00000000-0000-4000-8000-000000000002",
            "properties": {"daena": {"layerId": "base", "semanticType": "land", "name": null, "style": null, "label": null, "custom": {}}},
            "geometry": {"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]]}
        }]
    }))
    .unwrap();
    let authored_revision = store.asset(authored_source_id.clone()).unwrap().revision;
    let authored_hash = format!("sha256:{:x}", Sha256::digest(&authored_base_feature));
    assert!(matches!(
        store.replace_vector_source(
            authored_source_id.clone(),
            authored_base_feature,
            authored_hash,
            &authored_revision,
            None,
        ),
        Err(CoreError::Validation(message)) if message.contains("physical layers are immutable")
    ));
    assert!(matches!(
        store.accept_physical_map(
            "Different name".into(),
            source.clone(),
            generation,
            Some("00000000-0000-4000-8000-000000000001"),
        ),
        Err(CoreError::Conflict(_))
    ));
    store.flush_checkpoint("physical acceptance test").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.list_entities().unwrap().len(), 1);
    assert_eq!(
        rebuilt.asset_bytes(accepted.source.id.clone()).unwrap(),
        source
    );
    let rebuilt_descriptor = rebuilt
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        crate::maps::physical::validate_source(
            &rebuilt.asset_bytes(accepted.source.id.clone()).unwrap(),
            &rebuilt_descriptor.value["generation"],
        )
        .unwrap()
        .identity,
        accepted.physical_identity
    );
    assert_eq!(
        rebuilt.asset_bytes(authored_source_id).unwrap(),
        crate::maps::vector::empty_canonical_bytes()
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn external_import_commit_is_idempotent_and_survives_clean_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-external-commit-{}", Uuid::new_v4()));
    let source_root =
        std::env::temp_dir().join(format!("daena-external-source-{}", Uuid::new_v4()));
    std::fs::create_dir_all(source_root.join("assets")).unwrap();
    let asset_bytes = b"\x89PNG\r\n\x1a\nfixture";
    std::fs::write(source_root.join("assets/map.png"), asset_bytes).unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let existing = store
        .create_entity(CreateEntity {
            name: "Existing note".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    let generation = store.content_generation().unwrap();
    let importer = ImporterIdentity {
        id: "test.importer".into(),
        version: "1".into(),
        name: "Test importer".into(),
    };
    let source = ImportSource {
        id: "source-root".into(),
        kind: ImportSourceKind::Folder,
        display_name: "Fixture".into(),
    };
    let plan = ValidatedImportPlan {
        schema_version: VALIDATED_IMPORT_PLAN_SCHEMA_VERSION,
        plan_id: "validated-plan".into(),
        candidate_plan_id: "candidate-plan".into(),
        session_id: "session".into(),
        importer,
        source,
        content_generation: generation,
        manifest_fingerprint: "manifest".into(),
        objects: vec![
            ValidatedImportObject {
                staged_object_id: "create-object".into(),
                source_id: "create-source".into(),
                source_path: "Created.md".into(),
                content_hash: "create-hash".into(),
                title: "Created note".into(),
                entity_type: Some("note".into()),
                document: Some(StagedDocument {
                    format: "markdown".into(),
                    body: "# Created note".into(),
                }),
                fields: vec![ValidatedImportField {
                    source_key: "summary".into(),
                    namespace: "test.importer".into(),
                    key: "summary".into(),
                    value: serde_json::Value::String("Imported summary".into()),
                }],
                source_context: ValidatedImportSourceContext {
                    source_kind: "obsidian_markdown".into(),
                    tags: vec!["lore".into()],
                    aliases: vec!["Created alias".into()],
                    links: vec![StagedLink {
                        kind: StagedLinkKind::Internal,
                        target: "Missing note".into(),
                        label: None,
                        resolution: StagedLinkResolution::Missing,
                        resolved_object_id: None,
                        candidate_object_ids: Vec::new(),
                        raw: None,
                    }],
                    ..ValidatedImportSourceContext::default()
                },
                decision: ImportObjectDecision::Create,
            },
            ValidatedImportObject {
                staged_object_id: "mapped-object".into(),
                source_id: "mapped-source".into(),
                source_path: "Mapped.md".into(),
                content_hash: "mapped-hash".into(),
                title: "Mapped note".into(),
                entity_type: existing.entity_type.clone(),
                document: None,
                fields: Vec::new(),
                source_context: ValidatedImportSourceContext::default(),
                decision: ImportObjectDecision::MapToExisting {
                    entity_id: existing.id.clone(),
                    expected_revision: existing.revision.clone(),
                },
            },
            ValidatedImportObject {
                staged_object_id: "skipped-object".into(),
                source_id: "skipped-source".into(),
                source_path: "Skipped.md".into(),
                content_hash: "skipped-hash".into(),
                title: "Skipped note".into(),
                entity_type: Some("note".into()),
                document: None,
                fields: Vec::new(),
                source_context: ValidatedImportSourceContext::default(),
                decision: ImportObjectDecision::Skip,
            },
        ],
        relationships: vec![ValidatedImportRelationship {
            source_staged_object_id: "create-object".into(),
            target_staged_object_id: "mapped-object".into(),
            relationship_type: "references".into(),
            source_kind: "internal".into(),
            source_target: "Mapped".into(),
        }],
        assets: vec![ValidatedImportAsset {
            namespace: None,
            staged_asset_id: "asset-object".into(),
            owner_staged_object_id: "create-object".into(),
            source_path: "assets/map.png".into(),
            filename: "map.png".into(),
            content_hash: format!("sha256:{}", digest_bytes(asset_bytes)),
            size: asset_bytes.len() as u64,
            mime_type: "image/png".into(),
        }],
        unsupported: vec![UnsupportedSourceData {
            source_path: "Unsupported.bin".into(),
            source_kind: "file".into(),
            reason: "unsupported fixture".into(),
            raw_metadata: BTreeMap::new(),
        }],
        diagnostics: vec![ImportDiagnostic {
            severity: ImportDiagnosticSeverity::Warning,
            code: "fixture_diagnostic".into(),
            message: "Fixture diagnostic".into(),
            source_path: Some("Created.md".into()),
            object_id: Some("create-object".into()),
        }],
        warnings: vec![ImportValidationIssue {
            severity: ImportValidationSeverity::Warning,
            code: "fixture_warning".into(),
            message: "Fixture warning".into(),
            source_path: None,
            object_id: None,
            existing_entity_id: None,
        }],
    };

    let request_id = "00000000-0000-4000-8000-000000000001";
    assert!(store
        .commit_external_import(&plan, None, false, request_id)
        .is_err());
    std::fs::write(source_root.join("assets/map.png"), b"changed").unwrap();
    assert!(store
        .commit_external_import(&plan, Some(&source_root), true, request_id)
        .is_err());
    assert_eq!(store.list_entities().unwrap().len(), 1);
    std::fs::write(source_root.join("assets/map.png"), asset_bytes).unwrap();
    let runtime_asset = runtime_asset_path(&root, &plan.assets[0].content_hash).unwrap();
    assert!(store
        .commit_external_import(&plan, Some(&source_root), true, "invalid-request-id")
        .is_err());
    assert!(!runtime_asset.exists());
    let first = store
        .commit_external_import(&plan, Some(&source_root), true, request_id)
        .unwrap();
    let retry = store
        .commit_external_import(&plan, Some(&source_root), true, request_id)
        .unwrap();
    assert_eq!(retry, first);
    assert_eq!(first.created.len(), 1);
    assert_eq!(first.mapped.len(), 1);
    assert_eq!(first.assets.len(), 1);
    assert_eq!(first.relationships.len(), 1);
    assert_eq!(first.decisions.len(), 3);
    assert_eq!(first.fields.len(), 1);
    assert_eq!(first.unsupported.len(), 1);
    assert_eq!(first.missing_references.len(), 1);
    assert_eq!(first.diagnostics.len(), 1);
    assert_eq!(
        first.relationships[0].source_entity_id,
        first.created[0].entity_id
    );
    assert_eq!(first.relationships[0].target_entity_id, existing.id);
    assert_eq!(
        store.asset_bytes(first.assets[0].asset_id.clone()).unwrap(),
        asset_bytes
    );
    assert_eq!(first.skipped_source_paths, vec!["Skipped.md"]);
    assert_eq!(store.list_entities().unwrap().len(), 2);
    let duplicates = store
        .external_import_duplicate_targets(
            "test.importer",
            &[
                ("create-object".into(), "create-source".into()),
                ("mapped-object".into(), "mapped-source".into()),
            ],
        )
        .unwrap();
    assert_eq!(
        duplicates["create-object"],
        vec![first.created[0].entity_id.clone()]
    );
    assert_eq!(duplicates["mapped-object"], vec![existing.id]);

    store
        .flush_checkpoint("external import commit test")
        .unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.list_entities().unwrap().len(), 2);
    assert_eq!(
        rebuilt
            .list_relationships(first.created[0].entity_id.clone())
            .unwrap()
            .len(),
        1
    );
    let rebuilt_duplicates = rebuilt
        .external_import_duplicate_targets(
            "test.importer",
            &[("create-object".into(), "create-source".into())],
        )
        .unwrap();
    assert_eq!(
        rebuilt_duplicates["create-object"],
        vec![first.created[0].entity_id.clone()]
    );
    let rebuilt_assets = rebuilt
        .list_assets(first.created[0].entity_id.clone())
        .unwrap();
    assert_eq!(rebuilt_assets.len(), 1);
    assert_eq!(
        rebuilt.asset_bytes(rebuilt_assets[0].id.clone()).unwrap(),
        asset_bytes
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(source_root).unwrap();
}

#[test]
fn read_only_project_store_reads_while_writer_session_is_open() {
    let root = std::env::temp_dir().join(format!("daena-read-only-{}", Uuid::new_v4()));
    let writer = ProjectStore::open_directory(&root).unwrap();
    let entity = writer
        .create_entity(CreateEntity {
            name: "Independent read".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();

    let reader = ProjectStore::open_read_only(&root).unwrap();
    assert_eq!(reader.list_entities().unwrap()[0].id, entity.id);
    drop(reader);
    drop(writer);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fresh_runtime_starts_with_checkpoint_generation_metadata() {
    let root = std::env::temp_dir().join(format!("daena-runtime-meta-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let metadata = store
        .connection
        .query_row(
            "SELECT schema_version, portable_format_version, content_generation, exported_generation, checkpoint_digest, export_error FROM runtime_meta WHERE key='runtime'",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(metadata.0, RUNTIME_SCHEMA_VERSION);
    assert_eq!(
        metadata.1,
        i64::from(crate::storage::PROJECT_FORMAT_VERSION)
    );
    assert_eq!(metadata.2, 0);
    assert_eq!(metadata.3, 0);
    assert!(metadata.4.is_some());
    assert!(metadata.5.is_none());
    for obsolete in ["sync_state", "dirty_count", "clean_shutdown"] {
        assert!(!store
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('runtime_meta') WHERE name=?1)",
                [obsolete],
                |row| row.get::<_, bool>(0),
            )
            .unwrap());
    }
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_content_mutations_advance_generation_in_the_same_database() {
    let root = std::env::temp_dir().join(format!("daena-runtime-generation-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let generation = |store: &ProjectStore| {
        store
            .connection
            .query_row(
                "SELECT content_generation FROM runtime_meta WHERE key='runtime'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };
    assert_eq!(generation(&store), 0);
    let entity = store
        .create_entity(CreateEntity {
            name: "Generation owner".into(),
            entity_type: None,
        })
        .unwrap();
    assert_eq!(generation(&store), 1);
    store
        .update_entity(entity.id, Some("Updated generation owner".into()), None)
        .unwrap();
    assert_eq!(generation(&store), 2);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn completed_export_installs_checkpoint_manifest_before_advancing_state() {
    let root = std::env::temp_dir().join(format!("daena-checkpoint-export-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Checkpoint owner".into(),
            entity_type: None,
        })
        .unwrap();
    let flushed_generation = store.flush_checkpoint("checkpoint test").unwrap();
    let checkpoint_path = root.join(crate::storage::CHECKPOINT_MANIFEST_FILE);
    let checkpoint =
        crate::storage::read_json::<crate::storage::CheckpointManifest>(&checkpoint_path).unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    let state = store
        .connection
        .query_row(
            "SELECT content_generation, exported_generation, checkpoint_digest FROM runtime_meta WHERE key='runtime'",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(state.0, checkpoint.content_generation);
    assert_eq!(state.1, checkpoint.content_generation);
    assert_eq!(flushed_generation, checkpoint.content_generation);
    assert!(state.2.is_some());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_handle_flushes_without_borrowing_the_live_store() {
    let root = std::env::temp_dir().join(format!("daena-checkpoint-handle-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Detached barrier".into(),
            entity_type: None,
        })
        .unwrap();

    let handle = store.checkpoint_handle().unwrap();
    let generation = handle.flush_checkpoint("detached checkpoint test").unwrap();
    assert_eq!(generation, 1);
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    let checkpoint: crate::storage::CheckpointManifest =
        crate::storage::read_json(&root.join(crate::storage::CHECKPOINT_MANIFEST_FILE)).unwrap();
    assert_eq!(checkpoint.content_generation, generation);

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn concurrent_checkpoint_handles_share_the_export_worker() {
    let root = std::env::temp_dir().join(format!("daena-checkpoint-race-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Concurrent barrier".into(),
            entity_type: None,
        })
        .unwrap();

    let first = store.checkpoint_handle().unwrap();
    let second = store.checkpoint_handle().unwrap();
    let first = std::thread::spawn(move || first.flush_checkpoint("first concurrent barrier"));
    let second = std::thread::spawn(move || second.flush_checkpoint("second concurrent barrier"));
    assert!(first.join().unwrap().is_ok());
    assert!(second.join().unwrap().is_ok());
    assert_eq!(store.sync_summary().unwrap().state, "clean");

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn runtime_asset_bytes_survive_an_interrupted_export() {
    let root = std::env::temp_dir().join(format!("daena-runtime-asset-{}", Uuid::new_v4()));
    let source = std::env::temp_dir().join(format!("daena-asset-source-{}", Uuid::new_v4()));
    std::fs::write(&source, b"durable runtime asset").unwrap();

    let mut store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Asset owner".into(),
            entity_type: None,
        })
        .unwrap();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id,
            namespace: "lore".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "durable.bin".into(),
            mime_type: "application/octet-stream".into(),
            provenance: None,
        })
        .unwrap();
    assert!(!root.join(&asset.path).exists());
    drop(store);
    std::fs::remove_file(&source).unwrap();

    let reopened = ProjectStore::open_directory(&root).unwrap();
    reopened
        .flush_checkpoint("recover interrupted asset export")
        .unwrap();
    assert_eq!(
        std::fs::read(root.join(&asset.path)).unwrap(),
        b"durable runtime asset"
    );
    assert_eq!(reopened.sync_summary().unwrap().state, "clean");

    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn previous_runtime_schema_is_reset_required() {
    let root = std::env::temp_dir().join(format!("daena-runtime-reset-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let mismatched = RUNTIME_SCHEMA_VERSION.wrapping_add(1);
    store
        .connection
        .execute(
            "UPDATE runtime_meta SET schema_version=?1 WHERE key='runtime'",
            [mismatched],
        )
        .unwrap();
    drop(store);
    assert!(matches!(
        ProjectStore::open_directory(&root),
        Err(CoreError::ResetRequired(_))
    ));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn backup_copy_rejects_concurrent_changes_and_can_retry() {
    use super::recovery::AFTER_BACKUP_COPY;
    let (root, mut store, _) = protected_checkpoint_fixture();
    let out = root.with_extension("output");
    let marker = std::fs::read(root.join("checkpoint.json")).unwrap();
    AFTER_BACKUP_COPY.with(|hook| {
        hook.set(Some(|root, _| {
            std::fs::write(root.join("checkpoint.json"), "newer source")?;
            Ok(())
        }))
    });
    assert!(store.portable_backup_after_checkpoint(&out).is_err());
    assert_eq!(
        std::fs::read(root.join("checkpoint.json")).unwrap(),
        b"newer source"
    );
    std::fs::write(root.join("checkpoint.json"), marker).unwrap();
    AFTER_BACKUP_COPY.with(|hook| {
        hook.set(Some(|_, stage| {
            std::fs::write(stage.join("project.json"), "broken destination")?;
            Ok(())
        }))
    });
    assert!(store.portable_backup_after_checkpoint(&out).is_err());
    AFTER_BACKUP_COPY.with(|hook| {
        hook.set(Some(|_, stage| {
            std::fs::write(stage.join("index.sqlite"), "altered database")?;
            Ok(())
        }))
    });
    assert!(store.recovery_backup_to(&out).is_err());
    AFTER_BACKUP_COPY.with(|hook| {
        hook.set(Some(|_, stage| {
            std::fs::write(stage.join("recovery.json"), "altered marker")?;
            Ok(())
        }))
    });
    assert!(store.recovery_backup_to(&out).is_err());
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    store.portable_backup_to(&out).unwrap();
    store.recovery_backup_to(&out).unwrap();
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 2);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn recovery_retention_preserves_manual_modified_and_selected_copies() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let dir = root.join(".daena/backups");
    let manual = PathBuf::from(store.recovery_backup_to(&dir).unwrap());
    let legacy = dir.join("legacy");
    std::fs::create_dir(&legacy).unwrap();
    std::fs::write(legacy.join("index.sqlite"), "legacy").unwrap();
    let modified = PathBuf::from(store.archive_current_runtime().unwrap());
    std::fs::write(modified.join("notes"), "private").unwrap();
    let damaged = PathBuf::from(store.archive_current_runtime().unwrap());
    std::fs::write(damaged.join("index.sqlite"), "damaged").unwrap();
    let copies = (0..7)
        .map(|_| PathBuf::from(store.archive_current_runtime().unwrap()))
        .collect::<Vec<_>>();
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Later".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("later").unwrap();
    store.restore_recovery_backup(&copies[0]).unwrap();
    assert_eq!(store.list_documents(id).unwrap()[0].body.trim(), "Original");
    assert!(copies[0].exists());
    assert!(!copies[1].exists() && !copies[2].exists());
    assert!(copies[3..].iter().all(|c| c.exists()));
    let latest = store.archive_current_runtime().unwrap();
    store.prune_archives(Path::new(&latest), None, 1).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6);
    assert!(Path::new(&latest).is_dir());
    assert!(manual.join("index.sqlite").is_file());
    assert!(legacy.join("index.sqlite").exists());
    assert_eq!(std::fs::read(modified.join("notes")).unwrap(), b"private");
    assert_eq!(
        std::fs::read(damaged.join("index.sqlite")).unwrap(),
        b"damaged"
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn recovery_copy_restores_assets_rotates_epoch_and_rebuilds_without_runtime() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "source.txt", "text/plain"),
            b"source".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("before backup").unwrap();
    let backup = PathBuf::from(store.recovery_backup_to(&out).unwrap());
    let original_epoch = store.database_epoch().to_string();
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Later".into(),
            format: None,
        })
        .unwrap();
    let latest = store.flush_checkpoint("later").unwrap();
    std::fs::remove_file(runtime_asset_path(&root, &asset.content_hash).unwrap()).unwrap();
    store.restore_recovery_backup(&backup).unwrap();
    assert_ne!(store.database_epoch(), original_epoch);
    assert!(store.content_generation().unwrap() > latest);
    assert_eq!(
        store
            .trusted_checkpoint(&root)
            .unwrap()
            .0
            .content_generation,
        store.content_generation().unwrap()
    );
    assert_eq!(
        store.list_documents(id.clone()).unwrap()[0].body.trim(),
        "Original"
    );
    assert_eq!(store.asset_bytes(asset.id.clone()).unwrap(), b"source");
    let archive = std::fs::read_dir(root.join(".daena/backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(archive.join("recovery.json").exists());
    std::fs::rename(archive, out.join("archive")).unwrap();
    let archive = out.join("archive");
    let restored = canonical_files(&root);
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let mut rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.asset_bytes(asset.id.clone()).unwrap(), b"source");
    assert_eq!(
        rebuilt.list_documents(id.clone()).unwrap()[0].body.trim(),
        "Original"
    );
    assert_eq!(canonical_files(&root), restored);
    rebuilt.restore_recovery_backup(archive).unwrap();
    assert_eq!(rebuilt.list_documents(id).unwrap()[0].body.trim(), "Later");
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn recovery_copy_rescues_damaged_assets_without_touching_originals() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "source.txt", "text/plain"),
            b"verified".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("before damage").unwrap();
    let backup = PathBuf::from(store.recovery_backup_to(&out).unwrap());
    let runtime = runtime_asset_path(&root, &asset.content_hash).unwrap();
    let portable = root.join(&asset.path);
    let epoch = store.database_epoch().to_string();
    for missing in [false, true] {
        if missing {
            std::fs::remove_file(&runtime).unwrap();
            std::fs::remove_file(&portable).unwrap();
        } else {
            std::fs::write(&runtime, "damaged").unwrap();
        }
        let original = canonical_files(&root);
        assert!(store.restore_recovery_backup(&backup).is_err());
        let review = store.review_checkpoint().unwrap();
        assert!(review.local_error.is_some() && review.external_error.is_some());
        let copy = PathBuf::from(store.restore_recovery_copy(&backup).unwrap());
        assert_ne!(copy, root);
        assert!(!copy.join(".daena").exists());
        let recovered = ProjectStore::open_directory(&copy).unwrap();
        assert_ne!(recovered.database_epoch(), epoch);
        assert_eq!(
            recovered.asset_bytes(asset.id.clone()).unwrap(),
            b"verified"
        );
        assert_eq!(
            recovered.list_documents(id.clone()).unwrap()[0].body.trim(),
            "Original"
        );
        recovered.flush_checkpoint("recovered copy").unwrap();
        drop(recovered);
        std::fs::remove_dir_all(copy.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&copy).unwrap();
        assert_eq!(rebuilt.asset_bytes(asset.id.clone()).unwrap(), b"verified");
        drop(rebuilt);
        std::fs::remove_dir_all(copy).unwrap();
        assert_eq!(canonical_files(&root), original);
        assert_eq!(store.database_epoch(), epoch);
        if missing {
            assert!(!runtime.exists() && !portable.exists());
        } else {
            assert_eq!(std::fs::read(&runtime).unwrap(), b"damaged");
        }
    }
    std::fs::write(
        backup
            .join("assets")
            .join(asset_digest(&asset.content_hash).unwrap()),
        "bad",
    )
    .unwrap();
    assert!(store.restore_recovery_copy(&backup).is_err());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn recovery_copy_rejects_corruption_missing_assets_and_failed_publication() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "source.txt", "text/plain"),
            b"source".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("before backup").unwrap();
    let backup = PathBuf::from(store.recovery_backup_to(&out).unwrap());
    let epoch = store.database_epoch().to_owned();
    let tree = canonical_files(&root);
    let bytes = backup
        .join("assets")
        .join(asset.content_hash.strip_prefix("sha256:").unwrap());
    std::fs::write(&bytes, b"broken").unwrap();
    assert!(store.restore_recovery_backup(&backup).is_err());
    std::fs::remove_file(&bytes).unwrap();
    assert!(store.restore_recovery_backup(&backup).is_err());
    std::fs::write(&bytes, b"source").unwrap();
    std::fs::write(backup.join("index.sqlite"), b"broken").unwrap();
    assert!(store.restore_recovery_backup(&backup).is_err());
    assert!(store.recovery_backup_to(root.join("assets")).is_err());
    assert!(store.recovery_backup_to(root.join("project.json")).is_err());
    assert_eq!(store.database_epoch(), epoch);
    assert_eq!(canonical_files(&root), tree);
    assert!(store.export_worker.is_some());
    store.flush_checkpoint("still writable").unwrap();
    std::fs::remove_file(runtime_asset_path(&root, &asset.content_hash).unwrap()).unwrap();
    assert!(store.recovery_backup_to(&out).is_err());
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

// Run on a disposable volume with less than 8 MiB free or a read-only
// mount. This test never fills the host drive or changes mount permissions.
#[test]
#[ignore = "requires DAENA_TEST_BACKUP_VOLUME and DAENA_TEST_VOLUME_ERROR"]
fn destination_volume_backup_failures() {
    let volume = PathBuf::from(std::env::var_os("DAENA_TEST_BACKUP_VOLUME").unwrap());
    assert!(volume.is_dir());
    let expected = std::env::var("DAENA_TEST_VOLUME_ERROR").unwrap();
    let (root, mut store, id) = protected_checkpoint_fixture();
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "volume.bin", "application/octet-stream"),
            vec![7; 8 * 1024 * 1024],
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("volume fixture").unwrap();
    let tree = canonical_files(&root);
    let dest = volume.join(format!("test-{}", Uuid::new_v4()));
    for error in [
        store.portable_backup_to(&dest).unwrap_err(),
        store.recovery_backup_to(&dest).unwrap_err(),
    ] {
        eprintln!("Destination returned {error}");
        assert!(
            error.to_string().to_ascii_lowercase().contains(&expected),
            "{error}"
        );
    }
    if dest.try_exists().unwrap() {
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 0);
        std::fs::remove_dir(&dest).unwrap();
    }
    assert_eq!(canonical_files(&root), tree);
    let retry = root.with_extension("retry");
    let portable = store.portable_backup_to(&retry).unwrap();
    let recovery = store.recovery_backup_to(&retry).unwrap();
    store.restore_recovery_backup(recovery).unwrap();
    assert_eq!(
        store.asset_bytes(asset.id.clone()).unwrap(),
        vec![7; 8 * 1024 * 1024]
    );
    drop(store);
    let copy = ProjectStore::open_directory(portable).unwrap();
    assert_eq!(
        copy.asset_bytes(asset.id).unwrap(),
        vec![7; 8 * 1024 * 1024]
    );
    drop(copy);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(retry).unwrap();
}

#[test]
fn document_store_disk_full_does_not_acknowledge_and_can_retry() {
    let (root, store, id) = protected_checkpoint_fixture();
    let generation = store.content_generation().unwrap();
    let pages: i64 = store
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    let previous: i64 = store
        .connection
        .query_row("PRAGMA max_page_count", [], |row| row.get(0))
        .unwrap();
    store
        .connection
        .pragma_update(None, "max_page_count", pages)
        .unwrap();
    let failure = store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "a".repeat(512 * 1024),
            format: None,
        })
        .unwrap_err();
    assert!(
        matches!(failure,CoreError::Database(ref error) if error.sqlite_error_code()==Some(rusqlite::ErrorCode::DiskFull)),
        "{failure}"
    );
    assert_eq!(store.content_generation().unwrap(), generation);
    assert_eq!(
        store.list_documents(id.clone()).unwrap()[0].body.trim(),
        "Original"
    );
    store
        .connection
        .pragma_update(None, "max_page_count", previous)
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Retry".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("after disk full").unwrap();
    drop(store);
    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(reopened.list_documents(id).unwrap()[0].body.trim(), "Retry");
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn recovery_copy_rejects_another_project_and_unverified_legacy_database() {
    let (root, mut store, _) = protected_checkpoint_fixture();
    let (other, mut source, _) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let backup = PathBuf::from(source.recovery_backup_to(&out).unwrap());
    let original = canonical_files(&root);
    assert!(store.restore_recovery_backup(&backup).is_err());
    std::fs::remove_file(backup.join("recovery.json")).unwrap();
    let err = store.restore_recovery_backup(&backup).unwrap_err();
    assert!(err.to_string().contains("Missing recovery.json"));
    assert_eq!(canonical_files(&root), original);
    drop(store);
    drop(source);
    for path in [root, other, out] {
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn recovery_copy_busy_install_rolls_back_portable_files_and_keeps_writer() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let backup = store.recovery_backup_to(&out).unwrap();
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Later".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("latest").unwrap();
    let epoch = store.database_epoch().to_owned();
    let tree = canonical_files(&root);
    // A read transaction on the destination prevents sqlite3_backup_init
    // from installing the candidate, after portable publication has begun.
    store
        .connection
        .execute_batch("BEGIN; SELECT * FROM runtime_meta;")
        .unwrap();
    let failure = store.restore_recovery_backup(&backup).unwrap_err();
    store.connection.execute_batch("ROLLBACK").unwrap();
    assert!(
        failure.to_string().contains("in use") || failure.to_string().contains("busy"),
        "{failure}"
    );
    assert_eq!(canonical_files(&root), tree);
    assert_eq!(store.database_epoch(), epoch);
    assert_eq!(
        store.list_documents(id.clone()).unwrap()[0].body.trim(),
        "Later"
    );
    store
        .save_document(SaveDocument {
            entity_id: id,
            body: "Retry".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("retry").unwrap();
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn portable_backup_respects_active_export_and_reclaims_only_abandoned_staging() {
    let (root, store, _) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let active = crate::sync::SyncExporter::begin(&root, &Uuid::new_v4().to_string()).unwrap();
    assert!(store.portable_backup_after_checkpoint(&out).is_err());
    assert!(!out.exists());
    drop(active);
    drop(store);
    let make_stage = || {
        let id = Uuid::new_v4().to_string();
        let stage = root.join(".daena/checkpoints").join(&id);
        std::fs::create_dir(&stage).unwrap();
        std::fs::write(stage.join("staging-id"), &id).unwrap();
        stage
    };
    let abandoned = make_stage();
    let retained = make_stage();
    std::fs::create_dir(retained.join("backup")).unwrap();
    let unknown = make_stage();
    std::fs::write(unknown.join("staging-id"), "unknown").unwrap();
    std::fs::write(
        root.join(".daena/export.lock"),
        format!("{}\nowner\nguarded", std::process::id()),
    )
    .unwrap();
    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert!(!abandoned.exists());
    assert!(retained.exists() && unknown.exists());
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_backup_pins_clean_generation_and_writers_use_full_sync() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let worker =
        ProjectStore::open_checkpoint_writer(project_database_path(&root), root.clone()).unwrap();
    for db in [&store, &worker] {
        assert_eq!(
            db.connection
                .query_row("PRAGMA synchronous", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
    drop(worker);
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    store
        .save_document(SaveDocument {
            entity_id: id,
            body: "Later".into(),
            format: None,
        })
        .unwrap();
    assert!(store.portable_backup_after_checkpoint(&out).is_err());
    assert!(!out.exists());
    let backup = store.portable_backup_to(&out).unwrap();
    assert_eq!(canonical_files(&root), canonical_files(Path::new(&backup)));
    assert!(store
        .portable_backup_after_checkpoint(root.join("assets"))
        .is_err());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
#[ignore = "local WAL durability comparison"]
fn document_save_synchronization_cost() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    for mode in ["NORMAL", "FULL"] {
        store
            .connection
            .pragma_update(None, "synchronous", mode)
            .unwrap();
        let mut times = Vec::new();
        for n in 0..105 {
            let input = SaveDocument {
                entity_id: id.clone(),
                body: format!("{mode} {n} {}", "a".repeat(4096)),
                format: None,
            };
            let start = std::time::Instant::now();
            store.save_document(input).unwrap();
            if n >= 5 {
                times.push(start.elapsed());
            }
        }
        times.sort();
        eprintln!("{mode} median {:?}, p95 {:?}", times[49], times[94]);
    }
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_backup_flushes_pending_runtime_changes_before_serializing() {
    let root = std::env::temp_dir().join(format!("daena-portable-backup-{}", Uuid::new_v4()));
    let backup_dir = std::env::temp_dir().join(format!("daena-backup-output-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Backup owner".into(),
            entity_type: None,
        })
        .unwrap();

    let backup = store.portable_backup_to(&backup_dir).unwrap();
    assert!(Path::new(&backup).join("project.json").is_file());
    let entity_file = std::fs::read_dir(Path::new(&backup).join("entities"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("entity.json");
    assert!(std::fs::read_to_string(entity_file)
        .unwrap()
        .contains("Backup owner"));

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(backup_dir).unwrap();
}

#[test]
fn portable_backup_restore_archives_clean_target_and_fences_previous_requests() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let out = root.with_extension("copies");
    let entry = store
        .create_entity(CreateEntity {
            name: "Blank".into(),
            entity_type: None,
        })
        .unwrap();
    let backup = store.portable_backup_to(&out).unwrap();
    let epoch = store.database_epoch().to_string();
    let revision = store.list_documents(id.clone()).unwrap()[0]
        .revision
        .clone();
    let request = Uuid::new_v4().to_string();
    let save = SaveEntry {
        document: SaveDocument {
            entity_id: entry.id.clone(),
            body: "Later".into(),
            format: None,
        },
        fields: vec![],
    };
    store
        .save_entry_with_options(save.clone(), Some(""), Some(&request))
        .unwrap();
    let generation = store.flush_checkpoint("clean before restore").unwrap();
    let backups = root.join(".daena/backups");
    std::fs::remove_dir(&backups).unwrap();
    std::fs::write(&backups, "unavailable").unwrap();
    assert!(store.restore(backup.clone()).is_err());
    assert_eq!(store.database_epoch(), epoch);
    assert!(store.entry_save_receipt(&request).unwrap().is_some());
    std::fs::remove_file(&backups).unwrap();
    store.restore(backup).unwrap();
    let archive = std::fs::read_dir(&backups)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(archive.join("recovery.json").exists());
    assert_ne!(store.database_epoch(), epoch);
    assert_ne!(
        store.list_documents(id.clone()).unwrap()[0].revision,
        revision
    );
    assert!(store.flush_checkpoint("restored").unwrap() > generation);
    drop(store);
    let mut store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.entry_save_receipt(&request).unwrap().is_none());
    assert!(matches!(
        store.save_entry_with_options(save, Some(""), Some(&request)),
        Err(CoreError::Conflict(_))
    ));
    assert!(store.list_documents(entry.id.clone()).unwrap().is_empty());
    let payload = store.export_json().unwrap();
    let restore = Uuid::new_v4().to_string();
    // A busy destination rejects the final copy, including its new epoch
    // and receipt. The exact same request must still be able to commit.
    let before = store.database_epoch().to_string();
    store
        .connection
        .execute_batch("BEGIN; SELECT * FROM runtime_meta;")
        .unwrap();
    assert!(store
        .restore_payload_with_request(&payload, Some(&restore))
        .is_err());
    store.connection.execute_batch("ROLLBACK").unwrap();
    assert_eq!(store.database_epoch(), before);
    assert_eq!(store.export_json().unwrap(), payload);
    store
        .restore_payload_with_request(&payload, Some(&restore))
        .unwrap();
    assert_ne!(store.database_epoch(), before);
    let next = store.database_epoch().to_string();
    store
        .restore_payload_with_request(&payload, Some(&restore))
        .unwrap();
    assert_eq!(store.database_epoch(), next);
    assert!(store
        .restore_payload_with_request("{}", Some(&restore))
        .is_err());
    store.restore_recovery_backup(archive).unwrap();
    assert_eq!(store.list_documents(entry.id).unwrap()[0].body, "Later");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn portable_backup_restores_from_files_without_runtime_database() {
    let source_root =
        std::env::temp_dir().join(format!("daena-portable-source-{}", Uuid::new_v4()));
    let target_root =
        std::env::temp_dir().join(format!("daena-portable-target-{}", Uuid::new_v4()));
    let output =
        std::env::temp_dir().join(format!("daena-portable-restore-output-{}", Uuid::new_v4()));
    let source = ProjectStore::open_directory(&source_root).unwrap();
    let entity = source
        .create_entity(CreateEntity {
            name: "Portable source".into(),
            entity_type: None,
        })
        .unwrap();
    let asset = source
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "attachment.txt", "text/plain"),
            b"Only in backup".to_vec(),
            None,
            None,
        )
        .unwrap();
    let backup = source.portable_backup_to(&output).unwrap();
    drop(source);
    std::fs::remove_dir_all(source_root).unwrap();

    let mut target = ProjectStore::open_directory(&target_root).unwrap();
    let file = Path::new(&backup).join(&asset.path);
    std::fs::write(&file, "wrong data").unwrap();
    assert!(target.restore(backup.clone()).is_err());
    assert!(target.list_entities().unwrap().is_empty());
    std::fs::write(&file, "Only in backup").unwrap();
    target.restore(backup).unwrap();
    target.flush_checkpoint("restored attachments").unwrap();
    assert_eq!(target.list_entities().unwrap()[0].name, "Portable source");
    assert_eq!(
        target.asset_bytes(asset.id.clone()).unwrap(),
        b"Only in backup"
    );
    drop(target);
    std::fs::remove_dir_all(target_root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&target_root).unwrap();
    assert_eq!(rebuilt.asset_bytes(asset.id).unwrap(), b"Only in backup");
    drop(rebuilt);
    std::fs::remove_dir_all(target_root).unwrap();
    std::fs::remove_dir_all(output).unwrap();
}

#[test]
fn portable_backup_rejects_invalid_canonical_files() {
    let root = std::env::temp_dir().join(format!("daena-invalid-backup-{}", Uuid::new_v4()));
    let output =
        std::env::temp_dir().join(format!("daena-invalid-backup-output-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store.flush_checkpoint("test export").unwrap();
    std::fs::write(root.join("project.json"), b"{ invalid json").unwrap();

    assert!(matches!(
        store.backup_to(&output),
        Err(CoreError::NotFound(_))
            | Err(CoreError::Serialization(_))
            | Err(CoreError::Validation(_))
            | Err(CoreError::Conflict(_))
    ));
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    let _ = std::fs::remove_dir_all(output);
}

#[test]
fn rebuilding_disposable_index_invalidates_revisions_by_epoch() {
    let root = std::env::temp_dir().join(format!("daena-epoch-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Epoch owner".into(),
            entity_type: None,
        })
        .unwrap();
    let revision = entity.revision;
    drop(store);
    std::fs::remove_file(root.join(".daena/index.sqlite")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    let rebuilt_revision = rebuilt.list_entities().unwrap()[0].revision.clone();
    assert_ne!(revision, rebuilt_revision);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn request_id_reuse_with_different_entity_input_fails_closed() {
    let root = std::env::temp_dir().join(format!("daena-request-fingerprint-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let request_id = Uuid::new_v4().to_string();
    store
        .create_entity_with_request(
            CreateEntity {
                name: "First request".into(),
                entity_type: None,
            },
            Some(&request_id),
        )
        .unwrap();
    let retry = store.create_entity_with_request(
        CreateEntity {
            name: "Incompatible retry".into(),
            entity_type: None,
        },
        Some(&request_id),
    );
    assert!(
        matches!(retry, Err(CoreError::Conflict(message)) if message.contains("different inputs"))
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn creates_entities_and_rejects_empty_names() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Eldermere".into(),
            entity_type: None,
        })
        .unwrap();
    assert_eq!(store.list_entities().unwrap()[0].id, entity.id);
    assert!(store
        .create_entity(CreateEntity {
            name: "  ".into(),
            entity_type: None
        })
        .is_err());
}

#[test]
fn recovery_copy_is_markdown_and_stays_outside_canonical_sources() {
    let root = std::env::temp_dir().join(format!("daena-recovery-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Recovery record".into(),
            entity_type: None,
        })
        .unwrap();
    let path = store
        .save_recovery_copy(&entity.id, "Draft\r\nwithout final newline")
        .unwrap();
    assert!(path.starts_with(".daena/conflicts/") && path.ends_with(".md"));
    assert_eq!(
        std::fs::read_to_string(root.join(&path)).unwrap(),
        "Draft\nwithout final newline\n"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_history_pages_keep_the_original_tip_and_deleted_entry_names() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    let git = |args: &[&str]| {
        let result = store.run_git(args).unwrap();
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim().to_owned()
    };
    git(&["config", "user.name", "Page test"]);
    git(&["config", "user.email", "tests@daena.local"]);
    git(&["config", "commit.gpgsign", "false"]);
    let entity = store
        .create_entity(CreateEntity {
            name: "Earlier name".into(),
            entity_type: None,
        })
        .unwrap();
    store.git_commit("First version".into(), None).unwrap();
    let root = git(&["rev-parse", "HEAD"]);
    let path = format!("entities/{}/entity.json", entity.id);
    let initial = store.git_show_changes(&root).unwrap();
    assert!(initial
        .iter()
        .any(|c| c.status == "A" && c.entity_name.as_deref() == Some("Earlier name")));
    git(&["rm", "--", &path]);
    git(&["commit", "-qm", "Removed"]);
    let deleted = git(&["rev-parse", "HEAD"]);
    let changes = store.git_show_changes(&deleted).unwrap();
    assert_eq!(changes[0].entity_name.as_deref(), Some("Earlier name"));
    assert!(store
        .git_show_diff(&deleted, &path)
        .unwrap()
        .contains("Earlier name"));
    let tree = git(&["rev-parse", "HEAD^{tree}"]);
    let mut tip = deleted;
    for n in 0..49 {
        tip = git(&[
            "commit-tree",
            &tree,
            "-p",
            &tip,
            "-m",
            &format!("Entry {n}"),
        ]);
    }
    git(&["update-ref", "HEAD", &tip]);
    let page = store.git_log().unwrap();
    assert_eq!(page.len(), 50);
    assert_eq!(page[0].hash, tip);
    assert_eq!(page[49].subject, "Removed");
    git(&["commit", "--allow-empty", "-qm", "Arrived later"]);
    let tail = store.git_log_page(Some(&tip), 50).unwrap();
    assert_eq!(tail.len(), 1);
    assert_eq!(tail[0].hash, root);
    assert!(store.git_log_page(Some("--all"), 50).is_err());
    let merge = git(&[
        "commit-tree",
        &tree,
        "-p",
        &tip,
        "-p",
        &root,
        "-m",
        "No file changes",
    ]);
    assert!(store.git_show_changes(&merge).unwrap().is_empty());
}

#[test]
#[ignore = "large disposable Git tree and full portable rebuild"]
fn git_snapshot_large_tree_and_portable_rebuild() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = ProjectStore::open_directory(root).unwrap();
    store.git_init().unwrap();
    let git = |args: &[&str]| {
        let output = store.run_git(args).unwrap();
        assert!(
            output.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@daena.local"]);
    git(&["config", "commit.gpgsign", "false"]);
    let entity = store
        .create_entity(CreateEntity {
            name: "Template".into(),
            entity_type: None,
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "History ".repeat(1024),
            format: Some("markdown".into()),
        })
        .unwrap();
    let mut snapshot = store.export_snapshot().unwrap();
    for n in 1..1000 {
        let id = Uuid::new_v4().to_string();
        snapshot.entities.push(Entity {
            id: id.clone(),
            name: format!("Chapter {n}"),
            ..entity.clone()
        });
        snapshot.documents.push(Document {
            id: Uuid::new_v4().to_string(),
            entity_id: id,
            ..snapshot.documents[0].clone()
        });
    }
    store
        .import_snapshot_with_mode_and_sync_with_request_and_search(
            &snapshot, true, true, None, false,
        )
        .unwrap();
    store.flush_checkpoint("large tree").unwrap();
    git(&["add", "--all"]);
    git(&["commit", "-qm", "Long history"]);
    let hash = git(&["rev-parse", "HEAD"]);
    let cache = tempfile::tempdir().unwrap();
    let job = SnapshotRead {
        cache: cache.path(),
        scopes: &crate::RecordScopes::default(),
        cancelled: &std::sync::atomic::AtomicBool::new(false),
    };
    let past = store.git_open_snapshot(&hash, &job).unwrap();
    assert_eq!(past.snapshot.entities.len(), 1000);
    assert_eq!(past.snapshot.documents.len(), 1000);
    assert!(past
        .snapshot
        .entities
        .iter()
        .any(|e| e.name == "Chapter 999"));
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(root).unwrap();
    assert_eq!(rebuilt.list_entities().unwrap().len(), 1000);
    assert_eq!(rebuilt.export_snapshot().unwrap().documents.len(), 1000);
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
}

#[test]
fn git_snapshot_review_detects_concurrent_editor_and_external_edits() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    let make = |name: &str| {
        store
            .create_entity(CreateEntity {
                name: name.into(),
                entity_type: None,
            })
            .unwrap()
    };
    let a = make("Left");
    let b = make("Right");
    let old = store.git_staging_preview().unwrap();
    store
        .update_entity(a.id, Some("New draft".into()), None)
        .unwrap();
    let external = temp.path().join(format!("entities/{}/entity.json", b.id));
    std::fs::write(&external, "External edit").unwrap();
    assert!(store.flush_checkpoint("save both editors").is_err());
    assert!(store
        .git_commit_reviewed("Stale".into(), None, Some(&old.review_token))
        .is_err());
    assert_eq!(std::fs::read_to_string(external).unwrap(), "External edit");
    assert!(store.git_staged_paths().unwrap().is_empty());
    assert!(store.git_log().unwrap().is_empty());
}

#[test]
fn git_snapshot_inspection_uses_exact_selection_and_historical_map_assets() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@daena.local"),
        ("commit.gpgsign", "false"),
    ] {
        assert!(store
            .run_git(&["config", key, value])
            .unwrap()
            .status
            .success());
    }
    let cache = tempfile::tempdir().unwrap();
    let job = SnapshotRead {
        cache: cache.path(),
        scopes: &crate::RecordScopes::default(),
        cancelled: &std::sync::atomic::AtomicBool::new(false),
    };
    let create = |name: &str| {
        store
            .create_entity(CreateEntity {
                name: name.into(),
                entity_type: None,
            })
            .unwrap()
    };
    let coast = create("Coast");
    store.git_commit("Baseline".into(), None).unwrap();
    let town = create("Harbor");
    let unrelated = create("Other");
    let map = store
        .import_image_map(
            "Bay".into(),
            crate::maps::encode_transparent_png(12, 8).unwrap(),
            "image/png".into(),
            "bay.png".into(),
            None,
        )
        .unwrap();
    let chart = store.import_image_map(
        "Chart".into(),
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 320"><rect width="640" height="320"/></svg>"#.to_vec(),
        "image/svg+xml".into(),
        "chart.svg".into(),
        None,
    ).unwrap();
    let board = store.save_map_canvas(serde_json::from_value(serde_json::json!({
        "canvasId": Uuid::new_v4(), "name": "Atlas", "expectedRevision": null, "newMaps": [],
        "layout": { "schemaVersion": 1, "frames": [
            {"id": Uuid::new_v4(), "mapId": chart.entity.id, "x": -320, "y": 8, "width": 320, "height": 160},
            {"id": Uuid::new_v4(), "mapId": map.entity.id, "x": 0, "y": 8, "width": 240, "height": 160}
        ] }
    })).unwrap(), None).unwrap();
    let save = |body: String| {
        store
            .save_document(SaveDocument {
                entity_id: coast.id.clone(),
                body,
                format: Some("markdown".into()),
            })
            .unwrap()
    };
    save(format!(
        "Walk to [[]]({}) or [Harbor](daena://entity/{}). \x60[[]]({})\x60",
        town.id,
        town.id,
        Uuid::new_v4()
    ));
    let mut selected = store.git_preflight().unwrap().staging_paths;
    selected.retain(|p| !p.contains(&unrelated.id));
    let inspect = |paths: &[String]| store.git_inspect_snapshot(None, paths, &job);
    assert_eq!(inspect(&selected).unwrap(), Vec::<String>::new());
    let without_town: Vec<_> = selected
        .iter()
        .filter(|p| !p.contains(&town.id))
        .cloned()
        .collect();
    let missing = inspect(&without_town).unwrap();
    assert_eq!(missing.len(), 1);
    assert!(missing[0].contains(&town.id));
    assert!(missing[0].contains("Coast"));
    let without_asset: Vec<_> = selected
        .iter()
        .filter(|p| **p != map.preview.path)
        .cloned()
        .collect();
    assert!(inspect(&without_asset)
        .unwrap_err()
        .to_string()
        .contains("bay.png"));
    assert!(inspect(&["assets/../project.json".into()]).is_err());
    assert!(store.git_staged_paths().unwrap().is_empty());
    store
        .git_commit("Partial".into(), Some(without_town))
        .unwrap();
    let partial = store.git_log().unwrap()[0].hash.clone();
    assert_eq!(
        store
            .git_inspect_snapshot(Some(&partial), &[], &job)
            .unwrap(),
        missing
    );
    let relation = store
        .create_relationship(RelationshipInput {
            source_id: coast.id.clone(),
            target_id: town.id.clone(),
            relationship_type: "near".into(),
            metadata: None,
        })
        .unwrap();
    store.git_commit("Complete".into(), None).unwrap();
    let hash = store.git_log().unwrap()[0].hash.clone();
    store.delete_relationship(relation.id.clone()).unwrap();
    save("changed".into());
    store.delete_entity(town.id.clone()).unwrap();
    let reader = ProjectStore::open_read_only(temp.path()).unwrap();
    let past = reader.git_open_snapshot(&hash, &job).unwrap();
    assert_eq!(past.snapshot.relationships[0].id, relation.id);
    assert!(past.snapshot.documents[0].body.contains("Harbor"));
    assert!(past
        .snapshot
        .entities
        .iter()
        .any(|e| e.name == "Harbor" && !e.deleted));
    assert!(past.images[&map.preview.path].starts_with("data:image/png;base64,"));
    assert!(past.maps[&map.source.id].contains("FeatureCollection"));
    let layout = past
        .snapshot
        .fields
        .iter()
        .find(|f| f.entity_id == board.entity_id && f.key == "canvasLayout")
        .unwrap();
    assert_eq!(layout.value["frames"][0]["mapId"], chart.entity.id);
    assert_eq!(layout.value["frames"][1]["mapId"], map.entity.id);
    assert!(reader
        .git_snapshot_map_asset(&hash, &chart.entity.id, &chart.preview.id, &job)
        .unwrap()
        .starts_with("data:image/svg+xml;base64,"));
    let read = |id: &str| reader.git_snapshot_map_asset(&hash, &map.entity.id, id, &job);
    assert_eq!(
        read(&map.preview.id).unwrap(),
        past.images[&map.preview.path]
    );
    assert_eq!(read(&map.source.id).unwrap(), past.maps[&map.source.id]);
    assert!(reader
        .git_snapshot_map_asset(&hash, &town.id, &map.source.id, &job)
        .is_err());
    assert!(reader
        .update_entity(coast.id, Some("Rejected".into()), None)
        .is_err());
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
}

#[test]
fn git_snapshot_physical_relief_uses_only_the_pinned_source() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use daena_physical::engine;
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@daena.local"),
        ("commit.gpgsign", "false"),
    ] {
        assert!(store
            .run_git(&["config", key, value])
            .unwrap()
            .status
            .success());
    }
    let settings = engine::Settings::from_parts(
        831_429,
        engine::WorldPreset::Earthlike,
        32,
        daena_physical::DEFAULT_RADIUS_METRES,
        290_000,
        daena_physical::planetary::PlanetaryConfiguration::earth_like(),
    );
    let products = engine::generate(settings, &mut daena_physical::NoopProgress).unwrap();
    let world = store
        .accept_physical_map(
            "Saved world".into(),
            products.source().to_vec(),
            products.generation().unwrap().clone(),
            None,
        )
        .unwrap();
    store.git_commit("World".into(), None).unwrap();
    let hash = store.git_log().unwrap()[0].hash.clone();
    let cache = tempfile::tempdir().unwrap();
    let job = SnapshotRead {
        cache: cache.path(),
        scopes: &crate::RecordScopes::default(),
        cancelled: &std::sync::atomic::AtomicBool::new(false),
    };
    let reader = ProjectStore::open_read_only(temp.path()).unwrap();
    let past = reader.git_open_snapshot(&hash, &job).unwrap();
    let map = past
        .snapshot
        .fields
        .iter()
        .find(|f| f.key == "map")
        .unwrap();
    assert!(past
        .maps
        .contains_key(map.value["authoredSourceAssetId"].as_str().unwrap()));
    assert!(!past.images.contains_key(&world.source.path));
    std::fs::write(temp.path().join(&world.source.path), b"changed").unwrap();
    let read = |commit: &str| {
        reader.git_snapshot_map_asset(commit, &world.entity.id, &world.source.id, &job)
    };
    assert!(read("HEAD").is_err());
    let image = read(&hash).unwrap();
    let bytes = STANDARD
        .decode(image.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    let mut png = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; png.output_buffer_size()];
    let frame = png.next_frame(&mut rgb).unwrap();
    assert_eq!(
        (frame.width, frame.height),
        (engine::PRODUCT_VIEW_WIDTH, engine::PRODUCT_VIEW_HEIGHT)
    );
    let (pixels, _) = rgb.as_chunks::<3>();
    assert!(pixels.iter().any(|pixel| pixel[2] > pixel[0]));
    assert!(pixels.iter().any(|pixel| pixel[0] > pixel[2]));
    job.cancelled
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(read(&hash).is_err());
    assert_eq!(
        std::fs::read(temp.path().join(&world.source.path)).unwrap(),
        b"changed"
    );
}

#[test]
fn git_snapshot_reader_is_pinned_and_leaves_live_and_staged_edits_alone() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = ProjectStore::open_directory(root).unwrap();
    store.git_init().unwrap();
    let git = |args: &[&str]| {
        let output = store.run_git(args).unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };
    git(&["config", "user.name", "History Reader"]);
    git(&["config", "user.email", "tests@daena.local"]);
    git(&["config", "commit.gpgsign", "false"]);
    assert!(store.git_log().unwrap().is_empty());
    let entity = store
        .create_entity(CreateEntity {
            name: "Original Coast".into(),
            entity_type: None,
        })
        .unwrap();
    let bytes = b"\x89PNG\r\n\x1a\nimage preview";
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "coast.png", "image/png"),
            bytes.to_vec(),
            Some(&entity.revision),
            None,
        )
        .unwrap();
    let save = |body: &str| {
        store
            .save_document(SaveDocument {
                entity_id: entity.id.clone(),
                body: body.into(),
                format: Some("markdown".into()),
            })
            .unwrap()
    };
    save("At the shore\n");
    store.git_commit("Original".into(), None).unwrap();
    let original = store.git_log().unwrap().remove(0);
    assert_eq!(original.author, "History Reader");
    assert!(original.parents.is_empty());
    assert!(original.hash.len() >= 40);
    store
        .update_entity(entity.id.clone(), Some("New Coast".into()), None)
        .unwrap();
    save("Later chapter\n");
    let old = store.git_preflight().unwrap();
    save("Unreviewed change\n");
    store.flush_checkpoint("latest").unwrap();
    assert!(matches!(
        store.git_commit_reviewed("Stale".into(), None, Some(&old.review_token)),
        Err(CoreError::Conflict(_))
    ));
    assert!(store.git_staged_paths().unwrap().is_empty());
    store.git_commit("Renamed".into(), None).unwrap();
    assert_eq!(
        store.git_log().unwrap()[0].parents,
        std::slice::from_ref(&original.hash)
    );
    let new = store
        .create_entity(CreateEntity {
            name: "Untracked".into(),
            entity_type: None,
        })
        .unwrap();
    let new_path = format!("entities/{}/entity.json", new.id);
    store.flush_checkpoint("new").unwrap();
    assert!(store
        .git_worktree_diff(std::slice::from_ref(&new_path))
        .unwrap()
        .contains("Untracked"));
    git(&["add", "--", &new_path]);
    let document = format!("entities/{}/document.md", entity.id);
    std::fs::write(root.join(&document), "External edit\n").unwrap();
    assert!(store.git_staging_preview().is_err());
    let state = || {
        (
            git(&["symbolic-ref", "HEAD"]),
            git(&["show-ref"]),
            git(&["ls-files", "--stage"]),
            canonical_files(root),
            store.content_generation().unwrap(),
            store.database_epoch().to_owned(),
        )
    };
    let before = state();
    let reader = ProjectStore::open_read_only(root).unwrap();
    let scopes = crate::RecordScopes::default();
    let cache = tempfile::tempdir().unwrap();
    let job = SnapshotRead {
        cache: cache.path(),
        scopes: &scopes,
        cancelled: &std::sync::atomic::AtomicBool::new(false),
    };
    let past = reader.git_open_snapshot(&original.hash, &job).unwrap();
    assert_eq!(past.snapshot.entities.len(), 1);
    assert_eq!(past.snapshot.entities[0].name, "Original Coast");
    assert_eq!(past.snapshot.documents[0].body, "At the shore\n");
    assert_eq!(past.snapshot.assets[0].content_hash, asset.content_hash);
    assert!(past.images[&asset.path].starts_with("data:image/png;base64,"));
    assert!(reader.git_open_snapshot("HEAD", &job).is_err());
    assert!(reader.git_open_snapshot(&"a".repeat(40), &job).is_err());
    assert_eq!(before, state());
    // Construct a tree with a missing blob even when Git packs its objects.
    let missing = "f".repeat(original.hash.len());
    git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("100644,{missing},assets/missing"),
    ]);
    let tree = String::from_utf8(git(&["write-tree", "--missing-ok"])).unwrap();
    let hash = String::from_utf8(git(&["commit-tree", tree.trim(), "-m", "Offline"])).unwrap();
    let failure = reader.git_open_snapshot(hash.trim(), &job).err().unwrap();
    assert!(
        failure.to_string().contains("Missing snapshot file"),
        "{failure}"
    );
    git(&["update-index", "--force-remove", "assets/missing"]);
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
    // A partial commit must not borrow the missing attachment from the
    // current working tree or runtime, even if both copies are intact.
    git(&["rm", "--cached", "--", &asset.path]);
    git(&["commit", "-qm", "Incomplete"]);
    let partial = store.git_log().unwrap().remove(0);
    assert!(reader.git_open_snapshot(&partial.hash, &job).is_err());
    let oid = store
        .git_rev_parse(&format!("{}:{}", original.hash, asset.path))
        .unwrap()
        .unwrap();
    git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("120000,{oid},assets/link"),
    ]);
    git(&["commit", "-qm", "Link"]);
    let link = store.git_log().unwrap().remove(0);
    assert!(reader
        .git_open_snapshot(&link.hash, &job)
        .err()
        .unwrap()
        .to_string()
        .contains("unsupported Git entry"));
}

#[test]
fn git_conflict_review_survives_blocked_export_and_rebuilds_from_merge() {
    for (choice, expected) in [
        (GitConflictChoice::Current, "Current\n"),
        (GitConflictChoice::Incoming, "Incoming\n"),
        (GitConflictChoice::Working, "Manual edit\n"),
    ] {
        let root = std::env::temp_dir().join(format!("daena-git-conflict-{}", Uuid::new_v4()));
        let mut store = ProjectStore::open_directory(&root).unwrap();
        let git = |args: &[&str]| {
            let output = store.run_git(args).unwrap();
            assert!(
                output.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap()
        };
        store.git_init().unwrap();
        git(&["config", "core.autocrlf", "false"]);
        git(&["config", "user.name", "Daena tests"]);
        git(&["config", "user.email", "tests@daena.local"]);
        git(&["config", "commit.gpgsign", "false"]);
        let entity = store
            .create_entity(CreateEntity {
                name: "Coast".into(),
                entity_type: None,
            })
            .unwrap();
        let path = format!("entities/{}/document.md", entity.id);
        let file = root.join(&path);
        store
            .save_document(SaveDocument {
                entity_id: entity.id.clone(),
                body: "Base\n".into(),
                format: Some("markdown".into()),
            })
            .unwrap();
        store.git_commit("First snapshot".into(), None).unwrap();
        let branch = store.git_status().unwrap().branch.unwrap();
        git(&["checkout", "-qb", "other-side"]);
        // Also exercise a cleanly merged file, while keeping a separate
        // no-diff merge case when the current branch wins.
        if matches!(choice, GitConflictChoice::Incoming) {
            let ignore = root.join(".gitignore");
            let original = std::fs::read_to_string(&ignore).unwrap();
            std::fs::write(ignore, format!("{original}\n*.scratch\n")).unwrap();
        }
        std::fs::write(&file, "Incoming\n").unwrap();
        git(&["commit", "-qam", "Incoming"]);
        git(&["checkout", "-q", &branch]);
        store
            .save_document(SaveDocument {
                entity_id: entity.id.clone(),
                body: "Current\n".into(),
                format: Some("markdown".into()),
            })
            .unwrap();
        store.git_commit("Current".into(), None).unwrap();
        assert!(!store
            .run_git(&["merge", "other-side"])
            .unwrap()
            .status
            .success());
        assert!(store.git_staging_preview().is_err());
        assert!(store
            .review_checkpoint()
            .err()
            .unwrap()
            .to_string()
            .contains("Snapshots"));
        assert!(store
            .git_status()
            .unwrap()
            .changes
            .contains(&format!("UU {path}")));
        assert!(store.git_log().unwrap().len() >= 2);
        assert_eq!(store.git_status().unwrap().unmerged_paths, [path.as_str()]);
        assert!(store
            .git_review_conflict("entities/../project.json")
            .is_err());
        assert!(store.git_review_conflict(".daena/index.sqlite").is_err());
        let review = store.git_review_conflict(&path).unwrap();
        assert_eq!(review.current, "Current\n");
        assert_eq!(review.incoming, "Incoming\n");
        assert!(review.working.contains("<<<<<<<"));
        assert!(store
            .git_resolve_conflict(&path, &review.token, GitConflictChoice::Working)
            .is_err());
        std::fs::write(&file, "Manual edit\n").unwrap();
        assert!(store
            .git_resolve_conflict(&path, &review.token, GitConflictChoice::Current)
            .is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "Manual edit\n");
        let review = store.git_review_conflict(&path).unwrap();
        store
            .git_resolve_conflict(&path, &review.token, choice)
            .unwrap();
        assert!(store.git_status().unwrap().unmerged_paths.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), expected);
        let copies = std::fs::read_dir(root.join(".daena/conflicts"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            std::fs::read_to_string(copies.join("working")).unwrap(),
            "Manual edit\n"
        );
        assert_eq!(
            store.list_documents(entity.id.clone()).unwrap()[0].body,
            "Current\n"
        );
        if !matches!(choice, GitConflictChoice::Current) {
            assert!(store.git_preflight().is_err());
            let review = store.review_checkpoint().unwrap();
            store
                .resolve_checkpoint(&review.token, CheckpointChoice::External)
                .unwrap();
        }
        let preview = store.git_preflight().unwrap();
        assert!(!preview.ready);
        assert!(preview.diagnostics.is_empty(), "{:?}", preview.diagnostics);
        if matches!(choice, GitConflictChoice::Incoming) {
            assert!(preview.staged_paths.iter().any(|path| path == ".gitignore"));
        }
        let token = preview.merge_token.unwrap();
        assert!(store.git_commit("Partial".into(), None).is_err());
        assert!(store.git_finish_merge("stale", "Merge").is_err());
        std::fs::write(root.join("notes.txt"), "private").unwrap();
        assert!(store
            .run_git(&["add", "notes.txt"])
            .unwrap()
            .status
            .success());
        assert!(store.git_finish_merge(&token, "Merge").is_err());
        let blocked = store.git_preflight().unwrap();
        assert!(blocked
            .diagnostics
            .iter()
            .any(|d| d.contains("noncanonical-staged")));
        assert!(store
            .git_finish_merge(&blocked.merge_token.unwrap(), "Merge")
            .is_err());
        assert!(store
            .run_git(&["restore", "--staged", "notes.txt"])
            .unwrap()
            .status
            .success());
        store.git_finish_merge(&token, "Merge").unwrap();
        assert!(store.git_rev_parse("HEAD^2").unwrap().is_some());
        let head = store.git_log().unwrap()[0].hash.clone();
        if matches!(choice, GitConflictChoice::Incoming) {
            assert!(store
                .git_show_file(&head, ".gitignore")
                .unwrap()
                .contains("*.scratch"));
        }
        if !matches!(choice, GitConflictChoice::Current) {
            assert!(store
                .git_show_changes(&head)
                .unwrap()
                .iter()
                .any(|c| c.path == path));
            assert!(store
                .git_show_diff(&head, &path)
                .unwrap()
                .contains(&format!("+{expected}")));
        }
        assert!(store.git_preflight().unwrap().ready);
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let store = ProjectStore::open_directory(&root).unwrap();
        assert_eq!(store.list_documents(entity.id).unwrap()[0].body, expected);
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn git_preflight_lists_only_canonical_paths_and_rejects_staged_unrelated_files() {
    let root = std::env::temp_dir().join(format!("daena-git-preview-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    assert!(run_git(&["config", "user.email", "tests@daena.local"])
        .status
        .success());
    assert!(run_git(&["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&["add", "--all"]).status.success());
    assert!(run_git(&["commit", "-qm", "base"]).status.success());

    store
        .create_entity(CreateEntity {
            name: "Preview entity".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store.flush_checkpoint("test export").unwrap();
    let preview = store.git_staging_preview().unwrap();
    assert!(preview.ready);
    assert!(preview
        .staging_paths
        .iter()
        .any(|path| path.starts_with("entities/") && path.ends_with("/entity.json")));
    assert!(preview
        .staging_paths
        .iter()
        .all(|path| ProjectStore::is_canonical_git_path(path)));

    std::fs::write(root.join("README.md"), "unrelated\n").unwrap();
    assert!(run_git(&["add", "README.md"]).status.success());
    let rejected = store.git_preflight().unwrap();
    assert!(!rejected.ready);
    assert!(rejected
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.starts_with("git.noncanonical-staged:")));
    assert!(rejected
        .staging_paths
        .iter()
        .all(|path| { ProjectStore::is_canonical_git_path(path) }));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_status_caches_missing_repository_until_reprobe() {
    let root = std::env::temp_dir().join(format!("daena-git-cache-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(!store.git_status().unwrap().repository);

    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!store.git_status().unwrap().repository);

    let reader = ProjectStore::open_read_only(&root).unwrap();
    assert!(!reader.git_status().unwrap().repository);

    assert!(store.git_status_reprobe().unwrap().repository);
    assert!(reader.git_status().unwrap().repository);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_init_refreshes_cached_missing_repository() {
    let root = std::env::temp_dir().join(format!("daena-git-init-cache-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(!store.git_status().unwrap().repository);
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!store.git_status().unwrap().repository);
    assert!(store.git_init().unwrap().repository);
    assert!(store.git_status().unwrap().repository);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_tool_info_reports_system_git() {
    let info = ProjectStore::git_tool_info();
    assert!(info.available, "{:?}", info.error);
    assert!(info
        .version
        .as_deref()
        .is_some_and(|version| version.to_ascii_lowercase().contains("git")));
}

#[test]
fn git_integration_does_not_attach_to_a_parent_repository() {
    let parent = std::env::temp_dir().join(format!("daena-git-parent-{}", Uuid::new_v4()));
    let root = parent.join("project");
    std::fs::create_dir_all(&parent).unwrap();
    let run_git = |directory: &std::path::Path, args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(directory)
            .output()
            .unwrap()
    };
    assert!(run_git(&parent, &["init", "-q"]).status.success());

    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(!store.git_status().unwrap().repository);

    let initialized = store.git_init().unwrap();
    assert!(initialized.repository);
    let top_level =
        String::from_utf8(run_git(&root, &["rev-parse", "--show-toplevel"]).stdout).unwrap();
    assert_eq!(
        std::fs::canonicalize(top_level.trim()).unwrap(),
        std::fs::canonicalize(&root).unwrap()
    );
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn git_rename_status_and_snapshot_changes_use_the_destination_path() {
    let root = std::env::temp_dir().join(format!("daena-git-rename-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    assert!(run_git(&["config", "user.email", "tests@daena.local"])
        .status
        .success());
    assert!(run_git(&["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&["config", "commit.gpgsign", "false"])
        .status
        .success());
    std::fs::create_dir_all(root.join("assets/files")).unwrap();
    std::fs::write(root.join("assets/files/old.txt"), "rename me\n").unwrap();
    assert!(run_git(&["add", "--all"]).status.success());
    assert!(run_git(&["commit", "-qm", "base"]).status.success());

    assert!(
        run_git(&["mv", "assets/files/old.txt", "assets/files/new.txt"])
            .status
            .success()
    );
    let status = store.git_status().unwrap();
    assert!(status
        .canonical_changes
        .iter()
        .any(|path| path == "assets/files/new.txt"));
    assert!(!status
        .canonical_changes
        .iter()
        .any(|path| path == "assets/files/old.txt"));

    assert!(run_git(&["commit", "-qm", "rename asset"]).status.success());
    let head = store.git_rev_parse("HEAD").unwrap().unwrap();
    let changes = store.git_show_changes(&head).unwrap();
    assert!(changes
        .iter()
        .any(|change| change.status.starts_with('R') && change.path == "assets/files/new.txt"));
    assert!(changes.iter().all(|change| !change.path.contains('\t')));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_commit_rejects_paths_outside_preflight_and_accepts_subset() {
    let root = std::env::temp_dir().join(format!("daena-git-select-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    assert!(run_git(&["config", "user.email", "tests@daena.local"])
        .status
        .success());
    assert!(run_git(&["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&["add", "--all"]).status.success());
    assert!(run_git(&["commit", "-qm", "base"]).status.success());

    store
        .create_entity(CreateEntity {
            name: "Select entity".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let preview = store.git_staging_preview().unwrap();
    assert!(preview.ready);
    let entity_json = preview
        .staging_paths
        .iter()
        .find(|path| path.ends_with("/entity.json"))
        .cloned()
        .expect("entity.json in staging preview");

    let rejected = store.git_commit("should fail".into(), Some(vec!["README.md".into()]));
    assert!(matches!(rejected, Err(CoreError::Git(_))));

    store
        .git_commit("select entity".into(), Some(vec![entity_json.clone()]))
        .unwrap();
    let after = store.git_staging_preview().unwrap();
    assert!(!after.staging_paths.contains(&entity_json));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_commit_subset_does_not_include_previously_staged_canonical_paths() {
    let root = std::env::temp_dir().join(format!("daena-git-select-staged-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    assert!(run_git(&["config", "user.email", "tests@daena.local"])
        .status
        .success());
    assert!(run_git(&["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&["add", "--all"]).status.success());
    assert!(run_git(&["commit", "-qm", "base"]).status.success());

    let entity = store
        .create_entity(CreateEntity {
            name: "Select staged entity".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "Document body\n".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let preview = store.git_staging_preview().unwrap();
    let entity_json = format!("entities/{}/entity.json", entity.id);
    let document = format!("entities/{}/document.md", entity.id);
    assert!(preview.staging_paths.contains(&entity_json));
    assert!(preview.staging_paths.contains(&document));

    assert!(run_git(&["add", "--", &document]).status.success());
    store
        .git_commit(
            "select only identity".into(),
            Some(vec![entity_json.clone()]),
        )
        .unwrap();

    let staged = String::from_utf8(run_git(&["diff", "--cached", "--name-only"]).stdout).unwrap();
    assert!(!staged.lines().any(|path| path == document));
    let working_tree = String::from_utf8(run_git(&["status", "--porcelain"]).stdout).unwrap();
    assert!(working_tree.lines().any(|path| path.ends_with(&document)));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_show_tree_filters_to_canonical_paths_and_reset_moves_head() {
    let root = std::env::temp_dir().join(format!("daena-git-reset-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    assert!(run_git(&["config", "user.email", "tests@daena.local"])
        .status
        .success());
    assert!(run_git(&["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&["add", "--all"]).status.success());
    assert!(run_git(&["commit", "-qm", "base"]).status.success());
    let base = store.git_log().unwrap()[0].hash.clone();

    store
        .create_entity(CreateEntity {
            name: "Later entity".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let preview = store.git_staging_preview().unwrap();
    store
        .git_commit("later".into(), Some(preview.staging_paths.clone()))
        .unwrap();
    let later = store.git_log().unwrap()[0].hash.clone();
    assert_ne!(base, later);

    let tree = store.git_show_tree(&later).unwrap();
    assert!(tree.iter().any(|path| path == "project.json"));
    assert!(tree
        .iter()
        .all(|path| ProjectStore::is_canonical_git_path(path)));
    assert!(!tree.iter().any(|path| path.starts_with(".daena/")));

    let body = store.git_show_file(&later, "project.json").unwrap();
    assert!(
        body.contains("formatVersion") || body.contains("format_version") || body.contains("name")
    );

    // A blocked archive must fail before Git moves HEAD or changes files.
    let backups = root.join(".daena/backups");
    std::fs::remove_dir(&backups).unwrap();
    std::fs::write(&backups, "occupied").unwrap();
    let files = canonical_files(&root);
    assert!(store.git_reset_hard(&base).is_err());
    assert!(store
        .git_rev_parse("HEAD")
        .unwrap()
        .unwrap()
        .starts_with(&later));
    assert_eq!(canonical_files(&root), files);
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    std::fs::remove_file(&backups).unwrap();

    let reset = store.git_reset_hard(&base).unwrap();
    assert_eq!(
        reset.current_head.as_deref(),
        store.git_rev_parse("HEAD").unwrap().as_deref()
    );
    assert!(!reset.diverged_from_upstream);
    let entities = store.list_entities().unwrap();
    assert!(entities.iter().all(|entity| entity.name != "Later entity"));
    // Block the candidate after reset. Neither a flush nor a restart may
    // overwrite the new checkout with the previous runtime.
    let candidate = root.join(".daena/index.sqlite.next");
    std::fs::create_dir(&candidate).unwrap();
    assert!(store.git_reset_hard(&later).is_err());
    assert!(store
        .git_rev_parse("HEAD")
        .unwrap()
        .unwrap()
        .starts_with(&later));
    assert_eq!(store.sync_summary().unwrap().state, "failed");
    let checkout = canonical_files(&root);
    assert!(store.flush_checkpoint("failed import").is_err());
    assert_eq!(canonical_files(&root), checkout);
    assert_eq!(store.list_entities().unwrap().len(), entities.len());
    std::fs::remove_dir(&candidate).unwrap();
    drop(store);
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.flush_checkpoint("reopen failed import").is_err());
    assert_eq!(canonical_files(&root), checkout);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

pub(super) fn reviewed_destination(
    store: &ProjectStore,
    name: &str,
    recovery: bool,
) -> GitDestination {
    GitDestination {
        project_root: store.info().unwrap().root,
        remote: store
            .git_remote_list()
            .unwrap()
            .into_iter()
            .find(|r| r.name == name)
            .unwrap(),
        branch: store.git_status().unwrap().branch.unwrap(),
        head: store.git_rev_parse("HEAD").unwrap(),
        recovery: if recovery {
            store.git_upstream().unwrap()
        } else {
            None
        },
    }
}

pub(super) fn backup_fixture(root: &Path) -> ProjectStore {
    let store = ProjectStore::open_directory(root.join("local")).unwrap();
    store.git_init().unwrap();
    let remote = root.join("backup.git");
    for args in [
        &["config", "user.name", "Backup test"][..],
        &["config", "user.email", "test@daena.local"],
        &["config", "commit.gpgsign", "false"],
        &["init", "--bare", remote.to_str().unwrap()],
    ] {
        assert!(store.run_git(args).unwrap().status.success());
    }
    store
        .git_remote_add("backup", remote.to_str().unwrap())
        .unwrap();
    store
}

fn backup_now(store: &ProjectStore) -> Result<String, CoreError> {
    let cache = tempfile::tempdir().unwrap();
    let job = SnapshotRead {
        cache: cache.path(),
        scopes: &crate::RecordScopes::default(),
        cancelled: &std::sync::atomic::AtomicBool::new(false),
    };
    store.git_backup_now(&reviewed_destination(store, "backup", false), &job)
}

#[test]
fn git_backup_retries_offline_history_and_confirms_only_committed_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = backup_fixture(root);
    let entity = store
        .create_entity(CreateEntity {
            name: "First".into(),
            entity_type: None,
        })
        .unwrap();
    store.git_commit("First".into(), None).unwrap();
    let remote = root.join("backup.git");
    let offline = root.join("offline");
    std::fs::rename(&remote, &offline).unwrap();
    assert!(backup_now(&store).is_err());
    store
        .update_entity(entity.id.clone(), Some("Second".into()), None)
        .unwrap();
    store.git_commit("Second".into(), None).unwrap();
    let head = store.git_rev_parse("HEAD").unwrap().unwrap();
    drop(store);
    let store = ProjectStore::open_directory(root.join("local")).unwrap();
    store
        .update_entity(entity.id.clone(), Some("Local draft".into()), None)
        .unwrap();
    std::fs::rename(&offline, &remote).unwrap();
    assert_eq!(backup_now(&store).unwrap(), head);
    assert_eq!(backup_now(&store).unwrap(), head);
    assert!(store.git_upstream().unwrap().is_none());
    assert_eq!(store.list_entities().unwrap()[0].name, "Local draft");
    let copy = root.join("copy");
    let branch = store.git_status().unwrap().branch.unwrap();
    assert!(store
        .run_git(&[
            "clone",
            "--no-local",
            "--branch",
            &branch,
            remote.to_str().unwrap(),
            copy.to_str().unwrap()
        ])
        .unwrap()
        .status
        .success());
    let restored = ProjectStore::open_directory(&copy).unwrap();
    assert_eq!(restored.git_log().unwrap().len(), 2);
    assert_eq!(restored.git_rev_parse("HEAD").unwrap().unwrap(), head);
    assert_eq!(restored.list_entities().unwrap()[0].name, "Second");
    drop(restored);
    std::fs::remove_dir_all(copy.join(".daena")).unwrap();
    assert_eq!(
        ProjectStore::open_directory(&copy)
            .unwrap()
            .list_entities()
            .unwrap()[0]
            .id,
        entity.id
    );
}

#[test]
fn git_backup_blocks_missing_bytes_and_private_files_deleted_from_history() {
    let temp = tempfile::tempdir().unwrap();
    let store = backup_fixture(temp.path());
    let map = store
        .import_image_map(
            "Bay".into(),
            crate::maps::encode_transparent_png(12, 8).unwrap(),
            "image/png".into(),
            "bay.png".into(),
            None,
        )
        .unwrap();
    let paths = store
        .git_preflight()
        .unwrap()
        .staging_paths
        .into_iter()
        .filter(|path| *path != map.preview.path)
        .collect();
    store.git_commit("Incomplete".into(), Some(paths)).unwrap();
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("bay.png"));
    let check = || {
        store
            .git_check_destination(&reviewed_destination(&store, "backup", false))
            .unwrap()
    };
    assert_eq!(check(), GitDestinationState::Empty);
    store.git_commit("Include attachment".into(), None).unwrap();
    backup_now(&store).unwrap();
    assert_eq!(check(), GitDestinationState::SameTip);
    std::fs::write(temp.path().join("local/.daena/private-note"), b"private").unwrap();
    for args in [
        &["add", "-f", ".daena/private-note"][..],
        &["commit", "-qm", "External"],
        &["rm", "--cached", ".daena/private-note"],
        &["commit", "-qm", "Delete from tree"],
    ] {
        assert!(store.run_git(args).unwrap().status.success());
    }
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("earlier commits"));
    assert_eq!(check(), GitDestinationState::BehindLocal);
}

#[test]
fn git_backup_only_advances_the_reviewed_push_branch() {
    let temp = tempfile::tempdir().unwrap();
    let store = backup_fixture(temp.path());
    let git = |args: &[&str]| {
        let output = store.run_git(args).unwrap();
        assert!(
            output.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    let push = temp.path().join("push.git");
    let push = push.to_str().unwrap();
    let fetch = temp.path().join("backup.git");
    git(&["init", "--bare", push]);
    git(&["remote", "set-url", "--push", "backup", push]);
    store.git_commit("First".into(), None).unwrap();
    let branch = store.git_status().unwrap().branch.unwrap();
    let target = format!("refs/heads/{branch}");
    git(&["config", "push.followTags", "true"]);
    git(&["tag", "--no-sign", "-a", "local", "-m", "Local tag"]);
    let first = backup_now(&store).unwrap();
    git(&["commit", "--allow-empty", "-qm", "Next"]);
    let next = backup_now(&store).unwrap();
    assert_ne!(first, next);
    assert_eq!(
        git(&["ls-remote", "--refs", push]),
        format!("{next}\t{target}")
    );
    assert!(git(&["ls-remote", "--refs", fetch.to_str().unwrap()]).is_empty());
    // Simulate an independent rewrite in the disposable bare repository.
    let other = git(&[
        "-C",
        push,
        "-c",
        "user.name=Other",
        "-c",
        "user.email=other@daena.local",
        "commit-tree",
        &format!("{next}^{{tree}}"),
        "-m",
        "Unrelated",
    ]);
    git(&["-C", push, "update-ref", &target, &other, &next]);
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("other history"));
    assert_eq!(
        git(&["ls-remote", "--refs", push]),
        format!("{other}\t{target}")
    );
    assert_eq!(store.git_rev_parse("HEAD").unwrap().unwrap(), next);
}

#[cfg(unix)]
#[test]
fn git_backup_rejection_and_missing_confirmation_preserve_the_local_tip() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let store = backup_fixture(temp.path());
    store.git_commit("Local".into(), None).unwrap();
    let head = store.git_rev_parse("HEAD").unwrap();
    let hooks = temp.path().join("backup.git/hooks");
    let install = |name: &str, script: &str| {
        let path = hooks.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    install("pre-receive", "exit 1");
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("rejected"));
    install("pre-receive", "exit 0");
    // Simulate a successful receive followed by an independent remote rewrite.
    install(
        "post-receive",
        r#"read old new branch
git update-ref -d "$branch" "$new""#,
    );
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("unconfirmed"));
    assert_eq!(store.git_rev_parse("HEAD").unwrap(), head);
    // The server accepts this attempt but becomes unavailable before the
    // separate verification request. Retrying must only read the ref.
    install("post-receive", "mv \"$PWD\" \"$PWD.offline\"");
    assert!(backup_now(&store)
        .unwrap_err()
        .to_string()
        .contains("unconfirmed"));
    std::fs::rename(
        temp.path().join("backup.git.offline"),
        temp.path().join("backup.git"),
    )
    .unwrap();
    let pre_push = temp.path().join("local/.git/hooks/pre-push");
    std::fs::write(&pre_push, "#!/bin/sh\ntouch attempted-again\nexit 1\n").unwrap();
    std::fs::set_permissions(&pre_push, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(backup_now(&store).unwrap(), head.unwrap());
    assert!(!temp.path().join("local/attempted-again").exists());
}

#[test]
fn git_remote_manual_check_and_push_use_only_the_reviewed_destination() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    let git = |args: &[&str]| {
        let output = store.run_git(args).unwrap();
        assert!(
            output.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["config", "user.email", "test@daena.local"]);
    git(&["config", "user.name", "Backup test"]);
    git(&["config", "commit.gpgsign", "false"]);
    let parent = tempfile::tempdir().unwrap();
    let fetch = parent.path().join("fetch repo.git");
    let push = parent.path().join("backup repo.git");
    let fetch = fetch.to_str().unwrap();
    let push = push.to_str().unwrap();
    git(&["init", "--bare", fetch]);
    git(&["init", "--bare", push]);
    store.git_remote_add("origin", fetch).unwrap();
    store.git_remote_add("backup", fetch).unwrap();
    git(&["remote", "set-url", "--push", "backup", push]);
    let empty = reviewed_destination(&store, "backup", false);
    assert!(empty.remote.separate_push_url);
    assert_eq!(empty.remote.fetch_url, fetch);
    assert_eq!(empty.remote.push_url, push);
    assert_eq!(
        store.git_check_destination(&empty).unwrap(),
        GitDestinationState::Empty
    );
    store.git_commit("Local".into(), None).unwrap();
    assert!(store.git_push(&empty, false).is_err());
    let review = reviewed_destination(&store, "backup", false);
    git(&["remote", "set-url", "--push", "backup", fetch]);
    assert!(store.git_push(&review, false).is_err());
    assert!(store.git_check_destination(&review).is_err());
    git(&["remote", "set-url", "--push", "backup", push]);
    git(&["switch", "-c", "another"]);
    assert!(store.git_push(&review, false).is_err());
    git(&["switch", &review.branch]);
    assert_eq!(
        store.git_check_destination(&review).unwrap(),
        GitDestinationState::Empty
    );
    store.git_push(&review, false).unwrap();
    assert_eq!(
        store.git_check_destination(&review).unwrap(),
        GitDestinationState::SameTip
    );
    let origin = reviewed_destination(&store, "origin", false);
    assert_eq!(
        store.git_check_destination(&origin).unwrap(),
        GitDestinationState::Empty
    );
    git(&["switch", "-c", "new-branch"]);
    assert_eq!(
        store
            .git_check_destination(&reviewed_destination(&store, "backup", false))
            .unwrap(),
        GitDestinationState::NewBranch
    );
    git(&["switch", &review.branch]);
    git(&["commit", "--allow-empty", "-qm", "local change"]);
    assert_eq!(
        store
            .git_check_destination(&reviewed_destination(&store, "backup", false))
            .unwrap(),
        GitDestinationState::BehindLocal
    );
    let independent = store
        .run_git(&["commit-tree", "HEAD^{tree}", "-m", "Other project"])
        .unwrap();
    assert!(independent.status.success());
    let oid = String::from_utf8(independent.stdout).unwrap();
    git(&[
        "push",
        "origin",
        &format!("{}:refs/heads/{}", oid.trim(), review.branch),
    ]);
    let other = reviewed_destination(&store, "origin", false);
    assert_eq!(
        store.git_check_destination(&other).unwrap(),
        GitDestinationState::DifferentHistory
    );
    assert!(store.git_push(&other, false).is_err());
    assert_eq!(store.git_rev_parse("HEAD").unwrap(), other.head);
    let absent = parent.path().join("unreachable.git");
    store
        .git_remote_add("offline", absent.to_str().unwrap())
        .unwrap();
    let error = store
        .git_check_destination(&reviewed_destination(&store, "offline", false))
        .unwrap_err()
        .to_string();
    assert!(!error.contains("unreachable.git"));
    assert!(error.contains("connection"));
    git(&["switch", "--detach"]);
    assert!(store
        .git_check_destination(&reviewed_destination(&store, "backup", false))
        .is_err());
}

#[test]
fn git_remote_credentials_and_ambiguous_targets_never_reach_the_shell() {
    let temp = tempfile::tempdir().unwrap();
    let store = ProjectStore::open_directory(temp.path()).unwrap();
    store.git_init().unwrap();
    for address in [
        "https://secret@example.com/x",
        "https://user:secret@example.com/x",
        "ssh://git:secret@example.com/x",
        "https://example.com/x?token=secret",
        "https://example.com/x#secret",
        "secret",
    ] {
        let error = store
            .git_remote_add("origin", address)
            .unwrap_err()
            .to_string();
        assert!(!error.contains("secret"));
    }
    assert!(store.git_remote_list().unwrap().is_empty());
    assert!(store
        .git_remote_add("--mirror", "git@example.com:user/project.git")
        .is_err());
    let safe = "git@example.com:user/project.git";
    store.git_remote_add("origin", safe).unwrap();
    let secret = "https://secret@example.com/x";
    assert!(store
        .run_git(&["remote", "set-url", "--push", "origin", secret])
        .unwrap()
        .status
        .success());
    let remote = reviewed_destination(&store, "origin", false);
    assert!(remote.remote.blocked_reason.is_some());
    assert!(!serde_json::to_string(&remote).unwrap().contains("secret"));
    assert!(store.git_check_destination(&remote).is_err());
    assert!(store
        .run_git(&["remote", "set-url", "--push", "--add", "origin", safe])
        .unwrap()
        .status
        .success());
    let remote = reviewed_destination(&store, "origin", false);
    assert!(remote.remote.blocked_reason.is_some());
    assert!(remote.remote.push_url.is_empty());
    assert!(store.git_check_destination(&remote).is_err());
}

#[test]
fn git_remote_recovery_restores_upstream_and_force_pushes_with_lease() {
    let root = std::env::temp_dir().join(format!("daena-git-recovery-{}", Uuid::new_v4()));
    let remote = std::env::temp_dir().join(format!("daena-git-recovery-remote-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |directory: &std::path::Path, args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(directory)
            .output()
            .unwrap()
    };
    assert!(run_git(&root, &["init", "-q"]).status.success());
    assert!(
        run_git(&root, &["config", "user.email", "tests@daena.local"])
            .status
            .success()
    );
    assert!(run_git(&root, &["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&root, &["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&root, &["add", "--all"]).status.success());
    assert!(run_git(&root, &["commit", "-qm", "base"]).status.success());
    let branch = store.git_status().unwrap().branch.unwrap();
    let base = store.git_rev_parse("HEAD").unwrap().unwrap();

    std::fs::create_dir_all(&remote).unwrap();
    assert!(run_git(&remote, &["init", "--bare", "-q"]).status.success());
    store
        .git_remote_add("origin", &remote.to_string_lossy())
        .unwrap();
    store
        .git_push(&reviewed_destination(&store, "origin", false), false)
        .unwrap();
    let configured_upstream = store.git_upstream().unwrap().unwrap();
    assert_eq!(configured_upstream.remote, "origin");
    assert_eq!(configured_upstream.branch, branch);

    store
        .create_entity(CreateEntity {
            name: "Remote recovery entity".into(),
            entity_type: None,
        })
        .unwrap();
    let preview = store.git_staging_preview().unwrap();
    store
        .git_commit("remote recovery entity".into(), Some(preview.staging_paths))
        .unwrap();
    let later = store.git_rev_parse("HEAD").unwrap().unwrap();
    assert!(run_git(&root, &["push", "-q", "origin", &branch])
        .status
        .success());

    let squashed = store
        .git_super_squash_after_checkpoint("consolidated history")
        .unwrap();
    assert!(squashed.diverged_from_upstream);
    assert_ne!(squashed.current_head.as_deref(), Some(later.as_str()));
    let backups = root.join(".daena/backups");
    std::fs::remove_dir(&backups).unwrap();
    std::fs::write(&backups, "occupied").unwrap();
    assert!(store
        .git_restore_from_upstream(&reviewed_destination(&store, "origin", true))
        .is_err());
    assert_eq!(store.git_rev_parse("HEAD").unwrap(), squashed.current_head);
    std::fs::remove_file(&backups).unwrap();
    let restored = store
        .git_restore_from_upstream(&reviewed_destination(&store, "origin", true))
        .unwrap();
    assert_eq!(restored.current_head.as_deref(), Some(later.as_str()));
    assert!(store
        .list_entities()
        .unwrap()
        .iter()
        .any(|entity| entity.name == "Remote recovery entity"));

    let reset = store.git_reset_hard(&base).unwrap();
    assert!(reset.diverged_from_upstream);
    let pushed = store
        .git_push(&reviewed_destination(&store, "origin", true), true)
        .unwrap();
    assert_eq!(pushed.branch.as_deref(), Some(branch.as_str()));
    let remote_head = String::from_utf8(run_git(&remote, &["rev-parse", "HEAD"]).stdout)
        .unwrap()
        .trim()
        .to_string();
    assert_eq!(remote_head, base);

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(remote).unwrap();
}

#[test]
fn git_remote_add_list_and_remove_round_trip() {
    let root = std::env::temp_dir().join(format!("daena-git-remote-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let run_git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    assert!(run_git(&["init", "-q"]).status.success());
    let remotes = store
        .git_remote_add("origin", "https://example.com/daena.git")
        .unwrap();
    assert_eq!(remotes.len(), 1);
    assert_eq!(remotes[0].name, "origin");
    assert_eq!(remotes[0].fetch_url, "https://example.com/daena.git");
    let remotes = store
        .git_remote_set_url("origin", "https://example.com/daena-archive.git")
        .unwrap();
    assert_eq!(
        remotes[0].fetch_url,
        "https://example.com/daena-archive.git"
    );
    let remotes = store.git_remote_remove("origin").unwrap();
    assert!(remotes.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn directory_mutations_return_revisions_and_replay_requests() {
    let root = std::env::temp_dir().join(format!("daena-revision-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let request_id = Uuid::new_v4().to_string();
    let first = store
        .create_entity_with_request(
            CreateEntity {
                name: "Revisioned entity".into(),
                entity_type: Some("daena.lore:place".into()),
            },
            Some(&request_id),
        )
        .unwrap();
    let replay = store
        .create_entity_with_request(
            CreateEntity {
                name: "Revisioned entity".into(),
                entity_type: Some("daena.lore:place".into()),
            },
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(first.id, replay.id);
    assert!(!first.revision.is_empty());
    assert_eq!(store.list_entities().unwrap().len(), 1);

    let conflict = store.update_entity_with_options(
        first.id.clone(),
        Some("Changed concurrently".into()),
        None,
        Some("sha256:stale"),
        Some(&Uuid::new_v4().to_string()),
    );
    assert!(matches!(conflict, Err(CoreError::Conflict(_))));
    let updated = store
        .update_entity_with_options(
            first.id.clone(),
            Some("Changed safely".into()),
            None,
            Some(&first.revision),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    assert_ne!(first.revision, updated.revision);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_file_import_is_committed_with_canonical_metadata() {
    let root = std::env::temp_dir().join(format!("daena-asset-{}", Uuid::new_v4()));
    let source = root.with_extension("source.bin");
    std::fs::write(&source, b"asset bytes").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Asset owner".into(),
            entity_type: None,
        })
        .unwrap();
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id.clone(),
            namespace: "core".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "sample.bin".into(),
            mime_type: "application/octet-stream".into(),
            provenance: None,
        })
        .unwrap();
    store.flush_checkpoint("test export").unwrap();
    assert_eq!(
        std::fs::read(root.join(&asset.path)).unwrap(),
        b"asset bytes"
    );
    assert_eq!(
        store.list_assets(entity.id).unwrap()[0].revision,
        asset.revision
    );
    drop(store);
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn generated_asset_provenance_survives_checkpoint_and_runtime_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-generated-asset-{}", Uuid::new_v4()));
    let source = root.with_extension("png");
    std::fs::write(&source, b"generated-image-bytes").unwrap();
    let provenance = serde_json::json!({
        "schemaVersion": 1,
        "kind": "ai-image-generation",
        "finalPrompt": "A rain-dark citadel above the sea",
        "imageProvider": {"id": "comfyui-local", "local": true},
        "imageModel": "world.safetensors",
        "seed": 42,
        "dimensions": {"width": 1024, "height": 1024},
        "contextEntities": ["entity-context"],
        "creationTimestamp": "123",
    });

    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Citadel".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "citadel.png".into(),
            mime_type: "image/png".into(),
            provenance: Some(provenance.clone()),
        })
        .unwrap();
    assert_eq!(asset.provenance, Some(provenance.clone()));
    store.flush_checkpoint("generated provenance test").unwrap();
    let canonical: crate::storage::AssetsFile =
        crate::storage::read_json(&root.join("entities").join(&entity.id).join("assets.json"))
            .unwrap();
    assert_eq!(canonical.assets[0].provenance, Some(provenance.clone()));
    drop(store);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    let recovered = rebuilt.list_assets(entity.id).unwrap();
    assert_eq!(recovered[0].provenance, Some(provenance));
    drop(rebuilt);
    let _ = std::fs::remove_file(source);
    let _ = std::fs::remove_dir_all(root);
}

fn upload_input(entity_id: &str, filename: &str, mime_type: &str) -> AssetBytesInput {
    AssetBytesInput {
        entity_id: entity_id.into(),
        namespace: "language".into(),
        filename: filename.into(),
        mime_type: mime_type.into(),
        provenance: None,
    }
}

#[test]
fn asset_bytes_upload_is_stored_and_registered_like_a_copied_file() {
    let root = std::env::temp_dir().join(format!("daena-asset-upload-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Upload owner".into(),
            entity_type: None,
        })
        .unwrap();
    let bytes = b"uploaded bytes".to_vec();
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "notes.txt", "text/plain"),
            bytes.clone(),
            Some(&entity.revision),
            None,
        )
        .unwrap();
    assert_eq!(asset.size, bytes.len() as i64);
    assert_eq!(
        asset.content_hash,
        format!("sha256:{:x}", Sha256::digest(&bytes))
    );
    assert!(asset.path.starts_with("assets/files/"), "{}", asset.path);
    assert!(asset.path.ends_with("-notes.txt"), "{}", asset.path);
    assert_eq!(asset.namespace, "language");
    assert_eq!(asset.role, ASSET_ROLE_ATTACHMENT);
    assert_eq!(asset.reference_scope, ASSET_REFERENCE_SCOPE_ENTITY);
    assert_eq!(store.asset_bytes(asset.id.clone()).unwrap(), bytes);
    assert_eq!(
        store.list_assets(entity.id.clone()).unwrap()[0].revision,
        asset.revision
    );

    let picture = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "figure.png", "image/png"),
            b"\x89PNG bytes".to_vec(),
            None,
            None,
        )
        .unwrap();
    assert!(
        picture.path.starts_with("assets/images/"),
        "{}",
        picture.path
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_bytes_upload_validates_filename_mime_entity_and_revision() {
    let root = std::env::temp_dir().join(format!("daena-asset-upload-check-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Upload checks".into(),
            entity_type: None,
        })
        .unwrap();
    let revision = store.revision_for_entity(&entity.id).unwrap();

    for filename in ["", "   ", ".", "..", "nested/name.txt", "back\\slash.txt"] {
        assert!(
            matches!(
                store.validate_asset_upload(
                    &upload_input(&entity.id, filename, "text/plain"),
                    &revision
                ),
                Err(CoreError::Validation(_))
            ),
            "filename {filename:?} must be rejected"
        );
    }
    assert!(matches!(
        store.validate_asset_upload(&upload_input(&entity.id, "a.txt", "  "), &revision),
        Err(CoreError::Validation(_))
    ));
    let long_mime = "x".repeat(256);
    assert!(matches!(
        store.validate_asset_upload(&upload_input(&entity.id, "a.txt", &long_mime), &revision),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        store.validate_asset_upload(
            &upload_input("missing-entity", "a.txt", "text/plain"),
            &revision
        ),
        Err(CoreError::NotFound(_))
    ));
    assert!(matches!(
        store.validate_asset_upload(&upload_input(&entity.id, "a.txt", "text/plain"), "stale"),
        Err(CoreError::Conflict(_))
    ));
    store
        .validate_asset_upload(&upload_input(&entity.id, "a.txt", "text/plain"), &revision)
        .unwrap();

    store.delete_entity(entity.id.clone()).unwrap();
    assert!(matches!(
        store.validate_asset_upload(&upload_input(&entity.id, "a.txt", "text/plain"), &revision),
        Err(CoreError::NotFound(_))
    ));
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_bytes_upload_replays_by_request_and_survives_checkpoint_and_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-asset-upload-rebuild-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Upload rebuild".into(),
            entity_type: None,
        })
        .unwrap();
    let bytes = b"rebuild upload bytes".to_vec();
    let request_id = Uuid::new_v4().to_string();
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "rebuild.txt", "text/plain"),
            bytes.clone(),
            Some(&entity.revision),
            Some(&request_id),
        )
        .unwrap();
    let replayed = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "rebuild.txt", "text/plain"),
            bytes.clone(),
            Some(&entity.revision),
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(replayed.id, asset.id);
    assert_eq!(store.list_assets(entity.id.clone()).unwrap().len(), 1);

    store.flush_checkpoint("asset upload checkpoint").unwrap();
    assert_eq!(std::fs::read(root.join(&asset.path)).unwrap(), bytes);
    drop(store);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    let recovered = rebuilt.list_assets(entity.id.clone()).unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id, asset.id);
    assert_eq!(rebuilt.asset_bytes(asset.id.clone()).unwrap(), bytes);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_metadata_survives_checkpoint_and_runtime_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-asset-metadata-{}", Uuid::new_v4()));
    let source = root.with_extension("source.png");
    let replacement = root.with_extension("replacement.webp");
    std::fs::write(&source, b"profile bytes").unwrap();
    std::fs::write(&replacement, b"replacement profile bytes").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Profile owner".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "source.png".into(),
            mime_type: "image/png".into(),
            provenance: None,
        })
        .unwrap();
    let original_path = asset.path.clone();
    store.flush_checkpoint("initial asset export").unwrap();
    assert!(root.join(&original_path).is_file());
    let updated = store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: asset.id.clone(),
                filename: Some("portrait.png".into()),
                role: Some(ASSET_ROLE_PROFILE.into()),
                reference_scope: Some(ASSET_REFERENCE_SCOPE_PROJECT.into()),
            },
            &asset.revision,
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let replace_request_id = Uuid::new_v4().to_string();
    let replace_input = AssetFileReplaceInput {
        asset_id: updated.id.clone(),
        source_path: replacement.to_string_lossy().into_owned(),
        mime_type: "image/webp".into(),
    };
    let replace_expected_revision = updated.revision.clone();
    let updated = store
        .replace_asset_file_with_request(
            replace_input.clone(),
            &replace_expected_revision,
            Some(&replace_request_id),
        )
        .unwrap();
    assert_eq!(updated.filename, "portrait.png");
    assert_eq!(updated.role, ASSET_ROLE_PROFILE);
    assert_eq!(updated.reference_scope, ASSET_REFERENCE_SCOPE_PROJECT);
    std::fs::remove_file(&replacement).unwrap();
    let replay = store
        .replace_asset_file_with_request(
            replace_input.clone(),
            &replace_expected_revision,
            Some(&replace_request_id),
        )
        .unwrap();
    assert_eq!(replay.revision, updated.revision);
    assert!(matches!(
        store.replace_asset_file_with_request(
            replace_input,
            "different-input",
            Some(&replace_request_id),
        ),
        Err(CoreError::Conflict(_))
    ));
    store.flush_checkpoint("asset metadata export").unwrap();

    let canonical: crate::storage::AssetsFile =
        crate::storage::read_json(&root.join("entities").join(&entity.id).join("assets.json"))
            .unwrap();
    assert_eq!(canonical.assets[0].filename, "portrait.png");
    assert_eq!(canonical.assets[0].role, ASSET_ROLE_PROFILE);
    assert_eq!(
        canonical.assets[0].reference_scope,
        ASSET_REFERENCE_SCOPE_PROJECT
    );
    assert_eq!(
        std::fs::read(root.join(&updated.path)).unwrap(),
        b"replacement profile bytes"
    );
    assert!(!root.join(original_path).exists());

    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let reopened = ProjectStore::open_directory(&root).unwrap();
    let rebuilt = reopened.asset(updated.id).unwrap();
    assert_eq!(rebuilt.filename, "portrait.png");
    assert_eq!(rebuilt.role, ASSET_ROLE_PROFILE);
    assert_eq!(rebuilt.reference_scope, ASSET_REFERENCE_SCOPE_PROJECT);
    assert_eq!(rebuilt.path, updated.path);

    drop(reopened);
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_export_stages_existing_assets_from_the_transaction_tree() {
    let root = std::env::temp_dir().join(format!("daena-asset-export-{}", Uuid::new_v4()));
    let source = root.with_extension("source.bin");
    std::fs::write(&source, b"asset bytes").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Asset export owner".into(),
            entity_type: None,
        })
        .unwrap();
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id,
            namespace: "maps".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "map.map".into(),
            mime_type: "application/octet-stream".into(),
            provenance: None,
        })
        .unwrap();

    store.flush_checkpoint("asset export regression").unwrap();
    assert_eq!(
        std::fs::read(root.join(&asset.path)).unwrap(),
        b"asset bytes"
    );
    assert!(store.sync_summary().unwrap().export_error.is_none());

    drop(store);
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn module_defaults_are_part_of_the_initial_checkpoint_only() {
    let root = std::env::temp_dir().join(format!("daena-module-defaults-{}", Uuid::new_v4()));
    let defaults = [("example.one", true), ("example.two", false)];
    let store =
        ProjectStore::open_directory_with_modules(&root, Default::default(), &defaults).unwrap();
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    let initial = canonical_files(&root);
    let check_defaults = |project: &ProjectStore| {
        let states = project.module_states().unwrap();
        let actual: Vec<_> = states
            .iter()
            .map(|m| (m.module_id.as_str(), m.enabled))
            .collect();
        assert_eq!(actual, defaults);
    };
    check_defaults(&store);
    drop(store);

    let changed = [
        ("example.one", false),
        ("example.two", true),
        ("example.three", true),
    ];
    for rebuild in [false, true] {
        if rebuild {
            std::fs::remove_dir_all(root.join(".daena")).unwrap();
        }
        let reopened =
            ProjectStore::open_directory_with_modules(&root, Default::default(), &changed).unwrap();
        check_defaults(&reopened);
        assert_eq!(canonical_files(&root), initial);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn disabled_module_survives_directory_reopen() {
    let root = std::env::temp_dir().join(format!("daena-disabled-module-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .set_module_enabled("daena.lore".into(), false)
        .unwrap();
    assert!(!store.is_module_enabled("daena.lore").unwrap());
    drop(store);

    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert!(!reopened.is_module_enabled("daena.lore").unwrap());
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn module_records_are_scoped_revisioned_and_rebuild_from_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-module-records-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let language = store
        .create_entity(CreateEntity {
            name: "Asteri".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    let other = store
        .create_entity(CreateEntity {
            name: "Other".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    let request_id = Uuid::new_v4().to_string();
    let first = store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            Some(&request_id),
        )
        .unwrap();
    let retried = store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(first.id, retried.id);
    assert!(store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["star"]}),
            Some(&request_id),
        )
        .is_err());
    assert!(store
        .list_module_records("daena.language", "lexemes", &other.id, None, 50, 0,)
        .unwrap()
        .is_empty());
    assert!(store
        .update_module_record(
            "daena.language",
            "lexemes",
            &first.id,
            &other.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            &first.revision,
            Some(&Uuid::new_v4().to_string()),
        )
        .is_err());
    let updated = store
        .update_module_record(
            "daena.language",
            "lexemes",
            &first.id,
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun", "day"]}),
            &first.revision,
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    assert_ne!(updated.revision, first.revision);
    assert!(store
        .update_module_record(
            "daena.language",
            "lexemes",
            &first.id,
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            &first.revision,
            Some(&Uuid::new_v4().to_string()),
        )
        .is_err());
    store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({
                "lemma": "sol",
                "meanings": ["soil"],
                "status": "archaic",
                "tags": ["nature"],
                "senses": [{ "id": "s1", "gloss": "soil", "definition": "earth" }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let all = store
        .list_module_records("daena.language", "lexemes", &language.id, None, 50, 0)
        .unwrap();
    assert_eq!(
        all.len(),
        2,
        "all records: {:?}",
        all.iter().map(|record| &record.value).collect::<Vec<_>>()
    );
    let by_status = store
        .list_module_records_with(
            "daena.language",
            "lexemes",
            &language.id,
            crate::ModuleRecordListParams {
                status: Some("archaic"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    assert_eq!(
        by_status.len(),
        1,
        "status filter: {:?}",
        by_status
            .iter()
            .map(|record| &record.value)
            .collect::<Vec<_>>()
    );
    let filtered = store
        .list_module_records_with(
            "daena.language",
            "lexemes",
            &language.id,
            crate::ModuleRecordListParams {
                status: Some("archaic"),
                tag: Some("nature"),
                sort: Some("status"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].value["lemma"], "sol");
    assert!(store
        .list_module_records_with(
            "daena.language",
            "lexemes",
            &language.id,
            crate::ModuleRecordListParams {
                sort: Some("createdAt"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .is_err());
    assert_eq!(
        store
            .list_module_records_with(
                "daena.language",
                "lexemes",
                &language.id,
                crate::ModuleRecordListParams {
                    homonyms_only: true,
                    limit: 50,
                    ..crate::ModuleRecordListParams::default()
                },
            )
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "lexemes",
                &language.id,
                Some("earth"),
                50,
                0,
            )
            .unwrap()
            .len(),
        1
    );
    let disposable = store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "luna", "meanings": ["moon"]}),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let delete_request_id = Uuid::new_v4().to_string();
    store
        .delete_module_record(
            "daena.language",
            "lexemes",
            &disposable.id,
            &language.id,
            &disposable.revision,
            Some(&delete_request_id),
        )
        .unwrap();
    store
        .delete_module_record(
            "daena.language",
            "lexemes",
            &disposable.id,
            &language.id,
            &disposable.revision,
            Some(&delete_request_id),
        )
        .unwrap();
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "lexemes",
                &language.id,
                Some("sol"),
                50,
                0,
            )
            .unwrap()
            .len(),
        2
    );
    store.flush_checkpoint("module-record-test").unwrap();
    drop(store);

    let plugin_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("plugins/daena.language.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(plugin_json["records"].as_array().unwrap().len(), 2);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt
            .list_module_records("daena.language", "lexemes", &language.id, None, 50, 0,)
            .unwrap()
            .len(),
        2
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_plugin_records_follow_the_selected_manifest_or_remain_opaque() {
    let root = std::env::temp_dir().join(format!("daena-portable-records-{}", Uuid::new_v4()));
    let id = "org.example.tracker";
    let mut manifest = daena_plugin_api::parse_manifest(include_str!(
        "../../../../packages/modules/lore/manifest.json"
    ))
    .unwrap();
    manifest.id = id.into();
    manifest.version = "1.0.0".into();
    let mut installed = crate::RecordScopes::default();
    installed.register(&manifest, false);
    manifest.version = "2.0.0".into();
    manifest.records.clear();
    installed.register(&manifest, false);
    let mut newer_only = crate::RecordScopes::default();
    newer_only.register(&manifest, false);

    let open = |scopes| ProjectStore::open_directory_with_modules(&root, scopes, &[]);
    let store = open(installed.clone()).unwrap();
    store.set_module_enabled(id.into(), true).unwrap();
    store.set_module_package_version(id, Some("1.0.0")).unwrap();
    let record = store
        .create_project_module_record(
            id,
            "profile-preset",
            None,
            serde_json::json!({"note":"Keep this issue"}),
            None,
        )
        .unwrap();
    store.flush_checkpoint("portable-records").unwrap();
    drop(store);
    let path = root.join(format!("plugins/{id}.json"));
    let saved = std::fs::read(&path).unwrap();
    for scopes in [Default::default(), newer_only, installed.clone()] {
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = open(scopes).unwrap();
        let records = rebuilt
            .list_project_module_records(id, "profile-preset", Default::default())
            .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, record.id);
        assert_eq!(records[0].value, record.value);
        assert_eq!(
            rebuilt.module_package_version(id).unwrap().as_deref(),
            Some("1.0.0")
        );
        rebuilt.flush_checkpoint("round-trip").unwrap();
        drop(rebuilt);
        assert_eq!(std::fs::read(&path).unwrap(), saved);
    }
    let store = open(installed.clone()).unwrap();
    store.set_module_enabled(id.into(), false).unwrap();
    store.set_module_package_version(id, None).unwrap();
    store.flush_checkpoint("uninstalled").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let detached = open(Default::default()).unwrap();
    assert!(!detached.is_module_enabled(id).unwrap());
    assert_eq!(
        detached
            .list_project_module_records(id, "profile-preset", Default::default())
            .unwrap()[0]
            .id,
        record.id
    );
    drop(detached);

    // A checkout without an inventory must still validate actual references
    // and enforce any matching installed package's ownership declarations.
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    std::fs::remove_file(root.join("checkpoint.json")).unwrap();
    let mut state: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    state["selectedPackageVersion"] = "2.0.0".into();
    std::fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(open(installed)
        .err()
        .unwrap()
        .to_string()
        .contains("plugin.record.owner"));
    state["records"][0]["ownerEntityId"] = Uuid::new_v4().to_string().into();
    std::fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(open(Default::default())
        .err()
        .unwrap()
        .to_string()
        .contains("plugin.record.owner"));
    let mut owned = state["records"][0].clone();
    owned["id"] = Uuid::new_v4().to_string().into();
    state["records"][0]
        .as_object_mut()
        .unwrap()
        .remove("ownerEntityId");
    state["records"].as_array_mut().unwrap().push(owned);
    std::fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(open(Default::default())
        .err()
        .unwrap()
        .to_string()
        .contains("mixed record ownership"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_scoped_records_omit_owner_and_survive_entity_delete() {
    let root = std::env::temp_dir().join(format!("daena-project-records-{}", Uuid::new_v4()));
    let scopes = [
        ("daena.lore".to_string(), "profile-preset".to_string()),
        ("daena.lore".to_string(), "profile-defaults".to_string()),
    ];
    let store = ProjectStore::open_directory_with_project_records(&root, &scopes).unwrap();
    let owner = store
        .create_entity(CreateEntity {
            name: "Ada".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let preset_id = "ef2bce76-ca39-59f5-ab9d-28a0b665eb15";
    let preset = store
        .create_project_module_record(
            "daena.lore",
            "profile-preset",
            Some(preset_id),
            serde_json::json!({"schemaVersion": 1, "name": "Custom", "builtin": true, "components": []}),
            None,
        )
        .unwrap();
    assert_eq!(preset.id, preset_id);
    assert!(preset.owner_entity_id.is_none());
    let settings_id = "1124a20b-ef17-4c2d-b862-d899d4e6c94b";
    let settings = serde_json::json!({
        "schemaVersion": 1,
        "defaults": {
            "daena.lore:person": "1b2c999f-65b5-57b6-9d02-6ce2c40cc977",
            "daena.lore:artifact": "6f753e3f-342c-583d-88dc-9cdc55cb42ef",
            "daena.lore:traveler": preset_id
        }
    });
    store
        .create_project_module_record(
            "daena.lore",
            "profile-defaults",
            Some(settings_id),
            settings.clone(),
            None,
        )
        .unwrap();
    let profile = store
        .create_module_record(
            "daena.lore",
            "profile",
            &owner.id,
            serde_json::json!({"schemaVersion": 1, "components": []}),
            None,
        )
        .unwrap();
    store.flush_checkpoint("project-record-test").unwrap();
    drop(store);

    let plugin_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("plugins/daena.lore.json")).unwrap(),
    )
    .unwrap();
    let records = plugin_json["records"].as_array().unwrap();
    let preset_row = records
        .iter()
        .find(|record| record["id"] == preset_id)
        .unwrap();
    assert!(preset_row.get("ownerEntityId").is_none());
    let preferences = records.iter().find(|row| row["id"] == settings_id).unwrap();
    assert!(preferences.get("ownerEntityId").is_none());
    assert_eq!(preferences["value"], settings);
    let profile_row = records
        .iter()
        .find(|record| record["id"] == profile.id)
        .unwrap();
    assert_eq!(profile_row["ownerEntityId"], owner.id);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    // A manifest that only knows about presets cannot recover the new collection.
    assert!(ProjectStore::open_directory_with_project_records(&root, &scopes[..1]).is_err());
    let rebuilt = ProjectStore::open_directory_with_project_records(&root, &scopes).unwrap();
    assert_eq!(
        rebuilt
            .list_project_module_records(
                "daena.lore",
                "profile-preset",
                ModuleRecordListParams::default()
            )
            .unwrap()
            .len(),
        1
    );
    rebuilt.delete_entity(owner.id.clone()).unwrap();
    assert_eq!(
        rebuilt
            .list_project_module_records(
                "daena.lore",
                "profile-preset",
                ModuleRecordListParams::default()
            )
            .unwrap()
            .len(),
        1
    );
    let defaults = rebuilt
        .list_project_module_records(
            "daena.lore",
            "profile-defaults",
            ModuleRecordListParams::default(),
        )
        .unwrap();
    assert_eq!(defaults.len(), 1);
    assert_eq!(defaults[0].id, settings_id);
    assert_eq!(defaults[0].value, settings);
    drop(rebuilt);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    assert!(ProjectStore::open_directory(&root).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn entity_owned_profile_rows_survive_rebuild_and_reject_missing_owner() {
    let root = std::env::temp_dir().join(format!("daena-profile-owner-{}", Uuid::new_v4()));
    let scopes = [("daena.lore".to_string(), "profile-preset".to_string())];
    let store = ProjectStore::open_directory_with_project_records(&root, &scopes).unwrap();
    let owner = store
        .create_entity(CreateEntity {
            name: "Ada".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let fields = serde_json::json!([{
        "id": "agility", "kind": "attribute", "name": "Agility", "min": 0, "max": 10,
        "hidden": true, "bands": {"direction": "higher", "low": 3, "high": 8},
        "value": {"type": "number", "value": 7}
    }]);
    let mut instance = fields.clone();
    instance[0]["pin"] = serde_json::json!({"kind": "strength", "note": "Sure-footed"});
    instance[0]["presetDefault"] = serde_json::json!({"type": "number", "value": 5});
    let profile = store
        .create_module_record(
            "daena.lore",
            "profile",
            &owner.id,
            serde_json::json!({"schemaVersion": 1, "presetOrigin": "dnd", "components": instance}),
            None,
        )
        .unwrap();
    let change = store
        .create_module_record(
            "daena.lore",
            "profile-change",
            &owner.id,
            serde_json::json!({
                "schemaVersion": 1, "date": {"year": 1158}, "reason": "Training",
                "patches": [{"componentId": "agility", "value": {"type": "number", "value": 9}}]
            }),
            None,
        )
        .unwrap();
    store
        .create_project_module_record(
            "daena.lore",
            "profile-preset",
            Some("ef2bce76-ca39-59f5-ab9d-28a0b665eb15"),
            serde_json::json!({"schemaVersion": 1, "name": "Custom", "components": fields}),
            None,
        )
        .unwrap();
    store.flush_checkpoint("profile-owner-rebuild").unwrap();
    drop(store);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory_with_project_records(&root, &scopes).unwrap();
    let profiles = rebuilt
        .list_module_records("daena.lore", "profile", &owner.id, None, 10, 0)
        .unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].id, profile.id);
    assert_eq!(
        profiles[0].owner_entity_id.as_deref(),
        Some(owner.id.as_str())
    );
    assert_eq!(profiles[0].value["presetOrigin"], "dnd");
    assert_eq!(profiles[0].value["components"], instance);
    let presets = rebuilt
        .list_project_module_records(
            "daena.lore",
            "profile-preset",
            ModuleRecordListParams::default(),
        )
        .unwrap();
    assert_eq!(presets[0].value["components"], fields);
    let changes = rebuilt
        .list_module_records("daena.lore", "profile-change", &owner.id, None, 10, 0)
        .unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].id, change.id);
    assert_eq!(changes[0].value, change.value);
    assert_eq!(
        changes[0].owner_entity_id.as_deref(),
        Some(owner.id.as_str())
    );
    drop(rebuilt);

    let plugin_path = root.join("plugins/daena.lore.json");
    let original = std::fs::read_to_string(&plugin_path).unwrap();
    let mut plugin: serde_json::Value = serde_json::from_str(&original).unwrap();
    for record in plugin["records"].as_array_mut().unwrap() {
        if record["collection"] == "profile" {
            record.as_object_mut().unwrap().remove("ownerEntityId");
        }
    }
    std::fs::write(&plugin_path, serde_json::to_vec_pretty(&plugin).unwrap()).unwrap();
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let Err(mismatch) = ProjectStore::open_directory_with_project_records(&root, &scopes) else {
        panic!("edited plugin file accepted against the previous checkpoint")
    };
    assert!(
        mismatch.to_string().contains("checkpoint.digest"),
        "{mismatch}"
    );
    // Exercise record validation independently, as on a fresh Git checkout.
    std::fs::remove_file(root.join("checkpoint.json")).unwrap();
    let missing_profile = match ProjectStore::open_directory_with_project_records(&root, &scopes) {
        Ok(_) => panic!("profile row without an owner restored"),
        Err(error) => error,
    };
    assert!(
        missing_profile
            .to_string()
            .contains("record owner entity is missing"),
        "{missing_profile}"
    );

    let mut plugin: serde_json::Value = serde_json::from_str(&original).unwrap();
    for record in plugin["records"].as_array_mut().unwrap() {
        if record["collection"] == "profile-change" {
            record.as_object_mut().unwrap().remove("ownerEntityId");
        }
    }
    std::fs::write(&plugin_path, serde_json::to_vec_pretty(&plugin).unwrap()).unwrap();
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let missing_change = match ProjectStore::open_directory_with_project_records(&root, &scopes) {
        Ok(_) => panic!("profile-change row without an owner restored"),
        Err(error) => error,
    };
    assert!(
        missing_change
            .to_string()
            .contains("record owner entity is missing"),
        "{missing_change}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn legacy_preset_origin_rewrite_includes_archived_profiles() {
    let root = std::env::temp_dir().join(format!("daena-preset-origin-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let archived = store
        .create_entity(CreateEntity {
            name: "Archived".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let live = store
        .create_entity(CreateEntity {
            name: "Live".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let dnd = "9771b70b-04c4-506e-949b-b26ea5b61235";
    store
        .create_module_record(
            "daena.lore",
            "profile",
            &archived.id,
            serde_json::json!({"schemaVersion": 1, "presetOrigin": "dnd", "components": []}),
            None,
        )
        .unwrap();
    store
        .create_module_record(
            "daena.lore",
            "profile",
            &live.id,
            serde_json::json!({"schemaVersion": 1, "presetOrigin": dnd, "components": []}),
            None,
        )
        .unwrap();
    store.delete_entity(archived.id.clone()).unwrap();
    let replaced = store
        .replace_owned_record_string_field(
            "daena.lore",
            "profile",
            "presetOrigin",
            &[("dnd".into(), dnd.into())],
        )
        .unwrap();
    assert_eq!(replaced, 1);
    let records = store
        .list_owned_module_records("daena.lore", "profile")
        .unwrap();
    let archived_profile = records
        .iter()
        .find(|record| record.owner_entity_id.as_deref() == Some(archived.id.as_str()))
        .unwrap();
    assert_eq!(archived_profile.value["presetOrigin"], dnd);
    let live_profile = records
        .iter()
        .find(|record| record.owner_entity_id.as_deref() == Some(live.id.as_str()))
        .unwrap();
    assert_eq!(live_profile.value["presetOrigin"], dnd);
    assert!(store.get_entity(&archived.id).unwrap().is_none());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn runtime_schema_v1_is_reset_required() {
    let root = std::env::temp_dir().join(format!("daena-runtime-v1-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .connection
        .execute(
            "UPDATE runtime_meta SET schema_version=1 WHERE key='runtime'",
            [],
        )
        .unwrap();
    drop(store);
    assert!(matches!(
        ProjectStore::open_directory(&root),
        Err(CoreError::ResetRequired(_))
    ));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn language_phonology_and_orthography_records_round_trip() {
    let root = std::env::temp_dir().join(format!("daena-language-phonology-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let language = store
        .create_entity(CreateEntity {
            name: "Asteri".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    let fricative = store
        .create_module_record(
            "daena.language",
            "phonemes",
            &language.id,
            serde_json::json!({
                "symbol": "ʒ",
                "kind": "consonant",
                "place": "postalveolar",
                "manner": "fricative"
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "phonemes",
            &language.id,
            serde_json::json!({
                "symbol": "a",
                "kind": "vowel",
                "height": "open",
                "backness": "front"
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "phonology",
            &language.id,
            serde_json::json!({ "syllableStructure": "(C)V(C)", "tone": "none" }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "orthographies",
            &language.id,
            serde_json::json!({
                "name": "High script",
                "direction": "ltr",
                "description": "The everyday writing system.",
                "mappings": [{
                    "id": "m1",
                    "writtenForm": "zh",
                    "sounds": [{ "kind": "phoneme", "phonemeId": fricative.id, "symbol": "ʒ" }],
                    "romanization": "zh",
                    "group": "consonants"
                }],
                "samples": [{
                    "id": "sample-1",
                    "writtenText": "Zhara.",
                    "pronunciation": "ʒara",
                    "translation": "River."
                }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let phonemes = store
        .list_module_records_with(
            "daena.language",
            "phonemes",
            &language.id,
            crate::ModuleRecordListParams {
                sort: Some("symbol"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    assert_eq!(
        phonemes
            .iter()
            .map(|record| record.value["symbol"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["a", "ʒ"]
    );
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "phonemes",
                &language.id,
                Some("fricative"),
                50,
                0,
            )
            .unwrap()
            .len(),
        1
    );
    store.flush_checkpoint("phonology-test").unwrap();
    drop(store);
    let plugin_json: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("plugins/daena.language.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(plugin_json["records"].as_array().unwrap().len(), 4);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt
            .list_module_records("daena.language", "phonemes", &language.id, None, 50, 0)
            .unwrap()
            .len(),
        2
    );
    let orthographies = rebuilt
        .list_module_records("daena.language", "orthographies", &language.id, None, 50, 0)
        .unwrap();
    assert_eq!(orthographies.len(), 1);
    assert_eq!(orthographies[0].value["mappings"][0]["writtenForm"], "zh");
    assert_eq!(
        orthographies[0].value["samples"][0]["pronunciation"],
        "ʒara"
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn language_grammar_records_round_trip_and_rebuild_from_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-language-grammar-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let language = store
        .create_entity(CreateEntity {
            name: "Asteri".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    let lexeme = store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "grammar",
            &language.id,
            serde_json::json!({
                "recordKind": "custom-rule",
                "schemaVersion": 1,
                "title": "Verb stems",
                "tags": ["morphology"],
                "body": "See linked lexeme.",
                "examples": [],
                "links": [{ "id": "l1", "kind": "lexeme", "targetId": lexeme.id, "label": "sol" }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "grammar",
            &language.id,
            serde_json::json!({
                "recordKind": "system",
                "schemaVersion": 1,
                "systemId": "syntax.basic-word-order",
                "status": "configured",
                "config": {
                    "order": "svo",
                    "strength": "strict",
                    "influences": []
                },
                "notes": "",
                "examples": [],
                "links": []
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "grammar",
            &language.id,
            serde_json::json!({
                "recordKind": "agreement",
                "schemaVersion": 1,
                "title": "Subject verb",
                "controller": { "kind": "subject" },
                "target": { "kind": "verb" },
                "features": [{ "sourceSystemId": "nouns.number", "categoryId": "plural", "label": "Number" }],
                "behavior": "full",
                "notes": "",
                "examples": [],
                "links": []
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let records = store
        .list_module_records_with(
            "daena.language",
            "grammar",
            &language.id,
            crate::ModuleRecordListParams {
                sort: Some("title"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    let titles: Vec<&str> = records
        .iter()
        .filter_map(|record| record.value["title"].as_str())
        .collect();
    assert_eq!(titles, vec!["Subject verb", "Verb stems"]);
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "grammar",
                &language.id,
                Some("svo"),
                50,
                0,
            )
            .unwrap()
            .len(),
        1
    );
    let other = store
        .create_entity(CreateEntity {
            name: "Other".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    assert!(store
        .list_module_records("daena.language", "grammar", &other.id, None, 50, 0)
        .unwrap()
        .is_empty());
    store.flush_checkpoint("grammar-test").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    let rebuilt_records = rebuilt
        .list_module_records("daena.language", "grammar", &language.id, None, 50, 0)
        .unwrap();
    assert_eq!(rebuilt_records.len(), 3);
    assert!(rebuilt_records.iter().any(|record| {
        record.value["recordKind"] == "system"
            && record.value["systemId"] == "syntax.basic-word-order"
            && record.value["config"]["order"] == "svo"
    }));
    assert!(rebuilt_records
        .iter()
        .any(|record| record.value["recordKind"] == "agreement"));
    assert!(rebuilt_records
        .iter()
        .any(|record| record.value["recordKind"] == "custom-rule"));
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn language_paradigms_round_trip_and_sort_by_name() {
    let root = std::env::temp_dir().join(format!("daena-language-paradigms-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let language = store
        .create_entity(CreateEntity {
            name: "Asteri".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "paradigms",
            &language.id,
            serde_json::json!({
                "name": "Weak verb",
                "kind": "inflection",
                "slots": [{ "id": "s1", "label": "1sg" }],
                "rules": [{
                    "id": "r1",
                    "name": "default",
                    "kind": "inflection",
                    "operations": [{ "id": "o1", "slotId": "s1", "op": "suffix", "value": "o" }]
                }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "paradigms",
            &language.id,
            serde_json::json!({
                "name": "Agent noun",
                "kind": "derivation",
                "slots": [{ "id": "s1", "label": "agent" }],
                "rules": [{
                    "id": "r1",
                    "name": "agent",
                    "kind": "derivation",
                    "operations": [{ "id": "o1", "slotId": "s1", "op": "suffix", "value": "er" }]
                }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let tables = store
        .list_module_records_with(
            "daena.language",
            "paradigms",
            &language.id,
            crate::ModuleRecordListParams {
                sort: Some("name"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    assert_eq!(
        tables
            .iter()
            .map(|record| record.value["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["Agent noun", "Weak verb"]
    );
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "paradigms",
                &language.id,
                Some("Agent"),
                50,
                0,
            )
            .unwrap()
            .len(),
        1
    );
    let other = store
        .create_entity(CreateEntity {
            name: "Other".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    assert!(store
        .list_module_records("daena.language", "paradigms", &other.id, None, 50, 0)
        .unwrap()
        .is_empty());
    store.flush_checkpoint("paradigm-test").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt
            .list_module_records("daena.language", "paradigms", &language.id, None, 50, 0)
            .unwrap()
            .len(),
        2
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn language_samples_round_trip_and_sort_by_title() {
    let root = std::env::temp_dir().join(format!("daena-language-samples-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let language = store
        .create_entity(CreateEntity {
            name: "Asteri".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    let lexeme = store
        .create_module_record(
            "daena.language",
            "lexemes",
            &language.id,
            serde_json::json!({"lemma": "sol", "meanings": ["sun"]}),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "samples",
            &language.id,
            serde_json::json!({
                "title": "Sunrise",
                "kind": "sentence",
                "text": "sol oritur",
                "translation": "the sun rises",
                "tokens": [{
                    "id": "t1",
                    "text": "sol",
                    "gloss": "sun",
                    "grammar": "NOM",
                    "lexemeId": lexeme.id
                }]
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "samples",
            &language.id,
            serde_json::json!({
                "title": "Evening",
                "kind": "paragraph",
                "text": "luna lucet.",
                "tokens": []
            }),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    let items = store
        .list_module_records_with(
            "daena.language",
            "samples",
            &language.id,
            crate::ModuleRecordListParams {
                sort: Some("title"),
                limit: 50,
                ..crate::ModuleRecordListParams::default()
            },
        )
        .unwrap();
    assert_eq!(
        items
            .iter()
            .map(|record| record.value["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["Evening", "Sunrise"]
    );
    assert_eq!(
        store
            .list_module_records(
                "daena.language",
                "samples",
                &language.id,
                Some("oritur"),
                50,
                0,
            )
            .unwrap()
            .len(),
        1
    );
    let other = store
        .create_entity(CreateEntity {
            name: "Other".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    assert!(store
        .list_module_records("daena.language", "samples", &other.id, None, 50, 0)
        .unwrap()
        .is_empty());
    store.flush_checkpoint("sample-test").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt
            .list_module_records("daena.language", "samples", &language.id, None, 50, 0)
            .unwrap()
            .len(),
        2
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lore_schema_overlay_survives_directory_reopen_and_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-lore-overlay-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let overlay = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION,
        "disabledTemplates": ["concept"],
        "fieldScopeOverrides": [{ "fieldKey": "aliases", "entityTypes": ["daena.lore:person", "daena.lore:faction"] }],
        "templateOverrides": [{
            "templateId": "person",
            "fields": { "summary": "", "aliases": "", "occupation": "" },
            "requiredFields": ["occupation"]
        }],
        "customEntityTypes": [{
            "id": "daena.lore:species",
            "name": "Species",
            "icon": { "kind": "catalog", "id": "animal" },
            "iconColor": { "kind": "preset", "id": "moss" }
        }],
        "customFields": [{
            "key": "lifespan",
            "label": "Lifespan",
            "type": "text",
            "entityTypes": ["daena.lore:species"]
        }],
        "customTemplates": [{
            "id": "species",
            "name": "Species",
            "entityType": "daena.lore:species",
            "fields": { "summary": "", "lifespan": "" }
        }]
    });
    store
        .set_module_schema_overlay("daena.lore".into(), Some(overlay.clone()))
        .unwrap();
    assert_eq!(
        store.module_schema_overlay("daena.lore").unwrap(),
        Some(overlay.clone())
    );
    store.flush_checkpoint("lore-overlay-test").unwrap();
    // Give the export worker a moment to write portable plugin state.
    std::thread::sleep(std::time::Duration::from_millis(200));
    drop(store);

    let plugin_path = root.join("plugins/daena.lore.json");
    let plugin_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plugin_path).unwrap()).unwrap();
    assert_eq!(plugin_json["schemaOverlay"], overlay);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.module_schema_overlay("daena.lore").unwrap(),
        Some(overlay)
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lore_profile_record_survives_directory_reopen_and_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-lore-profile-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let owner = store
        .create_entity(CreateEntity {
            name: "Guild".into(),
            entity_type: Some("daena.lore:faction".into()),
        })
        .unwrap();
    let artifact = store
        .create_entity(CreateEntity {
            name: "Crown".into(),
            entity_type: Some("daena.lore:artifact".into()),
        })
        .unwrap();
    let overlay = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION,
        "customEntityTypes": [{
            "id": "daena.lore:species",
            "name": "Species",
            "icon": { "kind": "catalog", "id": "animal" },
            "iconColor": { "kind": "preset", "id": "moss" }
        }]
    });
    store
        .set_module_schema_overlay("daena.lore".into(), Some(overlay))
        .unwrap();
    let species = store
        .create_entity(CreateEntity {
            name: "Drake".into(),
            entity_type: Some("daena.lore:species".into()),
        })
        .unwrap();
    let value = serde_json::json!({
        "schemaVersion": 1,
        "presetOrigin": "custom",
        "components": [{
            "id": "str",
            "kind": "attribute",
            "name": "Strength",
            "value": { "type": "number", "value": 14 }
        }]
    });
    store
        .create_module_record(
            "daena.lore",
            "profile",
            &owner.id,
            value.clone(),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    assert!(store
        .create_module_record_with(
            "daena.lore",
            "profile",
            &owner.id,
            value.clone(),
            Some(&Uuid::new_v4().to_string()),
            true,
        )
        .is_err());
    store
        .create_module_record(
            "daena.lore",
            "profile",
            &artifact.id,
            value.clone(),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store
        .create_module_record(
            "daena.lore",
            "profile",
            &species.id,
            value.clone(),
            Some(&Uuid::new_v4().to_string()),
        )
        .unwrap();
    store.flush_checkpoint("lore-profile-test").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    drop(store);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    let faction_records = rebuilt
        .list_module_records("daena.lore", "profile", &owner.id, None, 50, 0)
        .unwrap();
    assert_eq!(faction_records.len(), 1);
    assert_eq!(faction_records[0].value, value);
    let artifact_records = rebuilt
        .list_module_records("daena.lore", "profile", &artifact.id, None, 50, 0)
        .unwrap();
    assert_eq!(artifact_records.len(), 1);
    assert_eq!(artifact_records[0].value, value);
    let species_records = rebuilt
        .list_module_records("daena.lore", "profile", &species.id, None, 50, 0)
        .unwrap();
    assert_eq!(species_records.len(), 1);
    assert_eq!(species_records[0].value, value);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lore_profile_change_record_survives_directory_reopen_and_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-lore-profile-change-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let person = store
        .create_entity(CreateEntity {
            name: "Scout".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let artifact = store
        .create_entity(CreateEntity {
            name: "Crown".into(),
            entity_type: Some("daena.lore:artifact".into()),
        })
        .unwrap();
    let overlay = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION,
        "customEntityTypes": [{
            "id": "daena.lore:species",
            "name": "Species",
            "icon": { "kind": "catalog", "id": "animal" },
            "iconColor": { "kind": "preset", "id": "moss" }
        }]
    });
    store
        .set_module_schema_overlay("daena.lore".into(), Some(overlay))
        .unwrap();
    let species = store
        .create_entity(CreateEntity {
            name: "Drake".into(),
            entity_type: Some("daena.lore:species".into()),
        })
        .unwrap();
    let change = serde_json::json!({
        "schemaVersion": 1,
        "date": { "calendar": "gregorian", "year": 247, "era": "CE", "precision": "year" },
        "eventId": "evt-1",
        "patches": [{
            "componentId": "str",
            "value": { "type": "number", "value": 14 }
        }]
    });
    for owner in [&person.id, &artifact.id, &species.id] {
        store
            .create_module_record(
                "daena.lore",
                "profile-change",
                owner,
                change.clone(),
                Some(&Uuid::new_v4().to_string()),
            )
            .unwrap();
    }
    let oversized = serde_json::json!({
        "schemaVersion": 1,
        "date": { "calendar": "gregorian", "year": 1, "era": "CE", "precision": "year" },
        "patches": [{
            "componentId": "str",
            "value": { "type": "text", "value": "x".repeat(70_000) }
        }]
    });
    assert!(store
        .create_module_record(
            "daena.lore",
            "profile-change",
            &person.id,
            oversized,
            Some(&Uuid::new_v4().to_string()),
        )
        .is_err());
    store.flush_checkpoint("lore-profile-change-test").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    drop(store);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    for owner in [&person.id, &artifact.id, &species.id] {
        let records = rebuilt
            .list_module_records("daena.lore", "profile-change", owner, None, 50, 0)
            .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].value, change);
    }
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn populated_custom_field_kind_requires_resolution_before_schema_save() {
    let store = ProjectStore::in_memory().unwrap();
    let package = daena_plugin_api::parse_manifest(include_str!(
        "../../../../packages/modules/lore/manifest.json"
    ))
    .unwrap();
    let mut raw = serde_json::json!({"version":1,"customFields":[{"key":"loyalty","type":"number","label":"Loyalty"}]});
    store
        .set_module_schema_overlay("daena.lore".into(), Some(raw.clone()))
        .unwrap();
    for value in [0.0, 7.5] {
        let person = store
            .create_entity(CreateEntity {
                name: format!("Person {value}"),
                entity_type: Some("daena.lore:person".into()),
            })
            .unwrap();
        store
            .set_field(FieldValue {
                entity_id: person.id,
                namespace: "lore".into(),
                key: "loyalty".into(),
                value: serde_json::json!(value),
                revision: String::new(),
            })
            .unwrap();
    }
    let preview = |raw: &serde_json::Value| {
        store
            .preview_module_schema_overlay(
                "daena.lore",
                &package,
                &daena_plugin_api::parse_module_overlay(raw).unwrap(),
            )
            .unwrap()
    };
    raw["customFields"][0]["label"] = serde_json::json!("Fealty");
    assert!(preview(&raw).ok);
    raw["customFields"][0]["entityTypes"] = serde_json::json!(["daena.lore:person"]);
    let scoped = preview(&raw);
    assert!(scoped.ok && scoped.requires_acknowledgement);
    assert_eq!(scoped.affected_fields[0].value_count, 2);
    raw["customFields"][0]["entityTypes"] = serde_json::json!(["daena.lore:place"]);
    let excluded = preview(&raw);
    assert!(!excluded.ok);
    assert!(excluded.errors[0].message.contains("Person 0"));
    raw["customFields"][0]["entityTypes"] = serde_json::Value::Null;
    raw["customFields"][0]["type"] = serde_json::json!("boolean");
    let blocked = preview(&raw);
    assert!(!blocked.ok);
    assert_eq!(blocked.errors[0].id, "loyalty");
    assert_eq!(blocked.affected_fields[0].value_count, 2);
}

#[test]
fn schema_overlay_preview_counts_and_revision_cas_are_idempotent() {
    let root = std::env::temp_dir().join(format!("daena-overlay-preview-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let package: daena_plugin_api::PluginManifest = daena_plugin_api::parse_manifest(include_str!(
        "../../../../packages/modules/lore/manifest.json"
    ))
    .unwrap();

    let custom_type = "daena.lore:knightly-order";
    let overlay = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION,
        "customEntityTypes": [{
            "id": custom_type,
            "name": "Knightly order",
            "icon": { "kind": "catalog", "id": "unknown" },
            "iconColor": { "kind": "preset", "id": "brass" }
        }],
        "customFields": [{
            "key": "motto",
            "label": "Motto",
            "type": "text",
            "entityTypes": [custom_type]
        }]
    });
    let revision = store
        .set_module_schema_overlay("daena.lore".into(), Some(overlay.clone()))
        .unwrap();
    assert!(!revision.is_empty());
    assert_eq!(
        store
            .revision_for_module_schema_overlay("daena.lore")
            .unwrap(),
        revision
    );

    store
        .create_entity(CreateEntity {
            name: "Order of Ash".into(),
            entity_type: Some(custom_type.into()),
        })
        .unwrap();
    store
        .create_entity(CreateEntity {
            name: "Order of Rivers".into(),
            entity_type: Some(custom_type.into()),
        })
        .unwrap();

    let candidate = daena_plugin_api::ModuleSchemaOverlay::default();
    let preview = store
        .preview_module_schema_overlay("daena.lore", &package, &candidate)
        .unwrap();
    assert!(!preview.ok);
    assert_eq!(
        preview.unresolved_type_removals,
        vec![custom_type.to_string()]
    );
    assert_eq!(
        preview
            .affected_types
            .iter()
            .find(|item| item.entity_type == custom_type)
            .map(|item| item.entity_count),
        Some(2)
    );
    assert!(preview.requires_acknowledgement);

    let stale = store.set_module_schema_overlay_with_request(
        "daena.lore".into(),
        Some(overlay.clone()),
        Some("sha256:not-the-revision"),
        None,
    );
    assert!(matches!(
        stale,
        Err(CoreError::Conflict(message)) if message.contains("revision conflict")
    ));

    let mut request_id = Uuid::new_v4().to_string();
    let empty = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION
    });
    // Core must refuse clearing custom types while live entities still use them.
    let blocked = store.set_module_schema_overlay_with_request(
        "daena.lore".into(),
        Some(empty.clone()),
        Some(&revision),
        Some(&request_id),
    );
    assert!(matches!(
        blocked,
        Err(CoreError::Validation(message)) if message.contains("still used by entities")
    ));

    for entity in store
        .query_entities(EntityListQuery {
            entity_types: vec![custom_type.into()],
            ..EntityListQuery::default()
        })
        .unwrap()
        .items
    {
        store
            .update_entity_with_options(
                entity.id.clone(),
                Some(entity.name.clone()),
                Some("daena.lore:person".into()),
                Some(&entity.revision),
                None,
            )
            .unwrap();
    }

    // Fresh request id after the blocked attempt (no receipt was written).
    request_id = Uuid::new_v4().to_string();
    let cleared_revision = store
        .set_module_schema_overlay_with_request(
            "daena.lore".into(),
            Some(empty.clone()),
            Some(&revision),
            Some(&request_id),
        )
        .unwrap();
    let retry = store
        .set_module_schema_overlay_with_request(
            "daena.lore".into(),
            Some(empty),
            Some(&revision),
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(cleared_revision, retry);
    assert_ne!(cleared_revision, revision);

    let after_clear = store
        .preview_module_schema_overlay(
            "daena.lore",
            &package,
            &daena_plugin_api::ModuleSchemaOverlay::default(),
        )
        .unwrap();
    assert!(after_clear.ok);

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn timeline_schema_overlay_survives_directory_reopen_and_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-timeline-overlay-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let overlay = serde_json::json!({
        "version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION,
        "disabledFields": ["endsAt"],
        "customFields": [{
            "key": "importance",
            "label": "Importance",
            "type": "number",
            "entityTypes": ["event"]
        }]
    });
    store
        .set_module_schema_overlay("daena.timeline".into(), Some(overlay.clone()))
        .unwrap();
    store.flush_checkpoint("timeline-overlay-test").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    drop(store);

    let plugin_path = root.join("plugins/daena.timeline.json");
    let plugin_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&plugin_path).unwrap()).unwrap();
    assert_eq!(plugin_json["schemaOverlay"], overlay);

    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.module_schema_overlay("daena.timeline").unwrap(),
        Some(overlay)
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn file_backed_project_paths_are_rejected() {
    let path = std::env::temp_dir().join(format!("daena-legacy-{}.sqlite", Uuid::new_v4()));
    std::fs::write(&path, b"legacy database placeholder").unwrap();
    let error = match ProjectStore::open(&path) {
        Ok(_) => panic!("file-backed project paths must be rejected"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("opened from a directory"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn pre_cut_runtime_database_requires_reset() {
    let root = std::env::temp_dir().join(format!("daena-pre-cut-db-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    drop(store);

    let database = root.join(".daena/index.sqlite");
    std::fs::remove_file(&database).unwrap();
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE project_meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO project_meta(key, value) VALUES ('schema_version', '1');",
        )
        .unwrap();
    drop(connection);

    let error = match ProjectStore::open_directory(&root) {
        Ok(_) => panic!("pre-cut runtime database must be rejected"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("remove .daena"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_matches_prefixes() {
    let store = ProjectStore::in_memory().unwrap();
    store
        .create_entity(CreateEntity {
            name: "Amulet".into(),
            entity_type: Some("daena.lore:artifact".into()),
        })
        .unwrap();

    let matches = store.search("Am".into()).unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].name, "Amulet");
}

#[test]
fn document_backlinks_follow_saved_links_across_checkpoint_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-backlinks-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let create = |name: &str| {
        store
            .create_entity(CreateEntity {
                name: name.into(),
                entity_type: None,
            })
            .unwrap()
            .id
    };
    let target = create("Parent");
    let article = create("Article");
    let custom = create("Custom");
    let protocol = create("Protocol");
    let save = |id: &str, body: String| {
        store
            .save_document(SaveDocument {
                entity_id: id.to_owned(),
                body,
                format: Some("markdown".into()),
            })
            .unwrap();
    };
    save(&article, format!("[[]]({target}) and [[]]({target})"));
    save(&custom, format!("[[Alias]]({target})"));
    save(&protocol, format!("[Name](daena://entity/{target})"));
    save(&target, format!("[[]]({target})"));
    save(
        &create("Examples"),
        format!("[plain]({target}) `[[]]({target})`\n\n```\n[[x]]({target})\n```"),
    );
    let check = |store: &ProjectStore| {
        let sources = store.document_backlinks(&target).unwrap();
        assert_eq!(
            sources.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["Article", "Custom", "Protocol"]
        );
    };
    check(&store);
    store.flush_checkpoint("backlinks").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    check(&rebuilt);
    rebuilt.delete_entity(custom).unwrap();
    rebuilt
        .save_document(SaveDocument {
            entity_id: article,
            body: "No link".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let remaining = rebuilt.document_backlinks(&target).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, protocol);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn entity_query_filters_sorts_counts_and_paginates_in_storage() {
    let store = ProjectStore::in_memory().unwrap();
    let alpha = store
        .create_entity(CreateEntity {
            name: "Alpha".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: alpha.id.clone(),
            body: "Keeper of the hidden valley".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    store
        .create_entity(CreateEntity {
            name: "Beta".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .create_entity(CreateEntity {
            name: "Gamma".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();

    let first = store
        .query_entities(EntityListQuery {
            entity_types: vec!["daena.lore:person".into()],
            sort_field: Some(EntitySortField::Name),
            limit: Some(1),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(first.total, 2);
    assert_eq!(first.items.len(), 1);
    assert_eq!(first.items[0].name, "Alpha");
    assert!(first.has_more);
    assert_eq!(
        first.type_counts[0].entity_type.as_deref(),
        Some("daena.lore:person")
    );
    assert_eq!(first.type_counts[0].count, 2);

    let second = store
        .query_entities(EntityListQuery {
            entity_types: vec!["daena.lore:person".into()],
            sort_field: Some(EntitySortField::Name),
            offset: Some(1),
            limit: Some(1),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(second.items[0].name, "Gamma");
    assert!(!second.has_more);

    let searched = store
        .query_entities(EntityListQuery {
            query: Some("hidden val".into()),
            entity_types: vec!["daena.lore:person".into()],
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(searched.total, 1);
    assert_eq!(searched.items[0].id, alpha.id);

    let excluded = store
        .query_entities(EntityListQuery {
            excluded_entity_types: vec!["daena.lore:person".into()],
            limit: Some(u32::MAX),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(excluded.limit, MAX_ENTITY_QUERY_LIMIT);
    assert_eq!(excluded.items.len(), 1);
    assert_eq!(excluded.items[0].name, "Beta");

    assert_eq!(store.get_entity(&alpha.id).unwrap().unwrap().id, alpha.id);
    assert!(store.get_entity("missing").unwrap().is_none());
    assert!(matches!(
        store.query_entities(EntityListQuery {
            query: Some("x".repeat(513)),
            ..EntityListQuery::default()
        }),
        Err(CoreError::Validation(message)) if message.contains("512")
    ));
}

#[test]
fn archived_entities_can_be_listed_restored_and_purged() {
    let store = ProjectStore::in_memory().unwrap();
    let alpha = store
        .create_entity(CreateEntity {
            name: "Archived Alpha".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let beta = store
        .create_entity(CreateEntity {
            name: "Live Beta".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: alpha.id.clone(),
            body: "Hidden notes".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    store.delete_entity(alpha.id.clone()).unwrap();

    let live = store.list_entities().unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].id, beta.id);

    let archived = store
        .query_entities(EntityListQuery {
            archived: Some(true),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(archived.total, 1);
    assert_eq!(archived.items[0].id, alpha.id);
    assert!(archived.items[0].deleted);

    let searched = store
        .query_entities(EntityListQuery {
            archived: Some(true),
            query: Some("alpha".into()),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(searched.total, 1);
    assert_eq!(searched.items[0].id, alpha.id);

    assert!(store.search("Hidden notes".into()).unwrap().is_empty());

    store.restore_entity(alpha.id.clone()).unwrap();
    let restored = store.list_entities().unwrap();
    assert_eq!(restored.len(), 2);
    assert!(!store.get_entity(&alpha.id).unwrap().unwrap().deleted);
    assert!(!store.search("Hidden notes".into()).unwrap().is_empty());

    store.delete_entity(alpha.id.clone()).unwrap();
    assert!(matches!(
        store.restore_entity(beta.id.clone()),
        Err(CoreError::NotFound(_))
    ));
    assert!(matches!(
        store.purge_entity(beta.id.clone()),
        Err(CoreError::Validation(message)) if message.contains("archived")
    ));

    store.purge_entity(alpha.id.clone()).unwrap();
    assert!(store.get_entity(&alpha.id).unwrap().is_none());
    let archived_after = store
        .query_entities(EntityListQuery {
            archived: Some(true),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(archived_after.total, 0);
}

#[test]
fn purge_removes_relationships_to_archived_entity() {
    let store = ProjectStore::in_memory().unwrap();
    let source = store
        .create_entity(CreateEntity {
            name: "Source".into(),
            entity_type: None,
        })
        .unwrap();
    let target = store
        .create_entity(CreateEntity {
            name: "Target".into(),
            entity_type: None,
        })
        .unwrap();
    let relationship = store
        .create_relationship(RelationshipInput {
            source_id: source.id.clone(),
            target_id: target.id.clone(),
            relationship_type: "points_to".into(),
            metadata: None,
        })
        .unwrap();
    store.delete_entity(target.id.clone()).unwrap();
    assert!(store
        .create_relationship(RelationshipInput {
            source_id: source.id.clone(),
            target_id: target.id.clone(),
            relationship_type: "points_to".into(),
            metadata: None,
        })
        .is_err());
    store.purge_entity(target.id.clone()).unwrap();
    let relationships = store.list_relationships(source.id).unwrap();
    assert!(relationships
        .iter()
        .all(|entry| entry.id != relationship.id));
}

#[test]
fn purge_removes_portable_entity_folder_after_checkpoint() {
    let root = std::env::temp_dir().join(format!("daena-purge-export-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "To Purge".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "Temporary".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&entity.id, "purge.txt", "text/plain"),
            b"temporary".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("before archive").unwrap();
    assert!(root.join(&asset.path).is_file());
    store.delete_entity(entity.id.clone()).unwrap();
    store.flush_checkpoint("after archive").unwrap();
    let entity_dir = root.join(format!("entities/{}", entity.id));
    assert!(entity_dir.join("entity.json").is_file());

    store.purge_entity(entity.id.clone()).unwrap();
    store.flush_checkpoint("after purge").unwrap();
    assert!(!entity_dir.exists());
    assert!(!root.join(&asset.path).exists());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn archived_entity_query_paginates() {
    let store = ProjectStore::in_memory().unwrap();
    for index in 0..3 {
        let entity = store
            .create_entity(CreateEntity {
                name: format!("Archived {index}"),
                entity_type: Some("daena.lore:person".into()),
            })
            .unwrap();
        store.delete_entity(entity.id).unwrap();
    }

    let first = store
        .query_entities(EntityListQuery {
            archived: Some(true),
            sort_field: Some(EntitySortField::Name),
            sort_direction: Some(EntitySortDirection::Asc),
            limit: Some(2),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(first.total, 3);
    assert_eq!(first.items.len(), 2);
    assert!(first.has_more);

    let second = store
        .query_entities(EntityListQuery {
            archived: Some(true),
            sort_field: Some(EntitySortField::Name),
            sort_direction: Some(EntitySortDirection::Asc),
            offset: Some(2),
            limit: Some(2),
            ..EntityListQuery::default()
        })
        .unwrap();
    assert_eq!(second.total, 3);
    assert_eq!(second.items.len(), 1);
    assert!(!second.has_more);
}

#[test]
fn purge_refreshes_entities_with_locations_on_purged_map() {
    let store = ProjectStore::in_memory().unwrap();
    let map = store
        .accept_vector_map(
            "Regional map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Old Harbor".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let location_id = Uuid::new_v4().to_string();
    store
        .set_field(FieldValue {
            entity_id: place.id.clone(),
            namespace: crate::maps::MAP_NAMESPACE.into(),
            key: "locations".into(),
            value: serde_json::json!({
                "schemaVersion": 1,
                "locations": [{
                    "id": location_id,
                    "mapEntityId": map.id,
                    "role": "origin",
                    "label": "Old Harbor",
                    "anchor": {"kind": "point", "point": [0.5, 0.5]},
                    "validity": {"from": null, "to": null}
                }]
            }),
            revision: String::new(),
        })
        .unwrap();

    assert_eq!(
        store
            .map_locations_for_entity(place.id.clone())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store.map_location_projection(map.id.clone()).unwrap().len(),
        1
    );

    store.delete_entity(map.id.clone()).unwrap();
    store.purge_entity(map.id.clone()).unwrap();

    assert!(store.get_entity(&map.id).unwrap().is_none());
    assert_eq!(
        store
            .map_locations_for_entity(place.id.clone())
            .unwrap()
            .len(),
        1,
        "location owners should be refreshed after purging a referenced map"
    );
}

#[test]
fn entity_ids_with_field_value_finds_live_flood_materialization_keys() {
    let store = ProjectStore::in_memory().unwrap();
    let key = "flood:map-a:world-1:1:12:-8000";
    let live = store
        .create_entry(CreateEntry {
            name: "Flood".into(),
            entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
            document: None,
            fields: vec![CreateEntryField {
                namespace: crate::maps::PHYSICAL_EVENT_NAMESPACE.into(),
                key: "materializationKey".into(),
                value: serde_json::json!(key),
            }],
            relationships: vec![],
        })
        .unwrap();
    let other = store
        .create_entry(CreateEntry {
            name: "Other flood".into(),
            entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
            document: None,
            fields: vec![CreateEntryField {
                namespace: crate::maps::PHYSICAL_EVENT_NAMESPACE.into(),
                key: "materializationKey".into(),
                value: serde_json::json!("flood:map-a:world-1:1:12:8000"),
            }],
            relationships: vec![],
        })
        .unwrap();
    store.delete_entity(other.id.clone()).unwrap();
    let ids = store
        .entity_ids_with_field_value(
            crate::maps::PHYSICAL_EVENT_NAMESPACE,
            "materializationKey",
            &serde_json::json!(key),
        )
        .unwrap();
    assert_eq!(ids, vec![live.id]);
    assert!(store
        .entity_ids_with_field_value(
            crate::maps::PHYSICAL_EVENT_NAMESPACE,
            "materializationKey",
            &serde_json::json!("flood:map-a:world-1:1:12:8000"),
        )
        .unwrap()
        .is_empty());
}

#[test]
fn create_entry_writes_template_content_atomically() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entry(CreateEntry {
            name: "The Ash Court".into(),
            entity_type: Some("daena.lore:faction".into()),
            document: Some(CreateEntryDocument {
                body: "A quiet power.".into(),
                format: Some("plain-text".into()),
            }),
            fields: vec![CreateEntryField {
                namespace: "lore".into(),
                key: "summary".into(),
                value: serde_json::json!("A quiet power."),
            }],
            relationships: vec![],
        })
        .unwrap();
    assert_eq!(
        store.list_documents(entity.id.clone()).unwrap()[0].body,
        "A quiet power."
    );
    assert_eq!(store.list_fields(entity.id).unwrap()[0].key, "summary");

    let result = store.create_entry(CreateEntry {
        name: "Should roll back".into(),
        entity_type: Some("daena.lore:place".into()),
        document: Some(CreateEntryDocument {
            body: "Not persisted".into(),
            format: None,
        }),
        fields: vec![
            CreateEntryField {
                namespace: "lore".into(),
                key: "summary".into(),
                value: serde_json::json!("first"),
            },
            CreateEntryField {
                namespace: "lore".into(),
                key: "summary".into(),
                value: serde_json::json!("duplicate"),
            },
        ],
        relationships: vec![],
    });
    assert!(result.is_err());
    assert_eq!(store.list_entities().unwrap().len(), 1);
}

#[test]
fn create_entry_writes_multiple_relationships_atomically() {
    let store = ProjectStore::in_memory().unwrap();
    let first_leader = store
        .create_entity(CreateEntity {
            name: "First leader".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let second_leader = store
        .create_entity(CreateEntity {
            name: "Second leader".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let faction = store
        .create_entry(CreateEntry {
            name: "The Twin Council".into(),
            entity_type: Some("daena.lore:faction".into()),
            document: None,
            fields: vec![],
            relationships: vec![CreateEntryRelationship {
                relationship_type: "led_by".into(),
                target_ids: vec![first_leader.id.clone(), second_leader.id.clone()],
            }],
        })
        .unwrap();
    assert_eq!(
        store.list_relationships(faction.id.clone()).unwrap().len(),
        2
    );

    let relationship = store.list_relationships(faction.id).unwrap().remove(0);
    store.delete_relationship(relationship.id).unwrap();
    let remaining_relationships = store.list_relationships(first_leader.id).unwrap().len()
        + store.list_relationships(second_leader.id).unwrap().len();
    assert_eq!(remaining_relationships, 1);

    let result = store.create_entry(CreateEntry {
        name: "Should roll back".into(),
        entity_type: Some("daena.lore:faction".into()),
        document: None,
        fields: vec![],
        relationships: vec![CreateEntryRelationship {
            relationship_type: "led_by".into(),
            target_ids: vec!["missing".into()],
        }],
    });
    assert!(result.is_err());
    assert_eq!(store.list_entities().unwrap().len(), 3);
}

#[test]
fn export_round_trip_preserves_entities_and_documents() {
    let source = ProjectStore::in_memory().unwrap();
    let entity = source
        .create_entity(CreateEntity {
            name: "Ash Court".into(),
            entity_type: Some("daena.lore:faction".into()),
        })
        .unwrap();
    source
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "A quiet power.".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let target = ProjectStore::in_memory().unwrap();
    let imported = target
        .import_json_with_mode_and_sync_with_request(
            &source.export_json().unwrap(),
            false,
            true,
            None,
        )
        .unwrap();
    assert_eq!(imported, 1);
    assert_eq!(target.list_entities().unwrap()[0].name, "Ash Court");
    assert_eq!(
        target.list_documents(entity.id).unwrap()[0].body,
        "A quiet power."
    );
}

#[test]
fn importing_the_same_snapshot_twice_preserves_children() {
    let source = ProjectStore::in_memory().unwrap();
    let entity = source
        .create_entity(CreateEntity {
            name: "Repeated import".into(),
            entity_type: None,
        })
        .unwrap();
    source
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "Content".into(),
            format: Some("plain-text".into()),
        })
        .unwrap();
    let payload = source.export_json().unwrap();
    let target = ProjectStore::in_memory().unwrap();
    target
        .import_json_with_mode_and_sync_with_request(&payload, false, true, None)
        .unwrap();
    target
        .import_json_with_mode_and_sync_with_request(&payload, false, true, None)
        .unwrap();
    assert_eq!(target.list_entities().unwrap().len(), 1);
    assert_eq!(target.list_documents(entity.id).unwrap().len(), 1);
}

#[test]
fn updates_canonical_document_and_preserves_namespaced_fields() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Harbor".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "First".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "Second".into(),
            format: Some("plain-text".into()),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            key: "summary".into(),
            value: serde_json::json!("A port"),
            revision: String::new(),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: entity.id.clone(),
            namespace: "timeline".into(),
            key: "startsAt".into(),
            value: serde_json::json!("0010-01-01"),
            revision: String::new(),
        })
        .unwrap();
    assert_eq!(store.list_documents(entity.id.clone()).unwrap().len(), 1);
    assert_eq!(
        store.list_documents(entity.id.clone()).unwrap()[0].body,
        "Second"
    );
    assert_eq!(store.list_fields(entity.id).unwrap().len(), 2);
}

#[test]
fn saving_identical_document_content_preserves_revision() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Stable revision".into(),
            entity_type: Some("daena.writing:manuscript".into()),
        })
        .unwrap();
    let document = SaveDocument {
        entity_id: entity.id.clone(),
        body: "The same content.".into(),
        format: Some("markdown".into()),
    };

    store.save_document(document.clone()).unwrap();
    let first_revision = store.list_documents(entity.id.clone()).unwrap()[0]
        .revision
        .clone();
    store.save_document(document).unwrap();
    let second_revision = store.list_documents(entity.id).unwrap()[0].revision.clone();

    assert_eq!(first_revision, second_revision);
}

#[test]
fn save_entry_checks_first_writes_and_replays_the_committed_revisions() {
    let root = std::env::temp_dir().join(format!("daena-save-entry-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let id = store
        .create_entity(CreateEntity {
            name: "Draft".into(),
            entity_type: None,
        })
        .unwrap()
        .id;
    let input = SaveEntry {
        document: SaveDocument {
            entity_id: id.clone(),
            body: "First".into(),
            format: Some("markdown".into()),
        },
        fields: vec![FieldValue {
            entity_id: id.clone(),
            namespace: "lore".into(),
            key: "summary".into(),
            value: serde_json::json!("first field"),
            revision: String::new(),
        }],
    };
    let request = Uuid::new_v4().to_string();
    let first = store
        .save_entry_with_options(input.clone(), Some(""), Some(&request))
        .unwrap();
    assert_eq!(
        first.document_revision,
        store.list_documents(id.clone()).unwrap()[0].revision
    );
    assert_eq!(
        first.field_revisions[0],
        store.list_fields(id.clone()).unwrap()[0].revision
    );
    assert!(matches!(
        store.save_document_with_options(input.document.clone(), Some(""), None),
        Err(CoreError::Conflict(_))
    ));
    let mut next = input.clone();
    next.document.body = "Second".into();
    assert!(matches!(
        store.save_entry_with_options(next.clone(), Some(&first.document_revision), None),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(store.list_documents(id.clone()).unwrap()[0].body, "First");
    next.fields[0].revision = first.field_revisions[0].clone();
    next.fields[0].value = serde_json::json!("second field");
    store
        .save_entry_with_options(next.clone(), Some(&first.document_revision), None)
        .unwrap();
    store.flush_checkpoint("save and reopen").unwrap();
    drop(store);
    let store = ProjectStore::open_directory(&root).unwrap();
    let generation = store.content_generation().unwrap();
    let receipt = store.entry_save_receipt(&request).unwrap().unwrap();
    assert_eq!(receipt.document_revision, first.document_revision);
    assert_eq!(receipt.field_revisions, first.field_revisions);
    assert!(store
        .entry_save_receipt(&Uuid::new_v4().to_string())
        .unwrap()
        .is_none());
    let replay = store
        .save_entry_with_options(input.clone(), Some(""), Some(&request))
        .unwrap();
    assert_eq!(replay.document_revision, first.document_revision);
    assert_eq!(replay.field_revisions, first.field_revisions);
    for (payload, expected) in [(next, ""), (input, first.document_revision.as_str())] {
        assert!(matches!(
            store.save_entry_with_options(payload, Some(expected), Some(&request)),
            Err(CoreError::Conflict(_))
        ));
    }
    assert_eq!(store.content_generation().unwrap(), generation);
    assert_eq!(store.list_documents(id.clone()).unwrap()[0].body, "Second");
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.list_documents(id.clone()).unwrap()[0].body,
        "Second\n"
    );
    assert_eq!(rebuilt.list_fields(id).unwrap()[0].value, "second field");
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn empty_document_revision_allows_first_document_save() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "First document".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();

    store
        .save_document_with_options(
            SaveDocument {
                entity_id: entity.id.clone(),
                body: "Initial notes".into(),
                format: Some("markdown".into()),
            },
            Some(""),
            None,
        )
        .unwrap();

    assert_eq!(
        store.list_documents(entity.id).unwrap()[0].body,
        "Initial notes"
    );
}

#[test]
fn opening_and_updating_rebuilds_search_for_documents_and_fields() {
    let path = std::env::temp_dir().join(format!("daena-search-test-{}", Uuid::new_v4()));
    {
        let store = ProjectStore::open_directory(&path).unwrap();
        let entity = store
            .create_entity(CreateEntity {
                name: "Search target".into(),
                entity_type: Some("daena.lore:place".into()),
            })
            .unwrap();
        store
            .save_document(SaveDocument {
                entity_id: entity.id.clone(),
                body: "old prose".into(),
                format: Some("markdown".into()),
            })
            .unwrap();
        store
            .set_field(FieldValue {
                entity_id: entity.id,
                namespace: "lore".into(),
                key: "summary".into(),
                value: serde_json::json!("old field"),
                revision: String::new(),
            })
            .unwrap();
        store
            .connection
            .execute("DELETE FROM world_search", [])
            .unwrap();
    }

    let store = ProjectStore::open_directory(&path).unwrap();
    let entity = store.search("old prose".into()).unwrap();
    assert_eq!(entity.len(), 1);
    let field_match = store.search("old field".into()).unwrap();
    assert_eq!(field_match.len(), 1);

    let entity_id = entity[0].id.clone();
    store
        .save_document(SaveDocument {
            entity_id: entity_id.clone(),
            body: "new prose".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    assert!(store.search("old prose".into()).unwrap().is_empty());
    assert_eq!(store.search("new prose".into()).unwrap().len(), 1);

    store
        .set_field(FieldValue {
            entity_id,
            namespace: "lore".into(),
            key: "summary".into(),
            value: serde_json::json!("new field"),
            revision: String::new(),
        })
        .unwrap();
    assert!(store.search("old field".into()).unwrap().is_empty());
    assert_eq!(store.search("new field".into()).unwrap().len(), 1);

    drop(store);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn valid_runtime_open_skips_full_portable_scan() {
    let root = std::env::temp_dir().join(format!("daena-fast-open-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Fast open owner".into(),
            entity_type: None,
        })
        .unwrap();
    store.flush_checkpoint("test export").unwrap();
    drop(store);

    std::fs::write(
        root.join("entities").join(entity.id).join("entity.json"),
        "{not valid json",
    )
    .unwrap();
    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(reopened.list_entities().unwrap().len(), 1);
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn passage_search_preserves_ranked_source_identity() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Passage target".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "The silver harbor keeps the oldest bell.".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let passages = store.search_passages("silver harbor".into(), 8).unwrap();
    assert_eq!(passages.len(), 1);
    assert_eq!(passages[0].entity_id, entity.id);
    assert!(passages[0].source_path.ends_with("/document.md"));
    assert!(passages[0].content.contains("oldest bell"));
    assert!(passages[0].lexical_rank.is_finite());
}

#[test]
fn typed_fields_round_trip_as_json_values() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Typed fields".into(),
            entity_type: None,
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: entity.id.clone(),
            namespace: "test".into(),
            key: "count".into(),
            value: serde_json::json!(42),
            revision: String::new(),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: entity.id.clone(),
            namespace: "test".into(),
            key: "published".into(),
            value: serde_json::json!(true),
            revision: String::new(),
        })
        .unwrap();
    let fields = store.list_fields(entity.id).unwrap();
    assert!(fields
        .iter()
        .any(|field| field.value == serde_json::json!(42)));
    assert!(fields
        .iter()
        .any(|field| field.value == serde_json::json!(true)));
}

#[test]
fn save_entry_rejects_invalid_fields_before_writing_document() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Atomic entry".into(),
            entity_type: None,
        })
        .unwrap();
    let result = store.save_entry(SaveEntry {
        document: SaveDocument {
            entity_id: entity.id.clone(),
            body: "Should not persist".into(),
            format: Some("plain-text".into()),
        },
        fields: vec![FieldValue {
            entity_id: "different-entity".into(),
            namespace: "test".into(),
            key: "value".into(),
            value: serde_json::json!("invalid"),
            revision: String::new(),
        }],
    });
    assert!(result.is_err());
    assert!(store.list_documents(entity.id).unwrap().is_empty());
}

#[test]
fn rename_updates_search_and_relationships_require_live_entities() {
    let store = ProjectStore::in_memory().unwrap();
    let source = store
        .create_entity(CreateEntity {
            name: "Old Name".into(),
            entity_type: None,
        })
        .unwrap();
    let target = store
        .create_entity(CreateEntity {
            name: "Target".into(),
            entity_type: None,
        })
        .unwrap();
    store
        .update_entity(source.id.clone(), Some("New Name".into()), None)
        .unwrap();
    assert!(store.search("Old Name".into()).unwrap().is_empty());
    assert_eq!(store.search("New Name".into()).unwrap()[0].id, source.id);
    store.delete_entity(target.id.clone()).unwrap();
    assert!(store
        .create_relationship(RelationshipInput {
            source_id: source.id,
            target_id: target.id,
            relationship_type: "points_to".into(),
            metadata: None
        })
        .is_err());
}

#[test]
fn assets_and_module_state_survive_export_import() {
    let source = ProjectStore::in_memory().unwrap();
    let entity = source
        .create_entity(CreateEntity {
            name: "Map Room".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let asset = source
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            filename: "map.png".into(),
            content_hash: "abc123".into(),
            size: 42,
            mime_type: "image/png".into(),
            path: "map.png".into(),
            provenance: None,
        })
        .unwrap();
    source
        .set_module_enabled("daena.lore".into(), false)
        .unwrap();
    source
        .set_module_package_version("daena.lore", Some("1.2.0"))
        .unwrap();
    let target = ProjectStore::in_memory().unwrap();
    target
        .import_json_with_mode_and_sync_with_request(
            &source.export_json().unwrap(),
            false,
            true,
            None,
        )
        .unwrap();
    assert_eq!(target.list_assets(entity.id).unwrap()[0].id, asset.id);
    assert!(!target.is_module_enabled("daena.lore").unwrap());
    assert_eq!(
        target
            .module_package_version("daena.lore")
            .unwrap()
            .as_deref(),
        Some("1.2.0")
    );
}

#[test]
fn seed_example_is_repeatable_after_modules_are_initialized() {
    let mut store = ProjectStore::in_memory().unwrap();
    store.set_module_enabled("daena.lore".into(), true).unwrap();
    store
        .set_module_enabled("daena.timeline".into(), true)
        .unwrap();
    let record_owner = store
        .create_entity(CreateEntity {
            name: "Record owner before seed".into(),
            entity_type: Some("daena.language:language".into()),
        })
        .unwrap();
    store
        .create_module_record(
            "daena.language",
            "lexemes",
            &record_owner.id,
            serde_json::json!({"lemma": "seed"}),
            None,
        )
        .unwrap();

    assert_eq!(store.seed_example().unwrap(), 25);
    assert_eq!(store.seed_example().unwrap(), 25);
    let entities = store.list_entities().unwrap();
    assert_eq!(entities.len(), 25);
    assert_eq!(
        entities
            .iter()
            .map(|entity| store.list_relationships(entity.id.clone()).unwrap().len())
            .sum::<usize>(),
        38
    );
    assert_eq!(store.search("Highland Culture".into()).unwrap().len(), 1);
    assert_eq!(
        entities
            .iter()
            .filter(|entity| entity.name == "Frostgate Pass")
            .count(),
        1
    );
    assert_eq!(
        entities
            .iter()
            .filter(|entity| entity.entity_type.as_deref() == Some(crate::maps::MAP_ENTITY_TYPE))
            .count(),
        0
    );
}

#[test]
fn example_copy_is_distinct_recoverable_and_never_replaces_a_project() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let create = |path: &std::path::Path| {
        ProjectStore::create_example_copy(
            path,
            crate::RecordScopes::default(),
            &[("daena.maps", true)],
        )
    };
    let path = create(first.path()).unwrap();
    let project = ProjectStore::open_directory(&path).unwrap();
    let original = project.list_entities().unwrap();
    assert_eq!(original.len(), 25);
    assert_eq!(project.info().unwrap().name, "Eldermere");
    let metadata = std::fs::read(path.join("project.json")).unwrap();
    assert!(create(first.path()).is_err());
    assert!(create(&path.join(".daena")).is_err());
    assert!(!path.join(".daena/Eldermere").exists());
    assert_eq!(std::fs::read(path.join("project.json")).unwrap(), metadata);
    let other = ProjectStore::open_directory(create(second.path()).unwrap()).unwrap();
    assert!(other
        .list_entities()
        .unwrap()
        .iter()
        .all(|entry| original.iter().all(|old| old.id != entry.id)));
    drop(project);
    std::fs::remove_dir_all(path.join(".daena")).unwrap();
    let restored = ProjectStore::open_directory(path).unwrap();
    assert_eq!(restored.list_entities().unwrap().len(), original.len());
    assert!(restored.get_entity(&original[0].id).unwrap().is_some());
}

#[test]
fn example_copy_preserves_occupied_and_invalid_destinations() {
    let parent = tempfile::tempdir().unwrap();
    let file = parent.path().join("Eldermere");
    std::fs::write(&file, "existing work").unwrap();
    for path in [parent.path(), file.as_path()] {
        assert!(ProjectStore::create_example_copy(path, Default::default(), &[]).is_err());
    }
    assert_eq!(std::fs::read_to_string(file).unwrap(), "existing work");
    assert_eq!(std::fs::read_dir(parent.path()).unwrap().count(), 1);
}

#[test]
fn seed_example_survives_reopen() {
    let root = std::env::temp_dir().join(format!("daena-seed-example-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();

    assert_eq!(store.seed_example().unwrap(), 25);
    let entities = store.list_entities().unwrap();
    assert_eq!(entities.len(), 25);
    assert_eq!(
        entities
            .iter()
            .filter(|entity| entity.entity_type.as_deref() == Some(crate::maps::MAP_ENTITY_TYPE))
            .count(),
        0
    );

    drop(store);
    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(reopened.list_entities().unwrap().len(), 25);
    assert_eq!(
        reopened
            .list_entities()
            .unwrap()
            .iter()
            .filter(|entity| entity.entity_type.as_deref() == Some(crate::maps::MAP_ENTITY_TYPE))
            .count(),
        0
    );
    drop(reopened);

    let mut again = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(again.seed_example().unwrap(), 25);
    assert_eq!(again.list_entities().unwrap().len(), 25);
    drop(again);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn markdown_export_uses_flat_named_files_and_relative_relationship_links() {
    let root = std::env::temp_dir().join(format!("daena-markdown-export-{}", Uuid::new_v4()));
    let destination =
        std::env::temp_dir().join(format!("daena-markdown-destination-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    store.seed_example().unwrap();

    let eldermere = store
        .list_entities()
        .unwrap()
        .into_iter()
        .find(|entity| entity.name == "Eldermere")
        .unwrap();
    let lord_ashford = store
        .list_entities()
        .unwrap()
        .into_iter()
        .find(|entity| entity.name == "Lord Ashford")
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: eldermere.id.clone(),
            body: format!(
                "The court follows [[Lord Ashford]]({}). The record also names [Lord Ashford](daena://entity/{}).",
                lord_ashford.id, lord_ashford.id
            ),
            format: Some("markdown".into()),
        })
        .unwrap();

    let export = store.export_markdown_to(&destination).unwrap();
    let export = Path::new(&export);
    let eldermere_markdown = std::fs::read_to_string(export.join("Eldermere.md")).unwrap();
    assert!(eldermere_markdown.contains("[Lord Ashford](Lord%20Ashford.md)"));
    assert!(eldermere_markdown.contains("## Relationships"));
    assert!(!eldermere_markdown.contains("[[Lord Ashford]]"));
    assert!(export.join("Lord Ashford.md").is_file());
    assert!(!export.join("entities").exists());

    drop(store);
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::remove_dir_all(&destination).unwrap();
}

#[test]
fn markdown_export_prefixes_colliding_entity_names() {
    let destination =
        std::env::temp_dir().join(format!("daena-markdown-collision-{}", Uuid::new_v4()));
    let store = ProjectStore::in_memory().unwrap();
    let first = store
        .create_entity(CreateEntity {
            name: "Twin".into(),
            entity_type: None,
        })
        .unwrap();
    let second = store
        .create_entity(CreateEntity {
            name: "Twin".into(),
            entity_type: None,
        })
        .unwrap();

    let export = store.export_markdown_to(&destination).unwrap();
    let export = Path::new(&export);
    assert!(export.join(format!("Twin-{}.md", &first.id[..8])).is_file());
    assert!(export
        .join(format!("Twin-{}.md", &second.id[..8]))
        .is_file());
    std::fs::remove_dir_all(&destination).unwrap();
}

#[test]
fn wiki_page_export_is_manifest_aware_standalone_and_safe() {
    let destination =
        std::env::temp_dir().join(format!("daena-wiki-page-export-{}", Uuid::new_v4()));
    let store = ProjectStore::in_memory().unwrap();
    let person = store
        .create_entity(CreateEntity {
            name: "Ada / Archivist".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let place = store
        .create_entity(CreateEntity {
            name: "The Glass Library".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: person.id.clone(),
            body: format!(
                "## Early life\n\nVisited [[The Glass Library]]({0}). The library is [[]]({0}). See [[our port]]({0}).\n\n<script>alert('no')</script>",
                place.id
            ),
            format: Some("markdown".into()),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: person.id.clone(),
            namespace: "lore".into(),
            key: "occupation".into(),
            value: serde_json::json!("Royal archivist"),
            revision: String::new(),
        })
        .unwrap();
    store
        .create_relationship(RelationshipInput {
            source_id: person.id.clone(),
            target_id: place.id.clone(),
            relationship_type: "originates_from".into(),
            metadata: Some(serde_json::json!({"note":"Western port"}).to_string()),
        })
        .unwrap();
    let manifest: daena_plugin_api::PluginManifest = daena_plugin_api::parse_manifest(
        include_str!("../../../../packages/modules/lore/manifest.json"),
    )
    .unwrap();

    let markdown_path = store
        .export_wiki_page_to(
            &person.id,
            &destination,
            WikiPageExportFormat::Markdown,
            &manifest,
        )
        .unwrap();
    let markdown = std::fs::read_to_string(markdown_path).unwrap();
    assert!(markdown.contains("# Ada / Archivist"));
    assert!(markdown.contains("| Occupation | Royal archivist |"));
    assert!(
        markdown
            .contains("Visited The Glass Library. The library is The Glass Library. See our port."),
        "{markdown}"
    );
    assert!(markdown.contains("Note: Western port"));
    assert!(markdown.contains("**Origin:** The Glass Library"));
    assert!(!markdown.contains("[[The Glass Library]]"));

    let html_path = store
        .export_wiki_page_to(
            &person.id,
            &destination,
            WikiPageExportFormat::Html,
            &manifest,
        )
        .unwrap();
    let html = std::fs::read_to_string(html_path).unwrap();
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("<h2>Early life</h2>"));
    assert!(html.contains("The library is The Glass Library. See our port."));
    assert!(html.contains("Note: Western port"));
    for format in [WikiPageExportFormat::Markdown, WikiPageExportFormat::Html] {
        let incoming = std::fs::read_to_string(
            store
                .export_wiki_page_to(&place.id, &destination, format, &manifest)
                .unwrap(),
        )
        .unwrap();
        assert!(incoming.contains("Note: Western port"));
    }
    store
        .update_entity(place.id.clone(), Some("Bayport".into()), None)
        .unwrap();
    let search = |query: &str| {
        store
            .query_entities(EntityListQuery {
                wiki: true,
                entity_types: vec!["daena.lore:person".into(), "daena.lore:place".into()],
                query: Some(query.into()),
                ..Default::default()
            })
            .unwrap()
            .items
    };
    assert_eq!(search("Bayport").len(), 2);
    assert!(search(&place.id[..8]).is_empty());
    assert_eq!(search("our port")[0].id, person.id);
    store.rebuild_search().unwrap();
    assert_eq!(search("Bayport").len(), 2);
    store.delete_entity(place.id.clone()).unwrap();
    let archived = std::fs::read_to_string(
        store
            .export_wiki_page_to(
                &person.id,
                &destination,
                WikiPageExportFormat::Markdown,
                &manifest,
            )
            .unwrap(),
    )
    .unwrap();
    assert!(
        archived.contains("The library is Bayport (archived)"),
        "{archived}"
    );
    assert!(archived.contains("**Origin:** Bayport (archived)"));
    assert!(!archived.contains(&place.id));
    assert!(html.contains("&lt;script&gt;alert(&#39;no&#39;)&lt;/script&gt;"));
    assert!(!html.contains("<script>"));
    assert!(!html.contains("https://"));

    std::fs::remove_dir_all(&destination).unwrap();
}

#[test]
fn wiki_labels_connection_details_and_custom_month_survive_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-wiki-rebuild-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let create = |name: &str, kind: &str| {
        store
            .create_entity(CreateEntity {
                name: name.into(),
                entity_type: Some(kind.into()),
            })
            .unwrap()
    };
    let person = create("Nora", "daena.lore:person");
    let lamp = create("Lantern", "daena.lore:artifact");
    let calendar = create("Lunar", "daena.timeline:calendar");
    let event = create("Dawn", "daena.timeline:event");
    let month = serde_json::json!({"calendar":calendar.id,"year":2012,"month":12,"anchorDay":16,"precision":"month","era":"CE"});
    assert!(is_calendar_date_object(&month));
    store
        .set_field(FieldValue {
            entity_id: event.id.clone(),
            namespace: "timeline".into(),
            key: "startsAt".into(),
            value: month.clone(),
            revision: String::new(),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: lamp.id.clone(),
            body: format!("Made by [[]]({}).", person.id),
            format: Some("markdown".into()),
        })
        .unwrap();
    for (kind, metadata) in [
        (
            "created_by",
            serde_json::json!({"commissioned":true,"role":"forger","date":{"calendar":"gregorian","year":1190,"precision":"year"}}),
        ),
        (
            "owned_by",
            serde_json::json!({"start":"1200","end":"1250","manner":"gifted","condition":"worn"}),
        ),
    ] {
        store
            .create_relationship(RelationshipInput {
                source_id: lamp.id.clone(),
                target_id: person.id.clone(),
                relationship_type: kind.into(),
                metadata: Some(metadata.to_string()),
            })
            .unwrap();
    }
    store
        .update_entity(person.id.clone(), Some("Elin".into()), None)
        .unwrap();
    store.flush_checkpoint("wiki-rebuild").unwrap();
    drop(store);
    let check = |store: &ProjectStore| {
        let fields = store.list_fields(event.id.clone()).unwrap();
        assert_eq!(
            fields
                .iter()
                .find(|field| field.key == "startsAt")
                .unwrap()
                .value,
            month
        );
        assert_eq!(
            store
                .query_entities(EntityListQuery {
                    wiki: true,
                    query: Some("Elin".into()),
                    ..Default::default()
                })
                .unwrap()
                .total,
            2
        );
    };
    let reopened = ProjectStore::open_directory(&root).unwrap();
    check(&reopened);
    drop(reopened);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    check(&rebuilt);
    let manifest = daena_plugin_api::parse_manifest(include_str!(
        "../../../../packages/modules/lore/manifest.json"
    ))
    .unwrap();
    for id in [&person.id, &lamp.id] {
        for format in [WikiPageExportFormat::Markdown, WikiPageExportFormat::Html] {
            let path = rebuilt
                .export_wiki_page_to(id, root.join("exports"), format, &manifest)
                .unwrap();
            let text = std::fs::read_to_string(path).unwrap();
            for detail in [
                "Role: forger",
                "Commissioned: Yes",
                "Date: 1190",
                "Starts: 1200",
                "Ends: 1250",
                "Manner: gifted",
                "Condition: worn",
            ] {
                assert!(text.contains(detail), "missing {detail} in {text}");
            }
            if id == &lamp.id {
                assert!(text.contains("Made by Elin."));
            }
        }
    }
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn restore_replaces_records_missing_from_the_backup() {
    let source = ProjectStore::in_memory().unwrap();
    source
        .create_entity(CreateEntity {
            name: "From backup".into(),
            entity_type: None,
        })
        .unwrap();
    let path = std::env::temp_dir().join(format!("daena-restore-test-{}.json", Uuid::new_v4()));
    std::fs::write(&path, source.export_json().unwrap()).unwrap();

    let mut target = ProjectStore::in_memory().unwrap();
    target
        .create_entity(CreateEntity {
            name: "Stale record".into(),
            entity_type: None,
        })
        .unwrap();
    target.restore(path.to_string_lossy().into_owned()).unwrap();

    assert_eq!(target.list_entities().unwrap().len(), 1);
    assert_eq!(target.list_entities().unwrap()[0].name, "From backup");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn applying_migration_creates_backup_and_records_version() {
    let mut store = ProjectStore::in_memory().unwrap();
    let migration = crate::migrations::Migration {
        id: "timeline-v1".into(),
        module_id: "daena.timeline".into(),
        from: 0,
        to: 1,
        operations: vec![crate::migrations::Operation::CreateNamespace {
            namespace: "timeline".into(),
        }],
        recovery: "backup".into(),
        package_digest: "sha256:test-package".into(),
    };
    store.apply_migration(&migration).unwrap();
    assert_eq!(store.get_module_version("daena.timeline").unwrap(), 1);
    let snapshot: serde_json::Value = serde_json::from_str(&store.export_json().unwrap()).unwrap();
    let history = &snapshot["migration_history"][0];
    assert_eq!(history["package_digest"], "sha256:test-package");
    assert!(history["applied_at"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
}

#[test]
fn plugin_backup_copy_restores_pre_migration_and_deleted_content_after_move() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let plugin = "org.example.tracker";
    let migration = crate::migrations::Migration {
        id: "tracker-v1".into(),
        module_id: plugin.into(),
        from: 0,
        to: 1,
        operations: vec![crate::migrations::Operation::CreateNamespace {
            namespace: "tracker".into(),
        }],
        recovery: "backup".into(),
        package_digest: String::new(),
    };
    store.set_module_enabled(plugin.into(), true).unwrap();
    store
        .set_module_package_version(plugin, Some("1.0.0"))
        .unwrap();
    let issue = store
        .create_project_module_record(
            plugin,
            "issues",
            None,
            serde_json::json!({"note":"Bridge"}),
            None,
        )
        .unwrap();
    let before = store
        .create_plugin_backup(plugin, Some("1.0.0"), Some("2.0.0"), 0)
        .unwrap();
    store.apply_migration(&migration).unwrap();
    store
        .set_module_package_version(plugin, Some("2.0.0"))
        .unwrap();
    let mut input = upload_input(&id, "bridge.txt", "text/plain");
    input.namespace = "tracker".into();
    let asset = store
        .register_asset_bytes_with_options(input, b"Bridge".to_vec(), None, None)
        .unwrap();
    store.set_module_enabled(plugin.into(), false).unwrap();
    let request = Uuid::new_v4().to_string();
    let deleted = store
        .delete_plugin_data_with_request(plugin, plugin, Some(&request))
        .unwrap();
    assert_eq!(
        store
            .delete_plugin_data_with_request(plugin, plugin, Some(&request))
            .unwrap(),
        deleted
    );
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Later work".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("after deletion").unwrap();
    drop(store);
    let moved = root.with_extension("moved");
    std::fs::rename(root, &moved).unwrap();
    let store = ProjectStore::open_directory(&moved).unwrap();
    let backups = store.plugin_backups().unwrap();
    assert_eq!(backups.len(), 2);
    assert_eq!(backups[1].id, before.id);
    assert_eq!(backups[0].path, deleted);
    assert!(backups[0].to_package_version.is_none());
    assert!(store.asset_bytes(asset.id.clone()).is_err());
    let current = canonical_files(&moved);
    for (backup, version, data_version) in [(&backups[1], "1.0.0", 0), (&backups[0], "2.0.0", 1)] {
        let copy = PathBuf::from(store.restore_plugin_backup_copy(&backup.id).unwrap());
        assert!(!copy.join(".daena").exists());
        let files = canonical_files(&copy);
        for _ in 0..2 {
            let recovered = ProjectStore::open_directory(&copy).unwrap();
            assert_eq!(
                recovered.module_package_version(plugin).unwrap().as_deref(),
                Some(version)
            );
            assert_eq!(recovered.get_module_version(plugin).unwrap(), data_version);
            assert_eq!(
                recovered.list_documents(id.clone()).unwrap()[0].body.trim(),
                "Original"
            );
            let records = recovered
                .list_project_module_records(plugin, "issues", Default::default())
                .unwrap();
            assert_eq!(records[0].id, issue.id);
            assert_eq!(records[0].value, issue.value);
            assert!(recovered.plugin_backups().unwrap().is_empty());
            assert!(recovered.restore_plugin_backup_copy(&backup.id).is_err());
            if data_version == 1 {
                assert_eq!(recovered.asset_bytes(asset.id.clone()).unwrap(), b"Bridge");
            }
            recovered.flush_checkpoint("verify copy").unwrap();
            drop(recovered);
            assert_eq!(canonical_files(&copy), files);
            std::fs::remove_dir_all(copy.join(".daena")).unwrap();
        }
        std::fs::remove_dir_all(copy).unwrap();
    }
    assert_eq!(canonical_files(&moved), current);
    assert_eq!(
        store.list_documents(id).unwrap()[0].body.trim(),
        "Later work"
    );
    assert!(store.module_package_version(plugin).unwrap().is_none());
    drop(store);
    std::fs::remove_dir_all(moved).unwrap();
}

#[test]
fn plugin_backup_copy_rejects_unverified_files_without_publishing() {
    let parent = std::env::temp_dir().join(format!("daena-backup-reject-{}", Uuid::new_v4()));
    std::fs::create_dir(&parent).unwrap();
    let root = parent.join("source");
    let store = ProjectStore::open_directory(&root).unwrap();
    let id = store
        .create_entity(CreateEntity {
            name: "Test".into(),
            entity_type: None,
        })
        .unwrap()
        .id;
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "a.txt", "text/plain"),
            b"original".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("fixture").unwrap();
    let backup = store
        .create_plugin_backup("org.example.tracker", Some("1.0.0"), Some("2.0.0"), 0)
        .unwrap();
    let path = PathBuf::from(&backup.path);
    let original = std::fs::read(&path).unwrap();
    let current = canonical_files(&root);
    assert!(store.restore_plugin_backup_copy(&backup.path).is_err());
    std::fs::write(&path, b"{}").unwrap();
    assert!(store
        .restore_plugin_backup_copy(&backup.id)
        .unwrap_err()
        .to_string()
        .contains("damaged"));
    std::fs::remove_file(&path).unwrap();
    assert!(store.restore_plugin_backup_copy(&backup.id).is_err());
    #[cfg(unix)]
    {
        let other = root.join("elsewhere.json");
        std::fs::write(&other, &original).unwrap();
        std::os::unix::fs::symlink(&other, &path).unwrap();
        assert!(store.restore_plugin_backup_copy(&backup.id).is_err());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(other).unwrap();
    }
    std::fs::write(&path, original).unwrap();
    let source = runtime_asset_path(&root, &asset.content_hash).unwrap();
    std::fs::write(&source, b"tampered").unwrap();
    assert!(store.restore_plugin_backup_copy(&backup.id).is_err());
    assert!(store
        .delete_plugin_data("org.example.tracker", "org.example.tracker")
        .is_err());
    assert_eq!(store.plugin_backups().unwrap().len(), 1);
    std::fs::remove_file(&source).unwrap();
    assert!(store
        .restore_plugin_backup_copy(&backup.id)
        .unwrap_err()
        .to_string()
        .contains("Missing attachment"));
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 1);
    assert_eq!(canonical_files(&root), current);
    drop(store);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn plugin_backup_restores_schema_and_migration_history() {
    let directory = std::env::temp_dir().join(format!("daena-plugin-backup-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&directory).unwrap();
    // Runtime/plugin recovery must not promote a full portable scan to its
    // normal backup path. An unrelated malformed external file is therefore
    // allowed to remain diagnostic-only while the DB snapshot is backed up.
    std::fs::create_dir_all(directory.join("entities/external-draft")).unwrap();
    std::fs::write(
        directory.join("entities/external-draft/entity.json"),
        b"{ malformed",
    )
    .unwrap();
    let backup = store
        .create_plugin_backup("daena.timeline", Some("0.1.0"), Some("0.2.0"), 0)
        .unwrap();
    assert_eq!(
        store
            .latest_plugin_backup("daena.timeline", Some("0.1.0"), Some("0.2.0"),)
            .unwrap()
            .unwrap()
            .id,
        backup.id
    );
    let migration = crate::migrations::Migration {
        id: "timeline-v1".into(),
        module_id: "daena.timeline".into(),
        from: 0,
        to: 1,
        operations: vec![crate::migrations::Operation::CreateNamespace {
            namespace: "timeline".into(),
        }],
        recovery: "backup".into(),
        package_digest: String::new(),
    };
    store.apply_migration(&migration).unwrap();
    assert!(store.flush_checkpoint("malformed external draft").is_err());
    assert_eq!(
        std::fs::read(directory.join("entities/external-draft/entity.json")).unwrap(),
        b"{ malformed"
    );
    std::fs::remove_dir_all(directory.join("entities/external-draft")).unwrap();
    store.flush_checkpoint("after moving draft").unwrap();
    store.restore_plugin_backup(&backup).unwrap();
    assert_eq!(store.get_module_version("daena.timeline").unwrap(), 0);
    store.apply_migration(&migration).unwrap();
    assert_eq!(store.get_module_version("daena.timeline").unwrap(), 1);
    drop(store);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn plugin_data_deletion_requires_confirmation_and_keeps_backup() {
    let mut store = ProjectStore::in_memory().unwrap();
    let migration = crate::migrations::Migration {
        id: "lore-v1".into(),
        module_id: "daena.lore".into(),
        from: 0,
        to: 1,
        operations: vec![crate::migrations::Operation::CreateNamespace {
            namespace: "lore".into(),
        }],
        recovery: "backup".into(),
        package_digest: String::new(),
    };
    store.apply_migration(&migration).unwrap();
    assert!(store.delete_plugin_data("daena.lore", "no").is_err());
    let backup = store
        .delete_plugin_data("daena.lore", "daena.lore")
        .unwrap();
    assert!(std::path::Path::new(&backup).is_file());
    assert_eq!(store.get_module_version("daena.lore").unwrap(), 0);
    std::fs::remove_file(backup).unwrap();
}

#[test]
fn migration_chain_failure_restores_the_pre_chain_state() {
    let mut store = ProjectStore::in_memory().unwrap();
    let first = crate::migrations::Migration {
        id: "lore-v1".into(),
        module_id: "daena.lore".into(),
        from: 0,
        to: 1,
        operations: vec![crate::migrations::Operation::CreateNamespace {
            namespace: "lore".into(),
        }],
        recovery: "backup".into(),
        package_digest: String::new(),
    };
    let second = crate::migrations::Migration {
        id: "lore-v2".into(),
        module_id: "daena.lore".into(),
        from: 1,
        to: 2,
        operations: vec![crate::migrations::Operation::AddField {
            namespace: "missing".into(),
            field: crate::migrations::FieldDefinition {
                key: "summary".into(),
                field_type: "text".into(),
                required: false,
            },
        }],
        recovery: "backup".into(),
        package_digest: String::new(),
    };
    assert!(store.apply_migrations(&[first, second]).is_err());
    assert_eq!(store.get_module_version("daena.lore").unwrap(), 0);
}

#[test]
fn directory_intents_reject_unrecognized_and_nested_destinations_without_writes() {
    use crate::ProjectDirectoryIntent::{Create, Open};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Atlas");
    let open = Open { expected_id: None };
    let load =
        |path: &Path, intent| ProjectStore::load_directory(path, intent, Default::default(), &[]);
    assert!(load(&root, open.clone()).is_err());
    assert!(load(&root.join("child"), Create).is_err());
    assert!(!root.exists());
    std::fs::create_dir(&root).unwrap();
    assert!(load(&root, open.clone()).is_err());
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    for file in [
        "notes.txt",
        ".hidden",
        "project.json",
        "checkpoint.json",
        "daena.sqlite",
    ] {
        let path = root.join(file);
        std::fs::write(&path, "unrelated").unwrap();
        assert!(load(&root, open.clone()).is_err());
        assert!(load(&root, Create).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "unrelated");
        std::fs::remove_file(path).unwrap();
    }
    let store = load(&root, Create).unwrap();
    assert!(store.info().unwrap().project_id.is_some());
    drop(store);
    assert!(load(&root, Create).is_err());
    assert!(load(&root.join("entities"), Create).is_err());
    assert!(load(&root.join("assets/maps/nested"), Create).is_err());
    assert!(!root.join("assets/maps/nested").exists());
    #[cfg(unix)]
    {
        let link = temp.path().join("alias");
        std::os::unix::fs::symlink(root.join("entities"), &link).unwrap();
        assert!(load(&link.join("child"), Create).is_err());
        assert!(load(&link, Create).is_err());
    }
    std::fs::remove_file(root.join("project.json")).unwrap();
    assert!(load(&root, open).is_err());
    assert!(!root.join("project.json").exists());
}

#[test]
fn directory_intents_pin_identity_across_moves_and_checkpoint_rebuilds() {
    use crate::ProjectDirectoryIntent::{Create, Open};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Original");
    let moved = temp.path().join("Moved");
    let load =
        |path: &Path, intent| ProjectStore::load_directory(path, intent, Default::default(), &[]);
    let store = load(&root, Create).unwrap();
    let id = store.info().unwrap().project_id.unwrap();
    let open = Open {
        expected_id: Some(id.clone()),
    };
    store.flush_checkpoint("portable copy").unwrap();
    drop(store);
    std::fs::rename(&root, &moved).unwrap();
    std::fs::remove_dir_all(moved.join(".daena")).unwrap();
    assert_eq!(
        ProjectStore::inspect_directory(&moved, &open).unwrap(),
        Some(id.clone())
    );
    assert!(!moved.join(".daena").exists());
    drop(load(&root, Create).unwrap());
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    assert!(load(&root, open.clone()).is_err());
    assert!(!root.join(".daena").exists());
    let rebuilt = load(&moved, open).unwrap();
    assert_eq!(rebuilt.info().unwrap().project_id, Some(id));
    rebuilt.flush_checkpoint("rebuilt").unwrap();
}

#[test]
fn directory_projects_create_portable_layout() {
    let root = std::env::temp_dir().join(format!("daena-project-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(store.info().unwrap().root, root.to_string_lossy());
    assert!(root.join("project.json").is_file());
    assert!(root.join(".daena/index.sqlite").is_file());
    assert!(root.join("entities").is_dir());
    assert!(root.join("plugins").is_dir());
    let manifest =
        crate::storage::read_json::<crate::storage::ProjectManifest>(&root.join("project.json"))
            .unwrap();
    assert_eq!(manifest.format_version, 1);
    assert_eq!(manifest.name, root.file_name().unwrap().to_string_lossy());
    assert_eq!(
        std::fs::read_to_string(root.join(".gitignore")).unwrap(),
        ".daena/\ncheckpoint.json\n"
    );
    assert!(root.join("assets/images").is_dir());
    assert!(root.join("assets/videos").is_dir());
    assert!(root.join("assets/maps").is_dir());
    assert!(root.join("assets/files").is_dir());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_theme_pack_round_trips_without_changing_other_projects() {
    let root = std::env::temp_dir().join(format!("daena-theme-pack-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        store.theme_pack().unwrap(),
        crate::storage::ProjectThemePack::Follow
    );
    let pack = crate::storage::ProjectThemePack::Pack {
        plugin_id: "com.example.skins".into(),
        theme_id: "parchment".into(),
    };
    store.set_theme_pack(pack.clone()).unwrap();
    store.flush_checkpoint("project theme pack").unwrap();
    let manifest =
        crate::storage::read_json::<crate::storage::ProjectManifest>(&root.join("project.json"))
            .unwrap();
    assert_eq!(manifest.theme_pack, pack);
    drop(store);
    let store = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(store.info().unwrap().theme_pack, pack);
    let other = std::env::temp_dir().join(format!("daena-theme-pack-other-{}", Uuid::new_v4()));
    let other_store = ProjectStore::open_directory(&other).unwrap();
    other_store
        .set_theme_pack(crate::storage::ProjectThemePack::Builtin)
        .unwrap();
    assert_eq!(store.theme_pack().unwrap(), pack);
    drop(other_store);
    std::fs::remove_dir_all(&other).unwrap();
    store
        .connection
        .execute(
            "INSERT INTO project_meta(key,value) VALUES ('theme_pack','not-json') ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [],
        )
        .unwrap();
    assert_eq!(store.theme_pack().unwrap(), pack);
    assert!(store.info().unwrap().theme_pack_error.is_none());
    store
        .set_theme_pack(crate::storage::ProjectThemePack::Builtin)
        .unwrap();
    assert_eq!(
        store.theme_pack().unwrap(),
        crate::storage::ProjectThemePack::Builtin
    );
    store.flush_checkpoint("builtin project theme").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.theme_pack().unwrap(),
        crate::storage::ProjectThemePack::Builtin
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ai_enabled_defaults_to_false_and_round_trips() {
    let root = std::env::temp_dir().join(format!("daena-ai-flag-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    assert!(!store.info().unwrap().ai_enabled);
    let manifest =
        crate::storage::read_json::<crate::storage::ProjectManifest>(&root.join("project.json"))
            .unwrap();
    assert!(!manifest.ai_enabled);
    let initial_generation = store.content_generation().unwrap();
    let info = store.set_ai_enabled(true).unwrap();
    assert!(info.ai_enabled);
    assert!(store.content_generation().unwrap() > initial_generation);
    let changed_generation = store.content_generation().unwrap();
    assert!(store.set_ai_enabled(true).unwrap().ai_enabled);
    assert_eq!(store.content_generation().unwrap(), changed_generation);
    store.flush_checkpoint("AI setting regression").unwrap();
    let manifest =
        crate::storage::read_json::<crate::storage::ProjectManifest>(&root.join("project.json"))
            .unwrap();
    assert!(manifest.ai_enabled);
    let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
        &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
    )
    .unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    // Importing the just-exported portable checkpoint must not fail with a
    // stale project.json digest after changing the AI setting.
    store.import_checkpoint().unwrap();
    assert!(store.info().unwrap().ai_enabled);
    drop(store);

    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.info().unwrap().ai_enabled);
    let info = store.set_ai_enabled(false).unwrap();
    assert!(!info.ai_enabled);
    store.flush_checkpoint("AI setting disabled").unwrap();
    let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
        &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
    )
    .unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ai_prompt_overlay_round_trips() {
    let root = std::env::temp_dir().join(format!("daena-ai-prompts-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let empty = store.ai_prompt_overlay().unwrap();
    assert_eq!(empty["templates"], serde_json::json!([]));
    let overlay = serde_json::json!({
        "templates": [{ "id": "rewrite", "instruction": "Keep it dry." }]
    });
    assert_eq!(
        store.set_ai_prompt_overlay(overlay.clone()).unwrap(),
        overlay
    );
    assert_eq!(store.ai_prompt_overlay().unwrap(), overlay);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_setting_mutations_keep_the_portable_checkpoint_valid() {
    fn flush_and_validate(store: &ProjectStore, root: &std::path::Path, reason: &str) {
        store.flush_checkpoint(reason).unwrap();
        let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
            &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
        )
        .unwrap();
        crate::storage::validate_checkpoint(root, &checkpoint).unwrap();
    }

    let root = std::env::temp_dir().join(format!("daena-project-settings-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();

    store.set_ai_enabled(true).unwrap();
    flush_and_validate(&store, &root, "AI setting");

    store
        .set_module_enabled("daena.lore".into(), false)
        .unwrap();
    flush_and_validate(&store, &root, "module enabled setting");

    store
        .set_module_schema_overlay("daena.lore".into(), Some(serde_json::json!({"version": daena_plugin_api::schema_overlay::SCHEMA_OVERLAY_VERSION})))
        .unwrap();
    flush_and_validate(&store, &root, "schema overlay setting");

    store
        .set_module_package_version("daena.lore", Some("1.2.0"))
        .unwrap();
    flush_and_validate(&store, &root, "module package setting");

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn manifest_without_ai_flag_reads_as_disabled() {
    let root = std::env::temp_dir().join(format!("daena-ai-legacy-{}", Uuid::new_v4()));
    ProjectStore::open_directory(&root).unwrap();
    // Simulate a canonical file written before the field existed.
    let path = root.join("project.json");
    let manifest = crate::storage::read_json::<crate::storage::ProjectManifest>(&path).unwrap();
    let without_flag = serde_json::json!({
        "formatVersion": manifest.format_version,
        "id": manifest.id,
        "name": manifest.name,
        "createdAt": manifest.created_at,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&without_flag).unwrap()).unwrap();
    let parsed = crate::storage::read_json::<crate::storage::ProjectManifest>(&path).unwrap();
    parsed.validate(&path).unwrap();
    assert!(!parsed.ai_enabled);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn directory_assets_are_copied_and_hashed() {
    let root = std::env::temp_dir().join(format!("daena-project-{}", Uuid::new_v4()));
    let source = std::env::temp_dir().join(format!("daena-asset-{}.txt", Uuid::new_v4()));
    std::fs::write(&source, b"asset contents").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Asset owner".into(),
            entity_type: None,
        })
        .unwrap();
    let asset = store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id,
            namespace: "lore".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "notes.txt".into(),
            mime_type: "text/plain".into(),
            provenance: None,
        })
        .unwrap();
    store.flush_checkpoint("test export").unwrap();
    assert_eq!(
        asset.content_hash,
        "sha256:f64ec9687efc98edc9ed69b2024bb23bcee2ba0a4e52b64ac3ab204f818716d4"
    );
    assert!(asset.path.starts_with("assets/files/"));
    assert!(root.join(&asset.path).is_file());
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(reopened.list_assets(asset.entity_id).unwrap().len(), 1);
    drop(reopened);
    std::fs::remove_file(source).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn canonical_files_survive_disposable_index_deletion() {
    let root = std::env::temp_dir().join(format!("daena-canonical-{}", Uuid::new_v4()));
    let mut first = ProjectStore::open_directory(&root).unwrap();
    let source = first
        .create_entity(CreateEntity {
            name: "Source".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let target = first
        .create_entity(CreateEntity {
            name: "Target".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    first
        .apply_migration(&crate::migrations::Migration {
            id: "notes-v1".into(),
            module_id: "com.example.notes".into(),
            from: 0,
            to: 1,
            operations: vec![crate::migrations::Operation::CreateNamespace {
                namespace: "notes".into(),
            }],
            recovery: "backup".into(),
            package_digest: "sha256:test".into(),
        })
        .unwrap();
    first
        .save_document(SaveDocument {
            entity_id: source.id.clone(),
            body: "# Canonical prose".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    first
        .set_field(FieldValue {
            entity_id: source.id.clone(),
            namespace: "notes".into(),
            key: "summary".into(),
            value: serde_json::json!("stored in files"),
            revision: String::new(),
        })
        .unwrap();
    first
        .create_relationship(RelationshipInput {
            source_id: source.id.clone(),
            target_id: target.id,
            relationship_type: "located-in".into(),
            metadata: None,
        })
        .unwrap();
    first.flush_checkpoint("test export").unwrap();
    assert!(root
        .join("entities")
        .join(&source.id)
        .join("entity.json")
        .is_file());
    assert!(root
        .join("entities")
        .join(&source.id)
        .join("document.md")
        .is_file());
    assert!(root.join("plugins/com.example.notes.json").is_file());
    first.flush_checkpoint("test export").unwrap();
    let canonical_before = canonical_files(&root);
    let search_before = first
        .search("Canonical prose".into())
        .unwrap()
        .into_iter()
        .map(|entity| entity.id)
        .collect::<Vec<_>>();
    let checkpoint: crate::storage::CheckpointManifest =
        crate::storage::read_json(&root.join(crate::storage::CHECKPOINT_MANIFEST_FILE)).unwrap();
    assert!(checkpoint
        .files
        .iter()
        .any(|file| { file.path == format!("entities/{}/document.md", source.id) }));
    drop(first);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();

    let reopened = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), canonical_before);
    let entities = reopened.list_entities().unwrap();
    assert_eq!(entities.len(), 2);
    assert_eq!(
        reopened.list_documents(source.id.clone()).unwrap()[0].body,
        "# Canonical prose\n"
    );
    assert_eq!(reopened.list_fields(source.id.clone()).unwrap().len(), 1);
    assert_eq!(
        reopened
            .list_relationships(source.id.clone())
            .unwrap()
            .len(),
        1
    );
    let search_after = reopened
        .search("Canonical prose".into())
        .unwrap()
        .into_iter()
        .map(|entity| entity.id)
        .collect::<Vec<_>>();
    assert_eq!(search_after, search_before);
    assert!(reopened
        .connection
        .query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='source_files')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap());
    assert!(!root.join(".daena/index.sqlite.next").exists());
    let document_path = root.join("entities").join(&source.id).join("document.md");
    std::fs::write(&document_path, b"# External change\n").unwrap();
    assert!(reopened.search("Canonical prose".into()).is_ok());
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn rebuild_initializes_clean_checkpoint_metadata() {
    let root = std::env::temp_dir().join(format!("daena-rebuild-clean-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let sync = store.sync_summary().unwrap();
    assert_eq!(sync.state, "clean");
    assert_eq!(sync.dirty_count, 0);
    assert!(root
        .join(crate::storage::CHECKPOINT_MANIFEST_FILE)
        .is_file());
    let generations: (i64, i64) = store
        .connection
        .query_row(
            "SELECT content_generation,exported_generation FROM runtime_meta WHERE key='runtime'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(generations, (0, 0));
    let journal_mode: String = store
        .connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "wal");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

fn protected_checkpoint_fixture() -> (PathBuf, ProjectStore, String) {
    let root = std::env::temp_dir().join(format!("daena-portable-guard-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let id = store
        .create_entity(CreateEntity {
            name: "Original".into(),
            entity_type: None,
        })
        .unwrap()
        .id;
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Original".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("baseline").unwrap();
    (root, store, id)
}

#[test]
fn portable_guard_keeps_external_edits_on_dirty_reopen_and_allows_retry() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let document = root.join(format!("entities/{id}/document.md"));
    let original = std::fs::read(&document).unwrap();
    let manifest = std::fs::read(root.join("checkpoint.json")).unwrap();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "New runtime text".into(),
            format: None,
        })
        .unwrap();
    drop(store);
    std::fs::write(&document, b"External edit\n").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.flush_checkpoint("dirty startup").is_err());
    assert_eq!(std::fs::read(&document).unwrap(), b"External edit\n");
    assert_eq!(
        std::fs::read(root.join("checkpoint.json")).unwrap(),
        manifest
    );
    assert_eq!(
        store.list_documents(id.clone()).unwrap()[0].body,
        "New runtime text"
    );
    assert_eq!(store.sync_summary().unwrap().state, "failed");
    std::fs::write(&document, original).unwrap();
    store
        .flush_checkpoint("retry after preserving the external copy")
        .unwrap();
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.list_documents(id).unwrap()[0].body,
        "New runtime text\n"
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_rejects_forged_inventory_before_deleting_anything() {
    let (root, store, _) = protected_checkpoint_fixture();
    let keep = root.join("author-notes.txt");
    std::fs::write(&keep, b"keep me").unwrap();
    let path = root.join("checkpoint.json");
    let mut forged: crate::storage::CheckpointManifest = crate::storage::read_json(&path).unwrap();
    forged.files.insert(
        0,
        crate::storage::CheckpointFile {
            path: "author-notes.txt".into(),
            size: 7,
            sha256: format!("sha256:{}", digest_bytes(b"keep me")),
        },
    );
    crate::storage::write_json(&path, &forged).unwrap();
    assert!(store.flush_checkpoint("untrusted removal list").is_err());
    assert_eq!(std::fs::read(&keep).unwrap(), b"keep me");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_rejects_partial_tree_before_rebuilding_runtime() {
    let (root, store, id) = protected_checkpoint_fixture();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let checkpoint = std::fs::read(root.join("checkpoint.json")).unwrap();
    std::fs::remove_dir_all(root.join("entities").join(id)).unwrap();
    assert!(ProjectStore::open_directory(&root).is_err());
    assert!(!root.join(".daena/index.sqlite").exists());
    assert_eq!(
        std::fs::read(root.join("checkpoint.json")).unwrap(),
        checkpoint
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_rejects_extra_missing_and_modified_stale_files() {
    let (root, store, id) = protected_checkpoint_fixture();
    let dir = root.join("entities").join(&id);
    let doc = dir.join("document.md");
    let original = std::fs::read(&doc).unwrap();
    let extra = root.join("assets/files/unrelated.txt");
    std::fs::write(&extra, b"external attachment").unwrap();
    assert!(store.flush_checkpoint("unexpected file").is_err());
    assert_eq!(std::fs::read(&extra).unwrap(), b"external attachment");
    std::fs::remove_file(extra).unwrap();
    std::fs::remove_file(&doc).unwrap();
    assert!(store.flush_checkpoint("missing file").is_err());
    assert!(!doc.exists());
    std::fs::write(&doc, b"keep this edit").unwrap();
    store.delete_entity(id.clone()).unwrap();
    store.purge_entity(id).unwrap();
    assert!(store.flush_checkpoint("stale changed file").is_err());
    assert_eq!(std::fs::read(&doc).unwrap(), b"keep this edit");
    assert!(dir.join("entity.json").is_file());
    std::fs::write(&doc, original).unwrap();
    store.flush_checkpoint("retry purge").unwrap();
    assert!(!dir.exists());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_allows_checkout_but_never_removes_loose_assets() {
    let (root, store, id) = protected_checkpoint_fixture();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    std::fs::remove_file(root.join("checkpoint.json")).unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(store.list_documents(id).unwrap()[0].body, "Original\n");
    store.flush_checkpoint("fresh checkout").unwrap();
    // Simulate an older checkpoint that included unreferenced files.
    let extra = root.join("assets/files/unrelated.txt");
    std::fs::write(&extra, b"loose asset").unwrap();
    let checkpoint = crate::storage::build_checkpoint_manifest(&root, 0).unwrap();
    store
        .install_checkpoint_manifest_value(&root, 0, &checkpoint)
        .unwrap();
    let error = store.flush_checkpoint("legacy inventory").unwrap_err();
    assert!(error.to_string().contains("unreferenced file"), "{error}");
    assert_eq!(std::fs::read(extra).unwrap(), b"loose asset");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn portable_guard_refuses_symlinked_roots_and_inventory() {
    use std::os::unix::fs::symlink;
    let (root, store, _) = protected_checkpoint_fixture();
    for name in ["entities", "checkpoint.json"] {
        let path = root.join(name);
        let saved = root.join("saved");
        std::fs::rename(&path, &saved).unwrap();
        symlink(&saved, &path).unwrap();
        assert!(store.flush_checkpoint("symlink").is_err());
        assert!(path.is_symlink());
        std::fs::remove_file(&path).unwrap();
        std::fs::rename(saved, path).unwrap();
    }
    assert!(crate::storage::normalized_project_path(&root, "assets/./file").is_err());
    store.flush_checkpoint("restored").unwrap();
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_rolls_back_files_and_inventory_on_record_failure() {
    let (root, store, id) = protected_checkpoint_fixture();
    let doc = root.join(format!("entities/{id}/document.md"));
    let before = std::fs::read(&doc).unwrap();
    let marker = root.join("checkpoint.json");
    let manifest = std::fs::read(&marker).unwrap();
    store.connection.execute_batch("CREATE TRIGGER refuse_checkpoint BEFORE UPDATE OF checkpoint_digest ON runtime_meta BEGIN SELECT RAISE(ABORT, 'refuse checkpoint'); END;").unwrap();
    store
        .save_document(SaveDocument {
            entity_id: id,
            body: "After".into(),
            format: None,
        })
        .unwrap();
    let error = store.flush_checkpoint("refused").unwrap_err();
    assert!(error.to_string().contains("refuse checkpoint"), "{error}");
    assert_eq!(std::fs::read(&doc).unwrap(), before);
    assert_eq!(std::fs::read(&marker).unwrap(), manifest);
    store
        .connection
        .execute_batch("DROP TRIGGER refuse_checkpoint")
        .unwrap();
    store.flush_checkpoint("retry").unwrap();
    assert_eq!(std::fs::read(&doc).unwrap(), b"After\n");
    assert_eq!(
        std::fs::read_dir(root.join(".daena/checkpoints"))
            .unwrap()
            .count(),
        0
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_guard_preserves_late_edit_during_rollback() {
    let (root, store, id) = protected_checkpoint_fixture();
    let relative = format!("entities/{id}/document.md");
    let path = root.join(&relative);
    let marker = root.join("checkpoint.json");
    let manifest = std::fs::read(&marker).unwrap();
    let request = Uuid::new_v4().to_string();
    let mut batch = crate::sync::SyncExporter::begin(&root, &request).unwrap();
    batch.stage_bytes(&relative, b"Batch").unwrap();
    batch
        .stage_bytes("checkpoint.json", b"Batch marker")
        .unwrap();
    let error = batch
        .commit_checked(|| {
            assert_eq!(std::fs::read(&path)?, b"Batch");
            std::fs::write(&path, b"Other")?;
            Err(CoreError::Conflict(
                "injected final validation failure".into(),
            ))
        })
        .unwrap_err();
    assert!(error.to_string().contains("Rollback incomplete"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), b"Other");
    assert_eq!(std::fs::read(&marker).unwrap(), manifest);
    let backups = root.join(".daena/checkpoints").join(request).join("backup");
    assert!(std::fs::read_dir(backups)
        .unwrap()
        .any(|entry| std::fs::read(entry.unwrap().path()).unwrap() == b"Original\n"));
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn export_failure_is_persisted_until_successful_barrier() {
    let root = std::env::temp_dir().join(format!("daena-export-error-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Failure probe".into(),
            entity_type: None,
        })
        .unwrap();
    let project_json = std::fs::read(root.join("project.json")).unwrap();
    std::fs::remove_file(root.join("project.json")).unwrap();
    assert!(store.flush_checkpoint("forced export failure").is_err());
    assert!(store.sync_summary().unwrap().export_error.is_some());
    std::fs::write(root.join("project.json"), project_json).unwrap();
    store.flush_checkpoint("recovery export").unwrap();
    assert!(store.sync_summary().unwrap().export_error.is_none());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn reopening_a_dirty_runtime_wakes_checkpoint_export() {
    let root = std::env::temp_dir().join(format!("daena-export-reopen-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .connection
        .execute(
            "UPDATE runtime_meta SET content_generation=content_generation+1, exported_generation=0 WHERE key='runtime'",
            [],
        )
        .unwrap();
    drop(store);

    let reopened = ProjectStore::open_directory(&root).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let state: (i64, i64) = reopened
            .connection
            .query_row(
                "SELECT content_generation,exported_generation FROM runtime_meta WHERE key='runtime'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        if state.0 == state.1 {
            let checkpoint: crate::storage::CheckpointManifest =
                crate::storage::read_json(&root.join(crate::storage::CHECKPOINT_MANIFEST_FILE))
                    .unwrap();
            assert_eq!(checkpoint.content_generation, state.0);
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "reopened exporter did not converge"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_import_uses_new_epoch_and_rejects_dirty_runtime() {
    let root = std::env::temp_dir().join(format!("daena-import-epoch-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let epoch: String = store
        .connection
        .query_row(
            "SELECT database_epoch FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    store
        .create_entity(CreateEntity {
            name: "Dirty import probe".into(),
            entity_type: None,
        })
        .unwrap();
    assert!(matches!(
        store.import_checkpoint(),
        Err(CoreError::Conflict(_))
    ));
    store.flush_checkpoint("prepare import").unwrap();
    store.import_checkpoint().unwrap();
    let new_epoch: String = store
        .connection
        .query_row(
            "SELECT database_epoch FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_ne!(epoch, new_epoch);
    let journal_mode: String = store
        .connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "wal");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn map_entities_and_locations_survive_disposable_index_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-maps-canonical-{}", Uuid::new_v4()));

    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted_a = store
        .accept_vector_map(
            "World map".into(),
            vector_candidate(),
            vector_generation(),
            None,
        )
        .unwrap();
    let map_a = accepted_a.entity.clone();
    let source_bytes = store.asset_bytes(accepted_a.source.id.clone()).unwrap();
    let feature_id = serde_json::from_slice::<serde_json::Value>(&source_bytes).unwrap()
        ["features"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let map_b = store
        .accept_vector_map(
            "Regional map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Old Harbor".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();

    let layer_id = Uuid::new_v4().to_string();
    store
        .set_field(FieldValue {
            entity_id: map_a.id.clone(),
            namespace: crate::maps::MAP_NAMESPACE.into(),
            key: "layers".into(),
            value: serde_json::json!({
                "schemaVersion": 1,
                "layers": [{
                    "id": layer_id,
                    "name": "Settlements",
                    "order": 0,
                    "defaultVisible": true,
                    "style": {"color": "#334155"},
                    "selector": {"roles": ["birthplace"]}
                }]
            }),
            revision: String::new(),
        })
        .unwrap();

    store
        .create_relationship(RelationshipInput {
            source_id: place.id.clone(),
            target_id: map_b.id.clone(),
            relationship_type: crate::maps::DETAIL_MAP_RELATIONSHIP.into(),
            metadata: None,
        })
        .unwrap();

    let location_a = Uuid::new_v4().to_string();
    let location_b = Uuid::new_v4().to_string();
    let location_c = Uuid::new_v4().to_string();
    store
            .set_field(FieldValue {
                entity_id: place.id.clone(),
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: "locations".into(),
                value: serde_json::json!({
                    "schemaVersion": 1,
                    "locations": [
                        {
                            "id": location_a,
                            "mapEntityId": map_a.id,
                            "role": "birthplace",
                            "label": "Old Harbor",
                            "anchor": {"kind": "provider-feature", "provider": "daena-openlayers", "featureKind": "geojson-feature", "featureId": feature_id, "fallbackPoint": [0.613, 0.428]},
                            "validity": {"from": null, "to": null}
                        },
                        {
                            "id": location_b,
                            "mapEntityId": map_b.id,
                            "role": "trade-port",
                            "label": "Regional harbor",
                            "anchor": {"kind": "point", "point": [0.2, 0.8]},
                            "validity": {"from": null, "to": null}
                        },
                        {
                            "id": location_c,
                            "mapEntityId": map_a.id,
                            "role": "route",
                            "label": "Coast road",
                            "anchor": {"kind": "path", "points": [[0.1, 0.2], [0.3, 0.4]]},
                            "validity": {"from": null, "to": null}
                        }
                    ]
                }),
                revision: String::new(),
            })
            .unwrap();

    store.flush_checkpoint("test export").unwrap();
    let canonical_before = canonical_files(&root);
    let projection_before = store.map_locations_for_entity(place.id.clone()).unwrap();
    assert_eq!(projection_before.len(), 3);
    assert!(projection_before
        .iter()
        .all(|location| location["resolution"] == "resolved"));
    let anchor_kinds = projection_before
        .iter()
        .map(|location| location["anchorKind"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        anchor_kinds,
        BTreeSet::from(["path", "point", "provider-feature"])
    );
    let search_before = store
        .search("World map".into())
        .unwrap()
        .into_iter()
        .map(|entity| entity.id)
        .collect::<BTreeSet<_>>();
    assert!(search_before.contains(&map_a.id));
    let relationships_before = store
        .list_relationships(place.id.clone())
        .unwrap()
        .into_iter()
        .filter(|relationship| {
            relationship.relationship_type == crate::maps::DETAIL_MAP_RELATIONSHIP
        })
        .map(|relationship| {
            (
                relationship.source_id,
                relationship.target_id,
                relationship.relationship_type,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(relationships_before.len(), 1);
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();

    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), canonical_before);
    assert_eq!(
        rebuilt
            .list_entities()
            .unwrap()
            .into_iter()
            .filter(|entity| entity.entity_type.as_deref() == Some(crate::maps::MAP_ENTITY_TYPE))
            .count(),
        2
    );
    assert_eq!(
        rebuilt.map_locations_for_entity(place.id.clone()).unwrap(),
        projection_before
    );
    let layers = rebuilt
        .list_fields(map_a.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.namespace == crate::maps::MAP_NAMESPACE && field.key == "layers")
        .expect("layers field");
    assert_eq!(layers.value["layers"][0]["id"], layer_id);
    let search_after = rebuilt
        .search("World map".into())
        .unwrap()
        .into_iter()
        .map(|entity| entity.id)
        .collect::<BTreeSet<_>>();
    assert_eq!(search_after, search_before);
    let relationships_after = rebuilt
        .list_relationships(place.id)
        .unwrap()
        .into_iter()
        .filter(|relationship| {
            relationship.relationship_type == crate::maps::DETAIL_MAP_RELATIONSHIP
        })
        .map(|relationship| {
            (
                relationship.source_id,
                relationship.target_id,
                relationship.relationship_type,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(relationships_after, relationships_before);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn map_locations_reject_dangling_maps_and_invalid_geometry() {
    let store = ProjectStore::in_memory().unwrap();
    let place = store
        .create_entity(CreateEntity {
            name: "Unbound place".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let dangling = store.set_field(FieldValue {
        entity_id: place.id.clone(),
        namespace: crate::maps::MAP_NAMESPACE.into(),
        key: "locations".into(),
        value: serde_json::json!({
            "schemaVersion": 1,
            "locations": [{
                "id": Uuid::new_v4(),
                "mapEntityId": Uuid::new_v4(),
                "role": "origin",
                "label": "Nowhere",
                "anchor": {"kind": "point", "point": [0.5, 0.5]},
                "validity": {"from": null, "to": null}
            }]
        }),
        revision: String::new(),
    });
    assert!(dangling
        .unwrap_err()
        .to_string()
        .contains("maps: dangling map reference"));

    let map = store
        .accept_vector_map(
            "Bound map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let malformed = store.set_field(FieldValue {
        entity_id: place.id,
        namespace: crate::maps::MAP_NAMESPACE.into(),
        key: "locations".into(),
        value: serde_json::json!({
            "schemaVersion": 1,
            "locations": [{
                "id": Uuid::new_v4(),
                "mapEntityId": map.id,
                "role": "origin",
                "label": "Out of bounds",
                "anchor": {"kind": "point", "point": [1.5, 0.5]},
                "validity": {"from": null, "to": null}
            }]
        }),
        revision: String::new(),
    });
    assert!(malformed
        .unwrap_err()
        .to_string()
        .contains("maps: invalid geometry:"));
}

#[test]
fn map_layers_round_trip_and_reject_non_map_owners() {
    let store = ProjectStore::in_memory().unwrap();
    let map = store
        .accept_vector_map(
            "Layered map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Not a map".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let layers = serde_json::json!({
        "schemaVersion": 1,
        "layers": [{
            "id": Uuid::new_v4(),
            "name": "Culture",
            "order": 1,
            "defaultVisible": false,
            "style": {},
            "selector": {"roles": ["place"]}
        }]
    });
    store
        .set_field(FieldValue {
            entity_id: map.id.clone(),
            namespace: crate::maps::MAP_NAMESPACE.into(),
            key: "layers".into(),
            value: layers.clone(),
            revision: String::new(),
        })
        .unwrap();
    let stored = store
        .list_fields(map.id)
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(stored.value, layers);
    let rejected = store.set_field(FieldValue {
        entity_id: place.id,
        namespace: crate::maps::MAP_NAMESPACE.into(),
        key: "layers".into(),
        value: layers,
        revision: String::new(),
    });
    assert!(rejected
        .unwrap_err()
        .to_string()
        .contains("maps: layers belong only on a map entity"));
}

#[test]
fn map_projection_refresh_matches_full_rebuild_after_location_upsert() {
    let store = ProjectStore::in_memory().unwrap();
    let map = store
        .accept_vector_map(
            "Incremental map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Incremental place".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let location_id = Uuid::new_v4().to_string();
    store
        .upsert_map_location(
            place.id.clone(),
            crate::maps::LocationReference {
                id: location_id.clone(),
                map_entity_id: map.id.clone(),
                role: "landmark".into(),
                label: "Tower".into(),
                anchor: crate::maps::Anchor::Point {
                    point: crate::maps::Point(0.25, 0.75),
                },
                validity: crate::maps::Validity {
                    from: None,
                    to: None,
                },
            },
            None,
        )
        .unwrap();
    let incremental = store.map_locations_for_entity(place.id.clone()).unwrap();
    assert_eq!(incremental.len(), 1);
    assert_eq!(incremental[0]["id"], location_id);
    store.reconcile_map_links(map.id).unwrap();
    assert_eq!(
        store.map_locations_for_entity(place.id).unwrap(),
        incremental
    );
}

#[test]
fn transaction_request_ids_must_be_uuids_but_may_be_absent() {
    let root = std::env::temp_dir().join(format!("daena-map-rid-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted = store
        .accept_vector_map(
            "Rid map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap();
    let map = accepted.entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Rid place".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let map_id = map.id.clone();
    let place_id = place.id.clone();
    let asset_id = accepted.source.id.clone();
    let revision = accepted.source.revision.clone();

    // Correlation tokens that are not UUIDs are rejected by the core
    // transaction layer. The host sanitizes such ids to None before
    // reaching the core (see sanitize_mutation_request_id in src-tauri),
    // and None must be accepted here with a generated UUID receipt.
    let bytes = crate::maps::empty_canonical_bytes();
    let rejected = store.replace_asset_bytes_with_request(
        AssetReplaceInput {
            asset_id: asset_id.clone(),
            content_hash: format!("sha256:{}", digest_bytes(&bytes)),
            size: bytes.len() as i64,
            mime_type: crate::maps::VECTOR_MIME.into(),
        },
        bytes.clone(),
        &revision,
        Some("maps-correlation-1"),
    );
    assert!(rejected.is_err());
    assert!(rejected
        .unwrap_err()
        .to_string()
        .contains("transaction request ID must be a UUID"));
    let accepted = store.replace_asset_bytes_with_request(
        AssetReplaceInput {
            asset_id: asset_id.clone(),
            content_hash: format!("sha256:{}", digest_bytes(&bytes)),
            size: bytes.len() as i64,
            mime_type: crate::maps::VECTOR_MIME.into(),
        },
        bytes,
        &revision,
        None,
    );
    assert!(accepted.is_ok(), "{accepted:?}");
    store
        .set_field_with_request(
            FieldValue {
                entity_id: place_id.clone(),
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: "locations".into(),
                value: serde_json::json!({
                    "schemaVersion": 1,
                    "locations": [{
                        "id": Uuid::new_v4(),
                        "mapEntityId": map_id,
                        "role": "origin",
                        "label": "Rid place",
                        "anchor": {"kind": "point", "point": [0.5, 0.5]},
                        "validity": {"from": null, "to": null}
                    }]
                }),
                revision: String::new(),
            },
            None,
        )
        .expect("absent request ids must be accepted");
    assert_eq!(store.map_locations(place_id).unwrap().len(), 1);

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn map_recovery_copies_are_canonical_listed_newest_first_and_restored() {
    let root = std::env::temp_dir().join(format!("daena-map-recovery-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted = store
        .accept_vector_map(
            "Recovered map".into(),
            vector_candidate(),
            vector_generation(),
            None,
        )
        .unwrap();
    let fields = store.list_fields(accepted.entity.id.clone()).unwrap();
    let map_field = fields
        .iter()
        .find(|field| field.key == "map")
        .cloned()
        .unwrap();
    let layers_field = fields
        .iter()
        .find(|field| field.key == "layers")
        .cloned()
        .unwrap();
    let original = store.asset_bytes(accepted.source.id.clone()).unwrap();
    let mut edited = serde_json::from_slice::<serde_json::Value>(&original).unwrap();
    edited["features"][0]["properties"]["daena"]["name"] = serde_json::json!("Draft land");
    let geojson = String::from_utf8(
        crate::maps::vector::canonicalize_committed(
            &serde_json::to_vec(&edited).unwrap(),
            &std::collections::BTreeSet::new(),
        )
        .unwrap(),
    )
    .unwrap();
    let draft = crate::maps::MapEditDraftPackage {
        schema_version: 1,
        kind: crate::maps::MAP_EDIT_DRAFT_KIND.into(),
        map_entity_id: accepted.entity.id.clone(),
        descriptor: map_field.value.clone(),
        layers: layers_field.value.clone(),
        geojson: geojson.clone(),
        link_mutations: Vec::new(),
    };
    let first = draft.encode().unwrap();
    let mut edited_v2 = edited.clone();
    edited_v2["features"][0]["properties"]["daena"]["name"] = serde_json::json!("Draft land v2");
    let geojson_v2 = String::from_utf8(
        crate::maps::vector::canonicalize_committed(
            &serde_json::to_vec(&edited_v2).unwrap(),
            &std::collections::BTreeSet::new(),
        )
        .unwrap(),
    )
    .unwrap();
    let second_draft = crate::maps::MapEditDraftPackage {
        geojson: geojson_v2,
        ..draft.clone()
    };
    let second = second_draft.encode().unwrap();
    let before = store.list_map_recovery_copies(&accepted.entity.id).unwrap();
    assert!(before.is_empty());
    let first_path = store
        .save_map_recovery_copy(&accepted.entity.id, &first)
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let second_path = store
        .save_map_recovery_copy(&accepted.entity.id, &second)
        .unwrap();
    assert!(first_path.starts_with(".daena/conflicts/maps/") && first_path.ends_with(".map"));
    assert!(second_path.starts_with(".daena/conflicts/maps/") && second_path.ends_with(".map"));
    assert_eq!(std::fs::read(root.join(&second_path)).unwrap(), second);

    let copies = store.list_map_recovery_copies(&accepted.entity.id).unwrap();
    assert_eq!(copies.len(), 2);
    assert!(copies
        .iter()
        .any(|copy| copy.file_name == first_path.rsplit('/').next().unwrap()));
    assert!(copies
        .iter()
        .any(|copy| copy.file_name == second_path.rsplit('/').next().unwrap()));
    assert!(copies[0].created_at >= copies[1].created_at);

    let restored = store
        .restore_map_recovery_copy(&accepted.entity.id, &copies[0].file_name, None)
        .unwrap();
    let restored_bytes = store.asset_bytes(restored.source.id.clone()).unwrap();
    assert_eq!(
        String::from_utf8(restored_bytes).unwrap(),
        second_draft.geojson
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn map_recovery_copies_require_map_entities_and_reject_traversal() {
    let store = ProjectStore::in_memory().unwrap();
    let place = store
        .create_entity(CreateEntity {
            name: "Not a map".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let accepted = store
        .accept_vector_map("Map".into(), vector_candidate(), vector_generation(), None)
        .unwrap();
    let fields = store.list_fields(accepted.entity.id.clone()).unwrap();
    let map_field = fields.iter().find(|field| field.key == "map").unwrap();
    let layers_field = fields.iter().find(|field| field.key == "layers").unwrap();
    let package = crate::maps::MapEditDraftPackage {
        schema_version: 1,
        kind: crate::maps::MAP_EDIT_DRAFT_KIND.into(),
        map_entity_id: accepted.entity.id.clone(),
        descriptor: map_field.value.clone(),
        layers: layers_field.value.clone(),
        geojson: String::from_utf8(crate::maps::empty_canonical_bytes()).unwrap(),
        link_mutations: Vec::new(),
    }
    .encode()
    .unwrap();
    assert!(store.save_map_recovery_copy(&place.id, &package).is_err());
    assert!(store.list_map_recovery_copies(&place.id).is_err());
    assert!(store
        .restore_map_recovery_copy(&place.id, "../escape.map", None)
        .is_err());
    assert!(store
        .restore_map_recovery_copy(&accepted.entity.id, "../escape.map", None)
        .is_err());
    assert!(store
        .restore_map_recovery_copy(
            &accepted.entity.id,
            "other-entity-00000000-0000-0000-0000-000000000000.map",
            None
        )
        .is_err());
    assert!(store
        .restore_map_recovery_copy(&accepted.entity.id, "missing.map", None)
        .is_err());
}

#[test]
fn fresh_git_clone_rebuilds_its_ignored_index() {
    let root = std::env::temp_dir().join(format!("daena-git-clone-source-{}", Uuid::new_v4()));
    let clone = std::env::temp_dir().join(format!("daena-git-clone-copy-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Cloned canonical entry".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    drop(store);

    let run_git = |cwd: &Path, args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .unwrap()
    };
    assert!(run_git(&root, &["init", "-q"]).status.success());
    assert!(
        run_git(&root, &["config", "user.email", "tests@daena.local"])
            .status
            .success()
    );
    assert!(run_git(&root, &["config", "user.name", "Daena tests"])
        .status
        .success());
    assert!(run_git(&root, &["config", "commit.gpgsign", "false"])
        .status
        .success());
    assert!(run_git(&root, &["add", "--all"]).status.success());
    assert!(run_git(&root, &["commit", "-qm", "canonical project"])
        .status
        .success());
    let clone_output = Command::new("git")
        .args([
            "clone",
            "--quiet",
            root.to_str().unwrap(),
            clone.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(clone_output.status.success());
    assert!(!clone.join(".daena").exists());

    let reopened = ProjectStore::open_directory(&clone).unwrap();
    assert_eq!(reopened.list_entities().unwrap()[0].id, entity.id);
    drop(reopened);
    std::fs::remove_dir_all(clone.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&clone).unwrap();
    assert_eq!(
        rebuilt.list_entities().unwrap()[0].name,
        "Cloned canonical entry"
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(clone).unwrap();
}

#[test]
fn create_and_save_entry_enforce_map_field_validation() {
    let store = ProjectStore::in_memory().unwrap();
    let invalid_field = CreateEntryField {
        namespace: crate::maps::MAP_NAMESPACE.into(),
        key: "map".into(),
        value: serde_json::json!({"schemaVersion": 99}),
    };
    let err = store.create_entry_with_request(
        CreateEntry {
            name: "Bad map entity".into(),
            entity_type: Some(crate::maps::MAP_ENTITY_TYPE.into()),
            fields: vec![invalid_field.clone()],
            document: None,
            relationships: vec![],
        },
        None,
    );
    assert!(err.is_err());

    let map = store
        .accept_vector_map(
            "Valid Map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let save_err = store.save_entry_with_options(
        SaveEntry {
            document: SaveDocument {
                entity_id: map.id.clone(),
                format: None,
                body: String::new(),
            },
            fields: vec![FieldValue {
                entity_id: map.id,
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: "map".into(),
                value: serde_json::json!({"schemaVersion": 99}),
                revision: String::new(),
            }],
        },
        None,
        None,
    );
    assert!(save_err.is_err());
}

#[test]
fn entry_batch_is_atomic_idempotent_and_rejects_request_input_reuse() {
    let root = std::env::temp_dir().join(format!("daena-entry-batch-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let map = store
        .accept_vector_map(
            "Materialization map".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let map_id = map.id.clone();
    let request_id = "00000000-0000-4000-8000-000000000042";
    let input = CreateEntry {
        name: "Earthquake · year 12 · M 5.100".into(),
        entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
        document: Some(CreateEntryDocument {
            body: "# Earthquake".into(),
            format: Some("markdown".into()),
        }),
        fields: vec![
            CreateEntryField {
                namespace: crate::maps::PHYSICAL_EVENT_NAMESPACE.into(),
                key: "provenance".into(),
                value: serde_json::json!({"prediction": false}),
            },
            CreateEntryField {
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: crate::maps::PHYSICAL_EVENT_CHRONOLOGY_KEY.into(),
                value: serde_json::json!({
                    "contractVersion": 1,
                    "kind": "physical-offset-years",
                    "reference": "accepted-source",
                    "startOffsetYears": 12,
                    "endOffsetYears": 12
                }),
            },
            CreateEntryField {
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: "locations".into(),
                value: serde_json::json!({
                    "schemaVersion": 1,
                    "locations": [{
                        "id": "00000000-0000-4000-8000-000000000043",
                        "mapEntityId": map.id,
                        "role": "physical-event",
                        "label": "Earthquake",
                        "anchor": {"kind": "point", "point": [0.5, 0.5]},
                        "validity": {"from": null, "to": null}
                    }]
                }),
            },
        ],
        relationships: vec![CreateEntryRelationship {
            relationship_type: crate::maps::PHYSICAL_EVENT_ON_MAP_RELATIONSHIP.into(),
            target_ids: vec![map.id.clone()],
        }],
    };
    let first = store
        .create_entries_with_request(vec![input.clone()], Some(request_id))
        .unwrap();
    let replayed = store
        .create_entries_with_request(vec![input], Some(request_id))
        .unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(replayed.len(), 1);
    assert_eq!(first[0].id, replayed[0].id);
    assert_eq!(first[0].revision, replayed[0].revision);
    assert_eq!(store.map_locations(first[0].id.clone()).unwrap().len(), 1);
    assert_eq!(
        store.map_location_projection(map_id.clone()).unwrap().len(),
        1
    );
    assert_eq!(store.list_entities().unwrap().len(), 2);

    let conflict = store.create_entries_with_request(
        vec![CreateEntry {
            name: "Different input".into(),
            entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
            document: None,
            fields: vec![],
            relationships: vec![CreateEntryRelationship {
                relationship_type: crate::maps::PHYSICAL_EVENT_ON_MAP_RELATIONSHIP.into(),
                target_ids: vec![map.id.clone()],
            }],
        }],
        Some(request_id),
    );
    assert!(
        matches!(conflict, Err(CoreError::Conflict(message)) if message.contains("different inputs"))
    );
    assert_eq!(store.list_entities().unwrap().len(), 2);
    let invalid = store.create_entries_with_request(
        vec![CreateEntry {
            name: "Invalid chronology".into(),
            entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
            document: None,
            fields: vec![CreateEntryField {
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: crate::maps::PHYSICAL_EVENT_CHRONOLOGY_KEY.into(),
                value: serde_json::json!({
                    "contractVersion": 1,
                    "kind": "physical-offset-years",
                    "reference": "accepted-source",
                    "startOffsetYears": 2,
                    "endOffsetYears": 1
                }),
            }],
            relationships: vec![],
        }],
        Some("00000000-0000-4000-8000-000000000044"),
    );
    assert!(
        matches!(invalid, Err(CoreError::Validation(message)) if message.contains("cannot be after"))
    );
    assert_eq!(store.list_entities().unwrap().len(), 2);
    let out_of_bounds = store.create_entries_with_request(
        vec![CreateEntry {
            name: "Out of bounds chronology".into(),
            entity_type: Some(crate::maps::PHYSICAL_EVENT_ENTITY_TYPE.into()),
            document: None,
            fields: vec![CreateEntryField {
                namespace: crate::maps::MAP_NAMESPACE.into(),
                key: crate::maps::PHYSICAL_EVENT_CHRONOLOGY_KEY.into(),
                value: serde_json::json!({
                    "contractVersion": 1,
                    "kind": "physical-offset-years",
                    "reference": "accepted-source",
                    "startOffsetYears": 100_001,
                    "endOffsetYears": 100_001
                }),
            }],
            relationships: vec![],
        }],
        Some("00000000-0000-4000-8000-000000000045"),
    );
    assert!(
        matches!(out_of_bounds, Err(CoreError::Validation(message)) if message.contains("within +/-100000"))
    );
    assert_eq!(store.list_entities().unwrap().len(), 2);
    store
        .flush_checkpoint("persist materialized event")
        .unwrap();
    drop(store);
    std::fs::remove_file(root.join(".daena/index.sqlite")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.list_entities().unwrap().len(), 2);
    assert_eq!(rebuilt.map_locations(first[0].id.clone()).unwrap().len(), 1);
    assert_eq!(rebuilt.map_location_projection(map_id).unwrap().len(), 1);
    assert_eq!(
        rebuilt
            .list_relationships(first[0].id.clone())
            .unwrap()
            .len(),
        1
    );
    let chronology = rebuilt
        .list_fields(first[0].id.clone())
        .unwrap()
        .into_iter()
        .find(|field| {
            field.namespace == crate::maps::MAP_NAMESPACE
                && field.key == crate::maps::PHYSICAL_EVENT_CHRONOLOGY_KEY
        })
        .unwrap();
    assert_eq!(chronology.value["startOffsetYears"], 12);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn feature_resolution_returns_unresolved_when_geojson_lacks_feature() {
    let root = std::env::temp_dir().join(format!("daena-map-no-feat-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let map = store
        .accept_vector_map(
            "Map without features".into(),
            crate::maps::empty_canonical_bytes(),
            vector_generation(),
            None,
        )
        .unwrap()
        .entity;
    let place = store
        .create_entity(CreateEntity {
            name: "Place".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();

    let missing_feature_id = "018f89ec-25fc-7816-8b47-6f80905f2868";
    let loc_id = Uuid::new_v4().to_string();
    store
        .set_field(FieldValue {
            entity_id: place.id.clone(),
            namespace: crate::maps::MAP_NAMESPACE.into(),
            key: "locations".into(),
            value: serde_json::json!({
                "schemaVersion": 1,
                "locations": [{
                    "id": loc_id,
                    "mapEntityId": map.id,
                    "role": "origin",
                    "label": "Test",
                    "anchor": {
                        "kind": "provider-feature",
                        "provider": "daena-openlayers",
                        "featureKind": "geojson-feature",
                        "featureId": missing_feature_id,
                        "fallbackPoint": [0.5, 0.5]
                    },
                    "validity": {"from": null, "to": null}
                }]
            }),
            revision: String::new(),
        })
        .unwrap();

    store.flush_checkpoint("test export").unwrap();
    let rows = store.map_location_details(place.id.clone()).unwrap();
    assert_eq!(rows[0]["resolution"], "unresolved");
    assert_eq!(rows[0]["mapName"], "Map without features");
    assert_eq!(rows[0]["anchor"]["featureId"], missing_feature_id);
    let projection = store.map_location_projection(map.id).unwrap();
    assert_eq!(projection[0]["resolution"], "unresolved");

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn feature_resolution_uses_physical_authored_geojson() {
    let (store, root, accepted, map_field, layers_field, authored_source_id) =
        physical_detach_fixture("physical-authored-resolution");
    let authored_before = store.asset(authored_source_id.clone()).unwrap();
    let (layers_next, detached, _) = physical_detach_layers_and_features(
        &layers_field.value,
        "rivers",
        &[("derived-river-1", [[10.0, 10.0], [12.0, 11.0]])],
    );
    let detached_bytes = serde_json::to_vec(&detached).unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&detached_bytes));
    store
        .apply_map_edit(
            accepted.entity.id.clone(),
            map_field.value.clone(),
            layers_next,
            detached_bytes,
            upload_hash,
            &map_field.revision,
            &layers_field.revision,
            &authored_before.revision,
            Vec::new(),
            None,
        )
        .unwrap();
    let stored: serde_json::Value =
        serde_json::from_slice(&store.asset_bytes(authored_source_id).unwrap()).unwrap();
    let feature_id = stored["features"][0]["id"].as_str().unwrap().to_string();
    let place = store
        .create_entity(CreateEntity {
            name: "Named region".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: place.id,
            namespace: crate::maps::MAP_NAMESPACE.into(),
            key: "locations".into(),
            value: serde_json::json!({
                "schemaVersion": 1,
                "locations": [{
                    "id": Uuid::new_v4().to_string(),
                    "mapEntityId": accepted.entity.id,
                    "role": "province",
                    "label": "Named region",
                    "anchor": {
                        "kind": "provider-feature",
                        "provider": "daena-physical",
                        "featureKind": "geojson-feature",
                        "featureId": feature_id,
                        "fallbackPoint": [0.5, 0.5]
                    },
                    "validity": {"from": null, "to": null}
                }]
            }),
            revision: String::new(),
        })
        .unwrap();
    let projection = store.map_location_projection(accepted.entity.id).unwrap();
    assert_eq!(projection[0]["resolution"], "resolved");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_replacement_rejects_wrong_hash_size_and_revision() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Map source".into(),
            entity_type: Some("daena.maps:world-map".into()),
        })
        .unwrap();
    let asset = store
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: crate::maps::MAP_NAMESPACE.into(),
            filename: "world.map".into(),
            content_hash: "sha256:old".into(),
            size: 3,
            mime_type: "application/octet-stream".into(),
            path: "assets/maps/world.map".into(),
            provenance: None,
        })
        .unwrap();
    let correct_hash = format!("sha256:{:x}", Sha256::digest(b"new"));
    assert!(store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: asset.id.clone(),
                content_hash: "sha256:wrong".into(),
                size: 3,
                mime_type: "application/octet-stream".into(),
            },
            b"new".to_vec(),
            &asset.revision,
            None,
        )
        .is_err());
    assert!(store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: asset.id.clone(),
                content_hash: correct_hash.clone(),
                size: 4,
                mime_type: "application/octet-stream".into(),
            },
            b"new".to_vec(),
            &asset.revision,
            None,
        )
        .is_err());
    let replaced = store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: asset.id.clone(),
                content_hash: correct_hash,
                size: 3,
                mime_type: "application/octet-stream".into(),
            },
            b"new".to_vec(),
            &asset.revision,
            None,
        )
        .unwrap();
    assert_ne!(replaced.revision, asset.revision);
    assert!(store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: asset.id,
                content_hash: replaced.content_hash,
                size: 3,
                mime_type: replaced.mime_type,
            },
            b"new".to_vec(),
            "stale-revision",
            None,
        )
        .is_err());
}

#[test]
fn asset_metadata_rename_profile_scope_and_replacement_are_consistent() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Portrait subject".into(),
            entity_type: Some("daena.lore:person".into()),
        })
        .unwrap();
    let first = store
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            filename: "first.png".into(),
            content_hash: "sha256:first".into(),
            size: 1,
            mime_type: "image/png".into(),
            path: "assets/images/original-first.png".into(),
            provenance: None,
        })
        .unwrap();
    let second = store
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: "lore".into(),
            filename: "second.webp".into(),
            content_hash: "sha256:second".into(),
            size: 1,
            mime_type: "image/webp".into(),
            path: "assets/images/original-second.webp".into(),
            provenance: None,
        })
        .unwrap();
    let other_namespace = store
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: "writing".into(),
            filename: "manuscript-cover.png".into(),
            content_hash: "sha256:writing".into(),
            size: 1,
            mime_type: "image/png".into(),
            path: "assets/images/manuscript-cover.png".into(),
            provenance: None,
        })
        .unwrap();

    assert_eq!(first.role, ASSET_ROLE_ATTACHMENT);
    assert_eq!(first.reference_scope, ASSET_REFERENCE_SCOPE_ENTITY);
    let first_profile = store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: first.id.clone(),
                filename: Some("portrait.png".into()),
                role: Some(ASSET_ROLE_PROFILE.into()),
                reference_scope: Some(ASSET_REFERENCE_SCOPE_PROJECT.into()),
            },
            &first.revision,
            None,
        )
        .unwrap();
    assert_eq!(first_profile.filename, "portrait.png");
    assert_eq!(
        first_profile.path,
        format!("assets/images/{}-portrait.png", first.id)
    );
    assert_eq!(first_profile.content_hash, first.content_hash);
    assert_eq!(first_profile.role, ASSET_ROLE_PROFILE);
    assert_eq!(first_profile.reference_scope, ASSET_REFERENCE_SCOPE_PROJECT);
    assert!(store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: first.id.clone(),
                filename: None,
                role: Some(ASSET_ROLE_ATTACHMENT.into()),
                reference_scope: None,
            },
            &first.revision,
            None,
        )
        .is_err());

    store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: other_namespace.id.clone(),
                filename: None,
                role: Some(ASSET_ROLE_PROFILE.into()),
                reference_scope: None,
            },
            &other_namespace.revision,
            None,
        )
        .unwrap();

    let second_profile = store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: second.id.clone(),
                filename: None,
                role: Some(ASSET_ROLE_PROFILE.into()),
                reference_scope: None,
            },
            &second.revision,
            None,
        )
        .unwrap();
    let assets = store.list_assets(entity.id).unwrap();
    assert_eq!(
        assets
            .iter()
            .filter(|asset| asset.namespace == "lore" && asset.role == ASSET_ROLE_PROFILE)
            .count(),
        1
    );
    assert_eq!(
        assets
            .iter()
            .filter(|asset| asset.namespace == "writing" && asset.role == ASSET_ROLE_PROFILE)
            .count(),
        1
    );
    assert_eq!(
        assets
            .iter()
            .find(|asset| asset.id == first.id)
            .unwrap()
            .role,
        ASSET_ROLE_ATTACHMENT
    );

    let replacement = b"replacement".to_vec();
    let replacement_hash = format!("sha256:{:x}", Sha256::digest(&replacement));
    let replaced = store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: second_profile.id,
                content_hash: replacement_hash,
                size: replacement.len() as i64,
                mime_type: "image/jpeg".into(),
            },
            replacement,
            &second_profile.revision,
            None,
        )
        .unwrap();
    assert_eq!(replaced.role, ASSET_ROLE_PROFILE);
    assert_eq!(replaced.reference_scope, ASSET_REFERENCE_SCOPE_ENTITY);
    assert_eq!(replaced.filename, second.filename);
    assert_eq!(replaced.path, second.path);
}

#[test]
fn asset_metadata_rejects_invalid_values_and_non_image_profiles() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Attachment owner".into(),
            entity_type: None,
        })
        .unwrap();
    let asset = store
        .register_asset(AssetInput {
            entity_id: entity.id,
            namespace: "lore".into(),
            filename: "notes.txt".into(),
            content_hash: "sha256:notes".into(),
            size: 5,
            mime_type: "text/plain".into(),
            path: "assets/files/notes.txt".into(),
            provenance: None,
        })
        .unwrap();

    for update in [
        AssetMetadataUpdate {
            asset_id: asset.id.clone(),
            filename: Some("../notes.txt".into()),
            role: None,
            reference_scope: None,
        },
        AssetMetadataUpdate {
            asset_id: asset.id.clone(),
            filename: None,
            role: Some("cover".into()),
            reference_scope: None,
        },
        AssetMetadataUpdate {
            asset_id: asset.id.clone(),
            filename: None,
            role: None,
            reference_scope: Some("global".into()),
        },
        AssetMetadataUpdate {
            asset_id: asset.id.clone(),
            filename: None,
            role: Some(ASSET_ROLE_PROFILE.into()),
            reference_scope: None,
        },
    ] {
        assert!(store
            .update_asset_metadata_with_request(update, &asset.revision, None)
            .is_err());
    }
}

fn checkpoint_delta_edit(store: &ProjectStore, id: &str, text: &str) {
    store
        .save_document(SaveDocument {
            entity_id: id.to_owned(),
            body: text.into(),
            format: None,
        })
        .unwrap();
}

fn inspector_value(id: &str, namespace: &str, key: &str, value: usize) -> FieldValue {
    FieldValue {
        entity_id: id.to_owned(),
        namespace: namespace.into(),
        key: key.into(),
        value: serde_json::json!({"count":value}),
        revision: String::new(),
    }
}

#[test]
fn checkpoint_delta_combines_first_document_and_inspector_namespaces() {
    let (root, store, id) = protected_checkpoint_fixture();
    let other = store
        .create_entity(CreateEntity {
            name: "New".into(),
            entity_type: None,
        })
        .unwrap()
        .id;
    store
        .connection
        .execute_batch(
            "INSERT INTO module_versions VALUES ('daena.lore',1);
         INSERT INTO module_namespaces VALUES ('daena.lore','lore');",
        )
        .unwrap();
    store
        .set_field(inspector_value(&id, "lore", "sibling", 4))
        .unwrap();
    store.flush_checkpoint("plugin ownership").unwrap();
    store
        .save_entry(SaveEntry {
            document: SaveDocument {
                entity_id: other.clone(),
                body: "First".into(),
                format: None,
            },
            fields: vec![
                inspector_value(&other, "lore", "rank", 1),
                inspector_value(&other, "draft.json", "n", 2),
            ],
        })
        .unwrap();
    checkpoint_delta_edit(&store, &id, "Another");
    for n in 1..4 {
        store
            .set_field(inspector_value(&id, "lore", "rank", n))
            .unwrap();
    }
    assert!(store.checkpoint_delta().unwrap().is_some());
    let generation = store.flush_checkpoint("mixed").unwrap();
    let path = root.join(format!("entities/{id}/fields/daena.lore--lore.json"));
    let fields: crate::storage::FieldsFile = crate::storage::read_json(&path).unwrap();
    assert_eq!(fields["rank"]["count"], 3);
    assert_eq!(fields["sibling"]["count"], 4);
    assert_eq!(
        store
            .export_complete_snapshot(
                &root,
                &store.runtime_project_manifest().unwrap(),
                &store.export_snapshot().unwrap(),
                generation
            )
            .unwrap(),
        0
    );
    store
        .connection
        .execute(
            "DELETE FROM entity_fields WHERE entity_id=?1 AND namespace='lore'",
            [&id],
        )
        .unwrap();
    assert!(store.checkpoint_delta().unwrap().is_some());
    let generation = store.flush_checkpoint("remove last field").unwrap();
    assert!(!path.exists());
    assert_eq!(
        store.trusted_checkpoint(&root).unwrap().0,
        crate::storage::build_checkpoint_manifest(&root, generation).unwrap()
    );
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert!(rebuilt.list_fields(id).unwrap().is_empty());
    assert_eq!(
        rebuilt.list_documents(other.clone()).unwrap()[0].body,
        "First\n"
    );
    let fields = rebuilt.list_fields(other).unwrap();
    assert_eq!(fields.len(), 2);
    assert!(fields
        .iter()
        .any(|f| f.namespace == "draft.json" && f.value["count"] == 2));
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_rolls_back_mixed_publication_and_rejects_unsafe_fields() {
    let (root, store, id) = protected_checkpoint_fixture();
    let files = canonical_files(&root);
    let marker = std::fs::read(root.join("checkpoint.json")).unwrap();
    checkpoint_delta_edit(&store, &id, "Newer");
    store
        .set_field(inspector_value(&id, "draft", "number", 3))
        .unwrap();
    assert!(store.checkpoint_delta().unwrap().is_some());
    store
        .connection
        .execute_batch(
            "CREATE TRIGGER reject_checkpoint BEFORE UPDATE OF exported_generation ON runtime_meta
        BEGIN SELECT RAISE(ABORT,'injected checkpoint failure'); END;",
        )
        .unwrap();
    assert!(store.flush_checkpoint("roll back").is_err());
    assert_eq!(files, canonical_files(&root));
    assert_eq!(marker, std::fs::read(root.join("checkpoint.json")).unwrap());
    store
        .connection
        .execute_batch("DROP TRIGGER reject_checkpoint")
        .unwrap();
    store.flush_checkpoint("retry").unwrap();
    store.trusted_checkpoint(&root).unwrap();
    let before = canonical_files(&root);
    let stray = root.join(format!("entities/{id}/fields/unexpected.json"));
    std::fs::write(&stray, b"{}").unwrap();
    let mut watch = CheckpointWatch::default();
    assert!(watch
        .verify(&store, &BTreeSet::from(["checkpoint.json".into()]))
        .is_err());
    std::fs::remove_file(stray).unwrap();
    for bad in ["../escape", "owner--name"] {
        store
            .set_field(inspector_value(&id, bad, "number", 1))
            .unwrap();
        assert!(store.checkpoint_delta().is_err());
        assert!(store.flush_checkpoint("invalid field").is_err());
        assert_eq!(before, canonical_files(&root));
        store
            .connection
            .execute("DELETE FROM entity_fields WHERE namespace=?1", [bad])
            .unwrap();
        store.flush_checkpoint("safe fields").unwrap();
    }
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn checkpoint_delta_validates_changed_layout_on_reopen() {
    let (root, store, id) = protected_checkpoint_fixture();
    drop(store);
    let document = root.join(format!("entities/{id}/document.md"));
    let moved = root.join("original.md");
    std::fs::rename(&document, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &document).unwrap();
    assert!(ProjectStore::open_directory(&root).is_err());
    assert_eq!(std::fs::read_to_string(moved).unwrap(), "Original\n");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_warm_startup_assets_and_watcher_use_verified_index() {
    use super::checkpoint_index::{supported_device, PROBES, READS};
    use crate::storage::LAYOUT_SCANS;
    let (root, store, id) = protected_checkpoint_fixture();
    let size = 1024 * 1024;
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "file.bin", "application/octet-stream"),
            vec![3; size],
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("with asset").unwrap();
    drop(store);
    let cached = supported_device(&root).is_some();
    #[cfg(target_os = "linux")]
    if cached {
        std::thread::sleep(Duration::from_millis(120));
        ProjectStore::open_directory(&root)
            .unwrap()
            .flush_checkpoint("warm stable timestamps")
            .unwrap();
    }
    READS.set((0, 0));
    LAYOUT_SCANS.set(0);
    let mut store = ProjectStore::open_directory(&root).unwrap();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    store.flush_checkpoint("startup").unwrap();
    let mut watch = CheckpointWatch::default();
    let initial = BTreeSet::from(["checkpoint.json".into()]);
    watch.verify(&store, &initial).unwrap();
    if cached {
        assert_eq!(READS.get(), (0, 0));
        assert_eq!(LAYOUT_SCANS.get(), 0);
    }
    PROBES.set(0);
    let known = BTreeSet::from([asset.path.clone()]);
    watch.verify(&store, &known).unwrap();
    if cached {
        assert_eq!(PROBES.get(), 1);
    }
    for n in 0..2 {
        checkpoint_delta_edit(&store, &id, &format!("Body {n}"));
        store
            .set_field(inspector_value(&id, "lore", "rank", n))
            .unwrap();
        store.flush_checkpoint("document and inspector").unwrap();
        watch.verify(&store, &known).unwrap();
    }
    if cached {
        assert_eq!(READS.get().1, 0);
        #[cfg(target_os = "macos")]
        assert_eq!(LAYOUT_SCANS.get(), 0);
    }
    store
        .connection
        .execute("UPDATE checkpoint_file_index SET data=x'00'", [])
        .unwrap();
    READS.set((0, 0));
    store.flush_checkpoint("bad hints").unwrap();
    assert_eq!(READS.get().1, size as u64 * 2);
    let empty = root.join("assets/files");
    std::fs::write(empty.join("extra"), b"outside").unwrap();
    assert!(watch.verify(&store, &initial).is_err());
    assert!(store.flush_checkpoint("extra path").is_err());
    std::fs::remove_file(empty.join("extra")).unwrap();
    let victim = root.join(&asset.path);
    let replacement = root.join("replacement");
    std::fs::write(&replacement, vec![4; size]).unwrap();
    std::fs::rename(&replacement, &victim).unwrap();
    assert!(watch.verify(&store, &known).is_err());
    std::fs::write(&victim, vec![3; size]).unwrap();
    watch.verify(&store, &known).unwrap();
    std::fs::write(root.join("checkpoint.json"), b"{}").unwrap();
    assert!(watch.verify(&store, &known).is_err());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_document_save_updates_home_order_after_rebuild() {
    let (root, store, id) = protected_checkpoint_fixture();
    let new = store
        .create_entity(CreateEntity {
            name: "Newer".into(),
            entity_type: None,
        })
        .unwrap();
    store.flush_checkpoint("new entry").unwrap();
    checkpoint_delta_edit(
        &store,
        &id,
        "Alpha  Bravo   Charlie\n\n<!-- note -->\n\nSee.[^fog]\n\n[^fog]: Chart.",
    );
    let updated = store.get_entity(&id).unwrap().unwrap().updated_at;
    assert!(updated > new.updated_at);
    assert!(store.checkpoint_delta().unwrap().is_some());
    store.flush_checkpoint("recent edit").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.get_entity(&id).unwrap().unwrap().updated_at,
        updated
    );
    assert_eq!(
        rebuilt.list_documents(id).unwrap()[0].body,
        "Alpha  Bravo   Charlie\n\n<!-- note -->\n\nSee.[^fog]\n\n[^fog]: Chart.\n"
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_matches_full_render_and_rebuild_after_coalesced_saves() {
    let (root, store, id) = protected_checkpoint_fixture();
    let attachment = store
        .register_asset_bytes_with_options(
            upload_input(&id, "test.txt", "text/plain"),
            b"asset".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("baseline with attachment").unwrap();
    drop(store);
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.checkpoint_delta().unwrap().is_some());
    // A clean barrier verifies the tree without acknowledging a new generation.
    store
        .connection
        .execute_batch(
            "CREATE TRIGGER block_record BEFORE UPDATE ON runtime_meta
         BEGIN SELECT RAISE(ABORT,'unexpected publication'); END;",
        )
        .unwrap();
    store.flush_checkpoint("unchanged after reopen").unwrap();
    store
        .connection
        .execute_batch("DROP TRIGGER block_record")
        .unwrap();

    for text in ["intermediate", "Final\r\ntext", "Final\ntext\n"] {
        checkpoint_delta_edit(&store, &id, text);
        assert!(store.checkpoint_delta().unwrap().is_some());
    }
    let generation = store.flush_checkpoint("coalesced document save").unwrap();
    let (tree, _) = store.trusted_checkpoint(&root).unwrap();
    assert_eq!(
        tree,
        crate::storage::build_checkpoint_manifest(&root, generation).unwrap()
    );
    let files = canonical_files(&root);
    assert_eq!(
        store
            .export_complete_snapshot(
                &root,
                &store.runtime_project_manifest().unwrap(),
                &store.export_snapshot().unwrap(),
                generation
            )
            .unwrap(),
        0
    );
    assert_eq!(files, canonical_files(&root));
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert!(rebuilt.checkpoint_delta().unwrap().is_none());
    assert_eq!(rebuilt.list_documents(id).unwrap()[0].body, "Final\ntext\n");
    assert_eq!(rebuilt.asset_bytes(attachment.id).unwrap(), b"asset");
    rebuilt
        .flush_checkpoint("first full export after rebuild")
        .unwrap();
    assert!(rebuilt.checkpoint_delta().unwrap().is_some());
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_tracks_multiple_entries_and_falls_back_for_untracked_edits() {
    let (root, store, id) = protected_checkpoint_fixture();
    let other = store
        .create_entity(CreateEntity {
            name: "Second".into(),
            entity_type: None,
        })
        .unwrap();
    checkpoint_delta_edit(&store, &other.id, "first write");
    assert!(store.checkpoint_delta().unwrap().is_none());
    store.flush_checkpoint("new entry").unwrap();
    checkpoint_delta_edit(&store, &id, "A");
    checkpoint_delta_edit(&store, &other.id, "B");
    assert!(store.checkpoint_delta().unwrap().is_some());
    store.flush_checkpoint("two documents").unwrap();
    checkpoint_delta_edit(&store, &id, "A again");
    store
        .update_entity(id.clone(), Some("Renamed".into()), None)
        .unwrap();
    assert!(store.checkpoint_delta().unwrap().is_none());
    store.flush_checkpoint("rename and edit").unwrap();
    // The normal generation trigger is independent of the optimization.
    store
        .connection
        .execute_batch("DROP TRIGGER checkpoint_document_edit_v2")
        .unwrap();
    checkpoint_delta_edit(&store, &id, "Untracked");
    assert!(store.checkpoint_delta().unwrap().is_none());
    store.flush_checkpoint("untracked update").unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join(format!("entities/{id}/document.md"))).unwrap(),
        "Untracked\n"
    );
    checkpoint_delta_edit(&store, &id, "Tracked again");
    assert!(store.checkpoint_delta().unwrap().is_some());
    store.flush_checkpoint("repaired tracking").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(
        rebuilt.list_documents(id.clone()).unwrap()[0].body,
        "Tracked again\n"
    );
    assert_eq!(rebuilt.get_entity(&id).unwrap().unwrap().name, "Renamed");
    assert_eq!(rebuilt.list_documents(other.id).unwrap()[0].body, "B\n");
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_keeps_a_newer_save_pending_during_publication() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    checkpoint_delta_edit(&store, &id, "Captured");
    let writer =
        ProjectStore::open_checkpoint_writer(project_database_path(&root), root.clone()).unwrap();
    let read = writer.connection.unchecked_transaction().unwrap();
    let captured = writer.content_generation().unwrap();
    checkpoint_delta_edit(&store, &id, "Newer");
    let delta = writer.checkpoint_delta().unwrap().unwrap();
    read.commit().unwrap();
    writer.export_delta(&root, captured, delta).unwrap();
    let path = root.join(format!("entities/{id}/document.md"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "Captured\n");
    assert_eq!(store.sync_summary().unwrap().state, "pending");
    assert_eq!(
        store
            .trusted_checkpoint(&root)
            .unwrap()
            .0
            .content_generation,
        captured
    );
    assert!(store.checkpoint_delta().unwrap().is_none());
    store.flush_checkpoint("catch up").unwrap();
    assert_eq!(std::fs::read_to_string(path).unwrap(), "Newer\n");
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    drop(writer);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_delta_verifies_same_size_asset_changes_on_clean_and_dirty_barriers() {
    let (root, store, id) = protected_checkpoint_fixture();
    let bytes = vec![7; 4 * 1024 * 1024];
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "data.bin", "application/octet-stream"),
            bytes.clone(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("baseline").unwrap();
    let portable = root.join(&asset.path);
    let runtime = runtime_asset_path(&root, &asset.content_hash).unwrap();
    for (n, path) in [&runtime, &portable, &runtime, &portable]
        .into_iter()
        .enumerate()
    {
        if n >= 2 {
            checkpoint_delta_edit(&store, &id, &format!("edit {n}"));
        }
        assert!(store.checkpoint_delta().unwrap().is_some());
        let before = std::fs::read(root.join("checkpoint.json")).unwrap();
        let mtime = path.metadata().unwrap().modified().unwrap();
        std::fs::write(path, vec![9; bytes.len()]).unwrap();
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert!(store.flush_checkpoint("same length damage").is_err());
        assert_eq!(std::fs::read(root.join("checkpoint.json")).unwrap(), before);
        assert_eq!(std::fs::read(path).unwrap()[0], 9);
        assert!(store.checkpoint_delta().unwrap().is_none());
        std::fs::write(path, &bytes).unwrap();
        store.flush_checkpoint("full retry after repair").unwrap();
    }
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn repeated_checkpoint_skips_unchanged_portable_files() {
    let root = std::env::temp_dir().join(format!("daena-checkpoint-skip-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    store
        .create_entity(CreateEntity {
            name: "Stable checkpoint".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    let generation = store.flush_checkpoint("initial checkpoint").unwrap();
    let manifest = store.runtime_project_manifest().unwrap();
    let snapshot = store.export_snapshot().unwrap();

    assert_eq!(
        store
            .export_complete_snapshot(&root, &manifest, &snapshot, generation)
            .unwrap(),
        0
    );
    let installed: crate::storage::CheckpointManifest =
        crate::storage::read_json(&root.join(crate::storage::CHECKPOINT_MANIFEST_FILE)).unwrap();
    let fully_rehashed = crate::storage::build_checkpoint_manifest(&root, generation).unwrap();
    assert_eq!(installed, fully_rehashed);
    assert!(crate::storage::checkpoint_manifest_from_sources(
        &root,
        generation,
        &[crate::storage::CanonicalSource {
            path: "entities/missing/entity.json".into(),
            content_hash: "sha256:missing".into(),
            format_version: crate::storage::PROJECT_FORMAT_VERSION,
        }],
        |relative| crate::storage::normalized_project_path(&root, relative),
    )
    .is_err());

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn entity_revision_batch_matches_point_revision() {
    let store = ProjectStore::in_memory().unwrap();
    let source = store
        .create_entity(CreateEntity {
            name: "Revision source".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    let target = store
        .create_entity(CreateEntity {
            name: "Revision target".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: source.id.clone(),
            body: "Revision body".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    store
        .set_field(FieldValue {
            entity_id: source.id.clone(),
            namespace: "test".into(),
            key: "value".into(),
            value: serde_json::json!("revision field"),
            revision: String::new(),
        })
        .unwrap();
    store
        .create_relationship(RelationshipInput {
            source_id: source.id.clone(),
            target_id: target.id,
            relationship_type: "references".into(),
            metadata: None,
        })
        .unwrap();

    let listed = store
        .list_entities()
        .unwrap()
        .into_iter()
        .find(|entity| entity.id == source.id)
        .unwrap();
    assert_eq!(
        listed.revision,
        store.revision_for_entity(&source.id).unwrap()
    );
}

#[test]
fn entity_revision_tracks_asset_role_and_reference_scope() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Revision asset owner".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    let asset = store
        .register_asset(AssetInput {
            entity_id: entity.id.clone(),
            namespace: "test".into(),
            filename: "portrait.png".into(),
            content_hash: "sha256:portrait".into(),
            size: 8,
            mime_type: "image/png".into(),
            path: "assets/images/portrait.png".into(),
            provenance: None,
        })
        .unwrap();
    let before = store
        .list_entities()
        .unwrap()
        .into_iter()
        .find(|candidate| candidate.id == entity.id)
        .unwrap()
        .revision;

    store
        .update_asset_metadata_with_request(
            AssetMetadataUpdate {
                asset_id: asset.id,
                filename: None,
                role: Some(ASSET_ROLE_PROFILE.into()),
                reference_scope: Some(ASSET_REFERENCE_SCOPE_PROJECT.into()),
            },
            &asset.revision,
            None,
        )
        .unwrap();

    let after = store
        .list_entities()
        .unwrap()
        .into_iter()
        .find(|candidate| candidate.id == entity.id)
        .unwrap()
        .revision;
    assert_ne!(after, before);
    assert_eq!(after, store.revision_for_entity(&entity.id).unwrap());
}

#[test]
#[ignore = "manual large-project storage benchmark"]
fn large_snapshot_rebuild_import_benchmark() {
    const ENTITY_COUNT: usize = 10_000;
    let seed = ProjectStore::in_memory().unwrap();
    let mut snapshot = seed.export_snapshot().unwrap();
    for index in 0..ENTITY_COUNT {
        let id = Uuid::new_v4().to_string();
        let timestamp = "2026-01-01T00:00:00Z".to_string();
        snapshot.entities.push(Entity {
            id: id.clone(),
            name: format!("Entity {index:05}"),
            entity_type: Some("benchmark".into()),
            deleted: false,
            created_at: timestamp.clone(),
            updated_at: timestamp.clone(),
            revision: String::new(),
        });
        snapshot.documents.push(Document {
            id: Uuid::new_v4().to_string(),
            entity_id: id.clone(),
            format: "markdown".into(),
            body: format!("# Entity {index}\n\nRepresentative benchmark content.\n"),
            updated_at: timestamp,
            revision: String::new(),
        });
        snapshot.fields.push(FieldValue {
            entity_id: id,
            namespace: "benchmark".into(),
            key: "index".into(),
            value: serde_json::json!(index),
            revision: String::new(),
        });
    }

    let old_like_store = ProjectStore::in_memory().unwrap();
    let old_like_started = std::time::Instant::now();
    let payload = serde_json::to_string(&snapshot).unwrap();
    old_like_store
        .import_json_with_mode_and_sync_with_request_and_search(&payload, true, false, None, false)
        .unwrap();
    let old_like_elapsed = old_like_started.elapsed();

    let direct_store = ProjectStore::in_memory().unwrap();
    let direct_started = std::time::Instant::now();
    direct_store
        .import_snapshot_with_mode_and_sync_with_request_and_search(
            &snapshot, true, false, None, false,
        )
        .unwrap();
    let direct_elapsed = direct_started.elapsed();
    let page_started = std::time::Instant::now();
    let page = direct_store
        .query_entities(EntityListQuery {
            limit: Some(100),
            ..EntityListQuery::default()
        })
        .unwrap();
    let page_elapsed = page_started.elapsed();
    let full_list_started = std::time::Instant::now();
    let full_list_count = direct_store.list_entities().unwrap().len();
    let full_list_elapsed = full_list_started.elapsed();

    eprintln!(
        "large snapshot ({ENTITY_COUNT} entities/documents/fields): JSON import {old_like_elapsed:?}, direct import {direct_elapsed:?}, 100-entity page {page_elapsed:?}, full revision list {full_list_elapsed:?}"
    );
    assert_eq!(page.items.len(), 100);
    assert_eq!(full_list_count, ENTITY_COUNT);
}

fn report_checkpoint_latency(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let p = |percent: usize| {
        samples[(samples.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1000.0
    };
    eprintln!("{label}: median {:.3} ms, p95 {:.3} ms", p(50), p(95));
}

#[test]
#[ignore = "manual writer latency, logical space and receipt cost benchmark"]
fn checkpoint_review_space_benchmark() {
    use std::time::Instant;
    // File lengths include separate names for hard links. Sampling can miss
    // transient files. This measures neither allocated blocks nor free space.
    fn lengths(dir: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some(if meta.is_dir() {
                    lengths(&entry.path())
                } else {
                    meta.len()
                })
            })
            .sum()
    }
    fn measure<T>(root: &Path, label: &str, op: impl FnOnce() -> T) -> T {
        let baseline = lengths(root);
        let (stop, rx) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            let sampler = scope.spawn(move || {
                let mut peak = baseline;
                while rx
                    .recv_timeout(Duration::from_millis(2))
                    .is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Timeout)
                {
                    peak = peak.max(lengths(root));
                }
                peak.max(lengths(root))
            });
            let start = Instant::now();
            let result = op();
            let elapsed = start.elapsed();
            drop(stop);
            let extra = sampler.join().unwrap() - baseline;
            eprintln!(
                "{label}: {elapsed:?}, sampled extra {:.2} MiB",
                extra as f64 / 1048576.0
            );
            result
        })
    }
    fn receipts(store: &ProjectStore, state: &str) -> (usize, usize) {
        store.connection.query_row("SELECT count(*), sum(length(request_id)+length(result)+length(fingerprint)+length(committed_at)+length(state))
            FROM mutation_receipts WHERE state=?1 AND request_id LIKE 'daea0000-%'",[state],|row|Ok((row.get(0)?,row.get(1)?))).unwrap()
    }
    let (root, mut store, id) = protected_checkpoint_fixture();
    store
        .register_asset_bytes_with_options(
            upload_input(&id, "large.bin", "application/octet-stream"),
            vec![42; 32 * 1024 * 1024],
            None,
            None,
        )
        .unwrap();
    let mut revision = store.list_documents(id.clone()).unwrap()[0]
        .revision
        .clone();
    for i in 0..1000 {
        let request = format!("daea0000-0000-4000-8000-{i:012}");
        revision = store
            .save_entry_with_options(
                SaveEntry {
                    document: SaveDocument {
                        entity_id: id.clone(),
                        body: format!("Edit {i}"),
                        format: None,
                    },
                    fields: vec![],
                },
                Some(&revision),
                Some(&request),
            )
            .unwrap()
            .document_revision;
    }
    store.flush_checkpoint("benchmark baseline").unwrap();
    let completed = receipts(&store, "completed");
    let out = root.join(".daena/backups");
    measure(&root, "recovery backup", || {
        store.recovery_backup_to(&out).unwrap()
    });
    measure(&root, "portable backup", || {
        store.portable_backup_to(&out).unwrap()
    });
    let payload = serde_json::to_string(&store.export_snapshot().unwrap()).unwrap();
    measure(&root, "replace snapshot", || {
        store.restore_payload(&payload).unwrap()
    });
    let invalidated = receipts(&store, "invalidated");
    assert_eq!((completed.0, invalidated.0), (1000, 1000));
    eprintln!(
        "1000 receipt text lengths: {} completed, {} invalidated",
        completed.1, invalidated.1
    );
    store.flush_checkpoint("after replacement").unwrap();
    std::fs::write(
        root.join(format!("entities/{id}/document.md")),
        b"External edit\n",
    )
    .unwrap();
    let review = measure(&root, "review", || store.review_checkpoint().unwrap());
    measure(&root, "preserve both and apply external", || {
        store
            .resolve_checkpoint(&review.token, CheckpointChoice::External)
            .unwrap()
    });
    store.flush_checkpoint("resolved").unwrap();
    assert_eq!(store.list_documents(id).unwrap()[0].body, "External edit\n");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "manual mixed entry checkpoint and watcher benchmark"]
fn checkpoint_delta_batch_benchmark() {
    use std::time::Instant;
    let (root, mut store, id) = protected_checkpoint_fixture();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    let mut ids = vec![id];
    for i in 1..100 {
        let id = store
            .create_entity(CreateEntity {
                name: format!("Other {i}"),
                entity_type: None,
            })
            .unwrap()
            .id;
        checkpoint_delta_edit(&store, &id, "Initial");
        ids.push(id);
    }
    for id in &ids[..8] {
        store
            .set_field(inspector_value(id, "profile", "rank", 0))
            .unwrap();
    }
    store.flush_checkpoint("baseline").unwrap();
    let known = BTreeSet::from([format!("entities/{}/document.md", ids[0])]);
    let mut full = Vec::new();
    let mut incremental = Vec::new();
    let mut initial = Vec::new();
    let mut event = Vec::new();
    for n in 1..=40 {
        for id in &ids[..8] {
            checkpoint_delta_edit(&store, id, &format!("Batch {n}"));
            store
                .set_field(inspector_value(id, "profile", "rank", n))
                .unwrap();
        }
        assert!(store.checkpoint_delta().unwrap().is_some());
        let times = if n % 2 == 0 {
            store
                .connection
                .execute("DELETE FROM checkpoint_base", [])
                .unwrap();
            &mut full
        } else {
            &mut incremental
        };
        let start = Instant::now();
        store.flush_checkpoint("publish batch").unwrap();
        times.push(start.elapsed());
        if n % 2 == 1 {
            let mut watch = CheckpointWatch::default();
            let start = Instant::now();
            watch
                .verify(
                    &ProjectStore::open_read_only(&root).unwrap(),
                    &BTreeSet::from(["checkpoint.json".into()]),
                )
                .unwrap();
            initial.push(start.elapsed());
            let start = Instant::now();
            watch
                .verify(&ProjectStore::open_read_only(&root).unwrap(), &known)
                .unwrap();
            event.push(start.elapsed());
        }
    }
    report_checkpoint_latency("8 documents + 8 inspector namespaces / 100, full", full);
    report_checkpoint_latency(
        "8 documents + 8 inspector namespaces / 100, incremental",
        incremental,
    );
    report_checkpoint_latency("initial watcher verification", initial);
    report_checkpoint_latency("one known watcher path", event);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "manual save and checkpoint latency benchmark"]
fn save_checkpoint_latency_benchmark() {
    use std::time::Instant;

    fn measure<T>(samples: &mut Vec<Duration>, op: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = op();
        samples.push(start.elapsed());
        result
    }
    for (entries, mib) in [(100, 0), (1, 32)] {
        let (root, mut store, id) = protected_checkpoint_fixture();
        for i in 1..entries {
            let other = store
                .create_entity(CreateEntity {
                    name: format!("Other {i}"),
                    entity_type: None,
                })
                .unwrap();
            store
                .save_document(SaveDocument {
                    entity_id: other.id,
                    body: "Other text".into(),
                    format: None,
                })
                .unwrap();
        }
        let asset = (mib > 0).then(|| {
            store
                .register_asset_bytes_with_options(
                    upload_input(&id, "large.bin", "application/octet-stream"),
                    vec![0x5a; mib * 1024 * 1024],
                    None,
                    None,
                )
                .unwrap()
        });
        let manuscript = "A short line of manuscript text.\n".repeat(5120);
        store
            .save_document(SaveDocument {
                entity_id: id.clone(),
                body: manuscript.clone(),
                format: None,
            })
            .unwrap();
        store.flush_checkpoint("warm up").unwrap();
        let mut revision = store.list_documents(id.clone()).unwrap()[0]
            .revision
            .clone();
        let (mut save, mut dirty, mut clean, mut startup, mut portable, mut runtime) =
            Default::default();
        let handle = store.checkpoint_handle().unwrap();
        for n in 0..20 {
            let input = SaveEntry {
                document: SaveDocument {
                    entity_id: id.clone(),
                    body: format!("{manuscript}Edit {n}"),
                    format: None,
                },
                fields: vec![],
            };
            let request = Uuid::new_v4().to_string();
            revision = measure(&mut save, || {
                store
                    .save_entry_with_options(input, Some(&revision), Some(&request))
                    .unwrap()
            })
            .document_revision;
            let g = measure(&mut dirty, || {
                handle.flush_checkpoint("after edit").unwrap()
            });
            assert_eq!(
                measure(&mut clean, || handle
                    .flush_checkpoint("clean barrier")
                    .unwrap()),
                g
            );
            let (tree, _) = measure(&mut portable, || store.trusted_checkpoint(&root).unwrap());
            assert_eq!(tree.content_generation, g);
            if let Some(asset) = &asset {
                let path = runtime_asset_path(&root, &asset.content_hash).unwrap();
                let (hash, _) = measure(&mut runtime, || streamed_file_digest(&path).unwrap());
                assert_eq!(hash, asset.content_hash);
            }
        }
        drop(handle);
        for _ in 0..20 {
            drop(store);
            store = measure(&mut startup, || {
                let opened = ProjectStore::open_directory(&root).unwrap();
                opened
                    .checkpoint_handle()
                    .unwrap()
                    .flush_checkpoint("startup")
                    .unwrap();
                opened
            });
        }
        assert_eq!(store.list_documents(id).unwrap()[0].revision, revision);
        eprintln!(
            "20 samples, {entries} entries, {mib} MiB attachment, {} byte body",
            manuscript.len()
        );
        report_checkpoint_latency("entry acknowledgement", save);
        report_checkpoint_latency("edited checkpoint", dirty);
        report_checkpoint_latency("clean checkpoint", clean);
        report_checkpoint_latency("open + checkpoint", startup);
        report_checkpoint_latency("single portable verification", portable);
        if asset.is_some() {
            report_checkpoint_latency("single runtime asset verification", runtime);
        }
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
#[ignore = "manual large-asset checkpoint benchmark"]
fn large_asset_checkpoint_hashing_benchmark() {
    use std::io::Write as _;

    const ASSET_MIB: usize = 32;
    let root = std::env::temp_dir().join(format!("daena-large-asset-{}", Uuid::new_v4()));
    let source = std::env::temp_dir().join(format!("daena-large-asset-{}.bin", Uuid::new_v4()));
    let mut source_file = std::fs::File::create(&source).unwrap();
    let block = vec![0x5a_u8; 1024 * 1024];
    for _ in 0..ASSET_MIB {
        source_file.write_all(&block).unwrap();
    }
    source_file.sync_all().unwrap();

    let store = ProjectStore::open_directory(&root).unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Large asset owner".into(),
            entity_type: Some("daena.maps:world-map".into()),
        })
        .unwrap();
    store
        .register_asset_file(AssetFileInput {
            entity_id: entity.id.clone(),
            namespace: "benchmark".into(),
            source_path: source.to_string_lossy().into_owned(),
            filename: "large-map.bin".into(),
            mime_type: "application/octet-stream".into(),
            provenance: None,
        })
        .unwrap();
    store.flush_checkpoint("initial large asset").unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id,
            body: "Checkpoint mutation".into(),
            format: Some("markdown".into()),
        })
        .unwrap();

    let checkpoint_started = std::time::Instant::now();
    let generation = store.flush_checkpoint("large asset benchmark").unwrap();
    let checkpoint_elapsed = checkpoint_started.elapsed();
    let redundant_rehash_started = std::time::Instant::now();
    crate::storage::build_checkpoint_manifest(&root, generation).unwrap();
    let redundant_rehash_elapsed = redundant_rehash_started.elapsed();
    eprintln!(
        "large asset checkpoint ({ASSET_MIB} MiB): verified export {checkpoint_elapsed:?}, standalone inventory scan {redundant_rehash_elapsed:?}"
    );

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_file(source).unwrap();
}

#[test]
fn search_updates_only_the_changed_source_row() {
    let store = ProjectStore::in_memory().unwrap();
    let entity = store
        .create_entity(CreateEntity {
            name: "Granular search".into(),
            entity_type: Some("note".into()),
        })
        .unwrap();
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "First document".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    for (key, value) in [("first", "alpha"), ("second", "beta")] {
        store
            .set_field(FieldValue {
                entity_id: entity.id.clone(),
                namespace: "test".into(),
                key: key.into(),
                value: serde_json::json!(value),
                revision: String::new(),
            })
            .unwrap();
    }
    let rowids = |store: &ProjectStore| {
        store
            .connection
            .prepare("SELECT source_key,rowid FROM world_search WHERE entity_id=?1")
            .unwrap()
            .query_map(params![entity.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .unwrap()
            .collect::<Result<BTreeMap<_, _>, _>>()
            .unwrap()
    };
    let before_document = rowids(&store);
    store
        .save_document(SaveDocument {
            entity_id: entity.id.clone(),
            body: "Second document".into(),
            format: Some("markdown".into()),
        })
        .unwrap();
    let after_document = rowids(&store);
    assert_eq!(before_document["entity"], after_document["entity"]);
    assert_eq!(
        before_document["field:test/first"],
        after_document["field:test/first"]
    );
    assert_eq!(
        before_document["field:test/second"],
        after_document["field:test/second"]
    );
    let document_key = before_document
        .keys()
        .find(|key| key.starts_with("document:"))
        .unwrap();
    assert_ne!(before_document[document_key], after_document[document_key]);

    store
        .set_field(FieldValue {
            entity_id: entity.id.clone(),
            namespace: "test".into(),
            key: "first".into(),
            value: serde_json::json!("updated"),
            revision: String::new(),
        })
        .unwrap();
    let after_field = rowids(&store);
    assert_ne!(
        after_document["field:test/first"],
        after_field["field:test/first"]
    );
    assert_eq!(
        after_document["field:test/second"],
        after_field["field:test/second"]
    );

    store
        .update_entity(entity.id.clone(), Some("Renamed search".into()), None)
        .unwrap();
    let after_entity = rowids(&store);
    assert_ne!(after_field["entity"], after_entity["entity"]);
    assert_eq!(after_field[document_key], after_entity[document_key]);
    assert_eq!(
        after_field["field:test/first"],
        after_entity["field:test/first"]
    );
    assert_eq!(
        after_field["field:test/second"],
        after_entity["field:test/second"]
    );
}

#[test]
fn search_projection_repairs_missing_maintenance_triggers() {
    let store = ProjectStore::in_memory().unwrap();
    store
        .connection
        .execute_batch("DROP TRIGGER entities_search_deleted")
        .unwrap();

    store.ensure_search_projection().unwrap();

    let trigger_exists: bool = store
        .connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='trigger' AND name='entities_search_deleted')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(trigger_exists);
}

#[test]
fn entity_scoped_reads_use_covering_indexes() {
    let store = ProjectStore::in_memory().unwrap();
    let query_plan = |sql: &str| {
        store
            .connection
            .prepare(sql)
            .unwrap()
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join("\n")
    };

    assert!(query_plan("EXPLAIN QUERY PLAN SELECT id,entity_id,format,body,updated_at FROM documents WHERE entity_id='entity' ORDER BY updated_at DESC").contains("documents_entity_updated_idx"));
    assert!(query_plan("EXPLAIN QUERY PLAN SELECT id,entity_id,namespace,filename,content_hash,size,mime_type,path,created_at FROM assets WHERE entity_id='entity' ORDER BY created_at").contains("assets_entity_created_idx"));
    assert!(query_plan("EXPLAIN QUERY PLAN SELECT id,name FROM entities WHERE deleted=0 ORDER BY name COLLATE NOCASE,id LIMIT 100").contains("entities_live_name_nocase_idx"));
    assert!(query_plan("EXPLAIN QUERY PLAN SELECT id,name FROM entities WHERE deleted=0 AND entity_type='map' ORDER BY name COLLATE NOCASE,id LIMIT 100").contains("entities_live_type_name_nocase_idx"));
}

#[test]
fn image_map_import_layer_mutations_and_checkpoint_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-image-map-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let png = crate::maps::encode_transparent_png(8, 6).unwrap();
    let imported = store
        .import_image_map(
            "Atlas".into(),
            png.clone(),
            "image/png".into(),
            "atlas.png".into(),
            None,
        )
        .unwrap();
    assert_eq!(
        imported.entity.entity_type.as_deref(),
        Some(crate::maps::MAP_ENTITY_TYPE)
    );
    let descriptor = store
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        descriptor.value["provider"]["id"],
        crate::maps::VECTOR_PROVIDER
    );
    assert_eq!(descriptor.value["sourceAssetId"], imported.source.id);
    assert_eq!(descriptor.value["previewAssetId"], imported.preview.id);
    assert_eq!(descriptor.value["coordinateSpace"]["kind"], "image");
    assert_eq!(
        descriptor.value["coordinateSpace"]["extent"],
        serde_json::json!([0, 0, 8, 6])
    );
    assert_eq!(imported.source.mime_type, crate::maps::VECTOR_MIME);
    assert_eq!(imported.preview.mime_type, "image/png");

    let jpeg_map = store
        .import_image_map(
            "Photo".into(),
            crate::maps::image::VALID_JPEG.to_vec(),
            "image/jpeg".into(),
            "photo.jpg".into(),
            None,
        )
        .unwrap();
    assert_eq!(jpeg_map.preview.mime_type, "image/jpeg");

    let unsafe_svg = b"<svg viewBox=\"0 0 10 10\"><script>alert(1)</script></svg>".to_vec();
    assert!(store
        .import_image_map(
            "Bad".into(),
            unsafe_svg,
            "image/svg+xml".into(),
            "bad.svg".into(),
            None
        )
        .unwrap_err()
        .to_string()
        .contains("unsupported active"));

    let overlay = crate::maps::encode_transparent_png(4, 3).unwrap();
    let attached = store
        .attach_map_raster_asset(
            imported.entity.id.clone(),
            overlay,
            "image/png".into(),
            "overlay.png".into(),
            None,
        )
        .unwrap();
    assert_eq!(attached.width, 4);
    assert_eq!(attached.height, 3);
    assert_eq!(attached.asset.entity_id, imported.entity.id);
    let layers_unchanged = store
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(
        layers_unchanged.value["layers"].as_array().unwrap().len(),
        0
    );
    let unsafe_overlay = b"<svg viewBox=\"0 0 10 10\"><script>alert(1)</script></svg>".to_vec();
    assert!(store
        .attach_map_raster_asset(
            imported.entity.id.clone(),
            unsafe_overlay,
            "image/svg+xml".into(),
            "bad.svg".into(),
            None
        )
        .unwrap_err()
        .to_string()
        .contains("unsupported active"));
    assert!(store
        .attach_map_raster_asset(
            imported.entity.id.clone(),
            vec![0_u8; crate::maps::image::IMAGE_MAX_ENCODED_BYTES + 1],
            "image/png".into(),
            "huge.png".into(),
            None
        )
        .unwrap_err()
        .to_string()
        .contains("encoded-byte budget"));

    let request_id = Uuid::new_v4().to_string();
    let layers_revision = store
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap()
        .revision;
    let created = store
        .create_raster_layer(
            imported.entity.id.clone(),
            "Ink".into(),
            &layers_revision,
            Some(&request_id),
        )
        .unwrap();
    assert!(!created.layers.revision.is_empty());
    assert!(!created.asset.as_ref().unwrap().revision.is_empty());
    let retried = store
        .create_raster_layer(
            imported.entity.id.clone(),
            "Ink".into(),
            &layers_revision,
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(created.layer_id, retried.layer_id);
    assert_eq!(
        created.asset.as_ref().unwrap().id,
        retried.asset.as_ref().unwrap().id
    );
    assert_eq!(created.layers.revision, retried.layers.revision);
    assert!(store
        .create_raster_layer(
            imported.entity.id.clone(),
            "Other".into(),
            &layers_revision,
            Some(&request_id),
        )
        .unwrap_err()
        .to_string()
        .contains("request ID"));

    assert!(store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: imported.preview.id.clone(),
                content_hash: crate::maps::image::content_hash(&png),
                size: png.len() as i64,
                mime_type: "image/png".into(),
            },
            png.clone(),
            &store.asset(imported.preview.id.clone()).unwrap().revision,
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("cannot be replaced"));

    let stale = store.create_raster_layer(
        imported.entity.id.clone(),
        "Other".into(),
        "not-a-revision",
        None,
    );
    assert!(stale.unwrap_err().to_string().contains("revision"));

    let layers_revision = created.layers.revision.clone();
    let updated = store
        .update_map_layer(
            imported.entity.id.clone(),
            created.layer_id.clone(),
            RasterLayerUpdate {
                name: Some("Coast".into()),
                order: Some(3),
                default_visible: Some(false),
                opacity: Some(0.25),
                locked: Some(true),
                style: None,
                selector: None,
            },
            &layers_revision,
            None,
        )
        .unwrap();
    assert_eq!(updated.layers.value["layers"][0]["name"], "Coast");
    assert_eq!(updated.layers.value["layers"][0]["opacity"], 0.25);

    let painted = crate::maps::encode_transparent_png(8, 6).unwrap();
    let raster_id = created.asset.as_ref().unwrap().id.clone();
    store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: raster_id.clone(),
                content_hash: crate::maps::image::content_hash(&painted),
                size: painted.len() as i64,
                mime_type: "image/png".into(),
            },
            painted,
            &store.asset(raster_id.clone()).unwrap().revision,
            None,
        )
        .unwrap();
    let wrong_size = crate::maps::encode_transparent_png(2, 2).unwrap();
    assert!(store
        .replace_asset_bytes_with_request(
            AssetReplaceInput {
                asset_id: raster_id.clone(),
                content_hash: crate::maps::image::content_hash(&wrong_size),
                size: wrong_size.len() as i64,
                mime_type: "image/png".into(),
            },
            wrong_size,
            &store.asset(raster_id.clone()).unwrap().revision,
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("dimensions"));

    store.flush_checkpoint("image map export").unwrap();
    let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
        &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
    )
    .unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    let before = canonical_files(&root);
    let source_hash = store
        .asset(imported.source.id.clone())
        .unwrap()
        .content_hash;
    let layer_hash = store.asset(raster_id.clone()).unwrap().content_hash;
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), before);
    assert_eq!(
        rebuilt
            .asset(imported.source.id.clone())
            .unwrap()
            .content_hash,
        source_hash
    );
    assert_eq!(
        rebuilt.asset(raster_id.clone()).unwrap().content_hash,
        layer_hash
    );
    let layers = rebuilt
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(layers.value["layers"].as_array().unwrap().len(), 1);
    assert_eq!(layers.value["layers"][0]["rasterAssetId"], raster_id);

    rebuilt
        .delete_raster_layer(
            imported.entity.id.clone(),
            created.layer_id.clone(),
            &layers.revision,
            None,
        )
        .unwrap();
    assert!(rebuilt.asset(raster_id).is_err());
    let leftover = rebuilt
        .list_fields(imported.entity.id)
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(leftover.value["layers"].as_array().unwrap().len(), 0);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

fn vector_generation() -> serde_json::Value {
    serde_json::json!({
        "id": "daena-landmass",
        "version": 1,
        "seed": 831429,
        "settings": {
            "landPercent": 40,
            "continentCount": 3,
            "coastlineRoughness": "medium",
            "islandFrequency": "medium"
        }
    })
}

fn vector_candidate() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "properties": {},
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [0.0, 0.0]]]
            }
        }]
    }))
    .unwrap()
}

#[test]
fn vector_map_import_geojson_as_readonly_base() {
    let root = std::env::temp_dir().join(format!("daena-vector-import-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let geojson = serde_json::to_vec(&serde_json::json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "id": "018f89ec-25fc-7816-8b47-6f80905f2869",
            "properties": {"name": "Pearl Gate", "code":1, "population":100, "active":true},
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [0.0, 0.0]]]
            }
        }]
    }))
    .unwrap();
    let request_id = Uuid::new_v4().to_string();
    let imported = store
        .import_vector_map("Imported".into(), geojson.clone(), Some(&request_id))
        .unwrap();
    let retried = store
        .import_vector_map("Imported".into(), geojson, Some(&request_id))
        .unwrap();
    assert_eq!(imported.entity.id, retried.entity.id);
    let descriptor = store
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        descriptor.value["provider"]["id"],
        crate::maps::VECTOR_PROVIDER
    );
    assert!(descriptor.value.get("generation").is_none());
    let canonical = store.asset_bytes(imported.source.id.clone()).unwrap();
    crate::maps::vector::require_canonical_bytes(
        std::path::Path::new("assets/maps/map.geojson"),
        &canonical,
        &std::collections::BTreeSet::new(),
    )
    .unwrap();
    let stored: serde_json::Value = serde_json::from_slice(&canonical).unwrap();
    let properties = &stored["features"][0]["properties"]["daena"];
    assert_eq!(properties["name"], "Pearl Gate");
    assert_eq!(
        properties["custom"],
        serde_json::json!({"code":1, "population":100, "active":true})
    );
    assert_eq!(
        stored["features"][0]["properties"]["daena"]["layerId"],
        "base"
    );
    assert_eq!(
        stored["features"][0]["properties"]["daena"]["semanticType"],
        "land"
    );
    assert_ne!(
        stored["features"][0]["id"],
        "018f89ec-25fc-7816-8b47-6f80905f2869"
    );
    assert!(store
        .import_vector_map(
            "Bad".into(),
            serde_json::to_vec(&serde_json::json!({
                "type": "FeatureCollection",
                "features": [{
                    "type": "Feature",
                    "properties": {},
                    "geometry": {"type": "Point", "coordinates": [1.0, 2.0]}
                }]
            }))
            .unwrap(),
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("Keep only Polygon and MultiPolygon features"));
    store.flush_checkpoint("vector import").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.asset_bytes(imported.source.id).unwrap(), canonical);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn vector_map_accept_replace_layer_delete_and_checkpoint_rebuild() {
    let root = std::env::temp_dir().join(format!("daena-vector-map-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let candidate = vector_candidate();
    let request_id = Uuid::new_v4().to_string();
    let accepted = store
        .accept_vector_map(
            "World".into(),
            candidate.clone(),
            vector_generation(),
            Some(&request_id),
        )
        .unwrap();
    let retried = store
        .accept_vector_map(
            "World".into(),
            candidate.clone(),
            vector_generation(),
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(accepted.entity.id, retried.entity.id);
    assert_eq!(accepted.source.id, retried.source.id);
    assert_eq!(
        accepted.entity.entity_type.as_deref(),
        Some(crate::maps::MAP_ENTITY_TYPE)
    );
    let descriptor = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        descriptor.value["provider"]["id"],
        crate::maps::VECTOR_PROVIDER
    );
    let canonical = store.asset_bytes(accepted.source.id.clone()).unwrap();
    crate::maps::vector::require_canonical_bytes(
        std::path::Path::new("assets/maps/map.geojson"),
        &canonical,
        &std::collections::BTreeSet::new(),
    )
    .unwrap();
    let stored: serde_json::Value = serde_json::from_slice(&canonical).unwrap();
    assert_eq!(
        stored["features"][0]["properties"]["daena"]["layerId"],
        "base"
    );
    assert_eq!(
        stored["features"][0]["properties"]["daena"]["semanticType"],
        "land"
    );

    let layers_revision = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap()
        .revision;
    let created = store
        .create_vector_layer(
            accepted.entity.id.clone(),
            "Countries".into(),
            &layers_revision,
            None,
            None,
        )
        .unwrap();
    assert_eq!(created.layers.value["layers"][0]["kind"], "vector");
    assert!(created.asset.is_none());

    let source = store.asset(accepted.source.id.clone()).unwrap();
    let feature_id = Uuid::new_v4().to_string();
    let layer_id = created.layer_id.clone();
    let authored = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            serde_json::from_slice::<serde_json::Value>(&canonical).unwrap()["features"][0],
            {
                "type": "Feature",
                "id": feature_id,
                "properties": {"daena": {"layerId": layer_id, "semanticType": "region", "name": "West", "style": null, "label": null, "custom": {}}},
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0], [4.0, 4.0]]]
                }
            }
        ]
    });
    let authored_bytes = serde_json::to_vec(&authored).unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&authored_bytes));
    let replaced = store
        .replace_vector_source(
            accepted.source.id.clone(),
            authored_bytes.clone(),
            upload_hash.clone(),
            &source.revision,
            None,
        )
        .unwrap();
    assert_ne!(replaced.source.content_hash, upload_hash);
    assert_eq!(
        replaced.source.content_hash,
        format!(
            "sha256:{:x}",
            Sha256::digest(
                crate::maps::vector::canonicalize_committed(
                    &authored_bytes,
                    &crate::maps::vector::layer_ids_from_layers_field(&created.layers.value)
                )
                .unwrap()
            )
        )
    );
    assert!(store
        .replace_vector_source(
            accepted.source.id.clone(),
            authored_bytes.clone(),
            upload_hash,
            "stale-revision",
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("revision"));

    let place = store
        .create_entity(CreateEntity {
            name: "West".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    store
        .upsert_map_location(
            place.id.clone(),
            crate::maps::LocationReference {
                id: Uuid::new_v4().to_string(),
                map_entity_id: accepted.entity.id.clone(),
                role: "region".into(),
                label: "West".into(),
                anchor: crate::maps::Anchor::ProviderFeature {
                    provider: crate::maps::VECTOR_PROVIDER.into(),
                    feature_kind: "geojson-feature".into(),
                    feature_id: feature_id.clone(),
                    fallback_point: crate::maps::Point(0.5, 0.5),
                },
                validity: crate::maps::Validity {
                    from: None,
                    to: None,
                },
            },
            None,
        )
        .unwrap();
    let linked = store
        .map_location_projection(accepted.entity.id.clone())
        .unwrap();
    assert_eq!(linked[0]["resolution"], "resolved");

    let count_mismatch = store.delete_vector_layer(
        accepted.entity.id.clone(),
        created.layer_id.clone(),
        &created.layers.revision,
        &replaced.source.revision,
        99,
        None,
    );
    assert!(count_mismatch
        .unwrap_err()
        .to_string()
        .contains("expectedFeatureCount"));
    assert_eq!(
        store.asset(accepted.source.id.clone()).unwrap().revision,
        replaced.source.revision
    );

    FAIL_NEXT_RUNTIME_ASSET_INSTALL.with(|flag| flag.set(true));
    let crashed = store.delete_vector_layer(
        accepted.entity.id.clone(),
        created.layer_id.clone(),
        &created.layers.revision,
        &replaced.source.revision,
        1,
        None,
    );
    assert!(crashed
        .unwrap_err()
        .to_string()
        .contains("install runtime asset"));
    assert_eq!(
        store.asset(accepted.source.id.clone()).unwrap().revision,
        replaced.source.revision
    );
    assert_eq!(
        store
            .list_fields(accepted.entity.id.clone())
            .unwrap()
            .into_iter()
            .find(|field| field.key == "layers")
            .unwrap()
            .value["layers"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let deleted = store
        .delete_vector_layer(
            accepted.entity.id.clone(),
            created.layer_id.clone(),
            &created.layers.revision,
            &replaced.source.revision,
            1,
            None,
        )
        .unwrap();
    assert_eq!(deleted.deleted_feature_count, 1);
    assert_eq!(deleted.layers.value["layers"].as_array().unwrap().len(), 0);

    store.flush_checkpoint("vector map export").unwrap();
    let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
        &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
    )
    .unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    let before = canonical_files(&root);
    let source_hash = store
        .asset(accepted.source.id.clone())
        .unwrap()
        .content_hash;
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), before);
    assert_eq!(
        rebuilt
            .asset(accepted.source.id.clone())
            .unwrap()
            .content_hash,
        source_hash
    );
    let layers = rebuilt
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(layers.value["layers"].as_array().unwrap().len(), 0);
    let rebuilt_links = rebuilt
        .map_location_projection(accepted.entity.id.clone())
        .unwrap();
    assert_eq!(rebuilt_links[0]["resolution"], "unresolved");
    let feature_count: i64 = rusqlite::Connection::open(root.join(".daena/index.sqlite"))
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM map_feature_projection WHERE map_entity_id=?1",
            rusqlite::params![accepted.entity.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(feature_count, 1);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn apply_map_edit_atomically_persists_descriptor_layers_geometry_and_links() {
    let root = std::env::temp_dir().join(format!("daena-map-edit-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted = store
        .accept_vector_map(
            "Editable".into(),
            vector_candidate(),
            vector_generation(),
            None,
        )
        .unwrap();
    let fields = store.list_fields(accepted.entity.id.clone()).unwrap();
    let map_field = fields
        .iter()
        .find(|field| field.key == "map")
        .cloned()
        .unwrap();
    let layers_field = fields
        .iter()
        .find(|field| field.key == "layers")
        .cloned()
        .unwrap();
    let created = store
        .create_vector_layer(
            accepted.entity.id.clone(),
            "Countries".into(),
            &layers_field.revision,
            None,
            None,
        )
        .unwrap();
    let layer_id = created.layer_id.clone();
    let feature_id = Uuid::new_v4().to_string();
    let authored = serde_json::json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "id": feature_id,
            "properties": {
                "daena": {
                    "layerId": layer_id,
                    "semanticType": "region",
                    "name": "West",
                    "style": null,
                    "label": null,
                    "custom": {"tier": 1}
                }
            },
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0], [4.0, 4.0]]]
            }
        }]
    });
    let authored_bytes = serde_json::to_vec(&authored).unwrap();
    let canonical = crate::maps::vector::canonicalize_committed(
        &authored_bytes,
        &crate::maps::vector::layer_ids_from_layers_field(&created.layers.value),
    )
    .unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&authored_bytes));
    let place = store
        .create_entity(CreateEntity {
            name: "West".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let location_id = Uuid::new_v4().to_string();
    let locations = serde_json::json!({
        "schemaVersion": 1,
        "locations": [{
            "id": location_id,
            "mapEntityId": accepted.entity.id,
            "role": "region",
            "label": "West",
            "anchor": {
                "kind": "provider-feature",
                "provider": crate::maps::VECTOR_PROVIDER,
                "featureKind": "geojson-feature",
                "featureId": feature_id,
                "fallbackPoint": [0.5, 0.5]
            },
            "validity": {"from": null, "to": null}
        }]
    });
    let mut next_descriptor = map_field.value.clone();
    next_descriptor["defaultView"]["zoom"] = serde_json::json!(2.5);
    let request_id = Uuid::new_v4().to_string();
    let applied = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            next_descriptor.clone(),
            created.layers.value.clone(),
            authored_bytes.clone(),
            upload_hash.clone(),
            &map_field.revision,
            &created.layers.revision,
            &accepted.source.revision,
            vec![MapLinkMutation {
                entity_id: place.id.clone(),
                expected_locations_revision: String::new(),
                locations: locations.clone(),
            }],
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(applied.map.value["defaultView"]["zoom"], 2.5);
    assert_eq!(
        applied.source.content_hash,
        format!("sha256:{:x}", Sha256::digest(&canonical))
    );
    assert_eq!(
        store.asset_bytes(accepted.source.id.clone()).unwrap(),
        canonical
    );
    assert_eq!(
        store.map_locations(place.id.clone()).unwrap()[0].id,
        location_id
    );
    let feature_matches = store.search_map_features("West tier".into(), 10).unwrap();
    assert_eq!(feature_matches.len(), 1);
    assert_eq!(feature_matches[0].map_entity_id, accepted.entity.id);
    assert_eq!(feature_matches[0].feature_id, feature_id);
    assert_eq!(feature_matches[0].layer_name, "Countries");
    assert!(store
        .search("West tier".into())
        .unwrap()
        .iter()
        .any(|entity| entity.id == accepted.entity.id));
    store.rebuild_search().unwrap();
    assert_eq!(
        store.search_map_features("West tier".into(), 10).unwrap()[0].feature_id,
        feature_id
    );
    store.delete_entity(accepted.entity.id.clone()).unwrap();
    assert!(store
        .search_map_features("West tier".into(), 10)
        .unwrap()
        .is_empty());
    assert!(!store
        .search("West tier".into())
        .unwrap()
        .iter()
        .any(|entity| entity.id == accepted.entity.id));
    store.restore_entity(accepted.entity.id.clone()).unwrap();
    assert_eq!(
        store.search_map_features("West tier".into(), 10).unwrap()[0].feature_id,
        feature_id
    );
    assert!(store
        .search("West tier".into())
        .unwrap()
        .iter()
        .any(|entity| entity.id == accepted.entity.id));
    let replayed = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            next_descriptor.clone(),
            created.layers.value.clone(),
            authored_bytes.clone(),
            upload_hash.clone(),
            &map_field.revision,
            &created.layers.revision,
            &accepted.source.revision,
            vec![MapLinkMutation {
                entity_id: place.id.clone(),
                expected_locations_revision: String::new(),
                locations: locations.clone(),
            }],
            Some(&request_id),
        )
        .unwrap();
    assert_eq!(replayed.map.revision, applied.map.revision);
    assert_eq!(replayed.source.revision, applied.source.revision);
    let before_hash = store
        .asset(accepted.source.id.clone())
        .unwrap()
        .content_hash;
    let stale = store.apply_map_edit(
        accepted.entity.id.clone(),
        next_descriptor,
        created.layers.value,
        authored_bytes,
        upload_hash,
        "stale-map-revision",
        &applied.layers.revision,
        &applied.source.revision,
        Vec::new(),
        None,
    );
    assert!(stale.unwrap_err().to_string().contains("revision conflict"));
    assert_eq!(
        store
            .asset(accepted.source.id.clone())
            .unwrap()
            .content_hash,
        before_hash
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn apply_map_edit_rejects_locked_layer_geometry_changes_and_keeps_raster_rows() {
    let root = std::env::temp_dir().join(format!("daena-map-edit-locked-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted = store
        .accept_vector_map(
            "Locked".into(),
            vector_candidate(),
            vector_generation(),
            None,
        )
        .unwrap();
    let fields = store.list_fields(accepted.entity.id.clone()).unwrap();
    let map_field = fields
        .iter()
        .find(|field| field.key == "map")
        .cloned()
        .unwrap();
    let layers_field = fields
        .iter()
        .find(|field| field.key == "layers")
        .cloned()
        .unwrap();
    let created = store
        .create_vector_layer(
            accepted.entity.id.clone(),
            "Countries".into(),
            &layers_field.revision,
            None,
            None,
        )
        .unwrap();
    let png = crate::maps::encode_transparent_png(8, 6).unwrap();
    let attached = store
        .attach_map_raster_asset(
            accepted.entity.id.clone(),
            png,
            "image/png".into(),
            "shade.png".into(),
            None,
        )
        .unwrap();
    let mut layers_with_raster = created.layers.value.clone();
    let raster_order = layers_with_raster["layers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|layer| layer.get("order").and_then(|value| value.as_i64()))
        .max()
        .unwrap_or(0)
        + 1;
    layers_with_raster["layers"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": Uuid::new_v4().to_string(),
            "name": "Shade",
            "order": raster_order,
            "defaultVisible": true,
            "style": {},
            "selector": {},
            "kind": "raster",
            "rasterAssetId": attached.asset.id,
            "opacity": 1.0,
            "locked": false,
            "blendMode": "normal"
        }));
    let layer_id = created.layer_id.clone();
    let feature_id = Uuid::new_v4().to_string();
    let authored = serde_json::json!({
        "type": "FeatureCollection",
        "features": [{
            "type": "Feature",
            "id": feature_id,
            "properties": {
                "daena": {
                    "layerId": layer_id,
                    "semanticType": "region",
                    "name": "West",
                    "style": null,
                    "label": null,
                    "custom": {}
                }
            },
            "geometry": {
                "type": "Polygon",
                "coordinates": [[[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0], [4.0, 4.0]]]
            }
        }]
    });
    let authored_bytes = serde_json::to_vec(&authored).unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&authored_bytes));
    let applied = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            map_field.value.clone(),
            layers_with_raster.clone(),
            authored_bytes.clone(),
            upload_hash.clone(),
            &map_field.revision,
            &created.layers.revision,
            &accepted.source.revision,
            Vec::new(),
            None,
        )
        .unwrap();
    assert!(applied.layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|layer| layer.get("kind").and_then(|value| value.as_str()) == Some("raster")));

    let mut lock_and_change = applied.layers.value.clone();
    for layer in lock_and_change["layers"].as_array_mut().unwrap() {
        if layer.get("id").and_then(|value| value.as_str()) == Some(layer_id.as_str()) {
            layer["locked"] = serde_json::json!(true);
        }
    }
    let mut changed = authored.clone();
    changed["features"][0]["geometry"]["coordinates"] =
        serde_json::json!([[[4.0, 4.0], [7.0, 4.0], [7.0, 7.0], [4.0, 7.0], [4.0, 4.0]]]);
    let changed_bytes = serde_json::to_vec(&changed).unwrap();
    let changed_hash = format!("sha256:{:x}", Sha256::digest(&changed_bytes));
    let locked_with_geometry = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            applied.map.value.clone(),
            lock_and_change.clone(),
            changed_bytes.clone(),
            changed_hash.clone(),
            &applied.map.revision,
            &applied.layers.revision,
            &applied.source.revision,
            Vec::new(),
            None,
        )
        .unwrap();

    let mut changed_again = changed.clone();
    changed_again["features"][0]["geometry"]["coordinates"] =
        serde_json::json!([[[4.0, 4.0], [8.0, 4.0], [8.0, 8.0], [4.0, 8.0], [4.0, 4.0]]]);
    let changed_again_bytes = serde_json::to_vec(&changed_again).unwrap();
    let changed_again_hash = format!("sha256:{:x}", Sha256::digest(&changed_again_bytes));
    let rejected = store.apply_map_edit(
        accepted.entity.id.clone(),
        locked_with_geometry.map.value.clone(),
        lock_and_change.clone(),
        changed_again_bytes,
        changed_again_hash,
        &locked_with_geometry.map.revision,
        &locked_with_geometry.layers.revision,
        &locked_with_geometry.source.revision,
        Vec::new(),
        None,
    );
    assert!(rejected.unwrap_err().to_string().contains("locked layer"));

    let mut without_locked_layer = locked_with_geometry.layers.value.clone();
    without_locked_layer["layers"]
        .as_array_mut()
        .unwrap()
        .retain(|layer| {
            layer.get("id").and_then(|value| value.as_str()) != Some(layer_id.as_str())
        });
    assert!(without_locked_layer["layers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|layer| layer.get("kind").and_then(|value| value.as_str()) == Some("raster")));
    let emptied = serde_json::json!({"type": "FeatureCollection", "features": []});
    let emptied_bytes = serde_json::to_vec(&emptied).unwrap();
    let emptied_hash = format!("sha256:{:x}", Sha256::digest(&emptied_bytes));
    let deleted = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            locked_with_geometry.map.value.clone(),
            without_locked_layer,
            emptied_bytes,
            emptied_hash,
            &locked_with_geometry.map.revision,
            &locked_with_geometry.layers.revision,
            &locked_with_geometry.source.revision,
            Vec::new(),
            None,
        )
        .unwrap();
    assert!(deleted.layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .all(|layer| layer.get("id").and_then(|value| value.as_str()) != Some(layer_id.as_str())));
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

/// Accepts a fresh physical map and returns everything a detach-for-editing
/// test needs: the open store, its temp-dir root, the acceptance result, the
/// `map`/`layers` field snapshots, and the authored GeoJSON asset id.
fn physical_detach_fixture(
    prefix: &str,
) -> (
    ProjectStore,
    std::path::PathBuf,
    AcceptedPhysicalMap,
    FieldValue,
    FieldValue,
    String,
) {
    let engine_settings = daena_physical::engine::Settings::from_parts(
        831_429,
        daena_physical::engine::WorldPreset::Earthlike,
        32,
        daena_physical::DEFAULT_RADIUS_METRES,
        290_000,
        daena_physical::planetary::PlanetaryConfiguration::earth_like(),
    );
    let mut progress = daena_physical::NoopProgress;
    let products = daena_physical::engine::generate(engine_settings, &mut progress).unwrap();
    let source = products.source().to_vec();
    let generation = products.generation().unwrap().clone();
    let root = std::env::temp_dir().join(format!("daena-{prefix}-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let accepted = store
        .accept_physical_map("Physical detach test".into(), source, generation, None)
        .unwrap();
    let fields = store.list_fields(accepted.entity.id.clone()).unwrap();
    let map_field = fields
        .iter()
        .find(|field| field.key == "map")
        .cloned()
        .unwrap();
    let layers_field = fields
        .iter()
        .find(|field| field.key == "layers")
        .cloned()
        .unwrap();
    let authored_source_id = map_field.value["authoredSourceAssetId"]
        .as_str()
        .unwrap()
        .to_owned();
    (
        store,
        root,
        accepted,
        map_field,
        layers_field,
        authored_source_id,
    )
}

/// Builds the `layers` and authored-GeoJSON payloads a real detach-for-editing
/// save would submit: `source_layer_id` becomes hidden (still locked and
/// otherwise unchanged), one new unlocked non-reserved vector layer inherits
/// its style/opacity/blend mode, and one feature per entry in
/// `feature_geometries` is copied onto that new layer with detach provenance.
/// Returns `(layers_next, authored_collection, new_layer_id)`.
fn physical_detach_layers_and_features(
    layers_value: &serde_json::Value,
    source_layer_id: &str,
    feature_geometries: &[(&str, [[f64; 2]; 2])],
) -> (serde_json::Value, serde_json::Value, String) {
    let source_layer = layers_value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == source_layer_id)
        .unwrap()
        .clone();
    let new_layer_id = Uuid::new_v4().to_string();
    let next_order = layers_value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|layer| layer.get("order").and_then(|value| value.as_i64()))
        .max()
        .unwrap_or(0)
        + 1;
    let mut layers_next = layers_value.clone();
    for layer in layers_next["layers"].as_array_mut().unwrap() {
        if layer["id"] == source_layer_id {
            layer["defaultVisible"] = serde_json::json!(false);
        }
    }
    layers_next["layers"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": new_layer_id,
            "name": format!("{} — detached at reference epoch", source_layer["name"].as_str().unwrap()),
            "order": next_order,
            "defaultVisible": true,
            "locked": false,
            // Physical reserved layers don't carry their own opacity/blendMode
            // (they render with renderer defaults), so the detached copy uses
            // the same defaults rather than inheriting an absent field.
            "opacity": 1.0,
            "blendMode": "normal",
            "selector": {},
            "style": source_layer["style"].clone(),
            "kind": "vector"
        }));
    let features: Vec<serde_json::Value> = feature_geometries
        .iter()
        .map(|(derived_from_id, coords)| {
            serde_json::json!({
                "type": "Feature",
                "id": Uuid::new_v4().to_string(),
                "properties": {
                    "daena": {
                        "layerId": new_layer_id,
                        "semanticType": "route",
                        "name": null,
                        "style": null,
                        "label": null,
                        "custom": {
                            "detachedFromProvider": "daena-physical",
                            "detachedFromLayerId": source_layer_id,
                            "detachedFromFeatureId": derived_from_id,
                            "detachedAtEpochYears": 0
                        }
                    }
                },
                "geometry": {"type": "LineString", "coordinates": [coords[0], coords[1]]}
            })
        })
        .collect();
    let collection = serde_json::json!({"type": "FeatureCollection", "features": features});
    (layers_next, collection, new_layer_id)
}

#[test]
fn regional_imagery_capture_keeps_old_overlay_after_edit_and_refreshes_on_recapture() {
    use crate::maps::atlas::{capture_snapshot, AtlasRenderSnapshot};
    use daena_atlas::cache::{AtlasDiskCache, CacheLookup};
    use daena_atlas::request::{AtlasRenderRequest, TERRAIN_SELECTION_VERSION};

    let (store, root, accepted, map, layers, authored) =
        physical_detach_fixture("regional-imagery");
    let (mut next, mut collection, layer) = physical_detach_layers_and_features(
        &layers.value,
        "rivers",
        &[("road", [[1., 5.], [10., 5.]])],
    );
    let style = &mut next["layers"].as_array_mut().unwrap().last_mut().unwrap()["style"];
    style["stroke"] = serde_json::json!("#ff00ff");
    style["strokeWidth"] = serde_json::json!(3.);
    let save = |features: &serde_json::Value,
                map_revision: &str,
                layers_revision: &str,
                source_revision: &str| {
        let bytes = serde_json::to_vec(features).unwrap();
        let hash = format!("sha256:{:x}", Sha256::digest(&bytes));
        store
            .apply_map_edit(
                accepted.entity.id.clone(),
                map.value.clone(),
                next.clone(),
                bytes,
                hash,
                map_revision,
                layers_revision,
                source_revision,
                Vec::new(),
                None,
            )
            .unwrap()
    };
    let first = save(
        &collection,
        &map.revision,
        &layers.revision,
        &store.asset(authored).unwrap().revision,
    );
    let mut request = AtlasRenderRequest::spike_png(256, 128).unwrap();
    request.schema_version = TERRAIN_SELECTION_VERSION;
    request.offset_years = -8000;
    request.style_id = daena_atlas::style::IMAGERY_STYLE_ID.into();
    request.projection = daena_atlas::projection::AtlasProjection::WebMercator;
    request.extent = daena_atlas::studio::xyz_extent(5, 16, 15).unwrap();
    request.height_px = 256;
    request.active_layer_ids = vec![layer.clone()];
    let capture = || capture_snapshot(&store, &accepted.entity.id, request.clone()).unwrap();
    let old = capture();
    let cache = AtlasDiskCache::open(root.join(".daena/cache/atlas")).unwrap();
    let render = |snapshot: &AtlasRenderSnapshot, cached: bool| {
        snapshot
            .render(
                cached.then_some(&cache),
                None,
                &mut daena_atlas::NoopProgress,
            )
            .unwrap()
    };
    let before = render(&old, true);
    assert_eq!(before.artifact_cache, CacheLookup::Miss);
    assert_eq!(before.provenance.terrain_zoom, Some(5));
    assert_eq!(
        before.provenance.content_generation,
        Some(old.content_generation)
    );
    // Generation alone must invalidate the cached PNG, even with identical pixels.
    let mut newer = old.clone();
    newer.content_generation += 1;
    let same_pixels = render(&newer, true);
    assert_eq!(same_pixels.artifact_cache, CacheLookup::Miss);
    assert!(same_pixels.rgba == before.rgba);
    assert_eq!(
        same_pixels.provenance.content_generation,
        Some(newer.content_generation)
    );
    assert_eq!(before.provenance.offset_years, -8000);
    assert_eq!(before.provenance.active_layer_ids, [layer]);
    let png = daena_atlas::encode::decode_png(&before.artifact).unwrap();
    assert_eq!(png.comment, Some(before.provenance.compact_json().unwrap()));
    assert!(png.rgba.as_chunks::<4>().0.contains(&[255, 0, 255, 255]));

    // Build the live pair as Studio does, independently of export's cold path.
    let live = crate::maps::physical::validate_source(&old.source_bytes, &map.value["generation"])
        .unwrap();
    let solved = daena_physical::history::solve_epoch(
        &live.source,
        old.forcing,
        old.request.offset_years,
        &daena_physical::NoopProgress,
    )
    .unwrap();
    let surface = live
        .source
        .derive_tool_surface_epoch(
            solved.sea_level_mm,
            f64::from(solved.temperature_offset_centi_c) / 100.,
            &mut daena_physical::NoopProgress,
        )
        .unwrap();
    let terrain = daena_atlas::terrain::AtlasTerrain::new(
        std::sync::Arc::new(surface),
        live.identity.as_bytes(),
    );
    let vectors = daena_atlas::terrain::TerrainVectors::new(&terrain);
    let borrowed = old
        .render(
            None,
            Some((&terrain, &vectors)),
            &mut daena_atlas::NoopProgress,
        )
        .unwrap();
    assert!(borrowed.artifact == before.artifact);

    collection["features"][0]["geometry"]["coordinates"] = serde_json::json!([[1., 7.], [10., 7.]]);
    let second = save(
        &collection,
        &first.map.revision,
        &first.layers.revision,
        &first.source.revision,
    );
    let updated = capture();
    assert!(updated.content_generation > old.content_generation);
    assert_eq!(old.identity, updated.identity);
    assert!(render(&old, false).artifact == before.artifact);
    assert_eq!(render(&old, true).artifact_cache, CacheLookup::Hit);
    let after = render(&updated, true);
    assert_eq!(after.artifact_cache, CacheLookup::Miss);
    assert_ne!(
        before.provenance.overlay_sha256,
        after.provenance.overlay_sha256
    );
    assert!(before.rgba != after.rgba);

    // The project allows more features than a single print. Capture still works
    // for inspection, but a regional print must never silently drop a part.
    let template = collection["features"][0].clone();
    collection["features"] = serde_json::Value::Array(
        (0..2049)
            .map(|_| {
                let mut feature = template.clone();
                feature["id"] = serde_json::json!(Uuid::new_v4().to_string());
                feature
            })
            .collect(),
    );
    save(
        &collection,
        &second.map.revision,
        &second.layers.revision,
        &second.source.revision,
    );
    let oversized = capture();
    let failure = oversized
        .render(Some(&cache), None, &mut daena_atlas::NoopProgress)
        .err()
        .unwrap();
    assert_eq!(failure.code, daena_atlas::CODE_RESOURCE_LIMIT);
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn apply_map_edit_accepts_detached_physical_snapshot_without_mutating_physical_source() {
    let (store, root, accepted, map_field, layers_field, authored_source_id) =
        physical_detach_fixture("physical-detach-accept");
    let pworld_before = store.asset(accepted.source.id.clone()).unwrap();
    let pworld_bytes_before = store.asset_bytes(accepted.source.id.clone()).unwrap();
    let authored_before = store.asset(authored_source_id.clone()).unwrap();

    let (layers_next, detached, new_layer_id) = physical_detach_layers_and_features(
        &layers_field.value,
        "rivers",
        &[
            ("derived-river-1", [[10.0, 10.0], [12.0, 11.0]]),
            ("derived-river-2", [[20.0, 5.0], [21.0, 6.0]]),
        ],
    );

    // Placing the same content directly on the reserved (and still locked)
    // "base" physical layer id is still rejected: detachment only succeeds
    // because the copies use the new non-reserved, unlocked layer id, not
    // because reserved-layer protection was relaxed. "base" stays locked
    // with zero features both before and after a real detach, so writing a
    // feature onto it here trips the locked-layer-features guard.
    let mut reserved_target = detached.clone();
    reserved_target["features"][0]["properties"]["daena"]["layerId"] = serde_json::json!("base");
    reserved_target["features"][0]["properties"]["daena"]["semanticType"] =
        serde_json::json!("land");
    reserved_target["features"][0]["geometry"] = serde_json::json!({
        "type": "Polygon",
        "coordinates": [[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]]
    });
    let reserved_bytes = serde_json::to_vec(&reserved_target).unwrap();
    let reserved_hash = format!("sha256:{:x}", Sha256::digest(&reserved_bytes));
    let reserved_attempt = store.apply_map_edit(
        accepted.entity.id.clone(),
        map_field.value.clone(),
        layers_next.clone(),
        reserved_bytes,
        reserved_hash,
        &map_field.revision,
        &layers_field.revision,
        &authored_before.revision,
        Vec::new(),
        None,
    );
    assert!(reserved_attempt
        .unwrap_err()
        .to_string()
        .contains("locked layer"));

    let detached_bytes = serde_json::to_vec(&detached).unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&detached_bytes));
    let known_layers = crate::maps::vector::layer_ids_from_layers_field(&layers_next);
    let canonical =
        crate::maps::vector::canonicalize_committed(&detached_bytes, &known_layers).unwrap();

    let applied = store
        .apply_map_edit(
            accepted.entity.id.clone(),
            map_field.value.clone(),
            layers_next,
            detached_bytes,
            upload_hash,
            &map_field.revision,
            &layers_field.revision,
            &authored_before.revision,
            Vec::new(),
            None,
        )
        .unwrap();

    // Authored source and layers revisions changed; the descriptor's own
    // identity fields (never touched by this edit) still resolve correctly.
    assert_ne!(applied.source.revision, authored_before.revision);
    assert_ne!(applied.layers.revision, layers_field.revision);
    assert_eq!(
        applied.source.content_hash,
        format!("sha256:{:x}", Sha256::digest(&canonical))
    );
    assert_eq!(
        store.asset_bytes(authored_source_id.clone()).unwrap(),
        canonical
    );

    let stored: serde_json::Value = serde_json::from_slice(&canonical).unwrap();
    let stored_features = stored["features"].as_array().unwrap();
    assert_eq!(stored_features.len(), 2);
    assert!(stored_features
        .iter()
        .all(|feature| feature["properties"]["daena"]["layerId"] == new_layer_id));

    let rivers_after = applied.layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == "rivers")
        .unwrap();
    assert_eq!(rivers_after["defaultVisible"], false);
    assert_eq!(rivers_after["locked"], true);
    let target_after = applied.layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == new_layer_id)
        .unwrap();
    assert_eq!(target_after["locked"], false);
    assert_eq!(target_after["defaultVisible"], true);

    // The accepted physical source is never touched by a detach save.
    let pworld_after = store.asset(accepted.source.id.clone()).unwrap();
    let pworld_bytes_after = store.asset_bytes(accepted.source.id.clone()).unwrap();
    assert_eq!(pworld_after.content_hash, pworld_before.content_hash);
    assert_eq!(pworld_after.size, pworld_before.size);
    assert_eq!(pworld_after.revision, pworld_before.revision);
    assert_eq!(pworld_bytes_after, pworld_bytes_before);

    drop(store);
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(rebuilt.asset_bytes(authored_source_id).unwrap(), canonical);
    let rebuilt_layers = rebuilt
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    let rebuilt_rivers = rebuilt_layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == "rivers")
        .unwrap();
    assert_eq!(rebuilt_rivers["defaultVisible"], false);
    assert_eq!(
        rebuilt.asset_bytes(accepted.source.id.clone()).unwrap(),
        pworld_bytes_before
    );
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn physical_detach_save_is_atomic_on_stale_revision() {
    let (store, root, accepted, map_field, layers_field, authored_source_id) =
        physical_detach_fixture("physical-detach-stale");
    let pworld_before = store.asset(accepted.source.id.clone()).unwrap();
    let authored_before = store.asset(authored_source_id.clone()).unwrap();
    let authored_bytes_before = store.asset_bytes(authored_source_id.clone()).unwrap();
    let layers_before_value = layers_field.value.clone();

    let (layers_next, detached, _new_layer_id) = physical_detach_layers_and_features(
        &layers_field.value,
        "rivers",
        &[("derived-river-1", [[10.0, 10.0], [12.0, 11.0]])],
    );
    let detached_bytes = serde_json::to_vec(&detached).unwrap();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&detached_bytes));

    store
        .flush_checkpoint("physical detach stale-revision test")
        .unwrap();
    let before_files = canonical_files(&root);

    let stale = store.apply_map_edit(
        accepted.entity.id.clone(),
        map_field.value.clone(),
        layers_next,
        detached_bytes,
        upload_hash,
        "stale-map-revision",
        &layers_field.revision,
        &authored_before.revision,
        Vec::new(),
        None,
    );
    assert!(stale.unwrap_err().to_string().contains("revision conflict"));

    // Nothing changed: descriptor, layers, authored source, physical source,
    // and the already-flushed checkpoint's portable files are all untouched.
    let map_after = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(map_after.revision, map_field.revision);

    let layers_after = store
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(layers_after.revision, layers_field.revision);
    assert_eq!(layers_after.value, layers_before_value);

    let authored_after = store.asset(authored_source_id.clone()).unwrap();
    assert_eq!(authored_after.revision, authored_before.revision);
    assert_eq!(authored_after.content_hash, authored_before.content_hash);
    assert_eq!(
        store.asset_bytes(authored_source_id).unwrap(),
        authored_bytes_before
    );

    let pworld_after = store.asset(accepted.source.id.clone()).unwrap();
    assert_eq!(pworld_after.revision, pworld_before.revision);
    assert_eq!(pworld_after.content_hash, pworld_before.content_hash);

    assert_eq!(canonical_files(&root), before_files);

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn physical_detach_survives_clean_checkpoint_rebuild() {
    let (store, root, accepted, map_field, layers_field, authored_source_id) =
        physical_detach_fixture("physical-detach-checkpoint");
    let pworld_before = store.asset(accepted.source.id.clone()).unwrap();
    let pworld_bytes_before = store.asset_bytes(accepted.source.id.clone()).unwrap();

    let (layers_next, detached, new_layer_id) = physical_detach_layers_and_features(
        &layers_field.value,
        "rivers",
        &[
            ("derived-river-1", [[10.0, 10.0], [12.0, 11.0]]),
            ("derived-river-2", [[20.0, 5.0], [21.0, 6.0]]),
        ],
    );
    let target_order = layers_next["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == new_layer_id)
        .unwrap()["order"]
        .clone();
    let target_style = layers_next["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == new_layer_id)
        .unwrap()["style"]
        .clone();
    let authored_revision = store.asset(authored_source_id.clone()).unwrap().revision;
    let detached_bytes = serde_json::to_vec(&detached).unwrap();
    let submitted_feature_ids: Vec<String> = detached["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| feature["id"].as_str().unwrap().to_owned())
        .collect();
    let upload_hash = format!("sha256:{:x}", Sha256::digest(&detached_bytes));
    let known_layers = crate::maps::vector::layer_ids_from_layers_field(&layers_next);
    let canonical =
        crate::maps::vector::canonicalize_committed(&detached_bytes, &known_layers).unwrap();

    // A webview round trip through JavaScript Number can change the decimal
    // representation of this u64 while retaining the same binary64 value.
    let save_overlay = |inventory: u64| {
        let mut submitted = map_field.value.clone();
        submitted["generation"]["settings"]["referenceWaterInventoryM3"] =
            serde_json::json!(inventory);
        store.apply_map_edit(
            accepted.entity.id.clone(),
            submitted,
            layers_next.clone(),
            detached_bytes.clone(),
            upload_hash.clone(),
            &map_field.revision,
            &layers_field.revision,
            &authored_revision,
            Vec::new(),
            None,
        )
    };
    let exact = map_field.value["generation"]["settings"]["referenceWaterInventoryM3"]
        .as_u64()
        .unwrap();
    let rounded = (exact as f64).to_string().parse::<u64>().unwrap();
    assert_ne!(rounded, exact);
    assert!(save_overlay(1)
        .unwrap_err()
        .to_string()
        .contains("referenceWaterInventoryM3"));
    let saved = save_overlay(rounded).unwrap();
    assert_eq!(saved.map.value["generation"], map_field.value["generation"]);

    store
        .flush_checkpoint("physical detach checkpoint test")
        .unwrap();
    let checkpoint = crate::storage::read_json::<crate::storage::CheckpointManifest>(
        &root.join(crate::storage::CHECKPOINT_MANIFEST_FILE),
    )
    .unwrap();
    crate::storage::validate_checkpoint(&root, &checkpoint).unwrap();
    let before_files = canonical_files(&root);

    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), before_files);

    // Target layer identity, order, style, visibility, and lock state.
    let rebuilt_layers = rebuilt
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    let rebuilt_target = rebuilt_layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == new_layer_id)
        .unwrap();
    assert_eq!(rebuilt_target["order"], target_order);
    assert_eq!(rebuilt_target["style"], target_style);
    assert_eq!(rebuilt_target["defaultVisible"], true);
    assert_eq!(rebuilt_target["locked"], false);

    // Source physical layer hidden state.
    let rebuilt_rivers = rebuilt_layers.value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == "rivers")
        .unwrap();
    assert_eq!(rebuilt_rivers["defaultVisible"], false);
    assert_eq!(rebuilt_rivers["locked"], true);

    // Detached feature IDs, geometry, and provenance metadata.
    let rebuilt_bytes = rebuilt.asset_bytes(authored_source_id).unwrap();
    assert_eq!(rebuilt_bytes, canonical);
    let rebuilt_collection: serde_json::Value = serde_json::from_slice(&rebuilt_bytes).unwrap();
    let rebuilt_features = rebuilt_collection["features"].as_array().unwrap();
    assert_eq!(rebuilt_features.len(), 2);
    let rebuilt_ids: std::collections::BTreeSet<String> = rebuilt_features
        .iter()
        .map(|feature| feature["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(rebuilt_ids, submitted_feature_ids.into_iter().collect());
    for feature in rebuilt_features {
        assert_eq!(feature["geometry"]["type"], "LineString");
        assert_eq!(feature["properties"]["daena"]["layerId"], new_layer_id);
        let custom = &feature["properties"]["daena"]["custom"];
        assert_eq!(custom["detachedFromProvider"], "daena-physical");
        assert_eq!(custom["detachedFromLayerId"], "rivers");
        assert_eq!(custom["detachedAtEpochYears"], 0);
        assert!(custom["detachedFromFeatureId"]
            .as_str()
            .unwrap()
            .starts_with("derived-river-"));
    }

    // Physical identity and accepted source hash are unchanged.
    let rebuilt_pworld = rebuilt.asset(accepted.source.id.clone()).unwrap();
    assert_eq!(rebuilt_pworld.content_hash, pworld_before.content_hash);
    assert_eq!(rebuilt_pworld.size, pworld_before.size);
    assert_eq!(
        rebuilt.asset_bytes(accepted.source.id.clone()).unwrap(),
        pworld_bytes_before
    );
    let rebuilt_descriptor = rebuilt
        .list_fields(accepted.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "map")
        .unwrap();
    assert_eq!(
        crate::maps::physical::validate_source(
            &pworld_bytes_before,
            &rebuilt_descriptor.value["generation"],
        )
        .unwrap()
        .identity,
        accepted.physical_identity
    );

    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn image_map_runtime_bytes_survive_an_interrupted_export() {
    let root = std::env::temp_dir().join(format!("daena-image-map-interrupt-{}", Uuid::new_v4()));
    let mut store = ProjectStore::open_directory(&root).unwrap();
    store
        .export_worker
        .take()
        .unwrap()
        .stop_without_drain()
        .unwrap();
    store.suppress_sync.set(true);
    let png = crate::maps::encode_transparent_png(4, 3).unwrap();
    let imported = store
        .import_image_map(
            "Atlas".into(),
            png.clone(),
            "image/png".into(),
            "atlas.png".into(),
            None,
        )
        .unwrap();
    assert!(!root.join(&imported.preview.path).exists());
    drop(store);

    let reopened = ProjectStore::open_directory(&root).unwrap();
    reopened
        .flush_checkpoint("recover interrupted image map export")
        .unwrap();
    assert_eq!(
        std::fs::read(root.join(&imported.preview.path)).unwrap(),
        png
    );
    assert_eq!(
        std::fs::read(root.join(&imported.source.path)).unwrap(),
        crate::maps::empty_canonical_bytes()
    );
    assert_eq!(reopened.sync_summary().unwrap().state, "clean");
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn image_map_semantic_features_survive_checkpoint_rebuild_and_spatial_query() {
    let root = std::env::temp_dir().join(format!("daena-image-map-semantic-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let png = crate::maps::encode_transparent_png(8, 6).unwrap();
    let imported = store
        .import_image_map(
            "Atlas".into(),
            png,
            "image/png".into(),
            "atlas.png".into(),
            None,
        )
        .unwrap();
    let layers_revision = store
        .list_fields(imported.entity.id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap()
        .revision;
    let overlay = store
        .create_semantic_layer(
            imported.entity.id.clone(),
            "Routes".into(),
            &layers_revision,
            None,
            Some(serde_json::json!({"stroke": "#d5ab6c", "strokeWidth": 2})),
            Some(serde_json::json!({"roles": ["route"], "anchorKind": "path"})),
        )
        .unwrap();
    assert_eq!(overlay.layers.value["layers"][0]["kind"], "semantic");
    assert!(overlay.asset.is_none());

    let place = store
        .create_entity(CreateEntity {
            name: "Coast road".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let location_id = Uuid::new_v4().to_string();
    store
        .upsert_map_location(
            place.id.clone(),
            crate::maps::LocationReference {
                id: location_id.clone(),
                map_entity_id: imported.entity.id.clone(),
                role: "route".into(),
                label: "Coast road".into(),
                anchor: crate::maps::Anchor::Path {
                    points: vec![
                        crate::maps::Point(0.1, 0.1),
                        crate::maps::Point(0.4, 0.2),
                        crate::maps::Point(0.7, 0.3),
                    ],
                },
                validity: crate::maps::Validity {
                    from: None,
                    to: None,
                },
            },
            None,
        )
        .unwrap();
    let open_area = store.upsert_map_location(
        place.id.clone(),
        crate::maps::LocationReference {
            id: Uuid::new_v4().to_string(),
            map_entity_id: imported.entity.id.clone(),
            role: "region".into(),
            label: "Broken ring".into(),
            anchor: crate::maps::Anchor::Area {
                rings: vec![vec![
                    crate::maps::Point(0.1, 0.1),
                    crate::maps::Point(0.2, 0.1),
                    crate::maps::Point(0.2, 0.2),
                ]],
            },
            validity: crate::maps::Validity {
                from: None,
                to: None,
            },
        },
        None,
    );
    assert!(open_area
        .unwrap_err()
        .to_string()
        .contains("invalid geometry"));

    let hits = store
        .query_map_locations(imported.entity.id.clone(), 0.35, 0.15, 0.45, 0.25)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["id"], location_id);
    assert_eq!(hits[0]["anchor"]["kind"], "path");
    assert_eq!(hits[0]["entityId"], place.id);
    let miss = store
        .query_map_locations(imported.entity.id.clone(), 0.9, 0.9, 1.0, 1.0)
        .unwrap();
    assert!(miss.is_empty());

    store.flush_checkpoint("semantic features").unwrap();
    let before = canonical_files(&root);
    let map_id = imported.entity.id.clone();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let rebuilt = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(canonical_files(&root), before);
    let projection = rebuilt.map_location_projection(map_id.clone()).unwrap();
    assert_eq!(projection[0]["anchor"]["kind"], "path");
    assert_eq!(
        projection[0]["anchor"]["points"].as_array().unwrap().len(),
        3
    );
    let layers = rebuilt
        .list_fields(map_id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(layers.value["layers"][0]["kind"], "semantic");
    rebuilt
        .delete_semantic_layer(
            map_id.clone(),
            overlay.layer_id.clone(),
            &layers.revision,
            None,
        )
        .unwrap();
    let leftover = rebuilt
        .list_fields(map_id.clone())
        .unwrap()
        .into_iter()
        .find(|field| field.key == "layers")
        .unwrap();
    assert_eq!(leftover.value["layers"].as_array().unwrap().len(), 0);
    assert_eq!(rebuilt.map_location_projection(map_id).unwrap().len(), 1);
    drop(rebuilt);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn point_location_projection_and_spatial_query() {
    let root = std::env::temp_dir().join(format!("daena-point-query-{}", Uuid::new_v4()));
    let store = ProjectStore::open_directory(&root).unwrap();
    let place = store
        .create_entity(CreateEntity {
            name: "Town".into(),
            entity_type: Some("daena.lore:place".into()),
        })
        .unwrap();
    let png = crate::maps::encode_transparent_png(8, 6).unwrap();
    let imported = store
        .import_image_map(
            "Atlas".into(),
            png,
            "image/png".into(),
            "atlas.png".into(),
            None,
        )
        .unwrap();
    let map_id = imported.entity.id.clone();
    let point_loc_id = Uuid::new_v4().to_string();
    store
        .upsert_map_location(
            place.id.clone(),
            crate::maps::LocationReference {
                id: point_loc_id.clone(),
                map_entity_id: map_id.clone(),
                role: "settlement".into(),
                label: "Town Center".into(),
                anchor: crate::maps::Anchor::Point {
                    point: crate::maps::Point(0.5, 0.5),
                },
                validity: crate::maps::Validity {
                    from: None,
                    to: None,
                },
            },
            None,
        )
        .unwrap();

    let hits = store
        .query_map_locations(map_id.clone(), 0.4, 0.4, 0.6, 0.6)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["id"], point_loc_id);
    assert_eq!(hits[0]["anchor"]["kind"], "point");
    assert_eq!(hits[0]["bounds"], serde_json::json!([0.5, 0.5, 0.5, 0.5]));

    let miss = store
        .query_map_locations(map_id, 0.6, 0.6, 0.8, 0.8)
        .unwrap();
    assert!(miss.is_empty());

    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn physical_claim_resolution_accepts_only_canonical_ids() {
    let store = ProjectStore::in_memory().unwrap();
    for (feature_kind, feature_id, expected) in [
        ("physical-lake", "lake:c12", "resolved"),
        ("physical-river", "river:c4", "resolved"),
        ("physical-landmass", "landmass:c512", "resolved"),
        ("physical-lake", "lake:12", "unresolved"),
        ("physical-river", "river:4", "unresolved"),
        ("physical-landmass", "landmass:512", "unresolved"),
        ("physical-lake", "lake:c", "unresolved"),
        ("physical-river", "river:c4:18", "unresolved"),
    ] {
        assert_eq!(
            store.provider_feature_resolution("map-entity", Some(feature_kind), Some(feature_id)),
            expected,
            "{feature_kind} {feature_id}"
        );
    }
}

// Exit from a child without dropping the store, closing SQLite or draining
// the exporter. All fixtures use independent disposable projects.
#[test]
fn durability_interruption_child() {
    let Ok(root) = std::env::var("DAENA_TEST_DURABILITY_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let mut store = ProjectStore::open_directory(&root).unwrap();
    let id = store.list_entities().unwrap()[0].id.clone();
    let out = root.with_extension("output");
    match std::env::var("DAENA_TEST_DURABILITY_ACTION")
        .unwrap()
        .as_str()
    {
        "restore" => {
            store.restore_recovery_backup(out).unwrap();
        }
        "portable" => {
            store.portable_backup_to(out).unwrap();
        }
        "recovery" => {
            store.recovery_backup_to(out).unwrap();
        }
        "wal" => {
            store
                .export_worker
                .take()
                .unwrap()
                .stop_without_drain()
                .unwrap();
            store.suppress_sync.set(true);
            store
                .connection
                .execute_batch("PRAGMA wal_autocheckpoint=0; PRAGMA wal_checkpoint(TRUNCATE);")
                .unwrap();
            store
                .save_document(SaveDocument {
                    entity_id: id.clone(),
                    body: "Committed".into(),
                    format: None,
                })
                .unwrap();
            store
                .register_asset_bytes_with_options(
                    upload_input(&id, "durable.txt", "text/plain"),
                    b"durable bytes".to_vec(),
                    None,
                    None,
                )
                .unwrap();
            // Force uncommitted frames to spill beyond the acknowledged WAL.
            let wal = root.join(".daena/index.sqlite-wal");
            let committed = wal.metadata().unwrap().len();
            store.connection.execute_batch("PRAGMA cache_size=5; BEGIN IMMEDIATE; UPDATE documents SET body='uncommitted'; CREATE TABLE unfinished AS SELECT zeroblob(524288);").unwrap();
            assert!(wal.metadata().unwrap().len() > committed + 512);
            std::process::exit(73);
        }
        _ => panic!(),
    }
    panic!("interruption point not reached");
}

fn stop_during(root: &Path, action: &str, point: &str) {
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("durability_interruption_child")
        .env("DAENA_TEST_DURABILITY_ROOT", root)
        .env("DAENA_TEST_DURABILITY_ACTION", action)
        .env("DAENA_TEST_BACKUP_INTERRUPT", format!("{action}-{point}"))
        .env("DAENA_TEST_INTERRUPT", format!("{point}:checkpoint.json"))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73), "{action} {point}");
}

#[test]
fn durability_interruption_torn_wal_tail_recovers_committed_document_and_asset() {
    let (root, store, id) = protected_checkpoint_fixture();
    drop(store);
    stop_during(&root, "wal", "");
    let wal = std::fs::OpenOptions::new()
        .write(true)
        .open(root.join(".daena/index.sqlite-wal"))
        .unwrap();
    wal.set_len(wal.metadata().unwrap().len() - 512).unwrap();
    drop(wal);
    for rebuild in [false, true] {
        if rebuild {
            std::fs::remove_dir_all(root.join(".daena")).unwrap();
        }
        let store = ProjectStore::open_directory(&root).unwrap();
        store.flush_checkpoint("after torn WAL").unwrap();
        assert_eq!(
            store.list_documents(id.clone()).unwrap()[0].body.trim(),
            "Committed"
        );
        let asset = store.list_assets(id.clone()).unwrap().pop().unwrap();
        assert_eq!(store.asset_bytes(asset.id).unwrap(), b"durable bytes");
        store.verify_index().unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn durability_interruption_restore_respects_commit_boundary() {
    for point in ["installed", "acknowledged"] {
        let (root, mut store, id) = protected_checkpoint_fixture();
        let out = root.with_extension("output");
        let backup = store.recovery_backup_to(&out).unwrap();
        let stage = out.with_extension("source");
        std::fs::rename(backup, &stage).unwrap();
        std::fs::remove_dir(&out).unwrap();
        std::fs::rename(stage, &out).unwrap();
        store
            .save_document(SaveDocument {
                entity_id: id.clone(),
                body: "Current".into(),
                format: None,
            })
            .unwrap();
        store.flush_checkpoint("latest").unwrap();
        let epoch = store.database_epoch().to_owned();
        drop(store);
        stop_during(&root, "restore", point);
        let store = ProjectStore::open_directory(&root).unwrap();
        store.flush_checkpoint("recovered").unwrap();
        store.trusted_checkpoint(&root).unwrap();
        let committed = point == "acknowledged";
        assert_eq!(store.database_epoch() != epoch, committed);
        assert_eq!(
            store.list_documents(id.clone()).unwrap()[0].body.trim(),
            if committed { "Original" } else { "Current" }
        );
        assert_eq!(
            std::fs::read_dir(root.join(".daena/backups"))
                .unwrap()
                .count(),
            1
        );
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(out).unwrap();
    }
}

#[test]
fn durability_interruption_publication_never_exposes_partial_backup() {
    for action in ["portable", "recovery"] {
        for point in ["staged", "published"] {
            let (root, store, id) = protected_checkpoint_fixture();
            drop(store);
            stop_during(&root, action, point);
            let out = root.with_extension("output");
            let backups = std::fs::read_dir(&out)
                .unwrap()
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("daena-"))
                .collect::<Vec<_>>();
            assert_eq!(backups.len(), usize::from(point == "published"));
            let mut store = ProjectStore::open_directory(&root).unwrap();
            if let Some(entry) = backups.first() {
                if action == "portable" {
                    let copy = ProjectStore::open_directory(entry.path()).unwrap();
                    assert_eq!(copy.list_documents(id).unwrap()[0].body.trim(), "Original");
                } else {
                    store.restore_recovery_backup(entry.path()).unwrap();
                }
            }
            store.flush_checkpoint("after termination").unwrap();
            drop(store);
            std::fs::remove_dir_all(root).unwrap();
            std::fs::remove_dir_all(out).unwrap();
        }
    }
}

#[test]
fn interrupted_install_child() {
    let Ok(root) = std::env::var("DAENA_TEST_INSTALL_ROOT") else {
        return;
    };
    let store = ProjectStore::open_directory(&root).unwrap();
    if std::env::var("DAENA_TEST_INTERRUPT")
        .unwrap()
        .ends_with(":project.json")
    {
        store
            .set_theme_pack(crate::ProjectThemePack::Builtin)
            .unwrap();
        store
            .flush_checkpoint("interrupt manifest replacement")
            .unwrap();
        panic!("did not reach manifest interruption point");
    }
    store
        .save_document(SaveDocument {
            entity_id: std::env::var("DAENA_TEST_ENTITY").unwrap(),
            body: "New runtime".into(),
            format: None,
        })
        .unwrap();
    store.flush_checkpoint("force interruption").unwrap();
    panic!("did not reach interruption point");
}

fn interrupted_fixture(point: &str, marker: bool) -> (PathBuf, String) {
    let (root, store, id) = protected_checkpoint_fixture();
    drop(store);
    let path = if marker {
        "checkpoint.json".into()
    } else {
        format!("entities/{id}/document.md")
    };
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("interrupted_install_child")
        .env("DAENA_TEST_INSTALL_ROOT", &root)
        .env("DAENA_TEST_ENTITY", &id)
        .env("DAENA_TEST_INTERRUPT", format!("{point}:{path}"))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
    (root, id)
}

#[test]
fn interrupted_install_recovers_displaced_manifest_only_for_matching_identity() {
    use crate::ProjectDirectoryIntent::Open;
    let (root, store, _) = protected_checkpoint_fixture();
    let id = store.info().unwrap().project_id;
    drop(store);
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("interrupted_install_child")
        .env("DAENA_TEST_INSTALL_ROOT", &root)
        .env("DAENA_TEST_INTERRUPT", "displaced:project.json")
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
    assert!(!root.join("project.json").exists());
    let load = |expected_id| {
        ProjectStore::load_directory(&root, Open { expected_id }, Default::default(), &[])
    };
    assert!(load(Some(Uuid::new_v4().to_string())).is_err());
    assert!(!root.join("project.json").exists());
    let recovered = load(id.clone()).unwrap();
    assert_eq!(recovered.info().unwrap().project_id, id);
    recovered.flush_checkpoint("retry manifest").unwrap();
    let manifest: crate::ProjectManifest = crate::read_json(&root.join("project.json")).unwrap();
    assert_eq!(manifest.theme_pack, crate::ProjectThemePack::Builtin);
    drop(recovered);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn interrupted_install_restarts_and_rebuilds() {
    for (point, marker) in [
        ("displaced", false),
        ("installed", false),
        ("displaced", true),
        ("installed", true),
    ] {
        let (root, id) = interrupted_fixture(point, marker);
        let store = ProjectStore::open_directory(&root).unwrap();
        store.flush_checkpoint("retry").unwrap();
        assert_eq!(store.sync_summary().unwrap().state, "clean");
        drop(store);
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&root).unwrap();
        assert_eq!(rebuilt.list_documents(id).unwrap()[0].body, "New runtime\n");
        drop(rebuilt);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn interrupted_install_never_reverts_an_acknowledged_generation() {
    let (root, id) = interrupted_fixture("acknowledged", true);
    let store = ProjectStore::open_directory(&root).unwrap();
    assert_eq!(store.sync_summary().unwrap().state, "clean");
    assert_eq!(
        std::fs::read_to_string(root.join(format!("entities/{id}/document.md"))).unwrap(),
        "New runtime\n"
    );
    assert!(store.portable_matches_runtime());
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn interrupted_install_keeps_a_later_edit() {
    let (root, id) = interrupted_fixture("installed", true);
    let doc = root.join(format!("entities/{id}/document.md"));
    std::fs::write(&doc, b"Newer external text").unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    assert!(store.flush_checkpoint("blocked retry").is_err());
    assert_eq!(store.list_documents(id).unwrap()[0].body, "New runtime");
    assert_eq!(std::fs::read(&doc).unwrap(), b"Newer external text");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_review_resolves_dirty_project_and_preserves_both_trees() {
    for choice in [CheckpointChoice::Local, CheckpointChoice::External] {
        let (root, mut store, id) = protected_checkpoint_fixture();
        let doc = root.join(format!("entities/{id}/document.md"));
        let asset = store
            .register_asset_bytes_with_options(
                upload_input(&id, "draft.txt", "text/plain"),
                b"attachment".to_vec(),
                None,
                None,
            )
            .unwrap();
        store.flush_checkpoint("with asset").unwrap();
        std::fs::write(&doc, b"External text\n").unwrap();
        store
            .save_document(SaveDocument {
                entity_id: id.clone(),
                body: "Local draft".into(),
                format: None,
            })
            .unwrap();
        assert!(store.flush_checkpoint("conflict").is_err());
        let review = store.review_checkpoint().unwrap();
        assert!(review
            .differences
            .iter()
            .any(|d| d.path.ends_with("/document.md")));
        let archive = PathBuf::from(store.resolve_checkpoint(&review.token, choice).unwrap());
        let wanted = match choice {
            CheckpointChoice::Local => "Local draft\n",
            CheckpointChoice::External => "External text\n",
        };
        store.flush_checkpoint("resolved").unwrap();
        assert_eq!(store.sync_summary().unwrap().state, "clean");
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), wanted);
        drop(store);
        for (folder, expected) in [("local", "Local draft\n"), ("external", "External text\n")] {
            let saved = ProjectStore::open_directory(archive.join(folder)).unwrap();
            assert_eq!(saved.list_documents(id.clone()).unwrap()[0].body, expected);
            assert_eq!(saved.asset_bytes(asset.id.clone()).unwrap(), b"attachment");
        }
        std::fs::remove_dir_all(root.join(".daena")).unwrap();
        let rebuilt = ProjectStore::open_directory(&root).unwrap();
        assert_eq!(rebuilt.list_documents(id.clone()).unwrap()[0].body, wanted);
        assert_eq!(
            rebuilt.asset_bytes(asset.id.clone()).unwrap(),
            b"attachment"
        );
        drop(rebuilt);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn checkpoint_review_refuses_stale_choices_and_untracked_removals() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let doc = root.join(format!("entities/{id}/document.md"));
    std::fs::write(&doc, b"external").unwrap();
    let first = store.review_checkpoint().unwrap();
    std::fs::write(&doc, b"modified").unwrap();
    assert!(store
        .resolve_checkpoint(&first.token, CheckpointChoice::Local)
        .is_err());
    let review = store.review_checkpoint().unwrap();
    store
        .save_document(SaveDocument {
            entity_id: id,
            body: "later".into(),
            format: None,
        })
        .unwrap();
    assert!(store
        .resolve_checkpoint(&review.token, CheckpointChoice::External)
        .is_err());
    let extra = root.join("assets/files/not-owned");
    std::fs::write(&extra, b"extra").unwrap();
    let review = store.review_checkpoint().unwrap();
    assert!(review.local_error.is_some());
    assert!(store
        .resolve_checkpoint(&review.token, CheckpointChoice::Local)
        .is_err());
    assert_eq!(std::fs::read(extra).unwrap(), b"extra");
    assert_eq!(std::fs::read(doc).unwrap(), b"modified");
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn portable_recovery_identifies_missing_entries_and_leaves_no_failed_copy() {
    let parent = std::env::temp_dir().join(format!("daena-recovery-test-{}", Uuid::new_v4()));
    let root = parent.join("source");
    std::fs::create_dir_all(&parent).unwrap();
    let store = ProjectStore::open_directory(&root).unwrap();
    let id = store
        .create_entity(CreateEntity {
            name: "Mira".into(),
            entity_type: None,
        })
        .unwrap()
        .id;
    store
        .save_document(SaveDocument {
            entity_id: id.clone(),
            body: "Biography".into(),
            format: None,
        })
        .unwrap();
    let survivor = store
        .create_entity(CreateEntity {
            name: "Survivor".into(),
            entity_type: None,
        })
        .unwrap();
    store.flush_checkpoint("recovery fixture").unwrap();
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    let folder = root.join("entities").join(&id);
    let metadata = folder.join("entity.json");
    let original = std::fs::read(&metadata).unwrap();
    let mut unsafe_doc: serde_json::Value = serde_json::from_slice(&original).unwrap();
    unsafe_doc["document"]["path"] = serde_json::json!("../moved.md");
    std::fs::write(&metadata, serde_json::to_vec(&unsafe_doc).unwrap()).unwrap();
    for _ in 0..2 {
        assert!(ProjectStore::recover_portable_copy(&root, &[]).is_err());
        assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 1);
    }
    std::fs::write(&metadata, original).unwrap();
    std::fs::remove_file(folder.join("document.md")).unwrap();
    assert!(ProjectStore::recover_portable_copy(&root, &[]).is_err());
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 1);
    std::fs::remove_dir_all(&folder).unwrap();
    let failure = ProjectStore::open_directory(&root)
        .err()
        .unwrap()
        .to_string();
    assert!(
        failure.contains(&format!("entities/{id}/entity.json")),
        "{failure}"
    );
    assert!(failure.contains("document.md"));
    let copy = ProjectStore::recover_portable_copy(&root, &[]).unwrap();
    let reopened = ProjectStore::open_directory(&copy).unwrap();
    assert!(reopened.get_entity(&survivor.id).unwrap().is_some());
    assert!(reopened.get_entity(&id).unwrap().is_none());
    drop(reopened);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn checkpoint_review_recovers_damaged_inventory_only_in_a_copy() {
    let (root, store, id) = protected_checkpoint_fixture();
    assert!(ProjectStore::recover_portable_copy(&root, &[]).is_err());
    drop(store);
    std::fs::remove_dir_all(root.join(".daena")).unwrap();
    std::fs::write(root.join("checkpoint.json"), b"broken").unwrap();
    assert!(ProjectStore::open_directory(&root).is_err());
    let copy = ProjectStore::recover_portable_copy(&root, &[]).unwrap();
    assert_eq!(
        std::fs::read(root.join("checkpoint.json")).unwrap(),
        b"broken"
    );
    let rebuilt = ProjectStore::open_directory(&copy).unwrap();
    assert_eq!(rebuilt.list_documents(id).unwrap()[0].body, "Original\n");
    drop(rebuilt);
    std::fs::remove_dir_all(copy).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_review_preserves_tampered_bytes_and_can_restore_a_managed_asset() {
    let (root, mut store, id) = protected_checkpoint_fixture();
    let asset = store
        .register_asset_bytes_with_options(
            upload_input(&id, "attachment.txt", "text/plain"),
            b"original".to_vec(),
            None,
            None,
        )
        .unwrap();
    store.flush_checkpoint("asset").unwrap();
    std::fs::write(root.join(&asset.path), b"modified").unwrap();
    let review = store.review_checkpoint().unwrap();
    assert!(review.external_error.is_some());
    assert!(store
        .resolve_checkpoint(&review.token, CheckpointChoice::External)
        .is_err());
    let archive = store
        .resolve_checkpoint(&review.token, CheckpointChoice::Local)
        .unwrap();
    assert_eq!(std::fs::read(root.join(&asset.path)).unwrap(), b"original");
    assert_eq!(
        std::fs::read(Path::new(&archive).join("external").join(&asset.path)).unwrap(),
        b"modified"
    );
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}
