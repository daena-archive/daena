//! An install is pending until the same SQLite transaction that acknowledges
//! its generation removes the journal. The staging directory alone is never
//! authority to replay a filesystem operation.
use super::*;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;

#[derive(Serialize, Deserialize)]
struct Install {
    id: Uuid,
    changes: Vec<Change>,
}

#[derive(Serialize, Deserialize)]
struct Change {
    path: String,
    before: Option<String>,
    after: Option<String>,
}

// Pin the real parent before moving or linking. A concurrent symlink swap
// must not redirect either operation through a different directory.
struct Target {
    #[cfg(unix)]
    parent: std::os::fd::OwnedFd,
    #[cfg(unix)]
    name: String,
    #[cfg(not(unix))]
    path: PathBuf,
}

impl Target {
    fn open(root: &Path, relative: &str) -> Result<Self, CoreError> {
        normalized_project_path(root, relative)?;
        #[cfg(unix)]
        {
            use rustix::fs::{mkdirat, open, openat, Mode, OFlags};
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mut parent = open(root, flags, Mode::empty()).map_err(io::Error::from)?;
            let mut parts = relative.split('/');
            let name = parts.next_back().unwrap().to_owned();
            for part in parts {
                parent = match openat(&parent, part, flags, Mode::empty()) {
                    Err(rustix::io::Errno::NOENT) => {
                        match mkdirat(&parent, part, Mode::from_raw_mode(0o755)) {
                            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
                            Err(e) => return Err(io::Error::from(e).into()),
                        }
                        openat(&parent, part, flags, Mode::empty())
                    }
                    result => result,
                }
                .map_err(io::Error::from)?;
            }
            Ok(Self { parent, name })
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(root.join(relative).parent().unwrap())?;
            Ok(Self {
                path: normalized_project_path(root, relative)?,
            })
        }
    }

    fn take(&self, private: &Path) -> io::Result<()> {
        #[cfg(unix)]
        return rustix::fs::renameat(&self.parent, &self.name, rustix::fs::CWD, private)
            .map_err(Into::into);
        #[cfg(not(unix))]
        fs::rename(&self.path, private)
    }

    // No replace, even if a file appears after we tested for absence.
    fn publish(&self, private: &Path) -> io::Result<()> {
        #[cfg(unix)]
        return rustix::fs::linkat(
            rustix::fs::CWD,
            private,
            &self.parent,
            &self.name,
            rustix::fs::AtFlags::empty(),
        )
        .map_err(Into::into);
        #[cfg(not(unix))]
        fs::hard_link(private, &self.path)
    }
}

impl Install {
    fn directory(&self, root: &Path) -> Result<PathBuf, CoreError> {
        normalized_project_path(root, &format!("{CHECKPOINT_ROOT}/{}", self.id))
    }

    fn prepare(db: &Connection, journal: &str) -> Result<(), CoreError> {
        db.pragma_update(None, "synchronous", "FULL")?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS checkpoint_install
            (singleton INTEGER PRIMARY KEY CHECK(singleton=1), journal TEXT NOT NULL)",
        )?;
        db.execute("INSERT INTO checkpoint_install VALUES(1,?1)", [journal])?;
        Ok(())
    }

    fn apply(&self, root: &Path, dir: &Path) -> Result<(), CoreError> {
        for (i, change) in self.changes.iter().enumerate() {
            let target = Target::open(root, &change.path)?;
            let backup = dir.join(format!("backup/{i}"));
            if change.before.is_some() {
                // Move first and check the bytes we actually acquired. Copy
                // followed by replace loses races with an editor's rename.
                target.take(&backup)?;
                // The displaced bytes must be recoverable before the new
                // name can become durable or replace the only original.
                sync_directory(backup.parent().unwrap())?;
                if hash_file(&backup)? != change.before {
                    return Err(CoreError::Conflict(format!(
                        "changed during export: {}",
                        change.path
                    )));
                }
            }
            #[cfg(test)]
            interrupt("displaced", &change.path);
            if change.after.is_some() {
                target.publish(&normalized_project_path(&dir.join("new"), &change.path)?)?;
            }
            #[cfg(test)]
            interrupt("installed", &change.path);
            let path = normalized_project_path(root, &change.path)?;
            sync_directory(path.parent().unwrap())?;
            if hash_file(&path)? != change.after {
                return Err(CoreError::Conflict(format!(
                    "changed during installation: {}",
                    change.path
                )));
            }
        }
        sync_directory(&dir.join("backup"))?;
        Ok(())
    }

    fn verify_originals(&self, dir: &Path) -> Result<(), CoreError> {
        // An editor holding a descriptor from before the rename can still
        // write the displaced inode while we validate the installed tree.
        for (i, change) in self.changes.iter().enumerate() {
            if change.before.is_some()
                && hash_file(&dir.join(format!("backup/{i}")))? != change.before
            {
                return Err(CoreError::Conflict(format!(
                    "original changed during installation: {}",
                    change.path
                )));
            }
        }
        Ok(())
    }

    fn rollback(&self, root: &Path, dir: &Path) -> Result<(), CoreError> {
        let mut conflicts = Vec::new();
        for (i, change) in self.changes.iter().enumerate().rev() {
            if let Err(error) = change.restore(root, dir, i) {
                conflicts.push(format!("{} ({error})", change.path));
            }
        }
        if !conflicts.is_empty() {
            return Err(CoreError::Conflict(format!(
                "Rollback incomplete for {}. Recovery files retained in {}",
                conflicts.join(", "),
                dir.display()
            )));
        }
        Ok(())
    }
}

impl Change {
    fn restore(&self, root: &Path, dir: &Path, i: usize) -> Result<(), CoreError> {
        let backup = normalized_project_path(dir, &format!("backup/{i}"))?;
        let captured = hash_file(&backup)?;
        if self.before.is_some() && captured.is_none() {
            // An interrupted rename may also have lost its directory entry.
            // Only the original bytes prove there is nothing to roll back.
            if hash_path(root, &self.path)? == self.before {
                return Ok(());
            }
            return Err(CoreError::Conflict(
                "missing original and rollback copy".into(),
            ));
        }
        let current = hash_path(root, &self.path)?;
        if current == self.before && captured == self.before {
            return Ok(());
        }
        let target = Target::open(root, &self.path)?;
        if current.is_some() {
            if current != self.after {
                return Err(CoreError::Conflict("newer content preserved".into()));
            }
            // Do not remove a file created by somebody else, even if its
            // bytes happen to equal our pending or installed version.
            #[cfg(unix)]
            let installed = |path: &Path| -> Result<bool, CoreError> {
                use std::os::unix::fs::MetadataExt;
                let staged =
                    fs::symlink_metadata(normalized_project_path(&dir.join("new"), &self.path)?)?;
                let current = fs::symlink_metadata(path)?;
                Ok((current.dev(), current.ino()) == (staged.dev(), staged.ino()))
            };
            #[cfg(not(unix))]
            let installed = |_: &Path| -> Result<bool, CoreError> { Ok(true) };
            if !installed(&normalized_project_path(root, &self.path)?)? {
                return Err(CoreError::Conflict("newer file preserved".into()));
            }
            let displaced = dir.join(format!("rollback-{}", Uuid::new_v4()));
            target.take(&displaced)?;
            if !installed(&displaced)? || hash_file(&displaced)? != self.after {
                target.publish(&displaced)?;
                return Err(CoreError::Conflict("changed during rollback".into()));
            }
        }
        if captured.is_some() {
            target.publish(&backup)?;
        }
        sync_directory(normalized_project_path(root, &self.path)?.parent().unwrap())?;
        if hash_path(root, &self.path)? != self.before {
            return Err(CoreError::Conflict("original changed during export".into()));
        }
        Ok(())
    }
}

pub(crate) fn has_journal_table(db: &Connection) -> Result<bool, CoreError> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='checkpoint_install')",
        [],
        |row| row.get(0),
    )?)
}

pub(crate) fn recover(root: &Path, db: &Connection) -> Result<(), CoreError> {
    if !has_journal_table(db)? {
        return Ok(());
    }
    let raw: Option<String> = db
        .query_row(
            "SELECT journal FROM checkpoint_install WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let Some(raw) = raw else { return Ok(()) };
    let install: Install = serde_json::from_str(&raw)?;
    let dir = install.directory(root)?;
    if !dir.is_dir() || !normalized_project_path(&dir, "backup")?.is_dir() {
        return Err(CoreError::RecoveryFailed(format!(
            "Missing interrupted export data at {}",
            dir.display()
        )));
    }
    for change in &install.changes {
        let path = change.path.as_str();
        if !matches!(path, "project.json" | "checkpoint.json")
            && !["entities/", "plugins/", "assets/"]
                .iter()
                .any(|prefix| path.starts_with(prefix))
        {
            return Err(CoreError::RecoveryFailed(format!(
                "Invalid recovery target {path}"
            )));
        }
        normalized_project_path(root, path)?;
    }
    let rollback = install.rollback(root, &dir);
    let tx = db.unchecked_transaction()?;
    tx.execute("DELETE FROM checkpoint_install", [])?;
    let message = match &rollback {
        Ok(()) => "Interrupted export rolled back. Retry checkpoint.".to_owned(),
        Err(error) => error.to_string(),
    };
    tx.execute(
        "UPDATE runtime_meta SET export_error=?1 WHERE key='runtime'",
        [message],
    )?;
    tx.commit()?;
    if rollback.is_ok() {
        let _ = fs::remove_dir_all(dir);
    }
    Ok(())
}

impl SyncExporter {
    pub(crate) fn commit_logged(
        self,
        db: &Path,
        verify: impl FnOnce() -> Result<(), CoreError>,
        finish: impl FnOnce() -> Result<(), CoreError>,
    ) -> Result<Vec<String>, CoreError> {
        self.install(Some(db), verify, finish)
    }

    pub(super) fn install(
        mut self,
        db: Option<&Path>,
        verify: impl FnOnce() -> Result<(), CoreError>,
        finish: impl FnOnce() -> Result<(), CoreError>,
    ) -> Result<Vec<String>, CoreError> {
        let mut changes = Vec::new();
        for r in self.replacements.values() {
            if hash_path(&self.root, &r.target)? != r.expected_old_hash {
                return Err(CoreError::Conflict(format!(
                    "portable baseline changed for {}",
                    r.target
                )));
            }
            if let Some(path) = &r.staged {
                if hash_file(path)? != r.new_hash {
                    return Err(CoreError::Conflict(format!(
                        "staged bytes changed for {}",
                        r.target
                    )));
                }
            }
            changes.push(Change {
                path: r.target.clone(),
                before: r.expected_old_hash.clone(),
                after: r.new_hash.clone(),
            });
        }
        changes.sort_by_key(|r| r.path == crate::storage::CHECKPOINT_MANIFEST_FILE);
        let install = Install {
            id: self.id,
            changes,
        };
        if install.changes.is_empty() {
            verify()?;
            finish()?;
            return Ok(Vec::new());
        }
        fs::create_dir(self.directory.join("backup"))?;
        // Both publication and rollback need exclusive creation. Reject an
        // unsupported volume before moving even the first original.
        // Retain the mapping of numeric backup names to paths if recovery
        // needs manual attention. Only SQLite authorizes replay.
        let journal = serde_json::to_string(&install)?;
        let index = self.directory.join("changes.json");
        let mut file = File::create_new(&index)?;
        file.write_all(journal.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::hard_link(&index, self.directory.join("link-test")).map_err(|source| {
            CoreError::Io {
                operation: "checkpoint requires local hard-link support",
                source,
            }
        })?;
        // Persist the journal's filesystem dependencies before authorizing
        // replay in SQLite. A synced file does not sync its directory entry.
        sync_directory(&self.directory)?;
        sync_directory(self.directory.parent().unwrap())?;
        if let Some(db) = db {
            Install::prepare(
                &Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?,
                &journal,
            )?;
        }
        self.keep_backups = true;
        let result = install
            .apply(&self.root, &self.directory)
            .and_then(|()| verify())
            .and_then(|()| install.verify_originals(&self.directory))
            .and_then(|()| finish());
        if let Err(error) = result {
            let restored = install.rollback(&self.root, &self.directory);
            if let Some(db) = db {
                Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?
                    .execute("DELETE FROM checkpoint_install", [])?;
            }
            if let Err(rollback) = restored {
                return Err(CoreError::Conflict(format!("{error}. {rollback}")));
            }
            self.keep_backups = false;
            return Err(error);
        }
        #[cfg(test)]
        interrupt("acknowledged", crate::storage::CHECKPOINT_MANIFEST_FILE);
        self.keep_backups = false;
        Ok(install.changes.into_iter().map(|r| r.path).collect())
    }
}

#[cfg(test)]
fn interrupt(point: &str, path: &str) {
    if std::env::var("DAENA_TEST_INTERRUPT").ok().as_deref() == Some(&format!("{point}:{path}")) {
        std::process::exit(73);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("daena-install-{}", Uuid::new_v4()));
        fs::create_dir_all(dir.join("assets")).unwrap();
        dir
    }

    #[test]
    fn concurrent_install_detects_open_handle_writes() {
        let root = fixture();
        let path = root.join("assets/old");
        fs::write(&path, b"before").unwrap();
        let mut writer = OpenOptions::new().write(true).open(&path).unwrap();
        let mut batch = SyncExporter::begin(&root, &Uuid::new_v4().to_string()).unwrap();
        batch.stage_bytes("assets/old", b"installed").unwrap();
        let result = batch.install(
            None,
            || {
                writer.write_all(b"edited")?;
                writer.sync_all()?;
                Ok(())
            },
            || panic!("changed original acknowledged"),
        );
        assert!(result.is_err());
        assert_eq!(fs::read(path).unwrap(), b"edited");
        drop(writer);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_install_cannot_clobber_an_arriving_file() {
        let root = fixture();
        let target = Target::open(&root, "assets/new").unwrap();
        fs::write(root.join("staged"), b"wanted").unwrap();
        fs::write(root.join("assets/new"), b"racing edit").unwrap();
        assert_eq!(
            target.publish(&root.join("staged")).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(root.join("assets/new")).unwrap(), b"racing edit");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn concurrent_install_does_not_follow_a_swapped_directory() {
        let root = fixture();
        let outside = fixture();
        fs::write(outside.join("original"), b"external").unwrap();
        fs::write(root.join("assets/original"), b"local").unwrap();
        let target = Target::open(&root, "assets/original").unwrap();
        fs::rename(root.join("assets"), root.join("renamed")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("assets")).unwrap();
        target.take(&root.join("captured")).unwrap();
        target.publish(&root.join("captured")).unwrap();
        assert_eq!(fs::read(root.join("captured")).unwrap(), b"local");
        assert_eq!(fs::read(outside.join("original")).unwrap(), b"external");
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
}
