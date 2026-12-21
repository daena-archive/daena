//! Explicit whole-project conflict resolution. A review grants no write access
//! to a subsequent version of either side.
use super::*;
use crate::storage::{
    self, normalized_project_path, CheckpointFile, CheckpointManifest,
    CHECKPOINT_MANIFEST_FILE as MARKER,
};
use std::fs;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointReview {
    pub token: String,
    pub differences: Vec<Difference>,
    pub external_error: Option<String>,
    pub local_error: Option<String>,
}

#[derive(Serialize)]
pub struct Difference {
    pub path: String,
    local: Option<String>,
    external: Option<String>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum CheckpointChoice {
    Local,
    External,
}

pub(super) fn copy_file(source: &Path, dir: &Path, relative: &str) -> Result<(), CoreError> {
    let target = normalized_project_path(dir, relative)?;
    fs::create_dir_all(target.parent().unwrap())?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&target)?;
    std::io::copy(&mut fs::File::open(source)?, &mut file)?;
    file.sync_all()?;
    crate::sync::sync_directory(target.parent().unwrap())?;
    Ok(())
}

pub(super) fn copy_inventory(
    root: &Path,
    dir: &Path,
    tree: &CheckpointManifest,
) -> Result<(), CoreError> {
    fs::create_dir(dir)?;
    copy_inventory_contents(root, dir, tree)
}

fn copy_inventory_contents(
    root: &Path,
    dir: &Path,
    tree: &CheckpointManifest,
) -> Result<(), CoreError> {
    for file in &tree.files {
        copy_file(&normalized_project_path(root, &file.path)?, dir, &file.path)?;
    }
    storage::validate_checkpoint(dir, tree)?;
    Ok(())
}

fn preview(
    root: &Path,
    file: Option<&&CheckpointFile>,
    budget: &mut u64,
) -> Result<Option<String>, CoreError> {
    use std::io::Read;
    let Some(file) = file else { return Ok(None) };
    if !file.path.starts_with("assets/") && file.size <= (*budget).min(32768) {
        let mut bytes = Vec::new();
        fs::File::open(normalized_project_path(root, &file.path)?)?
            .take(file.size + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 != file.size
            || format!("sha256:{}", digest_bytes(&bytes)) != file.sha256
        {
            return Err(stale());
        }
        *budget -= file.size;
        if let Ok(text) = String::from_utf8(bytes) {
            return Ok(Some(text));
        }
    }
    Ok(Some(format!("{} bytes · {}", file.size, file.sha256)))
}

fn stale() -> CoreError {
    CoreError::Conflict("The project changed. Review both versions again.".into())
}

impl ProjectStore {
    pub fn portable_matches_runtime(&self) -> bool {
        self.root
            .as_deref()
            .is_some_and(|root| self.trusted_checkpoint(root).is_ok())
    }

    /// Rescue a checkout with a damaged generated manifest without weakening
    /// normal open, replacing the source, or copying its private runtime.
    pub fn recover_portable_copy(
        root: &Path,
        records: &[(String, String)],
    ) -> Result<PathBuf, CoreError> {
        Self::recover_portable_copy_with_scopes(
            root,
            &crate::RecordScopes::from_project_records(records),
        )
    }

    pub fn recover_portable_copy_with_scopes(
        root: &Path,
        records: &crate::RecordScopes,
    ) -> Result<PathBuf, CoreError> {
        if normalized_project_path(root, ".daena/index.sqlite")?.try_exists()?
            || !normalized_project_path(root, MARKER)?.is_file()
        {
            return Err(CoreError::Conflict(
                "Recovery requires a portable folder with an inventory and no live runtime".into(),
            ));
        }
        let parent = root
            .parent()
            .ok_or_else(|| CoreError::Validation("Cannot recover a filesystem root".into()))?;
        let tree = storage::build_checkpoint_manifest(root, 0)?;
        storage::validate_checkpoint(root, &tree)?;
        let id = Uuid::new_v4();
        let stage = parent.join(format!(".incomplete-recovery-{id}"));
        let dir = parent.join(format!("Recovered-{id}"));
        fs::create_dir(&stage)?;
        let publish = || -> Result<(), CoreError> {
            copy_inventory_contents(root, &stage, &tree)?;
            storage::FilesystemRepository::open(&stage)?.scan_with_record_scopes(records)?;
            storage::validate_checkpoint(root, &tree)?;
            storage::write_checkpoint_manifest(&stage, &tree)?;
            fs::rename(&stage, &dir)?;
            Ok(())
        };
        if let Err(error) = publish() {
            let cleanup = fs::remove_dir_all(&stage)
                .err()
                .map(|reason| {
                    format!(
                        " Incomplete copy at {} could not be removed. {reason}",
                        stage.display()
                    )
                })
                .unwrap_or_default();
            let detail = error.to_string().replace(
                stage.to_string_lossy().as_ref(),
                root.to_string_lossy().as_ref(),
            );
            return Err(CoreError::Validation(format!(
                "Cannot recover {}. {detail}{cleanup}",
                root.display()
            )));
        }
        Ok(dir)
    }

    pub(super) fn write_portable_copy(
        &self,
        dir: &Path,
        source: &Path,
        manifest: &storage::ProjectManifest,
        snapshot: &ProjectSnapshot,
        generation: Generation,
    ) -> Result<(), CoreError> {
        Self::render_checkpoint(dir, manifest, snapshot)?;
        let mut copied = BTreeSet::new();
        for asset in &snapshot.assets {
            if !asset.path.starts_with("assets/") {
                return Err(CoreError::Validation("Invalid asset path".into()));
            }
            if copied.insert(&asset.path) {
                copy_file(
                    &normalized_project_path(
                        source,
                        &super::recovery::asset_path(&asset.content_hash)?,
                    )?,
                    dir,
                    &asset.path,
                )?;
            }
        }
        let saved = storage::build_checkpoint_manifest(dir, generation)?;
        storage::FilesystemRepository::open(dir)?
            .scan_with_record_scopes(&self.project_record_collections)?;
        storage::validate_checkpoint(dir, &saved)?;
        storage::write_checkpoint_manifest(dir, &saved)
    }

    pub fn review_checkpoint(&self) -> Result<CheckpointReview, CoreError> {
        let root = self.project_root()?;
        // A conflicted Markdown file can parse as a valid document. Never
        // import its markers or overwrite work in progress via Keep local.
        if root.join(".git").try_exists()?
            && self
                .git_status_reprobe()?
                .unmerged_paths
                .iter()
                .any(|path| Self::is_canonical_git_path(path))
        {
            return Err(CoreError::Conflict(
                "Resolve the project file conflicts in Snapshots or Git before reviewing portable files.".into(),
            ));
        }
        let batch = crate::sync::SyncExporter::begin(root, &Uuid::new_v4().to_string())?;
        let stage = batch.staging_root();
        let generation = self.content_generation()?;
        let snapshot = self.export_snapshot()?;
        Self::render_checkpoint(&stage, &self.runtime_project_manifest()?, &snapshot)?;
        let mut local = storage::build_checkpoint_manifest(&stage, generation)?;
        for asset in &snapshot.assets {
            local.files.push(CheckpointFile {
                path: asset.path.clone(),
                size: asset.size as u64,
                sha256: asset.content_hash.clone(),
            });
        }
        local.files.sort_by(|a, b| a.path.cmp(&b.path));
        local
            .files
            .dedup_by(|a, b| a.path == b.path && a.sha256 == b.sha256);
        local.validate(&stage.join(MARKER))?;
        let disk = storage::build_checkpoint_manifest(root, generation)?;
        storage::validate_checkpoint(root, &disk)?;
        let project_id: String = self.connection.query_row(
            "SELECT project_id FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )?;
        if disk.project_id != project_id {
            return Err(CoreError::Conflict(
                "These files belong to a different project".into(),
            ));
        }
        let marker = crate::sync::hash_path(root, MARKER)?;
        let token = self.review_token(&disk, &marker)?;
        let external_error = storage::FilesystemRepository::open(root)?
            .scan_with_record_scopes(&self.project_record_collections)
            .and_then(|project| {
                let assets = project
                    .snapshot
                    .assets
                    .iter()
                    .map(|a| a.path.as_str())
                    .collect::<BTreeSet<_>>();
                if let Some(extra) = disk.files.iter().find(|file| {
                    file.path.starts_with("assets/") && !assets.contains(file.path.as_str())
                }) {
                    return Err(CoreError::Conflict(format!(
                        "Move the unreferenced file {} outside the project first.",
                        extra.path
                    )));
                }
                Ok(())
            })
            .err()
            .map(|e| e.to_string());
        let runtime = local
            .files
            .iter()
            .map(|f| (&f.path, f))
            .collect::<BTreeMap<_, _>>();
        let portable = disk
            .files
            .iter()
            .map(|f| (&f.path, f))
            .collect::<BTreeMap<_, _>>();
        let mut differences = Vec::new();
        let mut budget = 256 * 1024;
        let mut local_error = None;
        let previous = self.acknowledged_paths(root)?;
        for path in runtime
            .keys()
            .chain(portable.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            let left = runtime.get(path);
            let right = portable.get(path);
            if left != right {
                if left.is_none() && !previous.contains(path) {
                    local_error = Some(format!(
                        "Move the untracked file {path} outside the project before keeping the local version."
                    ));
                }
                differences.push(Difference {
                    path: path.clone(),
                    local: preview(&stage, left, &mut budget)?,
                    external: preview(root, right, &mut budget)?,
                });
            }
        }
        // Both choices require a complete archive of the local version.
        // Don't offer an action that cannot preserve the author's data.
        for asset in &snapshot.assets {
            let path = normalized_project_path(
                root,
                &format!(".daena/assets/{}", asset_digest(&asset.content_hash)?),
            )?;
            if !matches!(streamed_file_digest(&path), Ok((hash, size)) if hash == asset.content_hash && size == asset.size)
            {
                let message = format!("Runtime bytes for {} are missing or damaged. Use Restore as separate project in Project Center with a verified recovery backup.", asset.path);
                return Ok(CheckpointReview {
                    token,
                    differences,
                    local_error: Some(message.clone()),
                    external_error: Some(message),
                });
            }
        }
        Ok(CheckpointReview {
            token,
            differences,
            external_error,
            local_error,
        })
    }

    fn acknowledged_paths(&self, root: &Path) -> Result<BTreeSet<String>, CoreError> {
        let path = normalized_project_path(root, MARKER)?;
        let digest: Option<String> = self.connection.query_row(
            "SELECT checkpoint_digest FROM runtime_meta WHERE key='runtime'",
            [],
            |row| row.get(0),
        )?;
        if let Ok(tree) = storage::read_json::<CheckpointManifest>(&path) {
            if Some(digest_bytes(&storage::canonical_json_bytes(&tree)?)) == digest {
                return Ok(tree.files.into_iter().map(|f| f.path).collect());
            }
        }
        Ok(BTreeSet::new())
    }

    fn review_token(
        &self,
        tree: &CheckpointManifest,
        marker: &Option<String>,
    ) -> Result<String, CoreError> {
        Ok(digest_bytes(&serde_json::to_vec(&(
            &self.database_epoch,
            tree,
            marker,
        ))?))
    }

    pub fn resolve_checkpoint(
        &mut self,
        token: &str,
        choice: CheckpointChoice,
    ) -> Result<String, CoreError> {
        if let Some(worker) = self.export_worker.take() {
            worker.stop_without_drain()?;
        }
        let result = self.resolve_quiesced(token, choice);
        self.restart_export_worker()?;
        result
    }

    fn resolve_quiesced(
        &mut self,
        token: &str,
        choice: CheckpointChoice,
    ) -> Result<String, CoreError> {
        let root = self.project_root()?.to_path_buf();
        let generation = self.content_generation()?;
        let disk = storage::build_checkpoint_manifest(&root, generation)?;
        let marker = crate::sync::hash_path(&root, MARKER)?;
        if token != self.review_token(&disk, &marker)? {
            return Err(stale());
        }
        storage::validate_checkpoint(&root, &disk)?;
        let review = self.review_checkpoint()?;
        if review.token != token {
            return Err(stale());
        }
        let blocked = match choice {
            CheckpointChoice::Local => review.local_error,
            CheckpointChoice::External => review.external_error,
        };
        if let Some(error) = blocked {
            return Err(CoreError::Conflict(error));
        }
        let archive =
            normalized_project_path(&root, &format!(".daena/conflicts/{}", Uuid::new_v4()))?;
        fs::create_dir(&archive)?;
        let external = archive.join("external");
        copy_inventory(&root, &external, &disk)?;
        if marker.is_some() {
            copy_file(
                &normalized_project_path(&root, MARKER)?,
                &archive,
                "original-checkpoint.json",
            )?;
            if crate::sync::hash_path(&archive, "original-checkpoint.json")? != marker {
                return Err(stale());
            }
        }
        storage::write_checkpoint_manifest(&external, &disk)?;
        let local = archive.join("local");
        let snapshot = self.export_snapshot()?;
        let manifest = self.runtime_project_manifest()?;
        self.write_portable_copy(
            &local,
            &root.join(".daena"),
            &manifest,
            &snapshot,
            generation,
        )?;
        if self.content_generation()? != generation
            || crate::sync::hash_path(&root, MARKER)? != marker
        {
            return Err(stale());
        }
        match choice {
            CheckpointChoice::Local => {
                self.export_against(
                    &root,
                    &manifest,
                    &snapshot,
                    generation,
                    Some((disk, marker)),
                )?;
            }
            CheckpointChoice::External => {
                self.install_import(disk, marker)?;
            }
        }
        Ok(archive.to_string_lossy().into_owned())
    }
}
