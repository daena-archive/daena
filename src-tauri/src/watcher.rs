// Portable filesystem events are hints. The recorded checkpoint decides whether they are external.
use super::*;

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
    let (event_sender, event_receiver) = mpsc::channel();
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
                    let _ =
                        event_sender.send(vec![daena_core::CHECKPOINT_MANIFEST_FILE.to_owned()]);
                    return;
                }
            };
            let paths = event
                .paths
                .into_iter()
                .filter_map(|path| {
                    watched_portable_path(std::path::Path::new(&callback_root), &path)
                })
                .collect::<BTreeSet<_>>();
            if !paths.is_empty() {
                let _ = event_sender.send(paths.into_iter().collect::<Vec<_>>());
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
        let mut pending = BTreeSet::from([daena_core::CHECKPOINT_MANIFEST_FILE.to_string()]);
        loop {
            match event_receiver.recv_timeout(Duration::from_millis(350)) {
                Ok(batch) => pending.extend(batch),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            while let Ok(batch) = event_receiver.try_recv() {
                pending.extend(batch);
            }
            if !matches!(receiver.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            if pending.is_empty() {
                continue;
            }
            let Ok(Some(info)) = current_info(&watched_core) else {
                continue;
            };
            if info.root != watched_root {
                return;
            }
            let Some(paths) = check_pending_paths(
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

pub(super) fn check_pending_paths(
    root: &std::path::Path,
    pending: &mut BTreeSet<String>,
    export_pending: bool,
) -> Option<BTreeSet<String>> {
    if pending.is_empty() || export_pending {
        return None;
    }
    let current = portable_checkpoint_is_current(root);
    let paths = std::mem::take(pending);
    (!current).then_some(paths)
}

pub(super) fn portable_checkpoint_is_current(root: &std::path::Path) -> bool {
    ProjectStore::open_read_only(root).is_ok_and(|store| store.portable_matches_runtime())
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
