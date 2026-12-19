// Portable filesystem events are hints. The recorded checkpoint decides whether they are external.
use super::*;
use daena_core::{CheckpointWatch, CHECKPOINT_MANIFEST_FILE};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_BATCHES: usize = 32;
const MAX_PATHS: usize = 256;

#[derive(Default)]
pub(super) struct PendingChanges {
    pub(super) paths: BTreeSet<String>,
    pub(super) rescan: bool,
    watch: CheckpointWatch,
}

impl PendingChanges {
    pub(super) fn extend(&mut self, paths: BTreeSet<String>) {
        if !self.rescan {
            self.paths.extend(paths);
        }
        if self.paths.len() > MAX_PATHS {
            self.require_rescan();
        }
    }

    fn require_rescan(&mut self) {
        self.rescan = true;
        self.paths = BTreeSet::from([CHECKPOINT_MANIFEST_FILE.to_owned()]);
    }
}

#[derive(Default)]
pub(super) struct ProjectWatcher {
    pub(super) stop: Option<mpsc::Sender<()>>,
    pub(super) filesystem: Option<RecommendedWatcher>,
}

pub(super) type SharedProjectWatcher = Arc<Mutex<ProjectWatcher>>;

pub(super) fn stop_project_watcher(watcher: &SharedProjectWatcher) -> Result<(), String> {
    let stop = {
        let mut watcher = watcher
            .lock()
            .map_err(|_| "project watcher lock poisoned".to_string())?;
        let stop = watcher.stop.take();
        watcher.filesystem.take();
        stop
    };
    if let Some(stop) = stop {
        let _ = stop.send(());
    }
    Ok(())
}

pub(super) fn start_project_watcher(
    app: &tauri::AppHandle,
    state: &SharedCore,
    watcher: &SharedProjectWatcher,
) -> Result<(), String> {
    stop_project_watcher(watcher)?;
    current_session(state)?
        .core
        .lock()
        .map_err(|_| "core lock poisoned".to_string())?
        .info()
        .ok_or_else(|| "project is not open".to_string())?;
    let (stop, receiver) = mpsc::channel();
    let (event_sender, event_receiver) = mpsc::sync_channel(MAX_BATCHES);
    let overflow = Arc::new(AtomicBool::new(false));
    let rescan = overflow.clone();
    let root = current_info(state)?
        .ok_or_else(|| "project is not open".to_string())?
        .root;
    let watched_root = root.clone();
    let callback_root = watched_root.clone();
    let mut filesystem = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| {
            let event = match event {
                Ok(event) if !event.need_rescan() => event,
                _ => {
                    rescan.store(true, Ordering::Release);
                    return;
                }
            };
            let paths = event
                .paths
                .into_iter()
                .filter_map(|path| {
                    watched_portable_path(std::path::Path::new(&callback_root), &path)
                })
                .take(MAX_PATHS + 1)
                .collect::<Vec<_>>();
            if paths.len() > MAX_PATHS
                || (!paths.is_empty()
                    && event_sender.try_send(paths.into_iter().collect()).is_err())
            {
                rescan.store(true, Ordering::Release);
            }
        },
        notify::Config::default(),
    )
    .map_err(|error| format!("start filesystem watcher: {error}"))?;
    filesystem
        .watch(std::path::Path::new(&root), RecursiveMode::Recursive)
        .map_err(|error| format!("watch project root: {error}"))?;
    watcher
        .lock()
        .map_err(|_| "project watcher lock poisoned".to_string())?
        .stop = Some(stop);
    watcher
        .lock()
        .map_err(|_| "project watcher lock poisoned".to_string())?
        .filesystem = Some(filesystem);
    let app = app.clone();
    let watched_core = state.clone();
    thread::spawn(move || {
        // Check once after subscribing to cover the gap between startup
        // export and watch registration. Keep events across pending exports.
        let mut pending = PendingChanges::default();
        let mut confirmation = None;
        pending.paths.insert(CHECKPOINT_MANIFEST_FILE.to_owned());
        loop {
            match event_receiver.recv_timeout(Duration::from_millis(350)) {
                Ok(batch) => pending.extend(batch),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            for batch in event_receiver.try_iter().take(MAX_BATCHES) {
                pending.extend(batch);
            }
            if overflow.swap(false, Ordering::AcqRel) {
                pending.require_rescan();
            }
            if !matches!(receiver.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            if pending.paths.is_empty() {
                continue;
            }
            let Ok(Some(info)) = current_info(&watched_core) else {
                continue;
            };
            if info.root != watched_root {
                return;
            }
            let Some(paths) = settled_external_change(
                &mut confirmation,
                std::time::Instant::now(),
                std::path::Path::new(&watched_root),
                &mut pending,
                info.sync.state == "pending",
            ) else {
                continue;
            };
            if !matches!(receiver.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            let _ = app.emit("project-portable-files-changed", (&watched_root, paths));
        }
    });
    Ok(())
}

/// A notification can arrive between replacing portable files and publishing
/// their inventory. Confirm a suspected external edit against the complete
/// acknowledged checkpoint on a later worker pass, including failed opens.
pub(super) fn settled_external_change(
    confirmation: &mut Option<std::time::Instant>,
    now: std::time::Instant,
    root: &std::path::Path,
    pending: &mut PendingChanges,
    export_pending: bool,
) -> Option<BTreeSet<String>> {
    if export_pending {
        *confirmation = None;
        return None;
    }
    if confirmation.is_some_and(|deadline| now < deadline) {
        return None;
    }
    let confirming = confirmation.take().is_some();
    if confirming {
        pending.rescan = true;
    }
    let paths = check_pending_paths(root, pending, false)?;
    if confirming {
        return Some(paths);
    }
    pending.extend(paths);
    *confirmation = Some(now + Duration::from_millis(350));
    None
}

pub(super) fn check_pending_paths(
    root: &std::path::Path,
    pending: &mut PendingChanges,
    export_pending: bool,
) -> Option<BTreeSet<String>> {
    if pending.paths.is_empty() || export_pending {
        return None;
    }
    // The session's status predates this read. A save can start (and even
    // finish publishing) while we compare the directory with its inventory.
    let Ok(store) = ProjectStore::open_read_only(root) else {
        pending.rescan = false;
        return Some(std::mem::take(&mut pending.paths));
    };
    let generation = store.content_generation().ok();
    let publishing = || {
        store
            .sync_summary()
            .is_ok_and(|sync| sync.state == "pending")
    };
    if publishing() {
        return None;
    }
    let current = if pending.rescan {
        pending.watch = CheckpointWatch::default();
        store.portable_matches_runtime()
    } else {
        pending.watch.verify(&store, &pending.paths).is_ok()
    };
    if publishing() || generation != store.content_generation().ok() {
        pending.require_rescan();
        return None;
    }
    pending.rescan = false;
    let paths = std::mem::take(&mut pending.paths);
    (!current).then_some(paths)
}

pub(super) fn watched_portable_path(
    root: &std::path::Path,
    path: &std::path::Path,
) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut components = relative.components();
    let first = components.next()?.as_os_str().to_str()?;
    if matches!(first, ".daena" | ".git")
        || relative
            .components()
            .any(|component| matches!(component.as_os_str().to_str(), Some(".daena" | ".git")))
    {
        return None;
    }
    let filename = relative.file_name()?.to_str()?;
    if filename == ".DS_Store"
        || filename.starts_with(".~")
        || filename.ends_with('~')
        || filename.ends_with(".swp")
        || filename.ends_with(".tmp")
    {
        return None;
    }
    if !matches!(
        first,
        "project.json" | "checkpoint.json" | "entities" | "plugins" | "assets"
    ) {
        return None;
    }
    Some(relative.to_string_lossy().replace('\\', "/"))
}
