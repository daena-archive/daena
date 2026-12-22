//! Device-local backup decisions and delivery records. The shell chooses
//! the app data directory. Nothing in the portable project grants consent.
use super::*;
use git_destination::AdvertisedBranch;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

// Never hold this lock across network access. A user can turn off uploads
// or commit again while a worker is waiting for Git.
static STATE: Mutex<()> = Mutex::new(());
const CHANGED: &str = "Automatic backup turned off because the project, repository, branch, destination or history changed. Review the latest snapshot and destination before enabling it again.";
const STOPPED: &str = "Automatic backup stopped. A transfer already sent may have arrived. Back up now checks the branch before sending again.";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Receipt {
    remote: GitRemote,
    branch: String,
    hash: String,
    confirmed_at: u64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Grant {
    id: String,
    target: GitDestination,
    pending: Vec<String>,
    attempts: u32,
    retry_at: Option<u64>,
    error: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitBackupStatus {
    identity: String,
    receipts: Vec<Receipt>,
    automatic: Option<Grant>,
    notice: Option<String>,
}

impl GitBackupStatus {
    fn confirmed(&self, target: &GitDestination) -> Option<&str> {
        self.receipts
            .iter()
            .find(|r| r.remote == target.remote && r.branch == target.branch)
            .map(|r| r.hash.as_str())
    }

    fn record(&mut self, target: &GitDestination, hash: &str) {
        self.receipts
            .retain(|r| r.remote != target.remote || r.branch != target.branch);
        self.receipts.push(Receipt {
            remote: target.remote.clone(),
            branch: target.branch.clone(),
            hash: hash.into(),
            confirmed_at: now(),
        });
        self.notice = None;
        if let Some(grant) = self.automatic.as_mut() {
            if grant.target.remote == target.remote
                && grant.target.branch == target.branch
                && grant.target.head == target.head
            {
                grant.pending.clear();
                grant.error = None;
                grant.attempts = 0;
                grant.retry_at = None;
            }
        }
    }

    fn revoke(&mut self, message: &str) {
        self.automatic = None;
        self.notice = Some(message.into());
    }
}

pub(super) struct BackupQueue {
    file: DeviceFile,
    tree: String,
}

struct DeviceFile {
    path: PathBuf,
    data: GitBackupStatus,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl DeviceFile {
    fn save(&self) -> Result<(), CoreError> {
        let dir = self.path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(temp.as_file_mut(), &self.data)?;
        temp.as_file().sync_all()?;
        temp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

impl ProjectStore {
    fn backup_identity(&self) -> Result<String, CoreError> {
        let root = self.project_root()?;
        let repo = fs::symlink_metadata(root.join(".git"))?;
        let mut digest = Sha256::new();
        digest.update(self.database_epoch());
        digest.update(root.as_os_str().as_encoded_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            digest.update(repo.dev().to_le_bytes());
            digest.update(repo.ino().to_le_bytes());
        }
        if let Ok(created) = repo.created() {
            digest.update(
                created
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
                    .to_le_bytes(),
            );
        }
        Ok(format!("{:x}", digest.finalize()))
    }

    fn backup_file(&self, dir: &Path, validate: bool) -> Result<DeviceFile, CoreError> {
        let _guard = STATE
            .lock()
            .map_err(|_| CoreError::Conflict("Backup settings unavailable.".into()))?;
        let key = Sha256::digest(self.project_root()?.as_os_str().as_encoded_bytes());
        let path = dir.join(format!("{key:x}.json"));
        let data = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => GitBackupStatus::default(),
            Err(e) => return Err(e.into()),
        };
        let mut file = DeviceFile { path, data, _guard };
        if !file.data.identity.is_empty()
            && self.backup_identity().ok().as_ref() != Some(&file.data.identity)
        {
            file.data = GitBackupStatus::default();
            file.data.notice = Some(CHANGED.into());
            file.save()?;
        } else if validate
            && file
                .data
                .automatic
                .as_ref()
                .is_some_and(|g| self.verify_destination(&g.target, false).is_err())
        {
            file.data.revoke(CHANGED);
            file.save()?;
        }
        Ok(file)
    }

    pub fn git_backup_status(&self, dir: &Path) -> Result<GitBackupStatus, CoreError> {
        Ok(self.backup_file(dir, true)?.data)
    }

    pub fn git_set_automatic_backup(
        &self,
        dir: &Path,
        target: Option<GitDestination>,
    ) -> Result<GitBackupStatus, CoreError> {
        let mut file = self.backup_file(dir, true)?;
        if let Some(target) = target {
            self.verify_destination(&target, false)?;
            if file.data.automatic.is_some() {
                return Err(CoreError::Conflict(
                    "Turn off the existing automatic backup first.".into(),
                ));
            }
            if file.data.confirmed(&target) != target.head.as_deref() {
                return Err(CoreError::Conflict(
                    "Use Back up now to review and confirm the current history first.".into(),
                ));
            }
            file.data.identity = self.backup_identity()?;
            file.data.notice = None;
            file.data.automatic = Some(Grant {
                id: Uuid::new_v4().to_string(),
                target,
                pending: vec![],
                attempts: 0,
                retry_at: None,
                error: None,
            });
        } else {
            let pending = file
                .data
                .automatic
                .as_ref()
                .is_some_and(|g| !g.pending.is_empty());
            file.data.automatic = None;
            file.data.notice = pending.then(|| STOPPED.into());
        }
        file.save()?;
        Ok(file.data)
    }

    pub fn git_backup_manual(
        &self,
        dir: &Path,
        target: &GitDestination,
        job: &SnapshotRead<'_>,
    ) -> Result<String, CoreError> {
        let identity = self.backup_identity()?;
        let result = self.git_backup_now(target, job);
        let mut file = self.backup_file(dir, true)?;
        self.verify_destination(target, false)?;
        if identity != self.backup_identity()? {
            return Err(CoreError::Conflict(CHANGED.into()));
        }
        file.data.identity = identity;
        match &result {
            Ok(hash) => file.data.record(target, hash),
            Err(error) => {
                file.data.notice = Some(format!(
                    "Backup to {} unconfirmed. {error}",
                    target.remote.name
                ))
            }
        }
        file.save()?;
        result
    }

    // Only a reviewed ordinary snapshot can advance the approved chain.
    // A merge, external commit or hook that substituted a different tree
    // requires a manual review even when every path looks portable.
    pub(super) fn prepare_backup_queue(&self, dir: &Path) -> Option<BackupQueue> {
        // Keep local state readers from mistaking the gap between commit and
        // queue registration for an external history change.
        let file = self.backup_file(dir, true).ok()?;
        file.data.automatic.as_ref()?;
        let result = self.run_git(&["write-tree"]).ok()?;
        result.status.success().then(|| BackupQueue {
            file,
            tree: String::from_utf8_lossy(&result.stdout).trim().to_owned(),
        })
    }

    pub(super) fn queue_backup(&self, queue: BackupQueue) -> Result<(), CoreError> {
        let BackupQueue { mut file, tree } = queue;
        let Some(grant) = file.data.automatic.as_mut() else {
            return Ok(());
        };
        let log = self.run_git(&[
            "--no-replace-objects",
            "log",
            "-1",
            "--format=%H %T %P",
            "HEAD",
            "--",
        ])?;
        let output = String::from_utf8_lossy(&log.stdout);
        let mut fields = output.split_whitespace();
        let head = fields.next().unwrap_or_default();
        let trusted = log.status.success()
            && fields.next() == Some(tree.as_str())
            && fields.next() == grant.target.head.as_deref()
            && fields.next().is_none();
        grant.target.head = Some(head.to_owned());
        if !trusted || self.verify_destination(&grant.target, false).is_err() {
            file.data.revoke(CHANGED);
        } else {
            grant.pending.push(head.into());
            // A complete follow-up can repair an incomplete selection. Other
            // permanent failures require explicit intervention.
            if grant.error.is_none()
                || grant.retry_at.is_some()
                || grant
                    .error
                    .as_deref()
                    .is_some_and(|e| e.starts_with(git_backup::INCOMPLETE))
            {
                grant.retry_at = Some(now());
                grant.error = None;
            }
        }
        file.save()
    }

    pub fn git_run_pending_backup(
        &self,
        dir: &Path,
        job: &SnapshotRead<'_>,
    ) -> Result<GitBackupStatus, CoreError> {
        let state = self.git_backup_status(dir)?;
        let Some(grant) = &state.automatic else {
            return Ok(state);
        };
        if grant.pending.is_empty() || grant.retry_at.is_none_or(|due| due > now()) {
            return Ok(state);
        }
        let target = &grant.target;
        let previous = state.confirmed(target);
        let result = self.backup_with_guard(target, job, |advertised| {
            let active = self.git_backup_status(dir)?.automatic;
            if !active.is_some_and(|g| g.id == grant.id && g.target.head == target.head) {
                return Err(CoreError::Conflict(STOPPED.into()));
            }
            if let Some(branch) = advertised {
                let expected = match branch {
                    AdvertisedBranch::Empty => previous.is_none(),
                    AdvertisedBranch::Absent => false,
                    AdvertisedBranch::Tip(hash) => {
                        previous == Some(hash.as_str()) || grant.pending.contains(hash)
                    }
                };
                if !expected {
                    return Err(CoreError::Conflict(
                        "The remote branch changed. Review its history before retrying manually."
                            .into(),
                    ));
                }
            }
            Ok(())
        });
        let mut file = self.backup_file(dir, true)?;
        if let Some(active) = file.data.automatic.as_mut() {
            if active.id != grant.id
                || active.target.head != target.head
                || job.cancelled.load(std::sync::atomic::Ordering::Relaxed)
            {
                return Ok(file.data);
            }
            match result {
                Ok(hash) => file.data.record(target, &hash),
                Err(error) => {
                    let message = error.to_string();
                    let transient = git_destination::retryable(&error);
                    active.retry_at = transient
                        .then(|| now() + (15_000u64 << active.attempts.min(6)).min(900_000));
                    active.attempts = active.attempts.saturating_add(1);
                    active.error = Some(message);
                }
            }
            file.save()?;
        }
        Ok(file.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::{backup_fixture, reviewed_destination};
    use std::sync::atomic::AtomicBool;

    fn target(store: &ProjectStore) -> GitDestination {
        reviewed_destination(store, "backup", false)
    }

    fn snapshot(store: &ProjectStore, dir: &Path, name: &str) -> String {
        store
            .create_entity(CreateEntity {
                name: name.into(),
                entity_type: None,
            })
            .unwrap();
        let preview = store.git_preflight().unwrap();
        store
            .git_commit_with_backup(name.into(), None, Some(&preview.review_token), Some(dir))
            .unwrap();
        target(store).head.unwrap()
    }

    fn run(store: &ProjectStore, dir: &Path) -> GitBackupStatus {
        let job = SnapshotRead {
            cache: &dir.join("scratch"),
            scopes: &crate::RecordScopes::default(),
            cancelled: &AtomicBool::new(false),
        };
        store.git_run_pending_backup(dir, &job).unwrap()
    }

    fn enable(store: &ProjectStore, dir: &Path) {
        store
            .git_set_automatic_backup(dir, Some(target(store)))
            .unwrap();
    }

    fn git(store: &ProjectStore, args: &[&str]) {
        let output = store.run_git(args).unwrap();
        assert!(
            output.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn git_backup_grant_survives_restart_and_reconciles_multiple_offline_snapshots() {
        let root = tempfile::tempdir().unwrap();
        let store = backup_fixture(root.path());
        let dir = &root.path().join("device");
        let remote = &root.path().join("backup.git");
        let offline = &root.path().join("offline");
        assert!(run(&store, dir).automatic.is_none());
        enable(&store, dir);
        assert!(run(&store, dir).automatic.unwrap().pending.is_empty());
        let first = snapshot(&store, dir, "One");
        fs::rename(remote, offline).unwrap();
        let failed = run(&store, dir).automatic.unwrap();
        assert_eq!(failed.pending, std::slice::from_ref(&first));
        assert_eq!(failed.attempts, 1);
        assert!(failed.retry_at.unwrap() > now());
        assert_eq!(run(&store, dir).automatic.unwrap().attempts, 1);
        let second = snapshot(&store, dir, "Two");
        drop(store);
        fs::rename(offline, remote).unwrap();
        let store = ProjectStore::open_directory(root.path().join("local")).unwrap();
        assert_eq!(
            store
                .git_backup_status(dir)
                .unwrap()
                .automatic
                .unwrap()
                .pending,
            [first.clone(), second.clone()]
        );
        let success = run(&store, dir);
        assert_eq!(success.confirmed(&target(&store)), Some(second.as_str()));
        assert!(success.automatic.unwrap().pending.is_empty());
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::SameTip
        );
        assert!(run(&store, &root.path().join("other-device"))
            .receipts
            .is_empty());
        // A remote rewind to a known ancestor must still pause automation.
        let branch = format!("refs/heads/{}", target(&store).branch);
        git(
            &store,
            &[
                "-C",
                remote.to_str().unwrap(),
                "update-ref",
                &branch,
                &first,
                &second,
            ],
        );
        snapshot(&store, dir, "Third");
        let paused = run(&store, dir).automatic.unwrap();
        assert!(paused.error.unwrap().contains("remote branch changed"));
        assert!(paused.retry_at.is_none());
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::BehindLocal
        );
    }

    #[test]
    fn git_backup_manual_confirmation_is_not_consent_and_offline_opt_out_is_durable() {
        let root = tempfile::tempdir().unwrap();
        let store = backup_fixture(root.path());
        let dir = &root.path().join("device");
        let first = snapshot(&store, dir, "Existing");
        assert!(store
            .git_set_automatic_backup(dir, Some(target(&store)))
            .is_err());
        let job = SnapshotRead {
            cache: &dir.join("scratch"),
            scopes: &crate::RecordScopes::default(),
            cancelled: &AtomicBool::new(false),
        };
        store.git_backup_manual(dir, &target(&store), &job).unwrap();
        assert!(run(&store, dir).automatic.is_none());
        enable(&store, dir);
        let remote = &root.path().join("backup.git");
        let offline = &root.path().join("offline");
        fs::rename(remote, offline).unwrap();
        snapshot(&store, dir, "Waiting");
        assert!(run(&store, dir).automatic.unwrap().retry_at.is_some());
        store.git_set_automatic_backup(dir, None).unwrap();
        drop(store);
        fs::rename(offline, remote).unwrap();
        let store = ProjectStore::open_directory(root.path().join("local")).unwrap();
        let status = run(&store, dir);
        assert!(status.automatic.is_none());
        assert_eq!(status.confirmed(&target(&store)), Some(first.as_str()));
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::BehindLocal
        );
    }

    #[test]
    fn git_backup_rejects_external_history_and_changed_targets_before_dispatch() {
        for change in ["url", "branch", "external", "repository"] {
            let root = tempfile::tempdir().unwrap();
            let store = backup_fixture(root.path());
            let dir = &root.path().join("device");
            enable(&store, dir);
            snapshot(&store, dir, "Pending");
            match change {
                "url" => {
                    store
                        .git_remote_set_url(
                            "backup",
                            root.path().join("different").to_str().unwrap(),
                        )
                        .unwrap();
                }
                "branch" => git(&store, &["switch", "-c", "elsewhere"]),
                "external" => {
                    git(&store, &["commit", "--allow-empty", "-qm", "Outside Daena"]);
                    snapshot(&store, dir, "Later");
                }
                _ => {
                    let old = root.path().join("old");
                    fs::rename(root.path().join("local/.git"), &old).unwrap();
                    store.git_init().unwrap();
                }
            }
            let state = run(&store, dir);
            assert!(state.automatic.is_none(), "{change}");
            assert!(state.notice.is_some());
            assert!(store
                .run_git(&[
                    "ls-remote",
                    "--refs",
                    root.path().join("backup.git").to_str().unwrap()
                ])
                .unwrap()
                .stdout
                .is_empty());
        }
    }

    #[cfg(unix)]
    fn hook(root: &Path, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = root.join("backup.git/hooks").join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn git_backup_pauses_rejections_and_never_stores_server_output() {
        for (message, expected) in [
            ("Authentication failed", "authenticate"),
            ("quota exceeded", "storage"),
            ("not allowed", "rejected"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let store = backup_fixture(root.path());
            let dir = &root.path().join("device");
            enable(&store, dir);
            hook(
                root.path(),
                "pre-receive",
                &format!("echo '{message} test-secret' >&2\nexit 1"),
            );
            snapshot(&store, dir, "Saved locally");
            let state = run(&store, dir);
            assert!(!serde_json::to_string(&state)
                .unwrap()
                .contains("test-secret"));
            let grant = state.automatic.unwrap();
            assert!(grant.retry_at.is_none());
            assert!(grant.error.unwrap().contains(expected));
            hook(root.path(), "pre-receive", "exit 0");
            snapshot(&store, dir, "Another");
            assert_eq!(run(&store, dir).automatic.unwrap().attempts, 1);
            assert_eq!(
                store.git_check_destination(&target(&store)).unwrap(),
                GitDestinationState::Empty
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn git_backup_opt_out_while_server_accepts_discards_late_confirmation() {
        let root = tempfile::tempdir().unwrap();
        let store = backup_fixture(root.path());
        let dir = &root.path().join("device");
        enable(&store, dir);
        snapshot(&store, dir, "Pending");
        hook(
            root.path(),
            "post-receive",
            r#"touch accepted
for i in 1 2 3 4 5 6 7 8 9 10; do
  test -e release && exit 0
  sleep 1
done"#,
        );
        let remote = root.path().join("backup.git");
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let reader = ProjectStore::open_read_only(root.path().join("local")).unwrap();
                run(&reader, dir)
            });
            let start = std::time::Instant::now();
            while !remote.join("accepted").exists() {
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(25));
            }
            store.git_set_automatic_backup(dir, None).unwrap();
            fs::write(remote.join("release"), "").unwrap();
            let state = worker.join().unwrap();
            assert!(state.automatic.is_none());
            assert!(state.receipts.is_empty());
            assert_eq!(state.notice.as_deref(), Some(STOPPED));
        });
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::SameTip
        );
    }

    #[test]
    fn git_backup_incomplete_selection_waits_for_a_complete_follow_up() {
        let root = tempfile::tempdir().unwrap();
        let store = backup_fixture(root.path());
        let dir = &root.path().join("device");
        enable(&store, dir);
        let map = store
            .import_image_map(
                "Bay".into(),
                crate::maps::encode_transparent_png(12, 8).unwrap(),
                "image/png".into(),
                "bay.png".into(),
                None,
            )
            .unwrap();
        let preview = store.git_preflight().unwrap();
        let paths = preview
            .staging_paths
            .into_iter()
            .filter(|path| *path != map.preview.path)
            .collect();
        store
            .git_commit_with_backup(
                "Incomplete".into(),
                Some(paths),
                Some(&preview.review_token),
                Some(dir),
            )
            .unwrap();
        let waiting = run(&store, dir).automatic.unwrap();
        assert!(waiting.retry_at.is_none());
        assert!(waiting.error.unwrap().contains("bay.png"));
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::Empty
        );
        let complete = snapshot(&store, dir, "Include all files");
        let state = run(&store, dir);
        assert_eq!(state.confirmed(&target(&store)), Some(complete.as_str()));
        assert!(state.automatic.unwrap().pending.is_empty());
    }

    #[test]
    fn git_backup_checks_large_blobs_even_when_deleted() {
        let root = tempfile::tempdir().unwrap();
        let store = backup_fixture(root.path());
        let dir = &root.path().join("device");
        enable(&store, dir);
        let path = "assets/files/large.bin";
        let file = root.path().join("local").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::File::create(&file)
            .unwrap()
            .set_len(100 * 1024 * 1024 + 1)
            .unwrap();
        git(&store, &["add", path]);
        git(&store, &["commit", "-qm", "Large"]);
        git(&store, &["rm", path]);
        git(&store, &["commit", "-qm", "Removed"]);
        let job = SnapshotRead {
            cache: &dir.join("scratch"),
            scopes: &crate::RecordScopes::default(),
            cancelled: &AtomicBool::new(false),
        };
        assert!(store
            .git_backup_now(&target(&store), &job)
            .unwrap_err()
            .to_string()
            .contains("100 MiB"));
        assert_eq!(
            store.git_check_destination(&target(&store)).unwrap(),
            GitDestinationState::Empty
        );
    }
}
