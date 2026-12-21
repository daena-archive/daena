mod install;
use crate::error::CoreError;
use crate::storage::normalized_project_path;
pub(crate) use install::{has_journal_table, recover};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

const CHECKPOINT_ROOT: &str = ".daena/checkpoints";
const LOCK_PATH: &str = ".daena/project.lock";
const EXPORT_LOCK_PATH: &str = ".daena/export.lock";

pub(crate) struct SyncLock {
    path: PathBuf,
    token: String,
    // Serialize stale-owner checks with creation and deletion. The OS releases
    // this guard on process exit, including on systems without POSIX signals.
    guard: File,
}

pub(crate) struct ProjectSessionLock {
    _lock: SyncLock,
}

impl ProjectSessionLock {
    pub(crate) fn acquire(root: &Path) -> Result<Self, CoreError> {
        Ok(Self {
            _lock: SyncLock::acquire(root, LOCK_PATH, "project is already open for writing")?,
        })
    }
}

impl SyncLock {
    pub(crate) fn export(root: &Path) -> Result<Self, CoreError> {
        Self::acquire(root, EXPORT_LOCK_PATH, "project sync lock is already held")
    }

    // Called on open under both the project and export locks, after journal
    // recovery. A directory that ever held originals needs separate review.
    pub(crate) fn prune_unpublished(&self, root: &Path) -> Result<(), CoreError> {
        let stages = normalized_project_path(root, CHECKPOINT_ROOT)?;
        if !stages.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(stages)?.flatten() {
            let Some(id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if Uuid::parse_str(&id).is_err() || !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let dir = entry.path();
            let absent = |file: &str| {
                matches!(
                    fs::symlink_metadata(dir.join(file)),
                    Err(error) if error.kind()==std::io::ErrorKind::NotFound
                )
            };
            if !absent("backup") || !absent("changes.json") {
                continue;
            }
            let Ok(marker) = normalized_project_path(&dir, "staging-id") else {
                continue;
            };
            if fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file() && m.len() == 36)
                && fs::read_to_string(marker).ok().as_ref() == Some(&id)
            {
                let _ = fs::remove_dir_all(dir);
            }
        }
        Ok(())
    }

    fn acquire(root: &Path, relative: &str, conflict: &str) -> Result<Self, CoreError> {
        let guard_path = normalized_project_path(root, &format!("{relative}.guard"))?;
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(guard_path)?;
        match guard.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Err(CoreError::Conflict(conflict.into())),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
        let path = normalized_project_path(root, relative)?;
        if path.try_exists()? {
            // Older Daena versions own only the PID file.
            let guarded = fs::read_to_string(&path)?.lines().nth(2) == Some("guarded");
            if !guarded && !lock_is_stale(&path) {
                return Err(CoreError::Conflict(conflict.into()));
            }
            fs::remove_file(&path)?;
        }
        let token = Uuid::new_v4().to_string();
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        writeln!(file, "{}\n{token}\nguarded", std::process::id())?;
        file.sync_all()?;
        Ok(Self { path, token, guard })
    }
}

impl Drop for SyncLock {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path)
            .is_ok_and(|contents| contents.lines().nth(1) == Some(self.token.as_str()))
        {
            let _ = fs::remove_file(&self.path);
        }
        // A concurrent fork may briefly hold another descriptor for the same
        // open file. Release ownership now rather than waiting for its exec.
        let _ = self.guard.unlock();
    }
}

#[cfg(all(unix, test))]
#[test]
fn session_lock_release_does_not_wait_for_a_duplicate_descriptor() {
    let root = std::env::temp_dir().join(format!("daena-session-{}", Uuid::new_v4()));
    fs::create_dir_all(root.join(".daena")).unwrap();
    let lock = ProjectSessionLock::acquire(&root).unwrap();
    let duplicate = lock._lock.guard.try_clone().unwrap();
    assert!(ProjectSessionLock::acquire(&root).is_err());
    drop(lock);
    drop(ProjectSessionLock::acquire(&root).unwrap());
    drop(duplicate);
    fs::remove_dir_all(root).unwrap();
}

struct Replacement {
    target: String,
    staged: Option<PathBuf>,
    expected_old_hash: Option<String>,
    new_hash: Option<String>,
}

pub(crate) struct SyncExporter {
    id: Uuid,
    root: PathBuf,
    directory: PathBuf,
    replacements: BTreeMap<String, Replacement>,
    _lock: SyncLock,
    keep_backups: bool,
}

impl Drop for SyncExporter {
    fn drop(&mut self) {
        if !self.keep_backups {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }
}

impl SyncExporter {
    pub(crate) fn begin(root: &Path, request_id: &str) -> Result<Self, CoreError> {
        let id = Uuid::parse_str(request_id)
            .map_err(|_| CoreError::Validation("transaction request ID must be a UUID".into()))?;
        let sync_root = normalized_project_path(root, CHECKPOINT_ROOT)?;
        fs::create_dir_all(&sync_root).map_err(|source| CoreError::Io {
            operation: "create sync root",
            source,
        })?;
        let lock = SyncLock::export(root)?;
        let directory = sync_root.join(request_id);
        fs::create_dir(&directory)?;
        let exporter = Self {
            root: root.to_path_buf(),
            directory,
            replacements: BTreeMap::new(),
            id,
            _lock: lock,
            keep_backups: false,
        };
        File::create_new(exporter.directory.join("staging-id"))?
            .write_all(request_id.as_bytes())?;
        fs::create_dir(exporter.directory.join("new"))?;
        Ok(exporter)
    }

    pub(crate) fn staging_root(&self) -> PathBuf {
        self.directory.join("project")
    }

    pub(crate) fn stage_bytes(&mut self, target: &str, bytes: &[u8]) -> Result<(), CoreError> {
        let expected_old_hash = hash_path(&self.root, target)?;
        self.stage_bytes_with_expected(target, bytes, expected_old_hash)
    }

    pub(crate) fn stage_bytes_with_expected(
        &mut self,
        target: &str,
        bytes: &[u8],
        expected_old_hash: Option<String>,
    ) -> Result<(), CoreError> {
        let staged = normalized_project_path(&self.directory.join("new"), target)?;
        if let Some(parent) = staged.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                operation: "create sync staging parent",
                source,
            })?;
        }
        let mut file = File::create(&staged).map_err(|source| CoreError::Io {
            operation: "create sync staged file",
            source,
        })?;
        file.write_all(bytes).map_err(|source| CoreError::Io {
            operation: "write sync staged file",
            source,
        })?;
        file.sync_all().map_err(|source| CoreError::Io {
            operation: "sync sync staged file",
            source,
        })?;
        self.replacements.insert(
            target.into(),
            Replacement {
                target: target.into(),
                staged: Some(staged),
                expected_old_hash,
                new_hash: Some(hash_bytes(bytes)),
            },
        );
        Ok(())
    }

    pub(crate) fn stage_file_with_expected(
        &mut self,
        target: &str,
        source: &Path,
        expected_old_hash: Option<String>,
    ) -> Result<(), CoreError> {
        let staged = normalized_project_path(&self.directory.join("new"), target)?;
        if let Some(parent) = staged.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                operation: "create sync staging parent",
                source,
            })?;
        }
        let mut input = File::open(source).map_err(|source| CoreError::Io {
            operation: "open asset source for sync",
            source,
        })?;
        let mut output = File::create(&staged).map_err(|source| CoreError::Io {
            operation: "create sync staged asset",
            source,
        })?;
        let mut digest = Sha256::new();
        let mut buffer = vec![0_u8; 128 * 1024];
        loop {
            let count =
                std::io::Read::read(&mut input, &mut buffer).map_err(|source| CoreError::Io {
                    operation: "read asset source for sync",
                    source,
                })?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|source| CoreError::Io {
                    operation: "stream asset into sync staging",
                    source,
                })?;
            digest.update(&buffer[..count]);
        }
        output.sync_all().map_err(|source| CoreError::Io {
            operation: "sync staged asset",
            source,
        })?;
        let new_hash = format!("sha256:{:x}", digest.finalize());
        self.replacements.insert(
            target.into(),
            Replacement {
                target: target.into(),
                staged: Some(staged),
                expected_old_hash,
                new_hash: Some(new_hash),
            },
        );
        Ok(())
    }

    pub(crate) fn pending_path(&self, target: &str) -> Result<PathBuf, CoreError> {
        match self.replacements.get(target) {
            Some(replacement) => replacement.staged.clone().ok_or_else(|| {
                CoreError::Validation(format!("removed checkpoint source {target}"))
            }),
            None => normalized_project_path(&self.root, target),
        }
    }

    pub(crate) fn stage_remove(&mut self, target: &str, expected_hash: String) {
        self.replacements.insert(
            target.into(),
            Replacement {
                target: target.into(),
                staged: None,
                expected_old_hash: Some(expected_hash),
                new_hash: None,
            },
        );
    }

    pub(crate) fn commit<T: Serialize>(
        self,
        _result: Option<&T>,
    ) -> Result<Vec<String>, CoreError> {
        self.commit_checked(|| Ok(()))
    }

    // Hold the export lock and rollback copies until the caller has checked
    // the entire installed tree and recorded its generation.
    pub(crate) fn commit_checked(
        self,
        finish: impl FnOnce() -> Result<(), CoreError>,
    ) -> Result<Vec<String>, CoreError> {
        self.install(None, || Ok(()), finish)
    }
}

fn hash_file(path: &Path) -> Result<Option<String>, CoreError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(metadata) if !metadata.is_file() => {
            return Err(CoreError::Conflict(format!(
                "expected a regular file at {}",
                path.display()
            )))
        }
        Ok(_) => {}
    }
    let mut file = File::open(path).map_err(|source| CoreError::Io {
        operation: "read sync hash target",
        source,
    })?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 128 * 1024];
    loop {
        let count =
            std::io::Read::read(&mut file, &mut buffer).map_err(|source| CoreError::Io {
                operation: "read sync hash target",
                source,
            })?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(Some(format!("sha256:{:x}", digest.finalize())))
}

#[cfg(not(windows))]
pub(crate) fn replace_staged_file(staged: &Path, target: &Path) -> io::Result<()> {
    fs::rename(staged, target)
}

#[cfg(windows)]
pub(crate) fn replace_staged_file(staged: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    if !target.exists() {
        return fs::rename(staged, target);
    }
    let target_wide = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let staged_wide = staged
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    unsafe extern "system" {
        fn ReplaceFileW(
            replaced_file_name: *const u16,
            replacement_file_name: *const u16,
            backup_file_name: *const u16,
            replace_flags: u32,
            exclude: *mut std::ffi::c_void,
            reserved: *mut std::ffi::c_void,
        ) -> i32;
    }
    let replaced = unsafe {
        ReplaceFileW(
            target_wide.as_ptr(),
            staged_wide.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if replaced == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(crate) fn hash_path(root: &Path, relative: &str) -> Result<Option<String>, CoreError> {
    hash_file(&normalized_project_path(root, relative)?)
}

#[cfg(not(windows))]
pub(crate) fn sync_directory(path: &Path) -> Result<(), CoreError> {
    let directory = File::open(path).map_err(|source| CoreError::Io {
        operation: "open sync directory",
        source,
    })?;
    directory.sync_all().map_err(|source| CoreError::Io {
        operation: "sync portable parent directory",
        source,
    })
}

#[cfg(windows)]
pub(crate) fn sync_directory(_path: &Path) -> Result<(), CoreError> {
    Ok(())
}

fn lock_is_stale(path: &Path) -> bool {
    let Ok(contents) = fs::read_to_string(path) else {
        return false;
    };
    let Some(pid) = contents
        .lines()
        .next()
        .and_then(|value| value.parse::<i32>().ok())
    else {
        return fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age >= Duration::from_secs(30));
    };
    if pid <= 0 {
        return fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age >= Duration::from_secs(30));
    }
    if pid == std::process::id() as i32 {
        return false;
    }
    #[cfg(unix)]
    unsafe {
        let ret = libc::kill(pid, 0);
        if ret == 0 {
            false
        } else {
            std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
        }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn hash_bytes(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}
