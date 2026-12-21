//! Verified backups and same-project runtime recovery.
use super::conflicts::{copy_file, copy_inventory};
use super::*;
use crate::storage::{self, normalized_project_path};
use std::fs;
use std::io::Write;

// Stage beside the destination so publication never crosses volumes.
struct Stage(PathBuf);
impl Stage {
    fn new(parent: &Path) -> Result<Self, CoreError> {
        let path = parent.join(format!(".daena-stage-{}", Uuid::new_v4()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn publish(
    root: &Path,
    dir: &Path,
    kind: &str,
    build: impl FnOnce(&Path, &str) -> Result<(), CoreError>,
) -> Result<String, CoreError> {
    let root = root.canonicalize()?;
    if dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(CoreError::Validation("Invalid backup destination".into()));
    }
    let ancestor = dir
        .ancestors()
        .find(|path| path.exists())
        .unwrap_or(Path::new("."));
    let resolved = ancestor
        .canonicalize()?
        .join(dir.strip_prefix(ancestor).unwrap_or(dir));
    if resolved.starts_with(&root) && !resolved.starts_with(root.join(".daena/backups")) {
        return Err(CoreError::Validation(
            "Choose a backup folder outside the project".into(),
        ));
    }
    fs::create_dir_all(dir)?;
    let stage = Stage::new(dir)?;
    let payload = stage.0.join("payload");
    let name = format!("daena-{kind}-{}-{}", chrono_like_now(), Uuid::new_v4());
    build(&payload, &name)?;
    crate::sync::sync_directory(&payload)?;
    let output = dir.join(name);
    #[cfg(test)]
    backup_interrupt(kind, "staged");
    fs::rename(payload, &output)?;
    crate::sync::sync_directory(dir)?;
    #[cfg(test)]
    backup_interrupt(kind, "published");
    Ok(output.to_string_lossy().into_owned())
}

#[cfg(test)]
type CopyHook = fn(&Path, &Path) -> Result<(), CoreError>;
#[cfg(test)]
thread_local! {
    pub(super) static AFTER_BACKUP_COPY:Cell<Option<CopyHook>>=const{Cell::new(None)};
}
#[cfg(test)]
fn after_copy(root: &Path, output: &Path) -> Result<(), CoreError> {
    if let Some(hook) = AFTER_BACKUP_COPY.with(Cell::take) {
        hook(root, output)?;
    }
    Ok(())
}

#[cfg(test)]
fn backup_interrupt(kind: &str, point: &str) {
    if std::env::var("DAENA_TEST_BACKUP_INTERRUPT").ok() == Some(format!("{kind}-{point}")) {
        std::process::exit(73);
    }
}

#[derive(Serialize, Deserialize)]
struct Recovery {
    version: u32,
    database_hash: String,
    database_size: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    automatic: Option<String>,
}

pub(super) fn asset_inventory(connection: &Connection) -> Result<Vec<(String, i64)>, CoreError> {
    let mut query = connection.prepare("SELECT DISTINCT content_hash,size FROM assets")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn asset_path(hash: &str) -> Result<String, CoreError> {
    Ok(format!("assets/{}", asset_digest(hash)?))
}

fn verify_recovery(connection: &Connection, dir: &Path) -> Result<(), CoreError> {
    ProjectStore::validate_runtime_metadata(connection, None)?;
    ProjectStore::verify_database(connection)?;
    if crate::sync::has_journal_table(connection)?
        && connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM checkpoint_install)",
            [],
            |row| row.get::<_, bool>(0),
        )?
    {
        return Err(CoreError::Conflict(
            "Recovery database has an unfinished checkpoint".into(),
        ));
    }
    for (hash, size) in asset_inventory(connection)? {
        let path = normalized_project_path(dir, &asset_path(&hash)?)?;
        if streamed_file_digest(&path)? != (hash, size) {
            return Err(CoreError::CorruptStorage(
                "Recovery asset failed verification".into(),
            ));
        }
    }
    Ok(())
}

// A single step completes the copy or rolls it back on drop, including
// SQLITE_BUSY. Never retry indefinitely during application shutdown.
fn copy_database(from: &Connection, to: &mut Connection) -> Result<(), CoreError> {
    let backup = rusqlite::backup::Backup::new(from, to)?;
    match backup.step(-1)? {
        rusqlite::backup::StepResult::Done => Ok(()),
        _ => Err(CoreError::Conflict(
            "Database busy during recovery copy".into(),
        )),
    }
}

impl ProjectStore {
    pub fn portable_backup_to(&self, dir: impl AsRef<Path>) -> Result<String, CoreError> {
        self.flush_checkpoint("portable backup")?;
        self.portable_backup_after_checkpoint(dir)
    }

    pub fn portable_backup_after_checkpoint(
        &self,
        dir: impl AsRef<Path>,
    ) -> Result<String, CoreError> {
        let root = self.project_root()?;
        let _lock = crate::sync::SyncLock::export(root)?;
        let (tree, marker) = self.trusted_checkpoint(root)?;
        if tree.content_generation != self.content_generation()? {
            return Err(CoreError::Conflict(
                "Project changed before backup. Retry the backup.".into(),
            ));
        }
        publish(root, dir.as_ref(), "portable", |out, _| {
            copy_inventory(root, out, &tree)?;
            storage::write_checkpoint_manifest(out, &tree)?;
            #[cfg(test)]
            after_copy(root, out)?;
            let saved: storage::CheckpointManifest =
                storage::read_json(&out.join(storage::CHECKPOINT_MANIFEST_FILE))?;
            if storage::canonical_json_bytes(&saved)? != storage::canonical_json_bytes(&tree)? {
                return Err(CoreError::Conflict("Backup inventory changed".into()));
            }
            storage::FilesystemRepository::open(out)?
                .scan_with_record_scopes(&self.project_record_collections)?;
            storage::validate_checkpoint(out, &tree)?;
            if self.trusted_checkpoint(root)?.1 != marker
                || self.content_generation()? != tree.content_generation
            {
                return Err(CoreError::Conflict(
                    "Project changed during backup. Retry the backup.".into(),
                ));
            }
            Ok(())
        })
    }

    pub(super) fn with_export_paused<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        if self.export_worker.is_none() {
            return operation(self);
        }
        // Allocate the replacement before stopping the current worker. It
        // receives no work until the exclusive operation has finished. A
        // thread creation error must never mask a committed restore.
        let root = self.project_root()?;
        let idle = ExportWorker::start(root, &project_database_path(root))?;
        let worker = self.export_worker.replace(idle).unwrap();
        let result = worker.stop_without_drain().and_then(|_| operation(self));
        // Resume pending generations even on error. Wake checks dirty state.
        self.wake_export_worker();
        result
    }

    pub fn recovery_backup_to(&mut self, dir: impl AsRef<Path>) -> Result<String, CoreError> {
        self.with_export_paused(|store| store.write_recovery(dir.as_ref(), false))
    }

    pub(super) fn archive_current_runtime(&self) -> Result<String, CoreError> {
        let dir = normalized_project_path(self.project_root()?, ".daena/backups")?;
        self.write_recovery(&dir, true)
    }

    fn write_recovery(&self, dir: &Path, automatic: bool) -> Result<String, CoreError> {
        let root = self.project_root()?;
        publish(root, dir, "recovery", |out, name| {
            fs::create_dir(out)?;
            let path = out.join("index.sqlite");
            let mut db = Connection::open(&path)?;
            copy_database(&self.connection, &mut db)?;
            db.pragma_update(None, "journal_mode", "DELETE")?;
            let inventory = asset_inventory(&db)?;
            db.close().map_err(|(_, error)| error)?;
            fs::OpenOptions::new().write(true).open(&path)?.sync_all()?;
            let (database_hash, database_size) = streamed_file_digest(&path)?;
            for (hash, _) in inventory {
                let relative = asset_path(&hash)?;
                let source = normalized_project_path(root, &format!(".daena/{relative}"))?;
                copy_file(&source, out, &relative)?;
            }
            let meta = Recovery {
                version: 1,
                database_hash,
                database_size,
                automatic: automatic.then(|| name.to_owned()),
            };
            let mut marker = fs::File::create_new(out.join("recovery.json"))?;
            let bytes = storage::canonical_json_bytes(&meta)?;
            marker.write_all(&bytes)?;
            marker.sync_all()?;
            drop(marker);
            #[cfg(test)]
            after_copy(root, out)?;
            if fs::read(normalized_project_path(out, "recovery.json")?)? != bytes
                || streamed_file_digest(&normalized_project_path(out, "index.sqlite")?)?
                    != (meta.database_hash, meta.database_size)
            {
                return Err(CoreError::Conflict(
                    "Recovery backup changed while copying".into(),
                ));
            }
            let saved = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            verify_recovery(&saved, out)
        })
    }

    pub fn restore_recovery_backup(&mut self, path: impl AsRef<Path>) -> Result<(), CoreError> {
        self.with_export_paused(|store| store.restore_verified(path.as_ref()))
    }

    // Build replacement state away from the writer. A failed projection,
    // validation or final SQLite copy must leave its epoch and receipts intact.
    pub(super) fn replace_snapshot(
        &mut self,
        snapshot: &ProjectSnapshot,
        request: &str,
        fingerprint: &str,
    ) -> Result<(), CoreError> {
        let archive = self
            .root
            .as_ref()
            .map(|_| self.archive_current_runtime())
            .transpose()?;
        let stage;
        let candidate = if let Some(path) = &archive {
            stage = Stage::new(&self.project_root()?.join(".daena"))?;
            self.recovery_candidate(Path::new(path), &stage)?
        } else {
            let mut candidate = Self::in_memory()?;
            copy_database(&self.connection, &mut candidate.connection)?;
            candidate
        };
        candidate.import_snapshot_with_mode_and_sync_with_request_and_search(
            snapshot, true, false, None, true,
        )?;
        let epoch = Uuid::new_v4().to_string();
        // Retain only a fence for previous request IDs. An old first-write
        // request might still match an absent document after restoration.
        candidate.connection.execute(
            "UPDATE mutation_receipts SET state='invalidated',result='null',fingerprint='invalidated' WHERE state!='invalidated'", [],
        )?;
        candidate.connection.execute(
            "UPDATE runtime_meta SET database_epoch=?1,content_generation=content_generation+1 WHERE key='runtime'",
            [&epoch],
        )?;
        candidate
            .begin_mutation_with_fingerprint(request, None, &[], fingerprint)?
            .commit()?;
        candidate.verify_index()?;
        copy_database(&candidate.connection, &mut self.connection)?;
        self.database_epoch = epoch;
        if let Some(path) = archive {
            self.rotate_archives(&path, None);
        }
        // with_export_paused resumes the worker after the operation.
        if self.export_worker.is_none() {
            self.notify_export_worker()?;
        }
        Ok(())
    }

    fn recovery_candidate(&self, artifact: &Path, stage: &Stage) -> Result<Self, CoreError> {
        let root = self.project_root()?.to_owned();
        let marker_path = normalized_project_path(artifact, "recovery.json")?;
        if !marker_path.is_file() {
            return Err(CoreError::Validation(
                "Missing recovery.json. A database-only backup cannot verify its assets. Keep the original database and asset folder together.".into()
            ));
        }
        let meta: Recovery = storage::read_json(&marker_path)?;
        copy_file(
            &normalized_project_path(artifact, "index.sqlite")?,
            &stage.0,
            "index.sqlite",
        )?;
        let path = stage.0.join("index.sqlite");
        if meta.version != 1
            || streamed_file_digest(&path)? != (meta.database_hash, meta.database_size)
        {
            return Err(CoreError::CorruptStorage(
                "Recovery database failed verification".into(),
            ));
        }
        let candidate = Self::open_database(&path, Some(root), None, false, false)?;
        verify_recovery(&candidate.connection, artifact)?;
        let identity = |db: &Connection| {
            db.query_row(
                "SELECT project_id FROM runtime_meta WHERE key='runtime'",
                [],
                |row| row.get::<_, String>(0),
            )
        };
        if identity(&candidate.connection)? != identity(&self.connection)? {
            return Err(CoreError::Conflict(
                "Recovery backup belongs to another project".into(),
            ));
        }
        Ok(candidate)
    }

    /// Materialize a files-only sibling from the verified backup. Never read
    /// damaged source assets or acknowledge a changed source inventory.
    pub fn restore_recovery_copy(&self, artifact: impl AsRef<Path>) -> Result<String, CoreError> {
        let root = self.project_root()?.canonicalize()?;
        let parent = root
            .parent()
            .ok_or_else(|| CoreError::Validation("Cannot recover a filesystem root".into()))?;
        let artifact = artifact.as_ref();
        let stage = Stage::new(parent)?;
        let candidate = self.recovery_candidate(artifact, &stage)?;
        let manifest = candidate.runtime_project_manifest()?;
        let project_id: String = candidate.connection.query_row(
            "SELECT project_id FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )?;
        if manifest.id != project_id {
            return Err(CoreError::Conflict(
                "Project identity changed during recovery".into(),
            ));
        }
        let snapshot = candidate.export_snapshot()?;
        publish(&root, parent, "recovered", |out, _| {
            self.write_portable_copy(
                out,
                artifact,
                &manifest,
                &snapshot,
                candidate.content_generation()?,
            )
        })
    }

    /// Recover project content without touching the live database, checkpoint,
    /// grants or drafts. Extension snapshots contain content, not project settings.
    pub fn restore_plugin_backup_copy(&self, id: &str) -> Result<String, CoreError> {
        let root = self.project_root()?.canonicalize()?;
        let parent = root
            .parent()
            .ok_or_else(|| CoreError::Validation("Cannot recover a filesystem root".into()))?;
        let snapshot = self.verified_plugin_snapshot(id)?;
        let manifest = self.runtime_project_manifest()?;
        let runtime = normalized_project_path(&root, ".daena")?;
        for asset in &snapshot.assets {
            let path = normalized_project_path(&runtime, &asset_path(&asset.content_hash)?)?;
            if !path.is_file() {
                return Err(CoreError::CorruptStorage(format!(
                    "Missing attachment for this extension backup: {}",
                    asset.filename
                )));
            }
        }
        // The portable scan checks copied bytes against the recorded hashes
        // and sizes before the staged directory becomes visible.
        publish(&root, parent, "recovered", |out, _| {
            self.write_portable_copy(out, &runtime, &manifest, &snapshot, 0)
        })
    }

    fn restore_verified(&mut self, artifact: &Path) -> Result<(), CoreError> {
        let root = self.project_root()?.to_owned();
        let (previous, marker) = self.trusted_checkpoint(&root)?;
        let stage = Stage::new(&root.join(".daena"))?;
        let candidate = self.recovery_candidate(artifact, &stage)?;
        let generation = self
            .content_generation()?
            .max(candidate.content_generation()?)
            .checked_add(1)
            .ok_or_else(|| CoreError::Validation("Generation overflow".into()))?;
        let epoch = Uuid::new_v4().to_string();
        candidate
            .connection
            .execute("DELETE FROM mutation_receipts", [])?;
        candidate.connection.execute(
            "UPDATE runtime_meta SET database_epoch=?1, content_generation=?2 WHERE key='runtime'",
            params![epoch, generation],
        )?;
        candidate.rebuild_search()?;
        candidate.rebuild_maps_projection()?;
        let manifest = candidate.runtime_project_manifest()?;
        let snapshot = candidate.export_snapshot()?;
        // Only add verified, content-addressed bytes. This also repairs a
        // missing local object shared by the candidate and the old runtime.
        for (hash, _) in asset_inventory(&candidate.connection)? {
            let relative = asset_path(&hash)?;
            normalized_project_path(&root, &format!(".daena/{relative}"))?;
            store_runtime_asset_file(
                &root,
                &normalized_project_path(artifact, &relative)?,
                Some(&hash),
            )?;
        }
        let archive = self.archive_current_runtime()?;
        // SQLite's backup transaction replaces the live database, including
        // its pending install row, only after portable verification succeeds.
        Self::install_snapshot(
            &root,
            &manifest,
            &snapshot,
            generation,
            false,
            || {
                storage::validate_checkpoint(&root, &previous)?;
                Ok((previous, Some(marker)))
            },
            |digest| {
                storage::FilesystemRepository::open(&root)?
                    .scan_with_record_scopes(&self.project_record_collections)?;
                candidate.record_checkpoint(generation, digest, true)?;
                candidate.verify_index()?;
                copy_database(&candidate.connection, &mut self.connection)
            },
        )?;
        self.database_epoch = epoch;
        self.rotate_archives(&archive, Some(artifact));
        Ok(())
    }
}

// Only automatic, same-project rollback points participate. Never let
// retention turn an already committed operation into an apparent failure.
const MAX_ARCHIVES: usize = 5;
const ARCHIVE_BUDGET: u64 = 2 * 1024 * 1024 * 1024;

struct Archive {
    path: PathBuf,
    size: u64,
    assets: BTreeSet<String>,
}

impl Archive {
    fn verified(path: PathBuf, project: &str) -> Result<Self, CoreError> {
        let marker = normalized_project_path(&path, "recovery.json")?;
        let meta: Recovery = storage::read_json(&marker)?;
        if meta.version != 1
            || meta.automatic.as_deref() != path.file_name().and_then(|n| n.to_str())
        {
            return Err(CoreError::Validation("Unmanaged backup".into()));
        }
        let db_path = normalized_project_path(&path, "index.sqlite")?;
        if streamed_file_digest(&db_path)? != (meta.database_hash, meta.database_size) {
            return Err(CoreError::CorruptStorage("Modified archive".into()));
        }
        let db = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let id: String = db.query_row(
            "SELECT project_id FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )?;
        if id != project {
            return Err(CoreError::Validation("Different project".into()));
        }
        verify_recovery(&db, &path)?;
        let mut size = meta.database_size as u64 + marker.metadata()?.len();
        let mut assets = BTreeSet::new();
        for (hash, bytes) in asset_inventory(&db)? {
            size = size.saturating_add(bytes as u64);
            assets.insert(asset_digest(&hash)?);
        }
        // Extra files may be personal notes or SQLite sidecars. Do not
        // count the archive towards the budget or prune anything inside it.
        let exact = |dir: &Path, expected: BTreeSet<String>| -> Result<(), CoreError> {
            let names = fs::read_dir(dir)?
                .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
                .collect::<Result<BTreeSet<_>, _>>()?;
            if names != expected {
                return Err(CoreError::Conflict("Archive contents changed".into()));
            }
            Ok(())
        };
        let mut files = BTreeSet::from(["index.sqlite".into(), "recovery.json".into()]);
        if !assets.is_empty() {
            files.insert("assets".into());
            exact(&path.join("assets"), assets.clone())?;
        }
        exact(&path, files)?;
        Ok(Self { path, size, assets })
    }

    fn remove(self) -> Result<(), CoreError> {
        // Never recursively delete a directory in the project. If a file
        // arrives after verification, leave it and the directory intact.
        let dir = self.path.join("assets");
        if !self.assets.is_empty() {
            for file in self.assets {
                fs::remove_file(normalized_project_path(
                    &self.path,
                    &format!("assets/{file}"),
                )?)?;
            }
            fs::remove_dir(dir)?;
        }
        for name in ["index.sqlite", "recovery.json"] {
            fs::remove_file(normalized_project_path(&self.path, name)?)?;
        }
        fs::remove_dir(self.path)?;
        Ok(())
    }
}

impl ProjectStore {
    pub(super) fn rotate_archives(&self, latest: &str, source: Option<&Path>) {
        if let Err(error) = self.prune_archives(Path::new(latest), source, ARCHIVE_BUDGET) {
            eprintln!("Kept recovery archives after cleanup error: {error}");
        }
    }

    pub(super) fn prune_archives(
        &self,
        latest: &Path,
        source: Option<&Path>,
        budget: u64,
    ) -> Result<(), CoreError> {
        let dir = normalized_project_path(self.project_root()?, ".daena/backups")?;
        let project: String = self.connection.query_row(
            "SELECT project_id FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )?;
        let source = source.map(Path::canonicalize).transpose()?;
        let mut paths = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let Some((stamp, id)) = name
                .to_str()
                .and_then(|n| n.strip_prefix("daena-recovery-"))
                .and_then(|n| n.split_once('-'))
            else {
                continue;
            };
            if let (Ok(stamp), Ok(_)) = (stamp.parse::<u128>(), Uuid::parse_str(id)) {
                paths.push((stamp, entry.path()));
            }
        }
        paths.sort_unstable_by(|a, b| b.cmp(a));
        // Clock rollback or a renamed latest backup is a reason to keep all.
        if paths.len() <= 2 || paths[0].1 != latest {
            return Ok(());
        }
        let mut count = 0;
        let mut total = 0u64;
        for (_, path) in paths {
            let archive = match Archive::verified(path.clone(), &project) {
                Ok(verified) => verified,
                Err(_) if path != latest => continue,
                Err(err) => return Err(err),
            };
            count += 1;
            total = total.saturating_add(archive.size);
            if count > 2
                && (count > MAX_ARCHIVES || total > budget)
                && Some(path.canonicalize()?) != source
            {
                archive.remove()?;
            }
        }
        crate::sync::sync_directory(&dir)
    }
}
