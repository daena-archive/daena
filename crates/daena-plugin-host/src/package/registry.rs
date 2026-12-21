use super::{
    review_package, verify_archive_bytes, write_atomic_bytes, ArchiveLimits, PackageError,
    PackageReview, TrustStatus, VerificationPolicy,
};
use crate::package::trust::CATALOG_FILE;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const CATALOG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CATALOG_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogPlugin {
    pub id: String,
    pub publisher: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    pub artifact_url: String,
}

impl CatalogPlugin {
    /// Registry downloads require a pinned signature even when the local file
    /// workflow would allow explicit consent to an unsigned package.
    pub fn review_download(
        &self,
        root: &Path,
        bytes: &[u8],
    ) -> Result<PackageReview, PackageError> {
        let digest = self
            .digest
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| PackageError("Catalog entry is missing a package digest.".into()))?;
        let mut policy = VerificationPolicy::from_install_root(root, false)?;
        policy.require_signature = true;
        let verified = verify_archive_bytes(bytes, ArchiveLimits::default(), &policy)?;
        let review = review_package(&verified, &policy.trust);
        if review.trust_status != TrustStatus::TrustedPublisher {
            return Err(PackageError(
                "Refresh the registry to verify the publisher’s signing key.".into(),
            ));
        }
        if self.id != review.plugin_id
            || self.publisher != review.publisher
            || self.version != review.version
        {
            return Err(PackageError(
                "The downloaded package does not match the catalog listing.".into(),
            ));
        }
        advertised_digest_matches(Some(digest), &review.digest)?;
        Ok(review)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiscoveryCatalog {
    #[serde(default = "catalog_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub plugins: Vec<CatalogPlugin>,
}

fn catalog_schema_version() -> u32 {
    CATALOG_SCHEMA_VERSION
}

impl Default for DiscoveryCatalog {
    fn default() -> Self {
        Self {
            schema_version: CATALOG_SCHEMA_VERSION,
            plugins: Vec::new(),
        }
    }
}

impl DiscoveryCatalog {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        if bytes.len() as u64 > MAX_CATALOG_BYTES {
            return Err(PackageError("discovery catalog exceeds size limit".into()));
        }
        let catalog: Self = serde_json::from_slice(bytes)
            .map_err(|error| PackageError(format!("invalid discovery catalog: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, PackageError> {
        let path = path.as_ref();
        if !path.is_file() {
            return Ok(Self::default());
        }
        let bytes = fs::read(path).map_err(|error| PackageError(error.to_string()))?;
        Self::from_bytes(&bytes)
    }

    pub fn load_from_install_root(root: impl AsRef<Path>) -> Result<Self, PackageError> {
        Self::load(root.as_ref().join(CATALOG_FILE))
    }

    pub fn store(&self, path: impl AsRef<Path>) -> Result<(), PackageError> {
        self.validate()?;
        let path = path.as_ref();
        let mut bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| PackageError(format!("invalid discovery catalog: {error}")))?;
        bytes.push(b'\n');
        if bytes.len() as u64 > MAX_CATALOG_BYTES {
            return Err(PackageError("discovery catalog exceeds size limit".into()));
        }
        write_atomic_bytes(path, &bytes)
    }

    fn validate(&self) -> Result<(), PackageError> {
        if self.schema_version != CATALOG_SCHEMA_VERSION {
            return Err(PackageError(
                "unsupported discovery catalog schema version".into(),
            ));
        }
        for plugin in &self.plugins {
            if plugin.id.is_empty()
                || plugin.publisher.is_empty()
                || plugin.name.is_empty()
                || plugin.version.is_empty()
                || plugin.artifact_url.is_empty()
            {
                return Err(PackageError(
                    "catalog plugin is missing required fields".into(),
                ));
            }
            if let Some(digest) = plugin.digest.as_deref() {
                if !is_hex_digest(digest) {
                    return Err(PackageError(
                        "catalog digest is not a SHA-256 hex digest".into(),
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn advertised_digest_matches(
    advertised: Option<&str>,
    computed: &str,
) -> Result<(), PackageError> {
    let Some(advertised) = advertised.filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    if !advertised.eq_ignore_ascii_case(computed) {
        return Err(PackageError(
            "downloaded package digest does not match catalog digest".into(),
        ));
    }
    Ok(())
}

fn is_hex_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

// Kept separate because older desktops reject additional catalog fields.
pub const METADATA_FILE: &str = "catalog-metadata.json";
pub const MAX_METADATA_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMetadata {
    schema_version: u32,
    generated_at: u64,
    plugins: Vec<ReleaseMetadata>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseMetadata {
    id: String,
    version: String,
    digest: String,
    host_api: String,
    observed_at: u64,
    downloads: Option<u64>,
    downloads_as_of: Option<u64>,
    release_notes: Option<String>,
}

impl CatalogMetadata {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        if bytes.len() as u64 > MAX_METADATA_BYTES {
            return Err(PackageError("release metadata exceeds size limit".into()));
        }
        let metadata: Self = serde_json::from_slice(bytes)
            .map_err(|error| PackageError(format!("invalid release metadata: {error}")))?;
        if metadata.schema_version != 1 {
            return Err(PackageError("unsupported release metadata schema".into()));
        }
        Ok(metadata)
    }

    pub fn load(root: &Path) -> Option<Self> {
        let path = root.join(METADATA_FILE);
        if fs::metadata(&path).ok()?.len() > MAX_METADATA_BYTES {
            return None;
        }
        Self::from_bytes(&fs::read(path).ok()?).ok()
    }

    pub fn store(root: &Path, bytes: &[u8]) -> Result<(), PackageError> {
        Self::from_bytes(bytes)?;
        write_atomic_bytes(&root.join(METADATA_FILE), bytes)
    }
}

impl DiscoveryCatalog {
    /// Join only an exact release, including its digest, even across a Pages rollout.
    pub fn desktop_view(&self, metadata: Option<&CatalogMetadata>) -> serde_json::Value {
        let mut view = serde_json::json!(self);
        let Some(metadata) = metadata else {
            return view;
        };
        let by_id = metadata
            .plugins
            .iter()
            .map(|m| (&m.id, m))
            .collect::<BTreeMap<_, _>>();
        for (i, entry) in self.plugins.iter().enumerate() {
            let Some(details) = by_id.get(&entry.id) else {
                continue;
            };
            if details.version != entry.version || Some(&details.digest) != entry.digest.as_ref() {
                continue;
            }
            let row = &mut view["plugins"][i];
            row["compatible"] =
                super::host_api_compatible(&details.host_api, super::HOST_API_VERSION).into();
            row["hostApi"] = details.host_api.clone().into();
            row["observedAt"] = details.observed_at.into();
            row["releaseNotes"] = details.release_notes.clone().into();
            if let (Some(count), Some(at)) = (details.downloads, details.downloads_as_of) {
                if count <= 9_007_199_254_740_991 {
                    row["downloads"] = count.into();
                    row["downloadsAsOf"] = at.into();
                }
            }
        }
        view
    }
}
