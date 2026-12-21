//! A disposable index of verified bytes, scoped to one acknowledged inventory.
//! A file stamp never authorizes publication or removal. Replacements still
//! compare actual bytes, including the displaced original, in SyncExporter.
use super::*;
use crate::storage::{self, CheckpointManifest};
use std::fs;

#[cfg(test)]
thread_local! {
    pub(super) static READS: Cell<(usize,u64)> = const { Cell::new((0,0)) };
    pub(super) static PROBES: Cell<usize> = const { Cell::new(0) };
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

// Do not assume Unix metadata semantics on arbitrary, remote or coarse
// timestamp filesystems. A nested mount must also miss the device check.
pub(super) fn supported_device(root: &Path) -> Option<u64> {
    #[cfg(target_os = "macos")]
    let supported = rustix::fs::statfs(root)
        .ok()?
        .f_fstypename
        .starts_with(&(*b"apfs\0").map(|b| b as _));
    #[cfg(target_os = "linux")]
    let supported = matches!(
        rustix::fs::statfs(root).ok()?.f_type as u32,
        0xef53 | 0x58465342 | 0x9123683e
    ); // ext, XFS, Btrfs
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        use std::os::unix::fs::MetadataExt;
        supported.then_some(fs::metadata(root).ok()?.dev())
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = root;
        None
    }
}

#[cfg(unix)]
fn stamp(device: Option<u64>, path: &Path, directory: bool) -> Option<Stamp> {
    use std::os::unix::fs::MetadataExt;
    let device = device?;
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.dev() != device
        || meta.ino() == 0
        || meta.ctime_nsec() == 0
        || !(if directory {
            meta.is_dir()
        } else {
            meta.is_file()
        })
    {
        return None;
    }
    // Linux may assign the same coarse clock tick to successive writes.
    // Never remember an identity while that tick can still be reused.
    #[cfg(target_os = "linux")]
    {
        let changed = std::time::UNIX_EPOCH.checked_add(Duration::new(
            meta.ctime().try_into().ok()?,
            meta.ctime_nsec().try_into().ok()?,
        ))?;
        if changed.elapsed().ok()? < Duration::from_millis(100) {
            return None;
        }
    }
    Some(Stamp {
        device,
        inode: meta.ino(),
        size: meta.len(),
        modified: (meta.mtime(), meta.mtime_nsec()),
        changed: (meta.ctime(), meta.ctime_nsec()),
    })
}

#[cfg(not(unix))]
fn stamp(_: Option<u64>, _: &Path, _: bool) -> Option<Stamp> {
    None
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct VerifiedIndex {
    directories: BTreeMap<String, Stamp>,
    files: BTreeMap<String, (Stamp, String)>,
    #[serde(skip)]
    device: Option<u64>,
    #[serde(skip)]
    changed: bool,
}

impl VerifiedIndex {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            device: supported_device(root),
            ..Self::default()
        }
    }

    pub(super) fn load(root: &Path, db: &Connection) -> Self {
        let mut index = Self::new(root);
        if index.device.is_none() {
            return index;
        }
        // A missing, older or unreadable cache always falls back to verification.
        let row = db.query_row(
            "SELECT i.data,i.checksum FROM checkpoint_file_index i JOIN runtime_meta m
             ON m.key='runtime' AND i.epoch=m.database_epoch AND i.digest=m.checkpoint_digest",
            [],
            |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, String>(1)?)),
        );
        if let Ok((bytes, checksum)) = row {
            if digest_bytes(&bytes) == checksum {
                if let Ok(saved) = serde_json::from_slice::<Self>(&bytes) {
                    index.directories = saved.directories;
                    index.files = saved.files;
                }
            }
        }
        index
    }

    // Called only after publication, when the staging hard links are gone.
    // Never turn a committed save into a failure because caching failed.
    pub(super) fn persist(&self, store: &ProjectStore, generation: Generation, digest: &str) {
        if self.device.is_none() || !self.changed {
            return;
        }
        let Ok(bytes) = serde_json::to_vec(self) else {
            return;
        };
        let _ = store.connection.execute(
            "INSERT OR REPLACE INTO checkpoint_file_index(singleton,epoch,digest,data,checksum)
             SELECT 1,database_epoch,checkpoint_digest,?1,?2 FROM runtime_meta
             WHERE key='runtime' AND exported_generation=?3 AND database_epoch=?4 AND checkpoint_digest=?5",
            params![bytes,digest_bytes(&bytes),generation, store.database_epoch(),digest],
        );
    }

    pub(super) fn verify_file(
        &mut self,
        root: &Path,
        relative: &str,
        hash: &str,
        size: u64,
    ) -> Result<(), CoreError> {
        #[cfg(test)]
        PROBES.with(|count| count.set(count.get() + 1));
        let path = root.join(relative);
        let before = stamp(self.device, &path, false);
        if let Some(identity) = before {
            if identity.size == size
                && self
                    .files
                    .get(relative)
                    .is_some_and(|(old, digest)| *old == identity && digest == hash)
            {
                return Ok(());
            }
        }
        let path = storage::normalized_project_path(root, relative)?;
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(CoreError::Conflict(format!(
                "Expected a regular file at {relative}"
            )));
        }
        #[cfg(test)]
        READS.with(|stats| {
            let (files, assets) = stats.get();
            stats.set((
                files + 1,
                assets
                    + if relative.starts_with("assets/") || relative.starts_with(".daena/assets/") {
                        size
                    } else {
                        0
                    },
            ));
        });
        let (actual, bytes) = streamed_file_digest(&path)?;
        if actual != hash || bytes as u64 != size {
            return Err(CoreError::Conflict(format!(
                "checkpoint.digest: file size or digest does not match for {relative}"
            )));
        }
        if let Some(identity) = before {
            if Some(identity) != stamp(self.device, &path, false) {
                return Err(CoreError::Conflict(format!(
                    "Changed during verification: {relative}"
                )));
            }
            self.files.insert(relative.to_owned(), (identity, actual));
            self.changed = true;
        }
        Ok(())
    }

    // Unchanged directories prove membership only. Each file still gets
    // its own identity check, including offline edits made in place.
    pub(super) fn layout_unchanged(&self, root: &Path) -> bool {
        self.changed_entries(root)
            .is_some_and(|entries| entries.is_empty())
    }

    fn changed_entries(&self, root: &Path) -> Option<BTreeSet<String>> {
        if !["entities", "plugins", "assets"]
            .iter()
            .all(|dir| self.directories.contains_key(*dir))
        {
            return None;
        }
        let mut entries = BTreeSet::new();
        for (dir, old) in &self.directories {
            let now = stamp(self.device, &root.join(dir), true)?;
            if now != *old {
                let id = dir.strip_prefix("entities/")?.split('/').next()?;
                entries.insert(format!("entities/{id}"));
            }
        }
        Some(entries)
    }

    pub(super) fn verify_tree(
        &mut self,
        root: &Path,
        tree: &CheckpointManifest,
    ) -> Result<(), CoreError> {
        tree.validate(&root.join(storage::CHECKPOINT_MANIFEST_FILE))?;
        let entries = self.changed_entries(root);
        if !entries.as_ref().is_some_and(BTreeSet::is_empty) {
            let mut directories = BTreeMap::new();
            let mut complete = true;
            let mut visit = |dir: &Path| {
                if let (Some(relative), Some(identity)) = (
                    dir.strip_prefix(root).ok().and_then(Path::to_str),
                    stamp(self.device, dir, true),
                ) {
                    directories.insert(relative.to_string(), identity);
                } else {
                    complete = false;
                }
            };
            if let Some(entries) = &entries {
                for entry in entries {
                    storage::validate_checkpoint_entity(root, tree, entry, &mut visit)?;
                }
            } else {
                storage::validate_checkpoint_membership(root, tree, &mut visit)?;
            }
            if directories
                .iter()
                .any(|(dir, old)| stamp(self.device, &root.join(dir), true) != Some(*old))
            {
                return Err(CoreError::Conflict(
                    "Directory changed during verification".into(),
                ));
            }
            if !complete {
                self.directories.clear();
            } else if entries.is_none() {
                self.directories = directories;
            } else {
                self.directories.extend(directories);
            }
            self.changed = true;
        }
        for file in &tree.files {
            self.verify_file(root, &file.path, &file.sha256, file.size)?;
        }
        Ok(())
    }

    pub(super) fn after_install(
        &mut self,
        root: &Path,
        tree: &CheckpointManifest,
        paths: &[String],
    ) {
        // Removing a staging hard link changes ctime. Never attach that new
        // timestamp to an earlier read. Verify the surviving file again.
        if self.device.is_none() {
            return;
        }
        for path in paths {
            if let Ok(i) = tree.files.binary_search_by(|f| f.path.cmp(path)) {
                let file = &tree.files[i];
                let _ = self.verify_file(root, path, &file.sha256, file.size);
            } else {
                self.files.remove(path);
            }
        }
        self.changed = true;
    }
}

/// Per-subscription hints. A different root, database, acknowledged inventory
/// or marker identity invalidates the entire cache, even for a single event.
#[derive(Default)]
pub struct CheckpointWatch {
    cached: Option<WatchedInventory>,
}

struct WatchedInventory {
    root: PathBuf,
    epoch: String,
    digest: String,
    marker: Option<Stamp>,
    tree: CheckpointManifest,
    index: VerifiedIndex,
}

impl CheckpointWatch {
    pub fn verify(
        &mut self,
        store: &ProjectStore,
        paths: &BTreeSet<String>,
    ) -> Result<(), CoreError> {
        let root = store.project_root()?;
        let read = store.connection.unchecked_transaction()?;
        let (epoch, digest): (String, String) = read.query_row(
            "SELECT database_epoch,checkpoint_digest FROM runtime_meta WHERE key='runtime'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let marker = storage::normalized_project_path(root, storage::CHECKPOINT_MANIFEST_FILE)?;
        let device = supported_device(root);
        let before = stamp(device, &marker, false);
        if let Some(cache) = self.cached.as_mut().filter(|c| {
            c.root == root && c.epoch == epoch && c.digest == digest && c.marker == before
        }) {
            // Without a reliable stamp, verify the marker bytes against
            // SQLite again. Known file events still avoid a full tree walk.
            if before.is_none() {
                store.read_checkpoint_inventory(root, None)?;
            }
            for path in paths {
                let Ok(i) = cache.tree.files.binary_search_by(|f| f.path.cmp(path)) else {
                    // Directory, marker, new or deleted file.
                    return cache.index.verify_tree(root, &cache.tree);
                };
                let file = &cache.tree.files[i];
                storage::normalized_project_path(root, path)?;
                cache
                    .index
                    .verify_file(root, path, &file.sha256, file.size)?;
            }
        } else {
            self.cached = None;
            let (tree, _) = store.read_checkpoint_inventory(root, None)?;
            let mut index = VerifiedIndex::load(root, &read);
            index.verify_tree(root, &tree)?;
            if let Some(identity) = before {
                if Some(identity) != stamp(device, &marker, false) {
                    return Err(CoreError::Conflict(
                        "Checkpoint changed during watcher verification".into(),
                    ));
                }
            }
            self.cached = Some(WatchedInventory {
                root: root.to_owned(),
                epoch,
                digest,
                marker: before,
                tree,
                index,
            });
        }
        Ok(())
    }
}
