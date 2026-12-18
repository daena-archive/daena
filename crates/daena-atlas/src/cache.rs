//! Explicit-directory atlas disk cache. Callers supply the root; this module
//! does not discover project paths.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::AtlasError;

pub const CACHE_FORMAT_VERSION: u32 = 1;
pub const KIND_RESIDUAL: u16 = 1;
pub const KIND_DRAINAGE: u16 = 2;
pub const KIND_ARTIFACT: u16 = 3;
pub const KIND_OCTAVE_STACK: u16 = 4;
pub const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_ENTRY_BYTES: u64 = 160 * 1024 * 1024;
pub const MAX_ENTRIES: u32 = 64;
const MAGIC: &[u8; 8] = b"DAENAATL";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheLookup {
    Off,
    Hit,
    Miss,
}

impl CacheLookup {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Hit => "hit",
            Self::Miss => "miss",
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CacheIndex {
    schema_version: u32,
    #[serde(default)]
    next_seq: u64,
    entries: Vec<CacheIndexEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheIndexEntry {
    key_hex: String,
    kind: u16,
    bytes: u64,
    accessed_unix: u64,
    #[serde(default)]
    seq: u64,
}

pub struct AtlasDiskCache {
    root: PathBuf,
    max_total_bytes: u64,
    max_entry_bytes: u64,
    max_entries: u32,
    index: Mutex<CacheIndex>,
    io_lock: Arc<Mutex<()>>,
}

fn root_lock(root: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let locks = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = locks
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    map.entry(root.to_path_buf())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

impl AtlasDiskCache {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, AtlasError> {
        let root = root.into();
        let io_lock = root_lock(&root);
        let _guard = io_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        fs::create_dir_all(&root).map_err(|error| {
            AtlasError::new(crate::CODE_RENDER_FAILED, format!("atlas cache: {error}"))
        })?;
        if root
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return Err(AtlasError::invalid(
                "atlas cache root must not be a symlink",
            ));
        }
        let index = read_index(&root).unwrap_or_default();
        let cache = Self {
            root,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_entry_bytes: MAX_ENTRY_BYTES,
            max_entries: MAX_ENTRIES,
            index: Mutex::new(CacheIndex {
                schema_version: 1,
                next_seq: index.next_seq.max(
                    index
                        .entries
                        .iter()
                        .map(|entry| entry.seq)
                        .max()
                        .unwrap_or(0)
                        + 1,
                ),
                entries: index.entries,
            }),
            io_lock: io_lock.clone(),
        };
        cache.evict()?;
        Ok(cache)
    }

    pub fn with_limits(
        mut self,
        max_total_bytes: u64,
        max_entry_bytes: u64,
        max_entries: u32,
    ) -> Self {
        self.max_total_bytes = max_total_bytes;
        self.max_entry_bytes = max_entry_bytes;
        self.max_entries = max_entries;
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn get(&self, kind: u16, key: &[u8; 32]) -> CacheLookupResult {
        self.get_with(kind, key, |file, len, digest| {
            let mut payload = vec![0; len];
            file.read_exact(&mut payload).map_err(io_error)?;
            digest.update(&payload);
            Ok(payload)
        })
        .map_or(CacheLookupResult::Miss, CacheLookupResult::Hit)
    }

    // Read directly into the returned buffers, without a second copy of
    // the combined preview and document while checking the entry.
    pub(crate) fn get_artifact(&self, key: &[u8; 32]) -> Option<(Vec<u8>, Vec<u8>, String)> {
        self.get_with(KIND_ARTIFACT, key, |file, len, digest| {
            read_artifact(file, len, Some(digest))
        })
    }

    fn get_with<T>(
        &self,
        kind: u16,
        key: &[u8; 32],
        read: impl FnOnce(&mut fs::File, usize, &mut Sha256) -> Result<T, AtlasError>,
    ) -> Option<T> {
        let _guard = self
            .io_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let hex = hex_key(key);
        let path = self.root.join(format!("{hex}.bin"));
        if let Ok((payload, len)) = read_entry(&path, kind, key, self.max_entry_bytes, read) {
            self.touch(&hex, kind, len);
            let _ = self.persist_index();
            Some(payload)
        } else {
            if path.exists() {
                let _ = fs::remove_file(&path);
                self.drop_entry(&hex);
                let _ = self.persist_index();
            }
            None
        }
    }

    pub fn delete_kinds(&self, kinds: &[u16]) -> Result<u32, AtlasError> {
        let _guard = self
            .io_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut hexes = Vec::new();
        {
            let Ok(index) = self.index.lock() else {
                return Ok(0);
            };
            for entry in &index.entries {
                if kinds.contains(&entry.kind) {
                    hexes.push(entry.key_hex.clone());
                }
            }
        }
        let mut deleted = 0_u32;
        for hex in hexes {
            let path = self.root.join(format!("{hex}.bin"));
            if fs::remove_file(&path).is_ok() {
                deleted = deleted.saturating_add(1);
            }
            self.drop_entry(&hex);
        }
        self.persist_index()?;
        Ok(deleted)
    }

    pub fn put(&self, kind: u16, key: &[u8; 32], payload: &[u8]) -> Result<(), AtlasError> {
        self.put_parts(kind, key, &[payload])
    }

    // Keep the existing length-prefixed layout, but write from the encoder's
    // buffers. In particular, an oversized 8K print needs no scratch copy.
    pub(crate) fn put_artifact(
        &self,
        key: &[u8; 32],
        png: &[u8],
        artifact: &[u8],
        json: &str,
    ) -> Result<(), AtlasError> {
        self.put_parts(
            KIND_ARTIFACT,
            key,
            &[
                &(json.len() as u32).to_le_bytes(),
                json.as_bytes(),
                &(png.len() as u32).to_le_bytes(),
                png,
                &(artifact.len() as u32).to_le_bytes(),
                artifact,
            ],
        )
    }

    fn put_parts(&self, kind: u16, key: &[u8; 32], parts: &[&[u8]]) -> Result<(), AtlasError> {
        let payload_len = parts.iter().map(|part| part.len() as u64).sum::<u64>();
        if payload_len > self.max_entry_bytes {
            return Ok(());
        }
        let _guard = self
            .io_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let hex = hex_key(key);
        if hex.bytes().any(|byte| !byte.is_ascii_hexdigit()) {
            return Err(AtlasError::invalid("atlas cache key must be hex"));
        }
        let dest = self.root.join(format!("{hex}.bin"));
        if dest
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return Err(AtlasError::invalid("atlas cache refused a symlink"));
        }
        let mut file = MAGIC.to_vec();
        file.extend_from_slice(&CACHE_FORMAT_VERSION.to_le_bytes());
        file.extend_from_slice(&kind.to_le_bytes());
        file.extend_from_slice(key);
        file.extend_from_slice(&payload_len.to_le_bytes());
        let mut digest = Sha256::new();
        for part in parts {
            digest.update(part);
        }
        file.extend_from_slice(&digest.finalize());
        let partial = dest.with_extension(format!("bin.{}.part", std::process::id()));
        // A failed write must not replace a complete cached document.
        let mut output = fs::File::create_new(&partial).map_err(io_error)?;
        (|| {
            output.write_all(&file)?;
            for part in parts {
                output.write_all(part)?;
            }
            drop(output);
            fs::rename(&partial, &dest)
        })()
        .map_err(|err| {
            let _ = fs::remove_file(&partial);
            io_error(err)
        })?;
        self.touch(&hex, kind, payload_len);
        self.evict()?;
        self.persist_index()
    }

    fn touch(&self, hex: &str, kind: u16, bytes: u64) {
        let Ok(mut index) = self.index.lock() else {
            return;
        };
        let now = unix_now();
        let seq = {
            index.next_seq = index.next_seq.saturating_add(1);
            index.next_seq
        };
        if let Some(entry) = index.entries.iter_mut().find(|entry| entry.key_hex == hex) {
            entry.accessed_unix = now;
            entry.bytes = bytes;
            entry.kind = kind;
            entry.seq = seq;
        } else {
            index.entries.push(CacheIndexEntry {
                key_hex: hex.to_string(),
                kind,
                bytes,
                accessed_unix: now,
                seq,
            });
        }
    }

    fn drop_entry(&self, hex: &str) {
        if let Ok(mut index) = self.index.lock() {
            index.entries.retain(|entry| entry.key_hex != hex);
        }
    }

    fn evict(&self) -> Result<(), AtlasError> {
        let mut doomed = Vec::new();
        {
            let Ok(mut index) = self.index.lock() else {
                return Ok(());
            };
            index.entries.sort_by(|left, right| {
                left.seq
                    .cmp(&right.seq)
                    .then(left.key_hex.cmp(&right.key_hex))
            });
            let mut total: u64 = index.entries.iter().map(|entry| entry.bytes).sum();
            while index.entries.len() as u32 > self.max_entries || total > self.max_total_bytes {
                if let Some(entry) = index.entries.first().cloned() {
                    total = total.saturating_sub(entry.bytes);
                    doomed.push(entry.key_hex.clone());
                    index.entries.remove(0);
                } else {
                    break;
                }
            }
        }
        for hex in doomed {
            let _ = fs::remove_file(self.root.join(format!("{hex}.bin")));
        }
        Ok(())
    }

    fn persist_index(&self) -> Result<(), AtlasError> {
        let Ok(index) = self.index.lock() else {
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(&*index).map_err(|error| {
            AtlasError::new(
                crate::CODE_RENDER_FAILED,
                format!("atlas cache index: {error}"),
            )
        })?;
        let dest = self.root.join("index.json");
        let partial = dest.with_extension("json.part");
        fs::write(&partial, bytes).map_err(io_error)?;
        fs::rename(&partial, dest).map_err(io_error)
    }
}

pub enum CacheLookupResult {
    Hit(Vec<u8>),
    Miss,
}

#[must_use]
pub fn cache_key(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u32).to_le_bytes());
        hasher.update(part);
    }
    hasher.finalize().into()
}

fn hex_key(key: &[u8; 32]) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn io_error(error: std::io::Error) -> AtlasError {
    AtlasError::new(crate::CODE_RENDER_FAILED, format!("atlas cache: {error}"))
}

fn read_index(root: &Path) -> Option<CacheIndex> {
    let bytes = fs::read(root.join("index.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn read_entry<T>(
    path: &Path,
    kind: u16,
    key: &[u8; 32],
    max_payload: u64,
    read: impl FnOnce(&mut fs::File, usize, &mut Sha256) -> Result<T, AtlasError>,
) -> Result<(T, u64), AtlasError> {
    if path
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_symlink())
    {
        return Err(AtlasError::invalid("atlas cache refused a symlink"));
    }
    let mut file = fs::File::open(path).map_err(io_error)?;
    let mut bytes = [0u8; 86];
    file.read_exact(&mut bytes).map_err(io_error)?;
    if &bytes[0..8] != MAGIC {
        return Err(AtlasError::invalid("atlas cache magic mismatch"));
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().expect("u32"));
    if version != CACHE_FORMAT_VERSION {
        return Err(AtlasError::invalid("atlas cache version mismatch"));
    }
    let stored_kind = u16::from_le_bytes(bytes[12..14].try_into().expect("u16"));
    if stored_kind != kind {
        return Err(AtlasError::invalid("atlas cache kind mismatch"));
    }
    let stored_key: [u8; 32] = bytes[14..46].try_into().expect("key");
    if &stored_key != key {
        return Err(AtlasError::invalid("atlas cache key mismatch"));
    }
    let payload_len = u64::from_le_bytes(bytes[46..54].try_into().expect("u64"));
    let checksum: [u8; 32] = bytes[54..86].try_into().expect("sha");
    if payload_len > max_payload
        || file
            .metadata()
            .map_err(io_error)?
            .len()
            .checked_sub(bytes.len() as u64)
            != Some(payload_len)
    {
        return Err(AtlasError::invalid("invalid atlas cache payload length"));
    }
    let len = usize::try_from(payload_len)
        .map_err(|_| AtlasError::limit("atlas cache exceeds address space"))?;
    let mut digest = Sha256::new();
    let payload = read(&mut file, len, &mut digest)?;
    if checksum != digest.finalize().as_slice() {
        return Err(AtlasError::invalid("atlas cache checksum mismatch"));
    }
    Ok((payload, payload_len))
}

#[must_use]
pub fn encode_residual(lattice_width: u32, lattice_height: u32, residual_mm: &[i32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 + residual_mm.len() * 4);
    bytes.extend_from_slice(&lattice_width.to_le_bytes());
    bytes.extend_from_slice(&lattice_height.to_le_bytes());
    bytes.extend_from_slice(&(residual_mm.len() as u32).to_le_bytes());
    for value in residual_mm {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

pub fn decode_residual(bytes: &[u8]) -> Result<(u32, u32, Vec<i32>), AtlasError> {
    if bytes.len() < 12 {
        return Err(AtlasError::invalid("residual cache is truncated"));
    }
    let lattice_width = u32::from_le_bytes(bytes[0..4].try_into().expect("u32"));
    let lattice_height = u32::from_le_bytes(bytes[4..8].try_into().expect("u32"));
    let count = u32::from_le_bytes(bytes[8..12].try_into().expect("u32")) as usize;
    let expected = (lattice_width as usize)
        .checked_mul(lattice_height as usize)
        .ok_or_else(|| AtlasError::limit("residual lattice overflowed"))?;
    let count_bytes = count
        .checked_mul(4)
        .ok_or_else(|| AtlasError::limit("residual lattice overflowed"))?;
    let needed = 12usize
        .checked_add(count_bytes)
        .ok_or_else(|| AtlasError::limit("residual lattice overflowed"))?;
    if count != expected || bytes.len() != needed {
        return Err(AtlasError::invalid("residual cache length mismatch"));
    }
    let mut residual = Vec::with_capacity(count);
    for index in 0..count {
        let start = 12 + index * 4;
        residual.push(i32::from_le_bytes(
            bytes[start..start + 4].try_into().expect("i32"),
        ));
    }
    Ok((lattice_width, lattice_height, residual))
}

#[must_use]
pub fn encode_artifact(png: &[u8], artifact: &[u8], provenance_json: &str) -> Vec<u8> {
    let provenance = provenance_json.as_bytes();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(provenance.len() as u32).to_le_bytes());
    bytes.extend_from_slice(provenance);
    bytes.extend_from_slice(&(png.len() as u32).to_le_bytes());
    bytes.extend_from_slice(png);
    bytes.extend_from_slice(&(artifact.len() as u32).to_le_bytes());
    bytes.extend_from_slice(artifact);
    bytes
}

pub fn decode_artifact(bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>, String), AtlasError> {
    read_artifact(bytes, bytes.len(), None)
}

fn read_artifact(
    mut input: impl Read,
    mut remaining: usize,
    mut digest: Option<&mut Sha256>,
) -> Result<(Vec<u8>, Vec<u8>, String), AtlasError> {
    let mut field = || -> Result<Vec<u8>, AtlasError> {
        let mut length = [0; 4];
        input.read_exact(&mut length).map_err(io_error)?;
        let len = u32::from_le_bytes(length) as usize;
        remaining = remaining
            .checked_sub(4)
            .and_then(|n| n.checked_sub(len))
            .ok_or_else(|| AtlasError::invalid("artifact cache is truncated"))?;
        let mut bytes = vec![0; len];
        input.read_exact(&mut bytes).map_err(io_error)?;
        if let Some(digest) = digest.as_mut() {
            digest.update(length);
            digest.update(&bytes);
        }
        Ok(bytes)
    };
    let provenance = String::from_utf8(field()?)
        .map_err(|_| AtlasError::invalid("artifact cache provenance is not UTF-8"))?;
    let png = field()?;
    let artifact = field()?;
    if remaining != 0 {
        return Err(AtlasError::invalid("artifact cache has trailing bytes"));
    }
    Ok((png, artifact, provenance))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache() -> (AtlasDiskCache, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-cache-{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = AtlasDiskCache::open(&root)
            .unwrap()
            .with_limits(2_000, 1_000, 2);
        (cache, root)
    }

    #[test]
    fn round_trip_and_corrupt_entry_is_a_miss() {
        let (cache, root) = temp_cache();
        let key = cache_key(&[b"fixture"]);
        cache.put(KIND_DRAINAGE, &key, b"hello").unwrap();
        match cache.get(KIND_DRAINAGE, &key) {
            CacheLookupResult::Hit(payload) => assert_eq!(payload, b"hello"),
            CacheLookupResult::Miss => panic!("expected hit"),
        }
        fs::write(root.join(format!("{}.bin", hex_key(&key))), b"truncated").unwrap();
        match cache.get(KIND_DRAINAGE, &key) {
            CacheLookupResult::Miss => {}
            CacheLookupResult::Hit(_) => panic!("corrupt cache must miss"),
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn split_artifact_writes_respect_the_budget_and_reject_corrupt_lengths() {
        let (cache, root) = temp_cache();
        let key = cache_key(&[b"print"]);
        cache.put_artifact(&key, b"png", b"svg", "{}").unwrap();
        let expected = encode_artifact(b"png", b"svg", "{}");
        cache
            .put_artifact(&key, &[0; 600], &[1; 600], "{}")
            .unwrap();
        let CacheLookupResult::Hit(hit) = cache.get(KIND_ARTIFACT, &key) else {
            panic!("lost valid entry")
        };
        assert_eq!(hit, expected);
        assert_eq!(
            cache.get_artifact(&key).unwrap(),
            decode_artifact(&expected).unwrap()
        );
        cache
            .put(KIND_ARTIFACT, &key, &u32::MAX.to_le_bytes())
            .unwrap();
        assert!(cache.get_artifact(&key).is_none());
        cache.put(KIND_ARTIFACT, &key, &expected).unwrap();
        let path = root.join(format!("{}.bin", hex_key(&key)));
        let mut bytes = fs::read(&path).unwrap();
        bytes[46..54].copy_from_slice(&u64::MAX.to_le_bytes());
        fs::write(&path, bytes).unwrap();
        assert!(matches!(
            cache.get(KIND_ARTIFACT, &key),
            CacheLookupResult::Miss
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn lru_evicts_oldest_when_over_quota() {
        let (cache, root) = temp_cache();
        let first = cache_key(&[b"a"]);
        let second = cache_key(&[b"b"]);
        let third = cache_key(&[b"c"]);
        cache.put(KIND_RESIDUAL, &first, &[1; 100]).unwrap();
        cache.put(KIND_RESIDUAL, &second, &[2; 100]).unwrap();
        cache.put(KIND_RESIDUAL, &third, &[3; 100]).unwrap();
        match cache.get(KIND_RESIDUAL, &first) {
            CacheLookupResult::Miss => {}
            CacheLookupResult::Hit(_) => panic!("oldest entry should be evicted"),
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn delete_kinds_removes_epoch_entries_only() {
        let root = std::env::temp_dir().join(format!(
            "daena-atlas-cache-kinds-{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = AtlasDiskCache::open(&root)
            .unwrap()
            .with_limits(10_000, 1_000, 8);
        let residual = cache_key(&[b"residual"]);
        let drainage = cache_key(&[b"drainage"]);
        cache.put(KIND_RESIDUAL, &residual, &[1; 32]).unwrap();
        cache.put(KIND_DRAINAGE, &drainage, &[2; 32]).unwrap();
        assert_eq!(cache.delete_kinds(&[KIND_DRAINAGE]).unwrap(), 1);
        match cache.get(KIND_RESIDUAL, &residual) {
            CacheLookupResult::Hit(_) => {}
            CacheLookupResult::Miss => panic!("residual must survive epoch regen"),
        }
        match cache.get(KIND_DRAINAGE, &drainage) {
            CacheLookupResult::Miss => {}
            CacheLookupResult::Hit(_) => panic!("drainage must be deleted"),
        }
        let _ = fs::remove_dir_all(root);
    }
}
