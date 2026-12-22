//! An immutable read model. No project writer, Git checkout, index or plugin
//! session is opened for the historical tree.
use super::*;
use crate::storage::{normalized_project_path, FilesystemRepository};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct SnapshotRead<'a> {
    pub cache: &'a Path,
    pub cancelled: &'a AtomicBool,
    pub scopes: &'a crate::RecordScopes,
}

impl SnapshotRead<'_> {
    fn check(&self) -> Result<(), CoreError> {
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(CoreError::Git("Snapshot reading cancelled.".into()));
        }
        Ok(())
    }
}

// Only sweep our own marked directories in the dedicated application cache.
// Take the lock *before* publishing the marker or writing any project data.
// A process exit releases the lock, including on an interrupted extraction.
pub fn cleanup_snapshot_cache(cache: &Path) -> std::io::Result<()> {
    if !cache.exists() {
        return Ok(());
    }
    if !fs::symlink_metadata(cache)?.is_dir() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    for entry in fs::read_dir(cache)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.strip_prefix("reader-")) else {
            continue;
        };
        if Uuid::parse_str(id).is_err() || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let lock = entry.path().join("owner");
        if !fs::symlink_metadata(&lock).is_ok_and(|m| m.is_file() && m.len() == 36) {
            continue;
        }
        let Ok(mut owner) = fs::OpenOptions::new().read(true).write(true).open(&lock) else {
            continue;
        };
        if owner.try_lock().is_err() {
            continue;
        }
        let mut marker = String::new();
        if owner.read_to_string(&mut marker).is_err() || marker != id {
            continue;
        }
        // Never recursively remove the surrounding directory or a tree
        // someone has since opened as a live project.
        let tree = entry.path().join("tree");
        if tree.join(".daena").try_exists().unwrap_or(true)
            || tree.join(".git").try_exists().unwrap_or(true)
        {
            continue;
        }
        if tree.try_exists()? && fs::remove_dir_all(&tree).is_err() {
            continue;
        }
        let _ = fs::remove_file(lock);
        let _ = fs::remove_dir(entry.path());
    }
    Ok(())
}

fn scratch(cache: &Path) -> Result<(tempfile::TempDir, fs::File), CoreError> {
    fs::create_dir_all(cache)?;
    cleanup_snapshot_cache(cache)?;
    let id = Uuid::new_v4().to_string();
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let dir = builder
        .prefix(&format!("reader-{id}"))
        .rand_bytes(0)
        .tempdir_in(cache)?;
    let mut owner = fs::File::create_new(dir.path().join("owner"))?;
    owner.lock()?;
    owner.write_all(id.as_bytes())?;
    fs::create_dir(dir.path().join("tree"))?;
    Ok((dir, owner))
}

fn copy_file(
    source: &mut impl Read,
    target: &mut impl Write,
    size: u64,
    job: &SnapshotRead<'_>,
) -> Result<(), CoreError> {
    let mut remaining = size;
    let mut buffer = [0; 64 * 1024];
    while remaining > 0 {
        job.check()?;
        let n = remaining.min(buffer.len() as u64) as usize;
        source.read_exact(&mut buffer[..n])?;
        target.write_all(&buffer[..n])?;
        remaining -= n as u64;
    }
    Ok(())
}

fn missing_links(snapshot: &ProjectSnapshot) -> Vec<String> {
    use pulldown_cmark::{Event, Parser, Tag};
    let names: BTreeMap<_, _> = snapshot
        .entities
        .iter()
        .map(|e| (e.id.as_str(), e.name.as_str()))
        .collect();
    let mut missing = BTreeSet::new();
    for doc in &snapshot.documents {
        if !doc.body.contains("]](") && !doc.body.contains("daena://entity/") {
            continue;
        }
        for (event, range) in Parser::new(&doc.body).into_offset_iter() {
            let Event::Start(Tag::Link { dest_url, .. }) = event else {
                continue;
            };
            let id = if let Some(id) = dest_url.strip_prefix("daena://entity/") {
                id
            } else if doc.body[range].starts_with("[[") {
                dest_url.as_ref()
            } else {
                continue;
            };
            if !names.contains_key(id) && Uuid::parse_str(id).is_ok() {
                let name = names
                    .get(doc.entity_id.as_str())
                    .copied()
                    .unwrap_or(&doc.entity_id);
                missing.insert(format!("“{name}” links to missing entry {id}."));
            }
        }
    }
    missing.into_iter().collect()
}

#[derive(Serialize)]
pub struct GitSnapshot {
    pub name: String,
    pub snapshot: ProjectSnapshot,
    pub images: BTreeMap<String, String>,
    pub maps: BTreeMap<String, String>,
}

fn invalid() -> CoreError {
    CoreError::Git("This snapshot contains an invalid or unsupported Git entry.".into())
}

fn relief_png(bytes: &[u8], job: &SnapshotRead<'_>) -> Result<Vec<u8>, CoreError> {
    use daena_atlas::style::{hypsometric, load_style, RELIEF_STYLE_ID};
    use daena_physical::engine::{
        decode_source_with_progress, PRODUCT_VIEW_HEIGHT, PRODUCT_VIEW_WIDTH,
    };

    let mut progress = daena_physical::CancellationProgress {
        cancelled: job.cancelled,
        on_progress: &|_, _, _| {},
    };
    let source = decode_source_with_progress(bytes, &mut progress)
        .map_err(|error| CoreError::Validation(error.to_string()))?;
    let heights = source
        .reference_elevation_view(&progress)
        .map_err(|error| CoreError::Validation(error.to_string()))?;
    let (style, _) = load_style(RELIEF_STYLE_ID).map_err(|_| invalid())?;
    let mut rgb = Vec::with_capacity(heights.len() * 3);
    // SVG and PNG are north-up, the physical product grid starts in the south.
    let (rows, _) = heights.as_chunks::<{ PRODUCT_VIEW_WIDTH as usize }>();
    for line in rows.iter().rev() {
        job.check()?;
        for &height in line {
            rgb.extend(hypsometric(&style, height, 0));
        }
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, PRODUCT_VIEW_WIDTH, PRODUCT_VIEW_HEIGHT);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&rgb))
            .map_err(|_| invalid())?;
    }
    Ok(bytes)
}

pub(super) fn full_oid(hash: &str) -> Result<(), CoreError> {
    if !matches!(hash.len(), 40 | 64) || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(CoreError::Validation(
            "A full snapshot ID is required.".into(),
        ));
    }
    Ok(())
}

struct BlobReader {
    input: std::process::ChildStdin,
    output: BufReader<std::process::ChildStdout>,
}

impl BlobReader {
    fn size(&mut self, spec: &str) -> Result<Option<u64>, CoreError> {
        writeln!(self.input, "{spec}")?;
        let mut response = String::new();
        self.output.read_line(&mut response)?;
        if response.ends_with(" missing\n") {
            return Ok(None);
        }
        let (oid, size) = response
            .trim_end()
            .split_once(" blob ")
            .ok_or_else(invalid)?;
        full_oid(oid)?;
        Ok(Some(size.parse().map_err(|_| invalid())?))
    }

    fn copy(&mut self, size: u64, target: &mut impl Write) -> Result<(), CoreError> {
        if std::io::copy(&mut self.output.by_ref().take(size), target)? != size {
            return Err(invalid());
        }
        self.end()
    }

    fn end(&mut self) -> Result<(), CoreError> {
        let mut end = [0];
        self.output.read_exact(&mut end)?;
        if end[0] != b'\n' {
            return Err(invalid());
        }
        Ok(())
    }
}

impl ProjectStore {
    fn read_snapshot_blobs<T>(
        &self,
        read: impl FnOnce(&mut BlobReader) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let mut batch = git_command(&["cat-file", "--batch"])
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(self.project_root()?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let result = (|| {
            read(&mut BlobReader {
                input: batch.stdin.take().ok_or_else(invalid)?,
                output: BufReader::new(batch.stdout.take().ok_or_else(invalid)?),
            })
        })();
        if result.is_err() {
            let _ = batch.kill();
        }
        let status = batch.wait()?;
        let value = result?;
        if !status.success() {
            return Err(invalid());
        }
        Ok(value)
    }

    /// Load one map asset omitted from the initial preview budget. Resolve
    /// both the owning manifest and the bytes in the same immutable tree.
    /// No caller-supplied path or raw physical source crosses the boundary.
    pub fn git_snapshot_map_asset(
        &self,
        hash: &str,
        map_id: &str,
        asset_id: &str,
        job: &SnapshotRead<'_>,
    ) -> Result<String, CoreError> {
        use crate::maps;
        job.check()?;
        full_oid(hash)?;
        let id = Uuid::parse_str(map_id).map_err(|_| invalid())?;
        if !self.git_repository_is_project_root_cached(false)? {
            return Err(invalid());
        }
        let manifest = format!("entities/{id}/assets.json");
        let tree = self.run_git(&[
            "--no-replace-objects",
            "ls-tree",
            "-r",
            "-z",
            hash,
            "--",
            &manifest,
            "assets/",
        ])?;
        if !tree.status.success() {
            return Err(invalid());
        }
        let (mime, bytes) = self.read_snapshot_blobs(|batch| {
            let mut read = |path: &str, limit: u64| {
                job.check()?;
                let oid = tree
                    .stdout
                    .split(|&b| b == 0)
                    .find_map(|record| {
                        let (header, name) = std::str::from_utf8(record).ok()?.split_once('\t')?;
                        (name == path)
                            .then_some(header)?
                            .strip_prefix("100644 blob ")
                    })
                    .ok_or_else(invalid)?;
                full_oid(oid)?;
                let size = batch
                    .size(oid)?
                    .filter(|n| *n <= limit)
                    .ok_or_else(invalid)?;
                let mut bytes = Vec::with_capacity(size as usize);
                copy_file(&mut batch.output, &mut bytes, size, job)?;
                batch.end()?;
                Ok::<_, CoreError>(bytes)
            };
            let file: crate::storage::AssetsFile =
                serde_json::from_slice(&read(&manifest, 64 * 1024 * 1024)?)
                    .map_err(|_| invalid())?;
            let asset = file
                .assets
                .into_iter()
                .find(|a| a.id == asset_id && a.namespace == maps::MAP_NAMESPACE)
                .ok_or_else(invalid)?;
            if !Self::is_asset_git_path(&asset.path) {
                return Err(invalid());
            }
            let limit = match asset.mime_type.as_str() {
                maps::PHYSICAL_MIME => maps::PHYSICAL_MAX_SOURCE_BYTES,
                maps::VECTOR_MIME => maps::VECTOR_MAX_BYTES,
                "image/png" | "image/jpeg" | "image/svg+xml" => maps::IMAGE_MAX_ENCODED_BYTES,
                _ => return Err(invalid()),
            };
            let bytes = read(&asset.path, limit as u64)?;
            if asset.size != bytes.len() as i64
                || asset.content_hash != format!("sha256:{:x}", Sha256::digest(&bytes))
            {
                return Err(invalid());
            }
            Ok((asset.mime_type, bytes))
        })?;
        job.check()?;
        let (mime, bytes) = match mime.as_str() {
            maps::VECTOR_MIME => return String::from_utf8(bytes).map_err(|_| invalid()),
            maps::PHYSICAL_MIME => ("image/png", relief_png(&bytes, job)?),
            mime => {
                maps::validate_image_source(&bytes, mime)?;
                (mime, bytes)
            }
        };
        job.check()?;
        Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
    }

    pub(super) fn name_snapshot_changes(
        &self,
        hash: &str,
        changes: &mut [GitChange],
    ) -> Result<(), CoreError> {
        let id_for = |change: &GitChange| {
            change
                .path
                .strip_prefix("entities/")?
                .split_once('/')
                .and_then(|(id, _)| Uuid::parse_str(id).ok())
        };
        if !changes.iter().any(|change| id_for(change).is_some()) {
            return Ok(());
        }
        let mut names = BTreeMap::new();
        self.read_snapshot_blobs(|batch| {
            for change in changes {
                let Some(id) = id_for(change) else { continue };
                if let std::collections::btree_map::Entry::Vacant(slot) = names.entry(id) {
                    let mut name = None;
                    for revision in [hash.to_owned(), format!("{hash}^1")] {
                        let spec = format!("{revision}:entities/{id}/entity.json");
                        let Some(size) = batch.size(&spec)? else {
                            continue;
                        };
                        if size > GIT_SHOW_FILE_MAX_BYTES as u64 {
                            batch.copy(size, &mut std::io::sink())?;
                        } else {
                            let mut bytes = Vec::new();
                            batch.copy(size, &mut bytes)?;
                            name = serde_json::from_slice::<crate::EntityFile>(&bytes)
                                .ok()
                                .map(|entity| entity.name);
                        }
                        break;
                    }
                    slot.insert(name);
                }
                change.entity_name = names[&id].clone();
            }
            Ok(())
        })
    }

    /// Overlay only the selected worktree files on HEAD. Never stage a file,
    /// or consult the live database to fill gaps in a historical version.
    fn snapshot_tree(
        &self,
        root: &Path,
        revision: Option<&str>,
        selected: &[String],
        job: &SnapshotRead<'_>,
    ) -> Result<crate::storage::CanonicalProject, CoreError> {
        job.check()?;
        if !self.git_repository_is_project_root_cached(false)? {
            return Err(CoreError::Git(
                "The project has no snapshot repository.".into(),
            ));
        }
        let selected: BTreeSet<_> = selected.iter().map(String::as_str).collect();
        let mut budget = 64 * 1024 * 1024u64;
        let mut create = |path: &str, size: u64| -> Result<fs::File, CoreError> {
            if !Self::is_asset_git_path(path) {
                budget = budget.checked_sub(size).ok_or_else(|| {
                    CoreError::Git("Snapshot text exceeds the 64 MiB browsing limit.".into())
                })?;
            }
            let file = normalized_project_path(root, path)?;
            fs::create_dir_all(file.parent().ok_or_else(invalid)?)?;
            Ok(fs::File::create_new(file)?)
        };
        if let Some(hash) = revision {
            full_oid(hash)?;
            let tree = self.run_git(&["--no-replace-objects", "ls-tree", "-r", "-z", hash])?;
            if !tree.status.success() {
                return Err(CoreError::Git(
                    "Snapshot unavailable. Refresh history.".into(),
                ));
            }
            self.read_snapshot_blobs(|batch| {
                for record in tree.stdout.split(|b| *b == 0).filter(|r| !r.is_empty()) {
                    job.check()?;
                    let (header, path) = std::str::from_utf8(record)
                        .map_err(|_| invalid())?
                        .split_once('\t')
                        .ok_or_else(invalid)?;
                    if !Self::is_canonical_git_path(path) || selected.contains(path) {
                        continue;
                    }
                    let oid = header.strip_prefix("100644 blob ").ok_or_else(invalid)?;
                    full_oid(oid)?;
                    let size = batch
                        .size(oid)?
                        .ok_or_else(|| CoreError::Git(format!("Missing snapshot file {path}.")))?;
                    copy_file(&mut batch.output, &mut create(path, size)?, size, job)?;
                    batch.end()?;
                }
                Ok(())
            })?;
        }
        for path in selected {
            job.check()?;
            if !Self::is_canonical_git_path(path) {
                return Err(invalid());
            }
            let src = normalized_project_path(self.project_root()?, path)?;
            if !src.try_exists()? {
                continue; // A selected deletion.
            }
            let meta = fs::symlink_metadata(&src)?;
            if !meta.is_file() {
                return Err(invalid());
            }
            copy_file(
                &mut fs::File::open(src)?,
                &mut create(path, meta.len())?,
                meta.len(),
                job,
            )?;
        }
        job.check()?;
        if !root.join("project.json").is_file() {
            return Err(CoreError::Git(
                "Missing project settings (project.json).".into(),
            ));
        }
        let project = FilesystemRepository::open(root)
            .and_then(|repo| repo.scan_with_record_scopes(job.scopes))
            .map_err(|error| {
                CoreError::Git(error.to_string().replace(
                    &format!("{}{}", root.display(), std::path::MAIN_SEPARATOR),
                    "",
                ))
            })?;
        job.check()?;
        Ok(project)
    }

    pub fn git_inspect_snapshot(
        &self,
        hash: Option<&str>,
        paths: &[String],
        job: &SnapshotRead<'_>,
    ) -> Result<Vec<String>, CoreError> {
        let revision = match hash {
            Some(hash) if paths.is_empty() => Some(hash.to_owned()),
            None if !paths.is_empty() => self.git_rev_parse("HEAD")?,
            _ => return Err(invalid()),
        };
        let (dir, _owner) = scratch(job.cache)?;
        let project =
            self.snapshot_tree(&dir.path().join("tree"), revision.as_deref(), paths, job)?;
        dir.close()?;
        Ok(missing_links(&project.snapshot))
    }

    /// Only the validated value crosses the desktop boundary. Reading raw
    /// blobs avoids archive attributes, checkout filters and working files.
    pub fn git_open_snapshot(
        &self,
        hash: &str,
        job: &SnapshotRead<'_>,
    ) -> Result<GitSnapshot, CoreError> {
        full_oid(hash)?;
        let (dir, _owner) = scratch(job.cache)?;
        let root = &dir.path().join("tree");
        let project = self.snapshot_tree(root, Some(hash), &[], job)?;
        let mut maps = BTreeMap::new();
        let mut images = BTreeMap::new();
        // Bound the IPC payload. Larger and unsupported attachments retain
        // their historical filenames, sizes and content hashes.
        let mut budget = 16 * 1024 * 1024u64;
        for asset in &project.snapshot.assets {
            job.check()?;
            if asset.size as u64 > budget || images.contains_key(&asset.path) {
                continue;
            }
            let data = fs::read(normalized_project_path(root, &asset.path)?)?;
            if asset.namespace == crate::maps::MAP_NAMESPACE
                && asset.mime_type == crate::maps::VECTOR_MIME
            {
                if let Ok(text) = String::from_utf8(data) {
                    budget -= text.len() as u64;
                    maps.insert(asset.id.clone(), text);
                }
                continue;
            }
            let mime = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
                "image/png"
            } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
                "image/jpeg"
            } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
                "image/webp"
            } else {
                continue;
            };
            budget -= data.len() as u64;
            images.insert(
                asset.path.clone(),
                format!("data:{mime};base64,{}", STANDARD.encode(data)),
            );
        }
        dir.close()?;
        Ok(GitSnapshot {
            name: project.manifest.name,
            snapshot: project.snapshot,
            images,
            maps,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_snapshot_cleanup_preserves_other_readers_and_unowned_paths() {
        let cache = tempfile::tempdir().unwrap();
        let (active, _owner) = scratch(cache.path()).unwrap();
        let (orphan, lock) = scratch(cache.path()).unwrap();
        let orphan = orphan.keep();
        fs::write(orphan.join("tree/interrupted"), "partial bytes").unwrap();
        drop(lock);
        let (live, owner) = scratch(cache.path()).unwrap();
        fs::create_dir(live.path().join("tree/.daena")).unwrap();
        drop(owner);
        let unrelated = cache.path().join(format!("reader-{}", Uuid::new_v4()));
        fs::create_dir(&unrelated).unwrap();
        fs::write(unrelated.join("project.json"), b"live").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            &unrelated,
            cache.path().join(format!("reader-{}", Uuid::new_v4())),
        )
        .unwrap();
        cleanup_snapshot_cache(cache.path()).unwrap();
        assert!(!orphan.exists());
        assert!(live.path().join("tree/.daena").exists());
        assert!(active.path().join("tree").exists());
        assert!(unrelated.join("project.json").exists());
    }

    #[test]
    fn git_snapshot_interruption_and_full_disk_stop_mid_file() {
        struct Writer<'a>(&'a AtomicBool, bool);
        impl Write for Writer<'_> {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if self.1 {
                    return Err(std::io::ErrorKind::StorageFull.into());
                }
                self.0.store(true, Ordering::Relaxed);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let cache = tempfile::tempdir().unwrap();
        let job = SnapshotRead {
            cache: cache.path(),
            scopes: &crate::RecordScopes::default(),
            cancelled: &AtomicBool::new(false),
        };
        for full in [false, true] {
            job.cancelled.store(false, Ordering::Relaxed);
            let (dir, _owner) = scratch(cache.path()).unwrap();
            let mut source = std::io::repeat(0).take(1024 * 1024);
            let result = copy_file(
                &mut source,
                &mut Writer(job.cancelled, full),
                1024 * 1024,
                &job,
            );
            if full {
                assert!(
                    matches!(result, Err(CoreError::Io { source, .. }) if source.kind() == std::io::ErrorKind::StorageFull)
                );
            } else {
                assert!(result.unwrap_err().to_string().contains("cancelled"));
            }
            assert!(source.limit() > 0);
            drop(dir);
            assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
        }
    }
}
