use crate::error::CoreError;
use crate::project::{
    Asset, Document, Entity, FieldValue, MigrationHistoryEntry, ModuleNamespace, ModuleRecord,
    ModuleState, ProjectSnapshot, Relationship,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

/// Portable checkpoint contract for the database-authoritative runtime.
/// This is an intentional alpha hard cut; older projects must be reset and
/// re-imported rather than silently interpreted by this runtime.
pub const PROJECT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProjectThemePack {
    #[default]
    Follow,
    Builtin,
    Pack {
        #[serde(rename = "pluginId")]
        plugin_id: String,
        #[serde(rename = "themeId")]
        theme_id: String,
    },
}

impl ProjectThemePack {
    fn is_follow(&self) -> bool {
        matches!(self, Self::Follow)
    }

    pub fn validate(&self, path: &Path) -> Result<(), CoreError> {
        let ProjectThemePack::Pack {
            plugin_id,
            theme_id,
        } = self
        else {
            return Ok(());
        };
        for (label, value) in [("pluginId", plugin_id), ("themeId", theme_id)] {
            if value.trim().is_empty()
                || value.len() > 128
                || value.chars().any(|character| {
                    character.is_whitespace() || matches!(character, '/' | '\\' | '\0')
                })
            {
                return Err(codec_error(
                    path,
                    "project.theme-pack",
                    format!("{label} is invalid"),
                ));
            }
        }
        Ok(())
    }
}
pub const CORE_PLUGIN_ID: &str = "daena.core";
pub const CHECKPOINT_MANIFEST_FILE: &str = "checkpoint.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub created_at: String,
    #[serde(default)]
    pub ai_enabled: bool,
    #[serde(default, skip_serializing_if = "ProjectThemePack::is_follow")]
    pub theme_pack: ProjectThemePack,
}

impl ProjectManifest {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: PROJECT_FORMAT_VERSION,
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            created_at: crate::project::chrono_like_now(),
            ai_enabled: false,
            theme_pack: ProjectThemePack::Follow,
        }
    }

    pub fn validate(&self, path: &Path) -> Result<(), CoreError> {
        if self.format_version != PROJECT_FORMAT_VERSION {
            return Err(codec_error(
                path,
                "project.format-version",
                format!(
                    "expected formatVersion {}, found {}",
                    PROJECT_FORMAT_VERSION, self.format_version
                ),
            ));
        }
        validate_uuid(path, "project.id", &self.id)?;
        if self.name.trim().is_empty() {
            return Err(codec_error(path, "project.name", "name cannot be empty"));
        }
        self.theme_pack.validate(path)?;
        if self.created_at.trim().is_empty() {
            return Err(codec_error(
                path,
                "project.created-at",
                "createdAt cannot be empty",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointManifest {
    pub format_version: u32,
    pub project_id: String,
    pub content_generation: i64,
    pub files: Vec<CheckpointFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

impl CheckpointManifest {
    pub fn validate(&self, path: &Path) -> Result<(), CoreError> {
        if self.format_version != PROJECT_FORMAT_VERSION {
            return Err(codec_error(
                path,
                "checkpoint.format-version",
                format!(
                    "expected formatVersion {}, found {}",
                    PROJECT_FORMAT_VERSION, self.format_version
                ),
            ));
        }
        validate_uuid(path, "checkpoint.project-id", &self.project_id)?;
        if self.content_generation < 0 {
            return Err(codec_error(
                path,
                "checkpoint.generation",
                "content generation cannot be negative",
            ));
        }
        let mut previous = None;
        for file in &self.files {
            let safe_path = !file.path.is_empty()
                && !file.path.contains('\\')
                && !file.path.contains('\0')
                && !file.path.starts_with('/')
                && !file.path.split('/').any(|component| {
                    component.is_empty()
                        || component == "."
                        || component == ".."
                        || component.contains(':')
                });
            if file.path == CHECKPOINT_MANIFEST_FILE || !safe_path {
                return Err(codec_error(
                    path,
                    "checkpoint.path",
                    format!("invalid checkpoint path {}", file.path),
                ));
            }
            if previous.is_some_and(|previous: &str| previous >= file.path.as_str()) {
                return Err(codec_error(
                    path,
                    "checkpoint.order",
                    "checkpoint files must be unique and sorted",
                ));
            }
            if !file.sha256.starts_with("sha256:") {
                return Err(codec_error(
                    path,
                    "checkpoint.digest",
                    format!("invalid digest for {}", file.path),
                ));
            }
            previous = Some(file.path.as_str());
        }
        Ok(())
    }
}

pub fn build_checkpoint_manifest(
    root: &Path,
    content_generation: i64,
) -> Result<CheckpointManifest, CoreError> {
    let sources = collect_canonical_sources(root)?;
    checkpoint_manifest_from_sources(root, content_generation, &sources, |relative| {
        normalized_project_path(root, relative)
    })
}

/// Resolve sizes from staged replacements or unchanged portable files.
/// The full installed tree is checked again before acknowledging it.
pub(crate) fn checkpoint_manifest_from_sources(
    root: &Path,
    content_generation: i64,
    sources: &[CanonicalSource],
    resolve: impl Fn(&str) -> Result<PathBuf, CoreError>,
) -> Result<CheckpointManifest, CoreError> {
    let manifest_path = resolve("project.json")?;
    let project: ProjectManifest = read_json(&manifest_path)?;
    project.validate(&manifest_path)?;
    if content_generation < 0 {
        return Err(codec_error(
            root,
            "checkpoint.generation",
            "content generation cannot be negative",
        ));
    }
    let files = sources
        .iter()
        .map(|source| {
            let path = resolve(&source.path)?;
            let size = fs::metadata(&path)
                .map_err(|error| codec_error(&path, "checkpoint.metadata", error))?
                .len();
            Ok(CheckpointFile {
                path: source.path.clone(),
                size,
                sha256: source.content_hash.clone(),
            })
        })
        .collect::<Result<Vec<_>, CoreError>>()?;
    let checkpoint = CheckpointManifest {
        format_version: PROJECT_FORMAT_VERSION,
        project_id: project.id,
        content_generation,
        files,
    };
    checkpoint.validate(&root.join(CHECKPOINT_MANIFEST_FILE))?;
    Ok(checkpoint)
}

pub fn validate_checkpoint(root: &Path, checkpoint: &CheckpointManifest) -> Result<(), CoreError> {
    validate_checkpoint_membership(root, checkpoint, &mut |_| {})?;
    for expected in &checkpoint.files {
        let path = normalized_project_path(root, &expected.path)?;
        let size = fs::metadata(&path)
            .map_err(|error| codec_error(&path, "checkpoint.metadata", error))?
            .len();
        if size != expected.size || digest_file(&path)? != expected.sha256 {
            return Err(codec_error(
                &path,
                "checkpoint.digest",
                "checkpoint file size or digest does not match",
            ));
        }
    }
    Ok(())
}

/// Record directory identity before enumeration, including empty folders.
pub(crate) fn validate_checkpoint_membership(
    root: &Path,
    checkpoint: &CheckpointManifest,
    visit: &mut dyn FnMut(&Path),
) -> Result<(), CoreError> {
    let checkpoint_path = root.join(CHECKPOINT_MANIFEST_FILE);
    checkpoint.validate(&checkpoint_path)?;
    validate_canonical_layout(root)?;
    let expected_project: ProjectManifest =
        read_json(&normalized_project_path(root, "project.json")?)?;
    expected_project.validate(&root.join("project.json"))?;
    if checkpoint.project_id != expected_project.id {
        return Err(codec_error(
            &checkpoint_path,
            "checkpoint.project-id",
            "checkpoint project ID does not match project.json",
        ));
    }
    let actual = collect_canonical_paths(root, visit)?;
    check_membership(root, &actual, &checkpoint.files)
}

/// A document or inspector replacement changes the enclosing directories.
/// Apply the same layout, symlink and inventory checks to just that entry.
pub(crate) fn validate_checkpoint_entity(
    root: &Path,
    checkpoint: &CheckpointManifest,
    dir: &str,
    visit: &mut dyn FnMut(&Path),
) -> Result<(), CoreError> {
    let path = normalized_project_path(root, dir)?;
    validate_entity_directory(root, &path)?;
    let mut actual = Vec::new();
    collect_files(&path, &mut actual, visit)?;
    let prefix = format!("{dir}/");
    let start = checkpoint.files.partition_point(|f| f.path < prefix);
    let candidates = &checkpoint.files[start..];
    let len = candidates.partition_point(|f| f.path.starts_with(&prefix));
    check_membership(root, &actual, &candidates[..len])
}

fn check_membership(
    root: &Path,
    actual: &[PathBuf],
    files: &[CheckpointFile],
) -> Result<(), CoreError> {
    if actual.len() != files.len()
        || actual
            .iter()
            .zip(files)
            .any(|(path, expected)| path.strip_prefix(root).ok() != Some(Path::new(&expected.path)))
    {
        let present: BTreeSet<_> = actual
            .iter()
            .filter_map(|path| path.strip_prefix(root).ok())
            .collect();
        let missing: Vec<_> = files
            .iter()
            .filter(|file| !present.contains(Path::new(&file.path)))
            .map(|file| file.path.as_str())
            .collect();
        let mut message = "checkpoint file inventory does not match the portable tree".to_owned();
        if !missing.is_empty() {
            let shown = missing.len().min(8);
            message.push_str(&format!(
                ". Missing files ({}). {}",
                missing.len(),
                missing[..shown].join(", ")
            ));
            if missing.len() > shown {
                message.push_str(&format!(" and {} more", missing.len() - shown));
            }
        }
        return Err(codec_error(
            &root.join(CHECKPOINT_MANIFEST_FILE),
            "checkpoint.files",
            message,
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct EntityFile {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub entity_type: Option<String>,
    pub deleted: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<EntityDocumentRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EntityDocumentRef {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RelationshipsFile {
    pub relationships: Vec<CanonicalRelationship>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalRelationship {
    pub id: String,
    pub target_id: String,
    #[serde(rename = "type")]
    pub relationship_type: String,
    pub metadata: serde_json::Value,
}

pub type FieldsFile = BTreeMap<String, serde_json::Value>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AssetsFile {
    pub assets: Vec<CanonicalAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAsset {
    pub id: String,
    pub namespace: String,
    pub filename: String,
    pub content_hash: String,
    pub size: i64,
    pub mime_type: String,
    pub path: String,
    pub created_at: String,
    #[serde(default = "default_asset_role")]
    pub role: String,
    #[serde(default = "default_asset_reference_scope")]
    pub reference_scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<serde_json::Value>,
}

fn default_asset_role() -> String {
    crate::project::ASSET_ROLE_ATTACHMENT.into()
}

fn default_asset_reference_scope() -> String {
    crate::project::ASSET_REFERENCE_SCOPE_ENTITY.into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct PluginStateFile {
    pub plugin_id: String,
    pub namespaces: Vec<String>,
    #[serde(default = "default_plugin_enabled")]
    pub enabled: bool,
    pub data_version: i64,
    pub schema_version: i64,
    pub schema_checksum: String,
    pub selected_package_version: Option<String>,
    pub migrations: Vec<CanonicalMigration>,
    pub preserved_state: serde_json::Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<CanonicalModuleRecord>,
    /// Project-owned schema overlay JSON (currently used by Lore).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_overlay: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalModuleRecord {
    pub collection: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_entity_id: Option<String>,
    pub value: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

fn default_plugin_enabled() -> bool {
    true
}

fn canonical_module_records(
    snapshot: &ProjectSnapshot,
    plugin_id: &str,
) -> Vec<CanonicalModuleRecord> {
    let mut records = snapshot
        .module_records
        .iter()
        .filter(|record| record.module_id == plugin_id)
        .map(|record| CanonicalModuleRecord {
            collection: record.collection.clone(),
            id: record.id.clone(),
            owner_entity_id: record.owner_entity_id.clone(),
            value: record.value.clone(),
            created_at: record.created_at.clone(),
            updated_at: record.updated_at.clone(),
        })
        .collect::<Vec<_>>();
    records
        .sort_by(|left, right| (&left.collection, &left.id).cmp(&(&right.collection, &right.id)));
    records
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalMigration {
    pub id: String,
    pub from_version: i64,
    pub to_version: i64,
    pub checksum: String,
    pub package_digest: String,
    pub applied_at: String,
}

#[derive(Debug, Clone)]
pub struct CanonicalProject {
    pub manifest: ProjectManifest,
    pub snapshot: ProjectSnapshot,
}

/// A transient path/hash pair used while building or validating a checkpoint.
/// It is never persisted in the runtime database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CanonicalSource {
    pub path: String,
    pub content_hash: String,
    pub format_version: u32,
}

/// Filesystem-backed repository boundary for canonical project data.
///
/// The repository owns the scan and codec; callers receive a validated
/// snapshot and its source manifest, never a database connection or an
/// arbitrary filesystem handle.
#[derive(Debug, Clone)]
pub struct FilesystemRepository {
    root: PathBuf,
}

impl FilesystemRepository {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let root = path.as_ref();
        let metadata = fs::symlink_metadata(root)
            .map_err(|error| codec_error(root, "repository.open", error))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(codec_error(
                root,
                "repository.root",
                "repository root must be a real directory",
            ));
        }
        validate_canonical_layout(root)?;
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    pub fn scan(&self) -> Result<CanonicalProject, CoreError> {
        self.scan_with_project_records(&std::collections::BTreeSet::new())
    }

    pub fn scan_with_project_records(
        &self,
        project_records: &std::collections::BTreeSet<(String, String)>,
    ) -> Result<CanonicalProject, CoreError> {
        let records = RecordScopes::from_project_records(project_records);
        self.scan_with_record_scopes(&records)
    }

    pub(crate) fn scan_with_record_scopes(
        &self,
        project_records: &RecordScopes,
    ) -> Result<CanonicalProject, CoreError> {
        read_canonical_project_with_project_records(&self.root, project_records)
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }
}

pub(crate) fn initialize_plugin_state(
    root: &Path,
    plugin_id: &str,
    enabled: bool,
) -> Result<(), CoreError> {
    validate_component(plugin_id, root, "plugin.id")?;
    let path = normalized_project_path(root, &format!("plugins/{plugin_id}.json"))?;
    if path.try_exists()? {
        return Ok(());
    }
    write_json(
        &path,
        &PluginStateFile {
            plugin_id: plugin_id.into(),
            namespaces: Vec::new(),
            enabled,
            data_version: 0,
            schema_version: 0,
            schema_checksum: digest_bytes(&canonical_json_bytes(&serde_json::json!([]))?),
            selected_package_version: None,
            migrations: Vec::new(),
            preserved_state: serde_json::json!({}),
            records: Vec::new(),
            schema_overlay: None,
        },
    )
}

impl PluginStateFile {
    fn validate(&self, path: &Path) -> Result<(), CoreError> {
        validate_component(&self.plugin_id, path, "plugin.id")?;
        if self.data_version < 0 || self.schema_version < 0 {
            return Err(codec_error(
                path,
                "plugin.version",
                "versions cannot be negative",
            ));
        }
        if self.schema_checksum.trim().is_empty() {
            return Err(codec_error(
                path,
                "plugin.schema-checksum",
                "schema checksum cannot be empty",
            ));
        }
        if !self.preserved_state.is_object() {
            return Err(codec_error(
                path,
                "plugin.preserved-state",
                "preserved state must be an object",
            ));
        }
        let mut record_ids = BTreeSet::new();
        for record in &self.records {
            validate_component(&record.collection, path, "plugin.record.collection")?;
            validate_uuid(path, "plugin.record.id", &record.id)?;
            if let Some(owner) = &record.owner_entity_id {
                validate_uuid(path, "plugin.record.owner", owner)?;
            }
            if !record.value.is_object() {
                return Err(codec_error(
                    path,
                    "plugin.record.value",
                    "record value must be an object",
                ));
            }
            if record.created_at.trim().is_empty() || record.updated_at.trim().is_empty() {
                return Err(codec_error(
                    path,
                    "plugin.record.timestamp",
                    "record timestamps cannot be empty",
                ));
            }
            if !record_ids.insert(record.id.clone()) {
                return Err(codec_error(path, "plugin.record.id", "duplicate record ID"));
            }
        }
        let mut namespaces = BTreeSet::new();
        for namespace in &self.namespaces {
            validate_component(namespace, path, "plugin.namespace")?;
            if !namespaces.insert(namespace.to_ascii_lowercase()) {
                return Err(codec_error(path, "plugin.namespace", "duplicate namespace"));
            }
        }
        Ok(())
    }
}

impl EntityFile {
    pub fn validate(&self, path: &Path) -> Result<(), CoreError> {
        validate_uuid(path, "entity.id", &self.id)?;
        if self.name.trim().is_empty() {
            return Err(codec_error(path, "entity.name", "name cannot be empty"));
        }
        if self.created_at.trim().is_empty() || self.updated_at.trim().is_empty() {
            return Err(codec_error(
                path,
                "entity.timestamp",
                "createdAt and updatedAt cannot be empty",
            ));
        }
        if let Some(document) = &self.document {
            validate_uuid(path, "entity.document.id", &document.id)?;
            if document.path != "document.md" {
                return Err(codec_error(
                    path,
                    "entity.document-path",
                    "document path must be document.md",
                ));
            }
        }
        Ok(())
    }
}

pub fn write_canonical_project(
    root: &Path,
    manifest: &ProjectManifest,
    snapshot: &ProjectSnapshot,
) -> Result<(), CoreError> {
    let manifest_path = root.join("project.json");
    manifest.validate(&manifest_path)?;
    fs::create_dir_all(root).map_err(|error| codec_error(root, "project.mkdir", error))?;
    let entities_root = normalized_project_path(root, "entities")?;
    let plugins_root = normalized_project_path(root, "plugins")?;
    fs::create_dir_all(&entities_root)
        .map_err(|error| codec_error(root, "entities.mkdir", error))?;
    fs::create_dir_all(&plugins_root).map_err(|error| codec_error(root, "plugins.mkdir", error))?;
    write_json(&manifest_path, manifest)?;

    let entity_ids = snapshot
        .entities
        .iter()
        .map(|entity| entity.id.clone())
        .collect::<BTreeSet<_>>();
    if entity_ids.len() != snapshot.entities.len() {
        return Err(codec_error(
            &manifest_path,
            "entity.duplicate-id",
            "entity IDs must be globally unique",
        ));
    }

    // The caller writes into transaction staging, which starts as a copy of
    // the current canonical tree. Remove records absent from the proposed
    // snapshot here so replacement/restore mutations cannot leave stale
    // entity or plugin files behind.
    if entities_root.exists() {
        for entry in fs::read_dir(&entities_root)
            .map_err(|error| codec_error(&entities_root, "entities.read", error))?
        {
            let entry =
                entry.map_err(|error| codec_error(&entities_root, "entities.read", error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !is_ignored_metadata_entry(&name) && !entity_ids.contains(&name) {
                fs::remove_dir_all(entry.path())
                    .map_err(|error| codec_error(&entities_root, "entity.remove", error))?;
            }
        }
    }

    let namespace_owners = namespace_owners(snapshot)?;
    let mut field_files: BTreeMap<(String, String, String), FieldsFile> = BTreeMap::new();
    for field in &snapshot.fields {
        validate_uuid(&manifest_path, "field.entity-id", &field.entity_id)?;
        if !entity_ids.contains(&field.entity_id) {
            return Err(codec_error(
                &manifest_path,
                "field.entity-reference",
                format!("field references unknown entity {}", field.entity_id),
            ));
        }
        validate_component(&field.namespace, &manifest_path, "field.namespace")?;
        validate_component(&field.key, &manifest_path, "field.key")?;
        let owner = namespace_owners
            .get(&field.namespace)
            .cloned()
            .unwrap_or_else(|| CORE_PLUGIN_ID.to_string());
        field_files
            .entry((field.entity_id.clone(), owner, field.namespace.clone()))
            .or_default()
            .insert(field.key.clone(), field.value.clone());
    }

    let mut relationships: BTreeMap<String, Vec<CanonicalRelationship>> = BTreeMap::new();
    let mut relationship_ids = BTreeSet::new();
    for relationship in &snapshot.relationships {
        validate_uuid(&manifest_path, "relationship.id", &relationship.id)?;
        validate_uuid(
            &manifest_path,
            "relationship.source-id",
            &relationship.source_id,
        )?;
        validate_uuid(
            &manifest_path,
            "relationship.target-id",
            &relationship.target_id,
        )?;
        if !entity_ids.contains(&relationship.source_id)
            || !entity_ids.contains(&relationship.target_id)
        {
            return Err(codec_error(
                &manifest_path,
                "relationship.entity-reference",
                "relationship must reference known entities",
            ));
        }
        if !relationship_ids.insert(relationship.id.clone()) {
            return Err(codec_error(
                &manifest_path,
                "relationship.duplicate-id",
                format!("duplicate relationship {}", relationship.id),
            ));
        }
        let metadata: serde_json::Value = serde_json::from_str(&relationship.metadata)
            .map_err(|error| codec_error(&manifest_path, "relationship.metadata", error))?;
        if !metadata.is_object() {
            return Err(codec_error(
                &manifest_path,
                "relationship.metadata",
                "metadata must be a JSON object",
            ));
        }
        relationships
            .entry(relationship.source_id.clone())
            .or_default()
            .push(CanonicalRelationship {
                id: relationship.id.clone(),
                target_id: relationship.target_id.clone(),
                relationship_type: relationship.relationship_type.clone(),
                metadata,
            });
    }

    let mut assets: BTreeMap<String, Vec<CanonicalAsset>> = BTreeMap::new();
    let mut asset_ids = BTreeSet::new();
    for asset in &snapshot.assets {
        validate_uuid(&manifest_path, "asset.id", &asset.id)?;
        validate_uuid(&manifest_path, "asset.entity-id", &asset.entity_id)?;
        if !entity_ids.contains(&asset.entity_id) {
            return Err(codec_error(
                &manifest_path,
                "asset.entity-reference",
                "asset must reference a known entity",
            ));
        }
        validate_component(&asset.namespace, &manifest_path, "asset.namespace")?;
        if asset.filename.trim().is_empty() {
            return Err(codec_error(
                &manifest_path,
                "asset.filename",
                "asset filename cannot be empty",
            ));
        }
        if !asset_ids.insert(asset.id.clone()) {
            return Err(codec_error(
                &manifest_path,
                "asset.duplicate-id",
                format!("duplicate asset {}", asset.id),
            ));
        }
        let asset_path = normalized_project_path(root, &asset.path)?;
        if !asset.path.starts_with("assets/") {
            return Err(codec_error(
                &manifest_path,
                "asset.path",
                "asset path must remain below assets/",
            ));
        }
        if !asset_path.is_file() {
            return Err(codec_error(
                &manifest_path,
                "asset.missing",
                format!("asset bytes are missing at {}", asset.path),
            ));
        }
        if digest_file(&asset_path)? != asset.content_hash {
            return Err(codec_error(
                &manifest_path,
                "asset.hash",
                format!("asset hash mismatch at {}", asset.path),
            ));
        }
        assets
            .entry(asset.entity_id.clone())
            .or_default()
            .push(CanonicalAsset {
                id: asset.id.clone(),
                namespace: asset.namespace.clone(),
                filename: asset.filename.clone(),
                content_hash: asset.content_hash.clone(),
                size: asset.size,
                mime_type: asset.mime_type.clone(),
                path: asset.path.clone(),
                created_at: asset.created_at.clone(),
                role: asset.role.clone(),
                reference_scope: asset.reference_scope.clone(),
                provenance: asset.provenance.clone(),
            });
    }

    let mut documents_by_entity = BTreeMap::new();
    for document in &snapshot.documents {
        if documents_by_entity
            .insert(document.entity_id.clone(), document)
            .is_some()
        {
            return Err(codec_error(
                &manifest_path,
                "document.multiple",
                format!("entity {} has more than one document", document.entity_id),
            ));
        }
    }

    for entity in &snapshot.entities {
        let entity_dir = normalized_project_path(root, &format!("entities/{}", entity.id))?;
        fs::create_dir_all(&entity_dir)
            .map_err(|error| codec_error(&entity_dir, "entity.mkdir", error))?;
        let document = documents_by_entity
            .get(&entity.id)
            .map(|document| EntityDocumentRef {
                id: document.id.clone(),
                path: "document.md".into(),
            });
        let entity_file = EntityFile {
            id: entity.id.clone(),
            name: entity.name.clone(),
            entity_type: entity.entity_type.clone(),
            deleted: entity.deleted,
            created_at: entity.created_at.clone(),
            updated_at: entity.updated_at.clone(),
            document,
        };
        entity_file.validate(&entity_dir.join("entity.json"))?;
        let entity_json_path =
            normalized_project_path(root, &format!("entities/{}/entity.json", entity.id))?;
        write_json(&entity_json_path, &entity_file)?;

        let document_path =
            normalized_project_path(root, &format!("entities/{}/document.md", entity.id))?;
        if let Some(document) = documents_by_entity.get(&entity.id) {
            fs::write(
                &document_path,
                canonical_markdown(&document.body).as_bytes(),
            )
            .map_err(|error| codec_error(&document_path, "markdown.write", error))?;
        } else if document_path.exists() {
            fs::remove_file(&document_path)
                .map_err(|error| codec_error(&document_path, "markdown.remove", error))?;
        }

        let fields_dir = normalized_project_path(root, &format!("entities/{}/fields", entity.id))?;
        fs::create_dir_all(&fields_dir)
            .map_err(|error| codec_error(&fields_dir, "fields.mkdir", error))?;
        clear_json_files(&fields_dir)?;
        let mut field_paths = BTreeSet::new();
        for ((entity_id, plugin_id, namespace), fields) in field_files
            .iter()
            .filter(|((id, _, _), _)| id == &entity.id)
        {
            let path = fields_dir.join(field_filename(plugin_id, namespace)?);
            if entity_id != &entity.id {
                continue;
            }
            if !field_paths.insert(path.to_string_lossy().to_ascii_lowercase()) {
                return Err(codec_error(
                    &path,
                    "path.case-collision",
                    "field paths collide case-insensitively",
                ));
            }
            write_json(&path, fields)?;
        }

        let relationships_path =
            normalized_project_path(root, &format!("entities/{}/relationships.json", entity.id))?;
        if let Some(mut values) = relationships.remove(&entity.id) {
            values.sort_by(|left, right| left.id.cmp(&right.id));
            write_json(
                &relationships_path,
                &RelationshipsFile {
                    relationships: values,
                },
            )?;
        } else if relationships_path.exists() {
            fs::remove_file(&relationships_path)
                .map_err(|error| codec_error(&relationships_path, "relationships.remove", error))?;
        }

        let assets_path =
            normalized_project_path(root, &format!("entities/{}/assets.json", entity.id))?;
        if let Some(mut values) = assets.remove(&entity.id) {
            values.sort_by(|left, right| left.id.cmp(&right.id));
            write_json(&assets_path, &AssetsFile { assets: values })?;
        } else if assets_path.exists() {
            fs::remove_file(&assets_path)
                .map_err(|error| codec_error(&assets_path, "assets.remove", error))?;
        }
    }

    let mut plugin_ids = BTreeSet::new();
    for module in &snapshot.modules {
        plugin_ids.insert(module.module_id.clone());
    }
    for namespace in &snapshot.module_namespaces {
        plugin_ids.insert(namespace.module_id.clone());
    }
    for migration in &snapshot.migration_history {
        plugin_ids.insert(migration.module_id.clone());
    }
    for record in &snapshot.module_records {
        plugin_ids.insert(record.module_id.clone());
    }
    if plugins_root.exists() {
        for entry in fs::read_dir(&plugins_root)
            .map_err(|error| codec_error(&plugins_root, "plugins.read", error))?
        {
            let entry = entry.map_err(|error| codec_error(&plugins_root, "plugins.read", error))?;
            let filename = entry.file_name().to_string_lossy().into_owned();
            let plugin_id = filename.strip_suffix(".json").unwrap_or_default();
            if !is_ignored_metadata_entry(&filename) && !plugin_ids.contains(plugin_id) {
                fs::remove_file(entry.path())
                    .map_err(|error| codec_error(&plugins_root, "plugin.remove", error))?;
            }
        }
    }
    for plugin_id in plugin_ids {
        validate_component(&plugin_id, &manifest_path, "plugin.id")?;
        let module = snapshot
            .modules
            .iter()
            .find(|module| module.module_id == plugin_id);
        let mut namespaces = snapshot
            .module_namespaces
            .iter()
            .filter(|namespace| namespace.module_id == plugin_id)
            .map(|namespace| namespace.namespace.clone())
            .collect::<Vec<_>>();
        namespaces.sort();
        namespaces.dedup();
        for namespace in &namespaces {
            validate_component(namespace, &manifest_path, "plugin.namespace")?;
        }
        let schema_fields = snapshot
            .module_fields
            .iter()
            .filter(|field| field.module_id == plugin_id)
            .collect::<Vec<_>>();
        let path = normalized_project_path(root, &format!("plugins/{plugin_id}.json"))?;
        let existing_state = read_existing_plugin_state(&path)?;
        let schema_checksum = if schema_fields.is_empty() {
            if let Some(state) = &existing_state {
                state.schema_checksum.clone()
            } else {
                digest_bytes(&canonical_json_bytes(&schema_fields)?)
            }
        } else {
            digest_bytes(&canonical_json_bytes(&schema_fields)?)
        };
        let migrations = snapshot
            .migration_history
            .iter()
            .filter(|migration| migration.module_id == plugin_id)
            .map(|migration| CanonicalMigration {
                id: migration.migration_id.clone(),
                from_version: migration.from_version,
                to_version: migration.to_version,
                checksum: migration.checksum.clone(),
                package_digest: migration.package_digest.clone(),
                applied_at: migration.applied_at.clone(),
            })
            .collect::<Vec<_>>();
        let preserved_state = existing_state.as_ref().map_or_else(
            || serde_json::json!({}),
            |state| state.preserved_state.clone(),
        );
        let records = canonical_module_records(snapshot, &plugin_id);
        let schema_overlay = module
            .and_then(|module| module.schema_overlay.clone())
            .or_else(|| {
                existing_state
                    .as_ref()
                    .and_then(|state| state.schema_overlay.clone())
            });
        let state = PluginStateFile {
            plugin_id,
            namespaces,
            enabled: module.is_none_or(|module| module.enabled),
            data_version: module.map(|module| module.version).unwrap_or_default(),
            schema_version: module.map(|module| module.version).unwrap_or_default(),
            schema_checksum,
            selected_package_version: module.and_then(|module| module.package_version.clone()),
            migrations,
            preserved_state,
            records,
            schema_overlay,
        };
        write_json(&path, &state)?;
    }
    Ok(())
}

/// Render only one entity's canonical records. This is the mutation-path
/// writer; the full-project writer above remains reserved for rebuild/import.
pub(crate) fn write_canonical_entity(
    root: &Path,
    entity: &Entity,
    document: Option<&Document>,
    fields: &[&FieldValue],
    relationships: &[&Relationship],
    assets: &[&Asset],
    owners: &BTreeMap<String, String>,
) -> Result<(), CoreError> {
    let entity_id = &entity.id;
    let entity_dir = normalized_project_path(root, &format!("entities/{entity_id}"))?;
    fs::create_dir_all(&entity_dir)
        .map_err(|error| codec_error(&entity_dir, "entity.mkdir", error))?;
    let document_ref = document.map(|document| EntityDocumentRef {
        id: document.id.clone(),
        path: "document.md".into(),
    });
    write_json(
        &entity_dir.join("entity.json"),
        &EntityFile {
            id: entity.id.clone(),
            name: entity.name.clone(),
            entity_type: entity.entity_type.clone(),
            deleted: entity.deleted,
            created_at: entity.created_at.clone(),
            updated_at: entity.updated_at.clone(),
            document: document_ref,
        },
    )?;

    let document_path = entity_dir.join("document.md");
    if let Some(document) = document {
        fs::write(
            &document_path,
            canonical_markdown(&document.body).as_bytes(),
        )
        .map_err(|error| codec_error(&document_path, "markdown.write", error))?;
    } else if document_path.exists() {
        fs::remove_file(&document_path)
            .map_err(|error| codec_error(&document_path, "markdown.remove", error))?;
    }

    let fields_dir = entity_dir.join("fields");
    fs::create_dir_all(&fields_dir)
        .map_err(|error| codec_error(&fields_dir, "fields.mkdir", error))?;
    clear_json_files(&fields_dir)?;
    let mut grouped = BTreeMap::<(String, String), FieldsFile>::new();
    for field in fields {
        validate_component(&field.key, &fields_dir, "field.key")?;
        let owner = owners
            .get(&field.namespace)
            .cloned()
            .unwrap_or_else(|| CORE_PLUGIN_ID.to_string());
        grouped
            .entry((owner, field.namespace.clone()))
            .or_default()
            .insert(field.key.clone(), field.value.clone());
    }
    for ((owner, namespace), fields) in grouped {
        write_json(
            &fields_dir.join(field_filename(&owner, &namespace)?),
            &fields,
        )?;
    }

    let relationships_path = entity_dir.join("relationships.json");
    let mut relationships = relationships
        .iter()
        .map(|relationship| {
            Ok(CanonicalRelationship {
                id: relationship.id.clone(),
                target_id: relationship.target_id.clone(),
                relationship_type: relationship.relationship_type.clone(),
                metadata: serde_json::from_str(&relationship.metadata).map_err(|error| {
                    codec_error(&relationships_path, "relationship.metadata", error)
                })?,
            })
        })
        .collect::<Result<Vec<_>, CoreError>>()?;
    relationships.sort_by(|left, right| left.id.cmp(&right.id));
    if relationships.is_empty() {
        if relationships_path.exists() {
            fs::remove_file(&relationships_path)
                .map_err(|error| codec_error(&relationships_path, "relationships.remove", error))?;
        }
    } else {
        write_json(&relationships_path, &RelationshipsFile { relationships })?;
    }

    let assets_path = entity_dir.join("assets.json");
    let mut assets = assets
        .iter()
        .map(|asset| CanonicalAsset {
            id: asset.id.clone(),
            namespace: asset.namespace.clone(),
            filename: asset.filename.clone(),
            content_hash: asset.content_hash.clone(),
            size: asset.size,
            mime_type: asset.mime_type.clone(),
            path: asset.path.clone(),
            created_at: asset.created_at.clone(),
            role: asset.role.clone(),
            reference_scope: asset.reference_scope.clone(),
            provenance: asset.provenance.clone(),
        })
        .collect::<Vec<_>>();
    assets.sort_by(|left, right| left.id.cmp(&right.id));
    if assets.is_empty() {
        if assets_path.exists() {
            fs::remove_file(&assets_path)
                .map_err(|error| codec_error(&assets_path, "assets.remove", error))?;
        }
    } else {
        write_json(&assets_path, &AssetsFile { assets })?;
    }
    Ok(())
}

pub(crate) fn write_canonical_plugin(
    root: &Path,
    _manifest: &ProjectManifest,
    snapshot: &ProjectSnapshot,
    plugin_id: &str,
) -> Result<(), CoreError> {
    let manifest_path = root.join("project.json");
    validate_component(plugin_id, &manifest_path, "plugin.id")?;
    let plugins_dir = normalized_project_path(root, "plugins")?;
    fs::create_dir_all(&plugins_dir)
        .map_err(|error| codec_error(&plugins_dir, "plugin.mkdir", error))?;
    let module = snapshot
        .modules
        .iter()
        .find(|module| module.module_id == plugin_id);
    let mut namespaces = snapshot
        .module_namespaces
        .iter()
        .filter(|namespace| namespace.module_id == plugin_id)
        .map(|namespace| namespace.namespace.clone())
        .collect::<Vec<_>>();
    namespaces.sort();
    namespaces.dedup();
    let schema_fields = snapshot
        .module_fields
        .iter()
        .filter(|field| field.module_id == plugin_id)
        .collect::<Vec<_>>();
    let path = normalized_project_path(root, &format!("plugins/{plugin_id}.json"))?;
    let existing_state = read_existing_plugin_state(&path)?;
    let schema_checksum = if schema_fields.is_empty() {
        existing_state
            .as_ref()
            .map(|state| state.schema_checksum.clone())
            .unwrap_or(digest_bytes(&canonical_json_bytes(&schema_fields)?))
    } else {
        digest_bytes(&canonical_json_bytes(&schema_fields)?)
    };
    let migrations = snapshot
        .migration_history
        .iter()
        .filter(|migration| migration.module_id == plugin_id)
        .map(|migration| CanonicalMigration {
            id: migration.migration_id.clone(),
            from_version: migration.from_version,
            to_version: migration.to_version,
            checksum: migration.checksum.clone(),
            package_digest: migration.package_digest.clone(),
            applied_at: migration.applied_at.clone(),
        })
        .collect::<Vec<_>>();
    let preserved_state = existing_state.as_ref().map_or_else(
        || serde_json::json!({}),
        |state| state.preserved_state.clone(),
    );
    let records = canonical_module_records(snapshot, plugin_id);
    let schema_overlay = module
        .and_then(|module| module.schema_overlay.clone())
        .or_else(|| {
            existing_state
                .as_ref()
                .and_then(|state| state.schema_overlay.clone())
        });
    write_json(
        &path,
        &PluginStateFile {
            plugin_id: plugin_id.into(),
            namespaces,
            enabled: module.is_none_or(|module| module.enabled),
            data_version: module.map(|module| module.version).unwrap_or_default(),
            schema_version: module.map(|module| module.version).unwrap_or_default(),
            schema_checksum,
            selected_package_version: module.and_then(|module| module.package_version.clone()),
            migrations,
            preserved_state,
            records,
            schema_overlay,
        },
    )?;
    Ok(())
}

/// Host-provided ownership declarations for portable records. An empty set
/// for an installed package means that all of its records need owners.
#[derive(Clone, Debug, Default)]
pub struct RecordScopes {
    fixed: BTreeMap<String, BTreeSet<String>>,
    packages: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
}

impl RecordScopes {
    pub(crate) fn from_project_records<'a>(
        records: impl IntoIterator<Item = &'a (String, String)>,
    ) -> Self {
        let mut scopes = Self::default();
        for (id, collection) in records {
            scopes
                .fixed
                .entry(id.clone())
                .or_default()
                .insert(collection.clone());
        }
        scopes
    }

    pub fn register(&mut self, manifest: &daena_plugin_api::PluginManifest, bundled: bool) {
        let collections = manifest
            .records
            .iter()
            .filter(|r| r.owner_scope == daena_plugin_api::RecordOwnerScope::Project)
            .map(|r| r.id.clone())
            .collect();
        if bundled {
            self.fixed.insert(manifest.id.clone(), collections);
        } else {
            self.packages
                .entry(manifest.id.clone())
                .or_default()
                .insert(manifest.version.clone(), collections);
        }
    }

    fn validate_owners(
        &self,
        path: &Path,
        state: &PluginStateFile,
        entities: &BTreeSet<String>,
    ) -> Result<(), CoreError> {
        // Never use a different release to interpret preserved records.
        // Uninstall clears the selection after the plugin is disabled.
        let empty = BTreeSet::new();
        let collections = match (
            self.fixed.get(&state.plugin_id),
            state.selected_package_version.as_deref(),
        ) {
            (Some(fixed), _) => Some(fixed),
            (None, Some(v)) if daena_plugin_api::is_semver(v) => self
                .packages
                .get(&state.plugin_id)
                .and_then(|versions| versions.get(v)),
            (None, None) if !state.enabled => None,
            _ => Some(&empty),
        };
        let mut observed = BTreeMap::new();
        let invalid = |reason| codec_error(path, "plugin.record.owner", reason);
        for record in &state.records {
            let project_scoped = record.owner_entity_id.is_none();
            if let Some(names) = collections {
                if names.contains(&record.collection) != project_scoped {
                    return Err(invalid(if project_scoped {
                        "record owner entity is missing"
                    } else {
                        "project-scoped record must omit ownerEntityId"
                    }));
                }
            } else if observed
                .insert(&record.collection, project_scoped)
                .is_some_and(|previous| previous != project_scoped)
            {
                return Err(invalid("mixed record ownership within a collection"));
            }
            if record
                .owner_entity_id
                .as_ref()
                .is_some_and(|owner| !entities.contains(owner))
            {
                return Err(invalid("record owner entity is missing"));
            }
        }
        Ok(())
    }
}

pub fn read_canonical_project(root: &Path) -> Result<CanonicalProject, CoreError> {
    read_canonical_project_with_project_records(root, &RecordScopes::default())
}

pub fn read_canonical_project_with_project_records(
    root: &Path,
    project_records: &RecordScopes,
) -> Result<CanonicalProject, CoreError> {
    let manifest_path = root.join("project.json");
    let manifest: ProjectManifest = read_json(&manifest_path)?;
    manifest.validate(&manifest_path)?;
    validate_canonical_layout(root)?;
    let entities_dir = normalized_project_path(root, "entities")?;
    let mut entities = Vec::new();
    let mut documents = Vec::new();
    let mut fields = Vec::new();
    let mut relationships = Vec::new();
    let mut assets = Vec::new();
    let mut entity_ids = BTreeSet::new();
    let mut document_ids = BTreeSet::new();
    let mut relationship_ids = BTreeSet::new();
    let mut asset_ids = BTreeSet::new();
    let mut field_owners = Vec::new();
    if entities_dir.exists() {
        let mut entries = fs::read_dir(&entities_dir)
            .map_err(|error| codec_error(&entities_dir, "entities.read", error))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| codec_error(&entities_dir, "entities.read", error))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        let mut names = BTreeSet::new();
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_ignored_metadata_entry(&name) {
                continue;
            }
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(codec_error(
                    &entities_dir,
                    "path.case-collision",
                    format!("case-colliding entity directory {name}"),
                ));
            }
            validate_component(&name, &entities_dir, "entity.directory")?;
            let entity_dir = normalized_project_path(root, &format!("entities/{name}"))?;
            if !entry
                .file_type()
                .map_err(|error| codec_error(&entity_dir, "entity.type", error))?
                .is_dir()
            {
                return Err(codec_error(
                    &entity_dir,
                    "entity.directory",
                    "entity entry must be a directory",
                ));
            }
            let entity_file_path =
                normalized_project_path(root, &format!("entities/{name}/entity.json"))?;
            let entity_file: EntityFile = read_json(&entity_file_path)?;
            entity_file.validate(&entity_file_path)?;
            Uuid::parse_str(&name)
                .map_err(|error| codec_error(&entity_dir, "entity.directory", error))?;
            if entity_file.id != name || !entity_ids.insert(entity_file.id.clone()) {
                return Err(codec_error(
                    &entity_file_path,
                    "entity.id",
                    "entity ID must match its directory and be unique",
                ));
            }
            entities.push(Entity {
                id: entity_file.id.clone(),
                name: entity_file.name,
                entity_type: entity_file.entity_type,
                deleted: entity_file.deleted,
                created_at: entity_file.created_at.clone(),
                updated_at: entity_file.updated_at.clone(),
                revision: String::new(),
            });
            let document_path =
                normalized_project_path(root, &format!("entities/{name}/document.md"))?;
            if let Some(document_ref) = entity_file.document {
                validate_uuid(&entity_file_path, "entity.document.id", &document_ref.id)?;
                if !document_ids.insert(document_ref.id.clone()) {
                    return Err(codec_error(
                        &entity_file_path,
                        "document.duplicate-id",
                        "document IDs must be globally unique",
                    ));
                }
                let bytes = fs::read(&document_path)
                    .map_err(|error| codec_error(&document_path, "markdown.read", error))?;
                let body = canonical_markdown_bytes(&document_path, &bytes)?;
                documents.push(Document {
                    id: document_ref.id,
                    entity_id: entity_file.id.clone(),
                    format: "markdown".into(),
                    body: String::from_utf8(body)
                        .map_err(|error| codec_error(&document_path, "markdown.utf8", error))?,
                    updated_at: entity_file.updated_at.clone(),
                    revision: String::new(),
                });
            } else if document_path.exists() {
                return Err(codec_error(
                    &document_path,
                    "markdown.orphan",
                    "document.md has no entity document reference",
                ));
            }

            let fields_dir = normalized_project_path(root, &format!("entities/{name}/fields"))?;
            if fields_dir.exists() {
                let mut field_entries = fs::read_dir(&fields_dir)
                    .map_err(|error| codec_error(&fields_dir, "fields.read", error))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| codec_error(&fields_dir, "fields.read", error))?;
                field_entries.sort_by_key(std::fs::DirEntry::file_name);
                let mut field_names = BTreeSet::new();
                for entry in field_entries {
                    let filename = entry.file_name().to_string_lossy().into_owned();
                    if is_ignored_metadata_entry(&filename) {
                        continue;
                    }
                    if !field_names.insert(filename.to_ascii_lowercase()) {
                        return Err(codec_error(&fields_dir, "path.case-collision", filename));
                    }
                    if !filename.ends_with(".json") {
                        return Err(codec_error(
                            &fields_dir,
                            "fields.file",
                            "field files must use .json",
                        ));
                    }
                    let stem = filename.strip_suffix(".json").unwrap();
                    let mut parts = stem.split("--");
                    let plugin_id = parts.next().unwrap_or_default();
                    let namespace = parts.next().unwrap_or_default();
                    if parts.next().is_some() {
                        return Err(codec_error(
                            &fields_dir,
                            "fields.filename",
                            "field filename must contain one plugin--namespace separator",
                        ));
                    }
                    validate_component(plugin_id, &fields_dir, "fields.plugin-id")?;
                    validate_component(namespace, &fields_dir, "fields.namespace")?;
                    let path = fields_dir.join(&filename);
                    let values: FieldsFile = read_json(&path)?;
                    for (key, value) in values {
                        validate_component(&key, &path, "field.key")?;
                        fields.push(FieldValue {
                            entity_id: entity_file.id.clone(),
                            namespace: namespace.into(),
                            key,
                            value,
                            revision: String::new(),
                        });
                    }
                    field_owners.push((plugin_id.to_string(), namespace.to_string()));
                }
            }

            let relationships_path =
                normalized_project_path(root, &format!("entities/{name}/relationships.json"))?;
            if relationships_path.exists() {
                let file: RelationshipsFile = read_json(&relationships_path)?;
                for relationship in file.relationships {
                    validate_uuid(&relationships_path, "relationship.id", &relationship.id)?;
                    validate_uuid(
                        &relationships_path,
                        "relationship.target-id",
                        &relationship.target_id,
                    )?;
                    if !relationship_ids.insert(relationship.id.clone()) {
                        return Err(codec_error(
                            &relationships_path,
                            "relationship.duplicate-id",
                            relationship.id,
                        ));
                    }
                    if relationship.relationship_type.trim().is_empty()
                        || !relationship.metadata.is_object()
                    {
                        return Err(codec_error(
                            &relationships_path,
                            "relationship.value",
                            "relationship type and object metadata are required",
                        ));
                    }
                    relationships.push(Relationship {
                        id: relationship.id,
                        source_id: entity_file.id.clone(),
                        target_id: relationship.target_id,
                        relationship_type: relationship.relationship_type,
                        metadata: canonical_json_string(&relationship.metadata)?,
                        revision: String::new(),
                    });
                }
            }

            let assets_path =
                normalized_project_path(root, &format!("entities/{name}/assets.json"))?;
            if assets_path.exists() {
                let file: AssetsFile = read_json(&assets_path)?;
                let mut profile_namespaces = BTreeSet::new();
                for asset in file.assets {
                    validate_uuid(&assets_path, "asset.id", &asset.id)?;
                    validate_component(&asset.namespace, &assets_path, "asset.namespace")?;
                    if !asset_ids.insert(asset.id.clone()) {
                        return Err(codec_error(&assets_path, "asset.duplicate-id", asset.id));
                    }
                    if asset.size < 0 {
                        return Err(codec_error(
                            &assets_path,
                            "asset.size",
                            "asset size cannot be negative",
                        ));
                    }
                    if asset.filename.trim().is_empty()
                        || matches!(asset.filename.as_str(), "." | "..")
                        || asset.filename.contains('/')
                        || asset.filename.contains('\\')
                    {
                        return Err(codec_error(
                            &assets_path,
                            "asset.filename",
                            "asset filename must be a single non-empty path component",
                        ));
                    }
                    if !matches!(
                        asset.role.as_str(),
                        crate::project::ASSET_ROLE_ATTACHMENT | crate::project::ASSET_ROLE_PROFILE
                    ) {
                        return Err(codec_error(&assets_path, "asset.role", asset.role));
                    }
                    if !matches!(
                        asset.reference_scope.as_str(),
                        crate::project::ASSET_REFERENCE_SCOPE_ENTITY
                            | crate::project::ASSET_REFERENCE_SCOPE_PROJECT
                    ) {
                        return Err(codec_error(
                            &assets_path,
                            "asset.reference-scope",
                            asset.reference_scope,
                        ));
                    }
                    if asset.role == crate::project::ASSET_ROLE_PROFILE {
                        if !matches!(
                            asset.mime_type.as_str(),
                            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
                        ) {
                            return Err(codec_error(
                                &assets_path,
                                "asset.profile-mime",
                                asset.mime_type,
                            ));
                        }
                        if !profile_namespaces.insert(asset.namespace.clone()) {
                            return Err(codec_error(
                                &assets_path,
                                "asset.profile-duplicate",
                                asset.namespace,
                            ));
                        }
                    }
                    let asset_path = normalized_project_path(root, &asset.path)?;
                    if !asset.path.starts_with("assets/") || !asset_path.is_file() {
                        return Err(codec_error(
                            &assets_path,
                            "asset.path",
                            format!(
                                "Missing or invalid attachment {} ({})",
                                asset.filename, asset.path
                            ),
                        ));
                    }
                    if digest_file(&asset_path)? != asset.content_hash {
                        return Err(codec_error(&assets_path, "asset.hash", asset.path));
                    }
                    let actual_size = fs::metadata(&asset_path)
                        .map_err(|error| codec_error(&asset_path, "asset.size", error))?
                        .len();
                    if actual_size != asset.size as u64 {
                        return Err(codec_error(
                            &assets_path,
                            "asset.size",
                            format!("declared {}, found {actual_size}", asset.size),
                        ));
                    }
                    assets.push(Asset {
                        id: asset.id,
                        entity_id: entity_file.id.clone(),
                        namespace: asset.namespace,
                        filename: asset.filename,
                        content_hash: asset.content_hash,
                        size: asset.size,
                        mime_type: asset.mime_type,
                        path: asset.path,
                        created_at: asset.created_at,
                        role: asset.role,
                        reference_scope: asset.reference_scope,
                        provenance: asset.provenance,
                        revision: String::new(),
                    });
                }
            }
        }
    }

    for relationship in &relationships {
        if !entity_ids.contains(&relationship.target_id) {
            return Err(codec_error(
                &manifest_path,
                "relationship.target-reference",
                format!("Missing linked entry {}", relationship.target_id),
            ));
        }
    }
    let plugins_dir = normalized_project_path(root, "plugins")?;
    let mut modules = Vec::new();
    let mut module_namespaces = Vec::new();
    let mut migration_history = Vec::new();
    let mut module_records = Vec::new();
    let mut known_owners = BTreeSet::new();
    if plugins_dir.exists() {
        let mut entries = fs::read_dir(&plugins_dir)
            .map_err(|error| codec_error(&plugins_dir, "plugins.read", error))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| codec_error(&plugins_dir, "plugins.read", error))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        let mut plugin_paths = BTreeSet::new();
        for entry in entries {
            let filename = entry.file_name().to_string_lossy().into_owned();
            if is_ignored_metadata_entry(&filename) {
                continue;
            }
            if !filename.ends_with(".json") {
                return Err(codec_error(
                    &plugins_dir,
                    "plugins.file",
                    "plugin state files must use .json",
                ));
            }
            let plugin_id = filename.trim_end_matches(".json");
            if !plugin_paths.insert(filename.to_ascii_lowercase()) {
                return Err(codec_error(&plugins_dir, "path.case-collision", filename));
            }
            validate_component(plugin_id, &plugins_dir, "plugin.id")?;
            let path = plugins_dir.join(&filename);
            let state: PluginStateFile = read_json(&path)?;
            state.validate(&path)?;
            if state.plugin_id != plugin_id || !known_owners.insert(plugin_id.to_string()) {
                return Err(codec_error(
                    &path,
                    "plugin.id",
                    "plugin ID must match its filename and be unique",
                ));
            }
            validate_component(plugin_id, &path, "plugin.id")?;
            let mut namespaces = state.namespaces.clone();
            namespaces.sort();
            namespaces.dedup();
            for namespace in namespaces {
                validate_component(&namespace, &path, "plugin.namespace")?;
                module_namespaces.push(ModuleNamespace {
                    module_id: plugin_id.into(),
                    namespace,
                });
            }
            project_records.validate_owners(&path, &state, &entity_ids)?;
            modules.push(ModuleState {
                module_id: plugin_id.into(),
                enabled: state.enabled,
                version: state.data_version,
                package_version: state.selected_package_version,
                schema_overlay: state.schema_overlay,
            });
            for record in state.records {
                module_records.push(ModuleRecord {
                    module_id: plugin_id.into(),
                    collection: record.collection,
                    id: record.id,
                    owner_entity_id: record.owner_entity_id,
                    value: record.value,
                    created_at: record.created_at,
                    updated_at: record.updated_at,
                    revision: String::new(),
                });
            }
            for migration in state.migrations {
                migration_history.push(MigrationHistoryEntry {
                    module_id: plugin_id.into(),
                    migration_id: migration.id,
                    from_version: migration.from_version,
                    to_version: migration.to_version,
                    checksum: migration.checksum,
                    package_digest: migration.package_digest,
                    applied_at: migration.applied_at,
                });
            }
        }
    }
    for (plugin_id, namespace) in field_owners {
        if plugin_id != CORE_PLUGIN_ID
            && !module_namespaces
                .iter()
                .any(|owner| owner.module_id == plugin_id && owner.namespace == namespace)
        {
            return Err(codec_error(
                &manifest_path,
                "namespace.owner",
                format!("{plugin_id} does not own {namespace}"),
            ));
        }
    }
    for relationship in &relationships {
        if !entity_ids.contains(&relationship.source_id) {
            return Err(codec_error(
                &manifest_path,
                "relationship.source-reference",
                relationship.source_id.clone(),
            ));
        }
    }
    modules.sort_by(|left, right| left.module_id.cmp(&right.module_id));
    module_namespaces.sort_by(|left, right| {
        (&left.module_id, &left.namespace).cmp(&(&right.module_id, &right.namespace))
    });
    migration_history.sort_by(|left, right| {
        (&left.module_id, &left.migration_id).cmp(&(&right.module_id, &right.migration_id))
    });
    module_records.sort_by(|left, right| {
        (&left.module_id, &left.collection, &left.id).cmp(&(
            &right.module_id,
            &right.collection,
            &right.id,
        ))
    });
    Ok(CanonicalProject {
        manifest,
        snapshot: ProjectSnapshot {
            format_version: 1,
            entities,
            documents,
            fields,
            relationships,
            assets,
            modules,
            module_namespaces,
            module_fields: Vec::new(),
            module_records,
            migration_history,
        },
    })
}

#[cfg(test)]
thread_local! {
    pub(crate) static LAYOUT_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn validate_canonical_layout(root: &Path) -> Result<(), CoreError> {
    #[cfg(test)]
    LAYOUT_SCANS.with(|count| count.set(count.get() + 1));
    for relative in ["project.json", "entities", "plugins", "assets"] {
        let path = root.join(relative);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(codec_error(&path, "path.read", error)),
        };
        if metadata.file_type().is_symlink() {
            return Err(codec_error(
                &path,
                "path.symlink",
                "canonical paths cannot cross symlinks",
            ));
        }
    }

    validate_canonical_directory(root, "entities", |relative, metadata| {
        if metadata.is_dir() {
            validate_entity_directory(root, relative)
        } else {
            Err(codec_error(
                relative,
                "entity.directory",
                "entity entry must be a directory",
            ))
        }
    })?;
    validate_canonical_directory(root, "plugins", |relative, metadata| {
        if !metadata.is_file() {
            return Err(codec_error(
                relative,
                "plugins.file",
                "plugin state entries must be files",
            ));
        }
        let name = relative
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if !name.ends_with(".json") {
            return Err(codec_error(
                relative,
                "plugins.file",
                "plugin state files must use .json",
            ));
        }
        Ok(())
    })?;
    validate_asset_directory(root, Path::new("assets"))?;
    Ok(())
}

fn validate_canonical_directory<F>(
    root: &Path,
    relative: &str,
    validate_entry: F,
) -> Result<(), CoreError>
where
    F: Fn(&Path, &fs::Metadata) -> Result<(), CoreError>,
{
    let directory = root.join(relative);
    let metadata = match fs::symlink_metadata(&directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(codec_error(&directory, "directory.read", error)),
    };
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(codec_error(
            &directory,
            "path.symlink",
            "canonical directory must be a real directory",
        ));
    }
    let mut entries = fs::read_dir(&directory)
        .map_err(|error| codec_error(&directory, "directory.read", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| codec_error(&directory, "directory.read", error))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_metadata_entry(&name) {
            continue;
        }
        let entry_path = directory.join(&name);
        let metadata = fs::symlink_metadata(&entry_path)
            .map_err(|error| codec_error(&entry_path, "path.read", error))?;
        if metadata.file_type().is_symlink() {
            return Err(codec_error(
                &entry_path,
                "path.symlink",
                "canonical paths cannot cross symlinks",
            ));
        }
        validate_entry(&entry_path, &metadata)?;
    }
    Ok(())
}

fn validate_entity_directory(root: &Path, entity_dir: &Path) -> Result<(), CoreError> {
    let name = entity_dir
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    validate_component(name, entity_dir, "entity.directory")?;
    Uuid::parse_str(name).map_err(|error| codec_error(entity_dir, "entity.directory", error))?;
    let allowed = [
        "entity.json",
        "document.md",
        "fields",
        "relationships.json",
        "assets.json",
    ];
    let mut entries = fs::read_dir(entity_dir)
        .map_err(|error| codec_error(entity_dir, "entity.read", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| codec_error(entity_dir, "entity.read", error))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_metadata_entry(&name) {
            continue;
        }
        if !allowed.contains(&name.as_str()) {
            return Err(codec_error(
                &entry.path(),
                "entity.path",
                "unknown entry in entity directory",
            ));
        }
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| codec_error(&entry.path(), "path.read", error))?;
        if metadata.file_type().is_symlink() {
            return Err(codec_error(
                &entry.path(),
                "path.symlink",
                "canonical paths cannot cross symlinks",
            ));
        }
        if name == "fields" {
            if !metadata.is_dir() {
                return Err(codec_error(
                    &entry.path(),
                    "fields.directory",
                    "fields must be a directory",
                ));
            }
            validate_fields_directory(&entry.path())?;
        } else if !metadata.is_file() {
            return Err(codec_error(
                &entry.path(),
                "entity.file",
                "entity records must be files",
            ));
        }
    }
    let _ = root;
    Ok(())
}

fn validate_fields_directory(directory: &Path) -> Result<(), CoreError> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| codec_error(directory, "fields.read", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| codec_error(directory, "fields.read", error))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut names = BTreeSet::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_metadata_entry(&name) {
            continue;
        }
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(codec_error(directory, "path.case-collision", name));
        }
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|error| codec_error(&entry.path(), "path.read", error))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(codec_error(
                &entry.path(),
                "fields.file",
                "field entries must be regular files",
            ));
        }
    }
    Ok(())
}

fn validate_asset_directory(root: &Path, relative: &Path) -> Result<(), CoreError> {
    let directory = root.join(relative);
    let metadata = match fs::symlink_metadata(&directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(codec_error(&directory, "assets.read", error)),
    };
    if metadata.file_type().is_symlink() {
        return Err(codec_error(
            &directory,
            "path.symlink",
            "asset directories cannot be symlinks",
        ));
    }
    if metadata.is_file() {
        return Ok(());
    }
    for entry in
        fs::read_dir(&directory).map_err(|error| codec_error(&directory, "assets.read", error))?
    {
        let entry = entry.map_err(|error| codec_error(&directory, "assets.read", error))?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| codec_error(&path, "assets.read", error))?;
        if metadata.file_type().is_symlink() {
            return Err(codec_error(
                &path,
                "path.symlink",
                "asset paths cannot cross symlinks",
            ));
        }
        let child = relative.join(entry.file_name());
        if metadata.is_dir() {
            validate_asset_directory(root, &child)?;
        }
    }
    Ok(())
}

fn collect_canonical_sources(root: &Path) -> Result<Vec<CanonicalSource>, CoreError> {
    collect_canonical_paths(root, &mut |_| {})?
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| codec_error(&path, "source.path", error))?;
            let path_string = relative.to_string_lossy().replace('\\', "/");
            Ok(CanonicalSource {
                path: path_string,
                content_hash: digest_file(&path)?,
                format_version: PROJECT_FORMAT_VERSION,
            })
        })
        .collect()
}

fn collect_canonical_paths(
    root: &Path,
    visit: &mut dyn FnMut(&Path),
) -> Result<Vec<PathBuf>, CoreError> {
    let mut paths = Vec::new();
    for relative in ["project.json", "entities", "plugins", "assets"] {
        let path = normalized_project_path(root, relative)?;
        if path.is_dir() {
            collect_files(&path, &mut paths, visit)?;
        } else if path.is_file() && relative == "project.json" {
            paths.push(path);
        }
    }
    paths.sort_by(|left, right| {
        left.strip_prefix(root)
            .unwrap()
            .cmp(right.strip_prefix(root).unwrap())
    });
    Ok(paths)
}

fn collect_files(
    directory: &Path,
    paths: &mut Vec<PathBuf>,
    visit: &mut dyn FnMut(&Path),
) -> Result<(), CoreError> {
    visit(directory);
    let mut entries = fs::read_dir(directory)
        .map_err(|error| codec_error(directory, "source.read", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| codec_error(directory, "source.read", error))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_metadata_entry(&name) {
            continue;
        }
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| codec_error(&path, "source.read", error))?;
        if metadata.file_type().is_symlink() {
            return Err(codec_error(
                &path,
                "path.symlink",
                "canonical paths cannot cross symlinks",
            ));
        }
        if metadata.is_dir() {
            collect_files(&path, paths, visit)?;
        } else if metadata.is_file() {
            paths.push(path);
        }
    }
    Ok(())
}

pub fn normalized_project_path(root: &Path, relative: &str) -> Result<PathBuf, CoreError> {
    if relative.is_empty()
        || relative.contains('\\')
        || relative.contains('\0')
        || relative.starts_with('/')
        || relative
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(codec_error(
            root,
            "path.invalid",
            "path must be a normalized relative path",
        ));
    }
    let path = Path::new(relative);
    for component in path.components() {
        match component {
            Component::Normal(value) => {
                let value = value.to_string_lossy();
                if value == "." || value == ".." || value.contains(':') {
                    return Err(codec_error(root, "path.invalid", relative));
                }
            }
            _ => return Err(codec_error(root, "path.invalid", relative)),
        }
    }
    let mut current = root.to_path_buf();
    if fs::symlink_metadata(&current)
        .map_err(|error| codec_error(&current, "path.root", error))?
        .file_type()
        .is_symlink()
    {
        return Err(codec_error(
            root,
            "path.symlink",
            "project root cannot be a symlink",
        ));
    }
    for component in path.components() {
        current.push(component.as_os_str());
        if let Ok(metadata) = fs::symlink_metadata(&current) {
            if metadata.file_type().is_symlink() {
                return Err(codec_error(
                    &current,
                    "path.symlink",
                    "canonical paths cannot cross symlinks",
                ));
            }
        }
    }
    Ok(root.join(path))
}

pub(crate) fn field_filename(owner: &str, namespace: &str) -> Result<String, CoreError> {
    for (part, label) in [(owner, "fields.plugin-id"), (namespace, "fields.namespace")] {
        validate_component(part, Path::new("fields"), label)?;
        if part.contains("--") || (part == owner && part.ends_with('-')) {
            return Err(codec_error(
                Path::new("fields"),
                label,
                "ambiguous field filename",
            ));
        }
    }
    Ok(format!("{owner}--{namespace}.json"))
}

pub(crate) fn namespace_owners(
    snapshot: &ProjectSnapshot,
) -> Result<BTreeMap<String, String>, CoreError> {
    let mut owners = BTreeMap::new();
    for namespace in &snapshot.module_namespaces {
        validate_component(
            &namespace.module_id,
            Path::new("project.json"),
            "namespace.plugin-id",
        )?;
        validate_component(
            &namespace.namespace,
            Path::new("project.json"),
            "namespace.name",
        )?;
        if let Some(existing) =
            owners.insert(namespace.namespace.clone(), namespace.module_id.clone())
        {
            if existing != namespace.module_id {
                return Err(codec_error(
                    Path::new("project.json"),
                    "namespace.owner",
                    format!("namespace {} has multiple owners", namespace.namespace),
                ));
            }
        }
    }
    Ok(owners)
}

pub(crate) fn validate_component(value: &str, path: &Path, code: &str) -> Result<(), CoreError> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.contains('\0')
        || value.chars().any(char::is_control)
        || !value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
    {
        return Err(codec_error(
            path,
            code,
            format!("invalid path component {value:?}"),
        ));
    }
    Ok(())
}

fn clear_json_files(directory: &Path) -> Result<(), CoreError> {
    let entries =
        fs::read_dir(directory).map_err(|error| codec_error(directory, "directory.read", error))?;
    for entry in entries {
        let entry = entry.map_err(|error| codec_error(directory, "directory.read", error))?;
        if entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            == Some("json")
        {
            fs::remove_file(entry.path())
                .map_err(|error| codec_error(directory, "json.remove", error))?;
        }
    }
    Ok(())
}

fn read_existing_plugin_state(path: &Path) -> Result<Option<PluginStateFile>, CoreError> {
    if !path.exists() {
        return Ok(None);
    }
    let state: PluginStateFile = read_json(path)?;
    state.validate(path)?;
    Ok(Some(state))
}

pub(crate) fn canonical_json_string(value: &serde_json::Value) -> Result<String, CoreError> {
    let mut bytes = canonical_json_bytes(value)?;
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    String::from_utf8(bytes).map_err(|error| CoreError::Serialization(error.to_string()))
}

fn digest_file(path: &Path) -> Result<String, CoreError> {
    let mut file = File::open(path).map_err(|error| codec_error(path, "asset.read", error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| codec_error(path, "asset.read", error))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("sha256:{:x}", hasher.finalize()))
}

fn digest_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("sha256:{:x}", hasher.finalize())
}

pub fn canonical_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, CoreError> {
    let value =
        serde_json::to_value(value).map_err(|error| CoreError::Serialization(error.to_string()))?;
    let value = sort_json(value);
    let mut bytes = serde_json::to_vec_pretty(&value)
        .map_err(|error| CoreError::Serialization(error.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn parse_json<T: DeserializeOwned>(path: &Path, bytes: &[u8]) -> Result<T, CoreError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| codec_error(path, "json.utf8", error.to_string()))?;
    serde_json::from_str(text).map_err(|error| codec_error(path, "json.syntax", error.to_string()))
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, CoreError> {
    let bytes =
        std::fs::read(path).map_err(|error| codec_error(path, "json.read", error.to_string()))?;
    parse_json(path, &bytes)
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), CoreError> {
    let bytes = canonical_json_bytes(value)?;
    std::fs::write(path, bytes).map_err(|error| codec_error(path, "json.write", error.to_string()))
}

pub fn write_checkpoint_manifest(
    root: &Path,
    checkpoint: &CheckpointManifest,
) -> Result<(), CoreError> {
    let path = root.join(CHECKPOINT_MANIFEST_FILE);
    checkpoint.validate(&path)?;
    let bytes = canonical_json_bytes(checkpoint)?;
    let temporary = root.join(format!(".checkpoint.json.tmp-{}", Uuid::new_v4()));
    let result = (|| {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| codec_error(&temporary, "checkpoint.write", error.to_string()))?;
        output
            .write_all(&bytes)
            .and_then(|()| output.sync_all())
            .map_err(|error| codec_error(&temporary, "checkpoint.write", error.to_string()))?;
        drop(output);
        crate::sync::replace_staged_file(&temporary, &path)
            .map_err(|error| codec_error(&path, "checkpoint.install", error.to_string()))?;
        crate::sync::sync_directory(root)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[must_use]
pub fn canonical_markdown(body: &str) -> String {
    let mut normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    if !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}

pub fn canonical_markdown_bytes(path: &Path, bytes: &[u8]) -> Result<Vec<u8>, CoreError> {
    let body = std::str::from_utf8(bytes)
        .map_err(|error| codec_error(path, "markdown.utf8", error.to_string()))?;
    Ok(canonical_markdown(body).into_bytes())
}

fn sort_json(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(object) => {
            let mut sorted = BTreeMap::new();
            for (key, value) in object {
                sorted.insert(key, sort_json(value));
            }
            serde_json::Value::Object(sorted.into_iter().collect())
        }
        serde_json::Value::Array(values) => {
            serde_json::Value::Array(values.into_iter().map(sort_json).collect())
        }
        value => value,
    }
}

fn validate_uuid(path: &Path, code: &str, value: &str) -> Result<(), CoreError> {
    let uuid =
        Uuid::parse_str(value).map_err(|error| codec_error(path, code, error.to_string()))?;
    if uuid.to_string() != value {
        return Err(codec_error(
            path,
            code,
            "UUID must use lowercase canonical form",
        ));
    }
    Ok(())
}

fn codec_error(path: &Path, code: &str, detail: impl std::fmt::Display) -> CoreError {
    CoreError::Validation(format!("{} [{code}] {detail}", path.display()))
}

pub(crate) fn is_ignored_metadata_entry(name: &str) -> bool {
    name.eq_ignore_ascii_case(".ds_store")
        || name.eq_ignore_ascii_case("thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
}

#[cfg(test)]
mod tests;
