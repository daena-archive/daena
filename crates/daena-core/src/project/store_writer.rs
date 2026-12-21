// Mutation transactions and receipts.
use super::checkpoint_index::VerifiedIndex;
use super::*;

impl ProjectStore {
    pub(crate) fn notify_export_worker(&self) -> Result<(), CoreError> {
        if self.suppress_sync.get() {
            return Ok(());
        }
        if self.root.is_some() {
            if self.export_worker.is_some() {
                self.wake_export_worker();
            } else {
                self.export_latest_generation()?;
            }
        }
        Ok(())
    }

    pub(crate) fn begin_mutation<'a>(
        &'a self,
        request_id: &str,
        result: Option<&serde_json::Value>,
        affected_prefixes: &[String],
    ) -> Result<rusqlite::Transaction<'a>, CoreError> {
        let fingerprint = result.map_or_else(
            || digest_bytes(b"null"),
            |value| digest_bytes(value.to_string().as_bytes()),
        );
        self.begin_mutation_with_fingerprint(request_id, result, affected_prefixes, &fingerprint)
    }

    pub(crate) fn begin_mutation_with_fingerprint<'a>(
        &'a self,
        request_id: &str,
        result: Option<&serde_json::Value>,
        affected_prefixes: &[String],
        fingerprint: &str,
    ) -> Result<rusqlite::Transaction<'a>, CoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let _ = affected_prefixes;
        let result_json = result.map_or_else(|| "null".into(), serde_json::Value::to_string);
        let stored_fingerprint: Option<String> = transaction
            .query_row(
                "SELECT fingerprint FROM mutation_receipts WHERE request_id=?1",
                params![request_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(stored_fingerprint) = stored_fingerprint {
            if stored_fingerprint != fingerprint {
                return Err(CoreError::Conflict(
                    "request ID was reused with different inputs".into(),
                ));
            }
        }
        transaction.execute(
            "INSERT INTO mutation_receipts(request_id,result,fingerprint,committed_at,state) VALUES (?1,?2,?3,?4,'completed') ON CONFLICT(request_id) DO UPDATE SET result=excluded.result,fingerprint=excluded.fingerprint,committed_at=excluded.committed_at,state='completed'",
            params![request_id, result_json, fingerprint, chrono_like_now()],
        )?;
        Ok(transaction)
    }

    pub(crate) fn write_mutation_result(
        &self,
        request_id: &str,
        result: &serde_json::Value,
    ) -> Result<(), CoreError> {
        self.connection.execute(
            "UPDATE mutation_receipts SET result=?1 WHERE request_id=?2",
            params![result.to_string(), request_id],
        )?;
        Ok(())
    }

    pub(crate) fn export_complete_snapshot(
        &self,
        root: &Path,
        manifest: &crate::storage::ProjectManifest,
        snapshot: &ProjectSnapshot,
        target_generation: Generation,
    ) -> Result<usize, CoreError> {
        self.export_against(root, manifest, snapshot, target_generation, None)
    }

    pub(super) fn export_against(
        &self,
        root: &Path,
        manifest: &crate::storage::ProjectManifest,
        snapshot: &ProjectSnapshot,
        target_generation: Generation,
        reviewed: Option<(crate::storage::CheckpointManifest, Option<String>)>,
    ) -> Result<usize, CoreError> {
        let (count, index, digest) = Self::install_snapshot(
            root,
            manifest,
            snapshot,
            target_generation,
            reviewed.is_some(),
            || match reviewed {
                Some((previous, hash)) => {
                    crate::storage::validate_checkpoint(root, &previous)?;
                    Ok((previous, hash))
                }
                None => {
                    let (previous, hash) = self.trusted_checkpoint(root)?;
                    Ok((previous, Some(hash)))
                }
            },
            |digest| self.record_checkpoint(target_generation, digest, true),
        )?;
        index.persist(self, target_generation, &digest);
        Ok(count)
    }

    // The final SQLite operation must either acknowledge the installed tree
    // atomically or fail with the old runtime and its install journal intact.
    pub(super) fn install_snapshot(
        root: &Path,
        manifest: &crate::storage::ProjectManifest,
        snapshot: &ProjectSnapshot,
        target_generation: Generation,
        resolving: bool,
        baseline: impl FnOnce()
            -> Result<(crate::storage::CheckpointManifest, Option<String>), CoreError>,
        finish: impl FnOnce(&str) -> Result<(), CoreError>,
    ) -> Result<(usize, VerifiedIndex, String), CoreError> {
        let mut index = VerifiedIndex::new(root);
        manifest.validate(&root.join("project.json"))?;
        let mut transaction = crate::sync::SyncExporter::begin(root, &Uuid::new_v4().to_string())?;
        let (previous, manifest_hash) = baseline()?;
        let previous_hashes = previous
            .files
            .iter()
            .map(|file| (file.path.as_str(), &file.sha256))
            .collect::<BTreeMap<_, _>>();
        let staging_root = transaction.staging_root();
        Self::render_checkpoint(&staging_root, manifest, snapshot)?;
        let mut current_sources = staged_canonical_sources(&staging_root, snapshot)?;
        let mut transaction_staged_paths = BTreeSet::new();
        let mut current_path_set = current_sources
            .iter()
            .map(|source| source.path.clone())
            .collect::<BTreeSet<_>>();
        for asset in &snapshot.assets {
            if current_path_set.contains(&asset.path) {
                continue;
            }
            let source = runtime_asset_path(root, &asset.content_hash)?;
            let relative = format!(".daena/{}", recovery::asset_path(&asset.content_hash)?);
            index.verify_file(root, &relative, &asset.content_hash, asset.size as u64)?;
            let portable_hash = previous_hashes.get(asset.path.as_str()).copied().cloned();
            if portable_hash.as_deref() != Some(asset.content_hash.as_str()) {
                transaction.stage_file_with_expected(&asset.path, &source, portable_hash)?;
                transaction_staged_paths.insert(asset.path.clone());
            }
            current_path_set.insert(asset.path.clone());
            current_sources.push(crate::storage::CanonicalSource {
                path: asset.path.clone(),
                content_hash: asset.content_hash.clone(),
                format_version: crate::storage::PROJECT_FORMAT_VERSION,
            });
        }
        let project_manifest_hash = crate::sync::hash_path(&staging_root, "project.json")?
            .ok_or_else(|| CoreError::Validation("staged project manifest is missing".into()))?;
        current_sources.push(crate::storage::CanonicalSource {
            path: "project.json".into(),
            content_hash: project_manifest_hash,
            format_version: crate::storage::PROJECT_FORMAT_VERSION,
        });
        current_sources.sort_by(|left, right| left.path.cmp(&right.path));
        current_sources.dedup_by(|left, right| left.path == right.path);
        let current_paths = current_sources
            .iter()
            .map(|source| source.path.as_str())
            .collect::<BTreeSet<_>>();
        for source in &current_sources {
            if transaction_staged_paths.contains(&source.path) {
                continue;
            }
            let portable_hash = previous_hashes.get(source.path.as_str()).copied().cloned();
            if portable_hash.as_deref() == Some(source.content_hash.as_str()) {
                continue;
            }
            let staged = crate::storage::normalized_project_path(&staging_root, &source.path)?;
            transaction.stage_file_with_expected(&source.path, &staged, portable_hash)?;
        }
        let mut stale_dirs = Vec::new();
        let mut owned_assets = None;
        for file in &previous.files {
            let stale = !current_paths.contains(file.path.as_str());
            if file.path.starts_with("assets/")
                && (stale || (!resolving && transaction_staged_paths.contains(&file.path)))
            {
                // Older inventories could include loose attachments that had
                // never been imported. Inventory membership alone is insufficient.
                if owned_assets.is_none() {
                    owned_assets = Some(checkpoint_assets(root, &previous)?);
                }
                if owned_assets
                    .as_ref()
                    .and_then(|assets| assets.get(&file.path))
                    != Some(&file.sha256)
                {
                    return Err(CoreError::Conflict(format!(
                        "cannot replace or remove unreferenced file {}",
                        file.path
                    )));
                }
            }
            if !stale {
                continue;
            }
            if let Some(dir) = file
                .path
                .strip_suffix("/entity.json")
                .filter(|dir| dir.starts_with("entities/"))
            {
                stale_dirs.push(dir);
            }
            transaction.stage_remove(&file.path, file.sha256.clone());
        }
        let checkpoint = crate::storage::checkpoint_manifest_from_sources(
            root,
            target_generation,
            &current_sources,
            |path| transaction.pending_path(path),
        )?;
        let (count, digest) = Self::publish_checkpoint(
            root,
            transaction,
            &checkpoint,
            manifest_hash,
            stale_dirs,
            &mut index,
            finish,
        )?;
        Ok((count, index, digest))
    }

    pub(super) fn publish_checkpoint(
        root: &Path,
        mut transaction: crate::sync::SyncExporter,
        checkpoint: &crate::storage::CheckpointManifest,
        manifest_hash: Option<String>,
        stale_dirs: Vec<&str>,
        index: &mut VerifiedIndex,
        finish: impl FnOnce(&str) -> Result<(), CoreError>,
    ) -> Result<(usize, String), CoreError> {
        let bytes = crate::storage::canonical_json_bytes(checkpoint)?;
        let digest = digest_bytes(&bytes);
        let expected_hash = format!("sha256:{digest}");
        let marker = crate::storage::CHECKPOINT_MANIFEST_FILE;
        if manifest_hash.as_ref() != Some(&expected_hash) {
            transaction.stage_bytes_with_expected(marker, &bytes, manifest_hash)?;
        }
        let applied = transaction.commit_logged(
            &project_database_path(root),
            || {
                index.verify_tree(root, checkpoint)?;
                if crate::sync::hash_path(root, marker)?.as_ref() != Some(&expected_hash) {
                    return Err(CoreError::Conflict(
                        "checkpoint.json changed during export".into(),
                    ));
                }
                for dir in stale_dirs {
                    for relative in [format!("{dir}/fields"), dir.to_owned()] {
                        let path = crate::storage::normalized_project_path(root, &relative)?;
                        match std::fs::remove_dir(&path) {
                            Ok(()) => {}
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                            Err(error) => {
                                return Err(CoreError::Conflict(format!(
                                    "cannot remove empty directory {relative}: {error}"
                                )))
                            }
                        }
                    }
                }
                Ok(())
            },
            || finish(&digest),
        )?;
        index.after_install(root, checkpoint, &applied);
        Ok((applied.len(), digest))
    }

    pub(super) fn render_checkpoint(
        staging_root: &Path,
        manifest: &crate::storage::ProjectManifest,
        snapshot: &ProjectSnapshot,
    ) -> Result<(), CoreError> {
        std::fs::create_dir_all(staging_root).map_err(|error| CoreError::Io {
            operation: "create checkpoint staging root",
            source: error,
        })?;
        crate::storage::write_json(&staging_root.join("project.json"), manifest)?;
        let mut documents_by_entity = BTreeMap::new();
        for document in &snapshot.documents {
            documents_by_entity
                .entry(document.entity_id.as_str())
                .or_insert(document);
        }
        let mut fields_by_entity = BTreeMap::<&str, Vec<&FieldValue>>::new();
        for field in &snapshot.fields {
            fields_by_entity
                .entry(field.entity_id.as_str())
                .or_default()
                .push(field);
        }
        let mut relationships_by_entity = BTreeMap::<&str, Vec<&Relationship>>::new();
        for relationship in &snapshot.relationships {
            relationships_by_entity
                .entry(relationship.source_id.as_str())
                .or_default()
                .push(relationship);
        }
        let mut assets_by_entity = BTreeMap::<&str, Vec<&Asset>>::new();
        for asset in &snapshot.assets {
            assets_by_entity
                .entry(asset.entity_id.as_str())
                .or_default()
                .push(asset);
        }
        let namespace_owners = crate::storage::namespace_owners(snapshot)?;
        for entity in &snapshot.entities {
            crate::storage::write_canonical_entity(
                staging_root,
                entity,
                documents_by_entity.get(entity.id.as_str()).copied(),
                fields_by_entity
                    .get(entity.id.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                relationships_by_entity
                    .get(entity.id.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                assets_by_entity
                    .get(entity.id.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
                &namespace_owners,
            )?;
        }
        let plugin_ids = snapshot
            .modules
            .iter()
            .map(|module| module.module_id.as_str())
            .chain(
                snapshot
                    .module_records
                    .iter()
                    .map(|record| record.module_id.as_str()),
            )
            .collect::<BTreeSet<_>>();
        for plugin_id in plugin_ids {
            crate::storage::write_canonical_plugin(staging_root, manifest, snapshot, plugin_id)?;
        }
        Ok(())
    }

    pub(crate) fn install_checkpoint_manifest_value(
        &self,
        root: &Path,
        generation: Generation,
        checkpoint: &crate::storage::CheckpointManifest,
    ) -> Result<(), CoreError> {
        let digest =
            crate::storage::canonical_json_bytes(checkpoint).map(|bytes| digest_bytes(&bytes))?;
        crate::storage::write_checkpoint_manifest(root, checkpoint)?;
        self.record_checkpoint(generation, &digest, false)
    }

    pub(super) fn record_checkpoint(
        &self,
        generation: Generation,
        digest: &str,
        exported: bool,
    ) -> Result<(), CoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        if exported && crate::sync::has_journal_table(&transaction)? {
            transaction.execute("DELETE FROM checkpoint_install", [])?;
        }
        let recorded = transaction.execute(
            "UPDATE runtime_meta SET exported_generation=?1, checkpoint_digest=?2, export_error=NULL
             WHERE key='runtime' AND exported_generation<=?1 AND content_generation>=?1",
            params![generation, digest],
        )?;
        if recorded != 1 {
            return Err(CoreError::Conflict(format!(
                "cannot acknowledge checkpoint generation {generation}"
            )));
        }
        if exported {
            Self::reset_checkpoint_delta(&transaction)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn committed_mutation<T: DeserializeOwned>(
        &self,
        request_id: Option<&str>,
    ) -> Result<Option<T>, CoreError> {
        self.committed_mutation_with_fingerprint(request_id, None)
    }

    pub(crate) fn committed_mutation_with_fingerprint<T: DeserializeOwned>(
        &self,
        request_id: Option<&str>,
        fingerprint: Option<&str>,
    ) -> Result<Option<T>, CoreError> {
        let Some(request_id) = request_id else {
            return Ok(None);
        };
        self.request_id(Some(request_id))?;
        let Some(_root) = self.root.as_deref() else {
            return Ok(None);
        };
        if let Some(fingerprint) = fingerprint {
            let stored: Option<String> = self
                .connection
                .query_row(
                    "SELECT fingerprint FROM mutation_receipts WHERE request_id=?1",
                    params![request_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(stored) = stored {
                if stored != fingerprint {
                    return Err(CoreError::Conflict(
                        "request ID was reused with different inputs".into(),
                    ));
                }
            }
        }
        let receipt: Option<(String, String)> = self
            .connection
            .query_row(
                "SELECT result,fingerprint FROM mutation_receipts WHERE request_id=?1 AND state='completed'",
                params![request_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let result = match receipt {
            Some((result, stored_fingerprint)) => {
                if let Some(fingerprint) = fingerprint {
                    if fingerprint != stored_fingerprint {
                        return Err(CoreError::Conflict(
                            "request ID was reused with different inputs".into(),
                        ));
                    }
                }
                result
            }
            None => return Ok(None),
        };
        let result = serde_json::from_str(&result)
            .map_err(|error| CoreError::Serialization(error.to_string()))?;
        serde_json::from_value(result)
            .map(Some)
            .map_err(|error| CoreError::Serialization(error.to_string()))
    }

    pub(crate) fn ensure_expected_revision(
        expected: Option<&str>,
        actual: String,
        record: &str,
    ) -> Result<(), CoreError> {
        if let Some(expected) = expected {
            if expected != actual {
                return Err(CoreError::Conflict(format!(
                    "{record} revision conflict: expected {expected}, current {actual}"
                )));
            }
        }
        Ok(())
    }
}

fn checkpoint_assets(
    root: &Path,
    checkpoint: &crate::storage::CheckpointManifest,
) -> Result<BTreeMap<String, String>, CoreError> {
    let mut owned = BTreeMap::new();
    for file in &checkpoint.files {
        if file.path.starts_with("entities/") && file.path.ends_with("/assets.json") {
            let path = crate::storage::normalized_project_path(root, &file.path)?;
            let bytes = std::fs::read(&path)?;
            if format!("sha256:{}", digest_bytes(&bytes)) != file.sha256 {
                return Err(CoreError::Conflict(format!(
                    "asset list changed during export: {}",
                    file.path
                )));
            }
            let metadata: crate::storage::AssetsFile = crate::storage::parse_json(&path, &bytes)?;
            for asset in metadata.assets {
                owned.insert(asset.path, asset.content_hash);
            }
        }
    }
    Ok(owned)
}
