//! Count the changes covered by each document or field namespace in the
//! same transaction as the generation update. A gap requires a full render.
use super::checkpoint_index::VerifiedIndex;
use super::*;
use crate::storage::{self, CHECKPOINT_MANIFEST_FILE};

pub(super) struct CheckpointDelta {
    base: Generation,
    digest: String,
    changes: BTreeMap<String, Option<Vec<u8>>>,
    assets: Vec<(String, i64)>,
}

impl ProjectStore {
    pub(super) fn reset_checkpoint_delta(db: &Connection) -> Result<(), CoreError> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS checkpoint_file_index (
                singleton INTEGER PRIMARY KEY CHECK(singleton=1), epoch TEXT NOT NULL,
                digest TEXT NOT NULL, data BLOB NOT NULL, checksum TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS checkpoint_base (
                singleton INTEGER PRIMARY KEY CHECK(singleton=1),
                epoch TEXT NOT NULL, generation INTEGER NOT NULL, digest TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS checkpoint_edits (
                entity_id TEXT NOT NULL, kind TEXT NOT NULL, namespace TEXT NOT NULL,
                edits INTEGER NOT NULL, PRIMARY KEY(entity_id,kind,namespace)
             ) WITHOUT ROWID;
             DELETE FROM checkpoint_edits;
             INSERT OR REPLACE INTO checkpoint_base
             SELECT 1,database_epoch,exported_generation,checkpoint_digest FROM runtime_meta WHERE key='runtime';"
        )?;
        // A document delta already writes entity.json. Count its timestamp
        // update only if the document edit was tracked in this generation.
        db.execute_batch(
            "CREATE TRIGGER IF NOT EXISTS checkpoint_document_timestamp
             AFTER UPDATE OF updated_at ON entities
             WHEN NEW.id=OLD.id AND NEW.name=OLD.name AND NEW.entity_type IS OLD.entity_type
              AND NEW.deleted=OLD.deleted AND NEW.created_at=OLD.created_at
             BEGIN
               UPDATE checkpoint_edits SET edits=edits+1
               WHERE entity_id=NEW.id AND kind='document' AND namespace='';
             END;",
        )?;
        // Count rows, not transactions. Multiple edits of the same file take
        // one slot. Key moves, entity changes and other tables are untracked.
        for (name, event, row, kind, namespace, guard) in [
            (
                "document_edit_v2",
                "UPDATE OF body ON documents",
                "NEW",
                "document",
                "''",
                "WHEN NEW.id=OLD.id AND NEW.entity_id=OLD.entity_id",
            ),
            (
                "document_insert",
                "INSERT ON documents",
                "NEW",
                "document",
                "''",
                "",
            ),
            (
                "field_insert",
                "INSERT ON entity_fields",
                "NEW",
                "fields",
                "NEW.namespace",
                "",
            ),
            (
                "field_update",
                "UPDATE ON entity_fields",
                "NEW",
                "fields",
                "NEW.namespace",
                "WHEN NEW.entity_id=OLD.entity_id AND NEW.namespace=OLD.namespace",
            ),
            (
                "field_delete",
                "DELETE ON entity_fields",
                "OLD",
                "fields",
                "OLD.namespace",
                "",
            ),
        ] {
            db.execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS checkpoint_{name} AFTER {event} {guard}
                 BEGIN
                    INSERT INTO checkpoint_edits VALUES({row}.entity_id,'{kind}',{namespace},1)
                    ON CONFLICT(entity_id,kind,namespace) DO UPDATE SET edits=edits+1;
                 END;"
            ))?;
        }
        Ok(())
    }

    pub(super) fn checkpoint_delta(&self) -> Result<Option<CheckpointDelta>, CoreError> {
        let db = &self.connection;
        if !db.query_row(
            "SELECT COUNT(*)=2 FROM sqlite_master WHERE type='table' AND name IN ('checkpoint_base','checkpoint_edits')",
            [], |row| row.get::<_, bool>(0),
        )? {
            return Ok(None);
        }
        let hint = db
            .query_row(
                "SELECT d.generation,d.digest FROM checkpoint_base d
             JOIN runtime_meta m ON m.key='runtime' AND m.database_epoch=d.epoch
             AND m.exported_generation=d.generation AND m.checkpoint_digest=d.digest
             WHERE m.export_error IS NULL AND m.content_generation-d.generation=
             (SELECT coalesce(sum(edits),0) FROM checkpoint_edits)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((base, digest)) = hint else {
            return Ok(None);
        };
        let mut changes = BTreeMap::new();
        let mut dirty = db.prepare("SELECT entity_id,kind,namespace FROM checkpoint_edits")?;
        let mut rows = dirty.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let kind: String = row.get(1)?;
            let namespace: String = row.get(2)?;
            storage::validate_component(&id, Path::new("entities"), "entity.id")?;
            match kind.as_str() {
                "document" => {
                    let mut query = db.prepare_cached(
                        "SELECT d.id,d.body,e.name,e.entity_type,e.deleted,e.created_at,e.updated_at
                         FROM documents d JOIN entities e ON e.id=d.entity_id WHERE d.entity_id=?1 LIMIT 2"
                    )?;
                    let mut docs = query.query([&id])?;
                    let Some(doc) = docs.next()? else {
                        return Ok(None);
                    };
                    let body: String = doc.get(1)?;
                    let entity = storage::EntityFile {
                        id: id.clone(),
                        name: doc.get(2)?,
                        entity_type: doc.get(3)?,
                        deleted: doc.get(4)?,
                        created_at: doc.get(5)?,
                        updated_at: doc.get(6)?,
                        document: Some(storage::EntityDocumentRef {
                            id: doc.get(0)?,
                            path: "document.md".into(),
                        }),
                    };
                    if docs.next()?.is_some() {
                        return Ok(None);
                    }
                    changes.insert(
                        format!("entities/{id}/document.md"),
                        Some(storage::canonical_markdown(&body).into_bytes()),
                    );
                    changes.insert(
                        format!("entities/{id}/entity.json"),
                        Some(storage::canonical_json_bytes(&entity)?),
                    );
                }
                "fields" => {
                    let owner = db
                        .query_row(
                            "SELECT module_id FROM module_namespaces WHERE namespace=?1",
                            [&namespace],
                            |row| row.get::<_, String>(0),
                        )
                        .optional()?
                        .unwrap_or_else(|| storage::CORE_PLUGIN_ID.into());
                    let filename = storage::field_filename(&owner, &namespace)?;
                    let mut fields = db.prepare_cached(
                        "SELECT key,value FROM entity_fields WHERE entity_id=?1 AND namespace=?2",
                    )?;
                    let values = fields
                        .query_map(params![id, namespace], |row| {
                            Ok((row.get(0)?, decode_field_value(row.get(1)?)))
                        })?
                        .collect::<Result<storage::FieldsFile, _>>()?;
                    for key in values.keys() {
                        storage::validate_component(key, Path::new(&filename), "field.key")?;
                    }
                    let bytes = if values.is_empty() {
                        None
                    } else {
                        Some(storage::canonical_json_bytes(&values)?)
                    };
                    changes.insert(format!("entities/{id}/fields/{filename}"), bytes);
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(CheckpointDelta {
            base,
            digest,
            changes,
            assets: recovery::asset_inventory(db)?,
        }))
    }

    pub(super) fn export_delta(
        &self,
        root: &Path,
        generation: Generation,
        delta: CheckpointDelta,
    ) -> Result<(), CoreError> {
        let mut transaction = crate::sync::SyncExporter::begin(root, &Uuid::new_v4().to_string())?;
        let (mut tree, marker) =
            self.read_checkpoint_inventory(root, Some((delta.base, &delta.digest)))?;
        let mut index = VerifiedIndex::load(root, &self.connection);
        index.verify_tree(root, &tree)?;
        for (hash, size) in &delta.assets {
            let relative = format!(".daena/{}", recovery::asset_path(hash)?);
            storage::normalized_project_path(root, &relative)?;
            index.verify_file(root, &relative, hash, *size as u64)?;
        }
        if !delta.changes.is_empty() {
            let mut files = tree
                .files
                .into_iter()
                .map(|file| (file.path.clone(), file))
                .collect::<BTreeMap<_, _>>();
            for (path, bytes) in delta.changes {
                let old = files.remove(&path).map(|file| file.sha256);
                if let Some(bytes) = bytes {
                    let hash = format!("sha256:{}", digest_bytes(&bytes));
                    if old.as_ref() != Some(&hash) {
                        transaction.stage_bytes_with_expected(&path, &bytes, old)?;
                    }
                    files.insert(
                        path.clone(),
                        storage::CheckpointFile {
                            path,
                            size: bytes.len() as u64,
                            sha256: hash,
                        },
                    );
                } else if let Some(hash) = old {
                    transaction.stage_remove(&path, hash);
                }
            }
            tree.files = files.into_values().collect();
        } else if marker == format!("sha256:{}", delta.digest) {
            // Nothing to publish. Still detect a marker swap during verification.
            if crate::sync::hash_path(root, CHECKPOINT_MANIFEST_FILE)? != Some(marker) {
                return Err(CoreError::Conflict(
                    "checkpoint.json changed during verification".into(),
                ));
            }
            index.persist(self, generation, &delta.digest);
            return Ok(());
        }
        tree.content_generation = generation;
        let (_, digest) = Self::publish_checkpoint(
            root,
            transaction,
            &tree,
            Some(marker),
            Vec::new(),
            &mut index,
            |digest| self.record_checkpoint(generation, digest, true),
        )?;
        index.persist(self, generation, &digest);
        Ok(())
    }
}
