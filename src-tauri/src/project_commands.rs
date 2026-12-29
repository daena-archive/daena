// Project, Git, and map-location Tauri commands.
use super::*;

#[tauri::command]
pub(super) async fn project_info(
    state: tauri::State<'_, SharedCore>,
) -> Result<Option<ProjectInfo>, String> {
    with_read_project(state, |project| Ok(project.info())).await
}

#[tauri::command]
pub(super) async fn project_ai_prompts_get(
    state: tauri::State<'_, SharedCore>,
) -> Result<serde_json::Value, String> {
    with_read_project(state, |project| project.ai_prompt_overlay()).await
}

#[tauri::command]
pub(super) async fn project_ai_prompts_set(
    state: tauri::State<'_, SharedCore>,
    overlay: serde_json::Value,
) -> Result<serde_json::Value, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .set_ai_prompt_overlay(overlay)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_set_theme_pack(
    state: tauri::State<'_, SharedCore>,
    theme_pack: daena_core::ProjectThemePack,
) -> Result<ProjectInfo, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.set_theme_pack(theme_pack)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_set_ai_enabled(
    state: tauri::State<'_, SharedCore>,
    enabled: bool,
    ai_runtime: tauri::State<'_, ai::SharedAiRuntime>,
) -> Result<ProjectInfo, String> {
    let runtime = ai_runtime.inner().clone();
    with_core(state, move |core| {
        let info = core.project(trusted_shell())?.set_ai_enabled(enabled)?;
        if !enabled {
            ai::cancel_project_work(&runtime);
        }
        Ok(info)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_review_checkpoint(
    state: tauri::State<'_, SharedCore>,
) -> Result<daena_core::CheckpointReview, String> {
    with_core(state, |core| {
        core.project(trusted_shell())?.review_checkpoint()
    })
    .await
}

#[tauri::command]
pub(super) async fn project_resolve_checkpoint(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    jobs: tauri::State<'_, SharedPhysicalJobs>,
    ai_runtime: tauri::State<'_, ai::SharedAiRuntime>,
    token: String,
    choice: daena_core::CheckpointChoice,
) -> Result<(String, Option<String>), String> {
    let shared = state.inner().clone();
    let external = matches!(choice, daena_core::CheckpointChoice::External);
    if external {
        cancel_physical_jobs(jobs.inner())?;
        cancel_external_import_jobs()?;
    }
    let session = current_session(&shared)?;
    let path = with_core(state, move |core| {
        session
            .read_pool
            .lock()
            .map_err(|_| CoreError::Conflict("read connection pool poisoned".into()))?
            .clear();
        core.project_mut(trusted_shell())?
            .resolve_checkpoint(&token, choice)
    })
    .await?;
    // A failed module refresh after a successful swap must not leave
    // the shell editing the previous epoch.
    let mut warning = None;
    if external {
        warning = begin_current_physical_session(jobs.inner(), &shared).err();
        if let Err(error) =
            sync_project_usage_and_wait(shared.clone(), plugins.inner().clone()).await
        {
            warning = Some(error);
        }
        schedule_ai_index_refresh(&shared, ai_runtime.inner());
    }
    Ok((path, warning))
}

#[tauri::command]
pub(super) async fn project_recover_portable_copy(
    plugins: tauri::State<'_, SharedPluginHost>,
    path: String,
) -> Result<String, String> {
    let records = {
        let host = plugins
            .lock()
            .map_err(|_| "plugin host lock poisoned".to_owned())?;
        super::broker::project_record_collections(&host)
    };
    tauri::async_runtime::spawn_blocking(move || {
        ProjectStore::recover_portable_copy_with_scopes(std::path::Path::new(&path), &records)
            .map(|copy| copy.to_string_lossy().into_owned())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(super) async fn project_import_checkpoint(
    state: tauri::State<'_, SharedCore>,
) -> Result<ExternalChangeReport, String> {
    with_core(state, |core| {
        core.project_mut(trusted_shell())?.import_checkpoint()
    })
    .await
}

#[tauri::command]
pub(super) async fn project_save_recovery_copy(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
    body: String,
) -> Result<String, String> {
    with_read_project(state, move |project| {
        project.save_recovery_copy(&entity_id, &body)
    })
    .await
}

#[tauri::command]
pub(super) async fn git_tool_info() -> Result<GitToolInfo, String> {
    tauri::async_runtime::spawn_blocking(ProjectStore::git_tool_info)
        .await
        .map_err(|error| format!("git tool info worker failed: {error}"))
}

#[tauri::command]
pub(super) async fn project_git_status(
    state: tauri::State<'_, SharedCore>,
    reprobe: Option<bool>,
) -> Result<GitStatus, String> {
    let force = reprobe.unwrap_or(false);
    with_read_project(state, move |project| {
        if force {
            project.git_status_reprobe()
        } else {
            project.git_status()
        }
    })
    .await
}

// Conflict review must be available when the checkout itself blocks export.
#[tauri::command]
pub(super) async fn project_git_review_conflict(
    state: tauri::State<'_, SharedCore>,
    path: String,
) -> Result<daena_core::GitConflictReview, String> {
    with_read_project(state, move |project| project.git_review_conflict(&path)).await
}

#[tauri::command]
pub(super) async fn project_git_resolve_conflict(
    state: tauri::State<'_, SharedCore>,
    path: String,
    token: String,
    choice: daena_core::GitConflictChoice,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?
            .git_resolve_conflict(&path, &token, choice)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_finish_merge(
    state: tauri::State<'_, SharedCore>,
    token: String,
    message: String,
) -> Result<GitStatus, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .git_finish_merge(&token, &message)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_preflight(
    state: tauri::State<'_, SharedCore>,
) -> Result<GitPreflight, String> {
    flush_project_checkpoint(state.clone(), "git preflight").await?;
    with_read_project(
        state,
        daena_core::ProjectStore::git_preflight_after_checkpoint,
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_staging_preview(
    state: tauri::State<'_, SharedCore>,
) -> Result<GitPreflight, String> {
    flush_project_checkpoint(state.clone(), "git staging preview").await?;
    with_read_project(
        state,
        daena_core::ProjectStore::git_preflight_after_checkpoint,
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_init(
    state: tauri::State<'_, SharedCore>,
) -> Result<GitStatus, String> {
    with_core(state, |core| core.project(trusted_shell())?.git_init()).await
}

#[tauri::command]
pub(super) async fn project_git_log(
    state: tauri::State<'_, SharedCore>,
    anchor: Option<String>,
    offset: Option<u32>,
) -> Result<Vec<GitLogEntry>, String> {
    with_read_project(state, move |project| {
        project.git_log_page(anchor.as_deref(), offset.unwrap_or_default())
    })
    .await
}

static SNAPSHOT_READS: Mutex<BTreeMap<String, Arc<AtomicBool>>> = Mutex::new(BTreeMap::new());

struct SnapshotJob(String);

fn start_snapshot_job(request_id: String) -> Result<(SnapshotJob, Arc<AtomicBool>), String> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let job = {
        let mut reads = SNAPSHOT_READS
            .lock()
            .map_err(|_| "snapshot jobs unavailable")?;
        if reads.contains_key(&request_id) {
            return Err("Duplicate snapshot request".into());
        }
        reads.insert(request_id.clone(), cancelled.clone());
        SnapshotJob(request_id)
    };
    Ok((job, cancelled))
}

pub(super) fn cancel_snapshot_jobs() {
    if let Ok(reads) = SNAPSHOT_READS.lock() {
        for flag in reads.values() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for SnapshotJob {
    fn drop(&mut self) {
        if let Ok(mut reads) = SNAPSHOT_READS.lock() {
            reads.remove(&self.0);
        }
    }
}

#[tauri::command]
pub(super) fn project_git_cancel_snapshot(request_id: String) {
    if let Ok(reads) = SNAPSHOT_READS.lock() {
        if let Some(cancelled) = reads.get(&request_id) {
            cancelled.store(true, Ordering::Relaxed);
        }
    }
}

async fn with_snapshot_read<T: Send + 'static>(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    project_id: String,
    request_id: String,
    read: impl FnOnce(&ProjectStore, &daena_core::SnapshotRead<'_>) -> Result<T, CoreError>
        + Send
        + 'static,
) -> Result<T, String> {
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("snapshot-readers");
    let (job, cancelled) = start_snapshot_job(request_id)?;
    let records = {
        let host = plugins
            .lock()
            .map_err(|_| "plugin host lock poisoned".to_owned())?;
        super::broker::project_record_collections(&host)
    };
    with_read_project(state, move |project| {
        let _job = job;
        if project.info().is_none_or(|info| info.root != project_id) {
            return Err(CoreError::Conflict("The active project changed.".into()));
        }
        read(
            project,
            &daena_core::SnapshotRead {
                cache: &cache,
                scopes: &records,
                cancelled: &cancelled,
            },
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_open_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    project_id: String,
    request_id: String,
    hash: String,
) -> Result<daena_core::GitSnapshot, String> {
    with_snapshot_read(
        app,
        state,
        plugins,
        project_id,
        request_id,
        move |project, job| project.git_open_snapshot(&hash, job),
    )
    .await
}

#[tauri::command]
#[expect(
    clippy::too_many_arguments,
    reason = "Tauri injects three handles alongside the five snapshot asset request fields"
)]
pub(super) async fn project_git_snapshot_map_asset(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    project_id: String,
    request_id: String,
    hash: String,
    map_id: String,
    asset_id: String,
) -> Result<String, String> {
    with_snapshot_read(
        app,
        state,
        plugins,
        project_id,
        request_id,
        move |project, job| project.git_snapshot_map_asset(&hash, &map_id, &asset_id, job),
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_inspect_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    project_id: String,
    request_id: String,
    hash: Option<String>,
    paths: Vec<String>,
) -> Result<Vec<String>, String> {
    with_snapshot_read(
        app,
        state,
        plugins,
        project_id,
        request_id,
        move |project, job| project.git_inspect_snapshot(hash.as_deref(), &paths, job),
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_commit(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    message: String,
    paths: Option<Vec<String>>,
    review_token: String,
) -> Result<GitStatus, String> {
    flush_project_checkpoint(state.clone(), "git commit").await?;
    let dir = backup_dir(&app).ok();
    with_read_project(state, move |project| {
        project.git_commit_with_backup(message, paths, Some(&review_token), dir.as_deref())
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_super_squash(
    state: tauri::State<'_, SharedCore>,
    message: String,
) -> Result<GitResetResult, String> {
    flush_project_checkpoint(state.clone(), "git super squash").await?;
    with_read_project(state, move |project| {
        project.git_super_squash_after_checkpoint(&message)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_show_tree(
    state: tauri::State<'_, SharedCore>,
    hash: String,
) -> Result<Vec<String>, String> {
    with_read_project(state, move |project| project.git_show_tree(&hash)).await
}

#[tauri::command]
pub(super) async fn project_git_show_message(
    state: tauri::State<'_, SharedCore>,
    hash: String,
) -> Result<String, String> {
    with_read_project(state, move |project| project.git_show_message(&hash)).await
}

#[tauri::command]
pub(super) async fn project_git_show_changes(
    state: tauri::State<'_, SharedCore>,
    hash: String,
) -> Result<Vec<daena_core::GitChange>, String> {
    with_read_project(state, move |project| project.git_show_changes(&hash)).await
}

#[tauri::command]
pub(super) async fn project_git_show_diff(
    state: tauri::State<'_, SharedCore>,
    hash: String,
    path: String,
) -> Result<String, String> {
    with_read_project(state, move |project| project.git_show_diff(&hash, &path)).await
}

#[tauri::command]
pub(super) async fn project_git_worktree_diff(
    state: tauri::State<'_, SharedCore>,
    paths: Vec<String>,
) -> Result<String, String> {
    with_read_project(state, move |project| project.git_worktree_diff(&paths)).await
}

#[tauri::command]
pub(super) async fn project_git_show_file(
    state: tauri::State<'_, SharedCore>,
    hash: String,
    path: String,
) -> Result<String, String> {
    with_read_project(state, move |project| project.git_show_file(&hash, &path)).await
}

#[tauri::command]
pub(super) async fn project_git_reset_hard(
    state: tauri::State<'_, SharedCore>,
    hash: String,
) -> Result<GitResetResult, String> {
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?.git_reset_hard(&hash)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_remote_list(
    state: tauri::State<'_, SharedCore>,
) -> Result<Vec<GitRemote>, String> {
    with_read_project(state, daena_core::ProjectStore::git_remote_list).await
}

#[tauri::command]
pub(super) async fn project_git_remote_add(
    state: tauri::State<'_, SharedCore>,
    name: String,
    url: String,
) -> Result<Vec<GitRemote>, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.git_remote_add(&name, &url)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_remote_set_url(
    state: tauri::State<'_, SharedCore>,
    name: String,
    url: String,
) -> Result<Vec<GitRemote>, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .git_remote_set_url(&name, &url)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_remote_remove(
    state: tauri::State<'_, SharedCore>,
    name: String,
) -> Result<Vec<GitRemote>, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.git_remote_remove(&name)
    })
    .await
}

// Daena has one active project. Never queue a second transfer with a
// confirmation that may be stale by the time the first transfer finishes.
fn begin_remote_operation() -> Result<std::sync::MutexGuard<'static, ()>, CoreError> {
    static REMOTE: Mutex<()> = Mutex::new(());
    REMOTE.try_lock().map_err(|_| CoreError::Conflict("Another remote operation is running. Wait for it to finish, then review the destination again.".into()))
}

fn backup_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("snapshot-backups"))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(super) async fn project_git_backup_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    project_id: String,
) -> Result<daena_core::GitBackupStatus, String> {
    let dir = backup_dir(&app)?;
    with_read_project(state, move |project| {
        if project.info().is_none_or(|info| info.root != project_id) {
            return Err(CoreError::Conflict("The active project changed.".into()));
        }
        project.git_backup_status(&dir)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_set_automatic_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    project_id: String,
    destination: Option<daena_core::GitDestination>,
) -> Result<daena_core::GitBackupStatus, String> {
    let dir = backup_dir(&app)?;
    with_read_project(state, move |project| {
        if project.info().is_none_or(|info| info.root != project_id) {
            return Err(CoreError::Conflict("The active project changed.".into()));
        }
        project.git_set_automatic_backup(&dir, destination)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_run_pending_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    project_id: String,
    request_id: String,
) -> Result<daena_core::GitBackupStatus, String> {
    let dir = backup_dir(&app)?;
    with_snapshot_read(
        app,
        state,
        plugins,
        project_id,
        request_id,
        move |project, job| {
            let _remote = begin_remote_operation()?;
            project.git_run_pending_backup(&dir, job)
        },
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_backup_now(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    destination: daena_core::GitDestination,
    request_id: String,
) -> Result<String, String> {
    let dir = backup_dir(&app)?;
    with_snapshot_read(
        app,
        state,
        plugins,
        destination.project_root.clone(),
        request_id,
        move |project, job| {
            let _remote = begin_remote_operation()?;
            project.git_backup_manual(&dir, &destination, job)
        },
    )
    .await
}

#[tauri::command]
pub(super) async fn project_git_check_destination(
    state: tauri::State<'_, SharedCore>,
    destination: daena_core::GitDestination,
    request_id: String,
) -> Result<daena_core::GitDestinationState, String> {
    let (job, cancelled) = start_snapshot_job(request_id)?;
    with_read_project(state, move |project| {
        let _job = job;
        let _remote = begin_remote_operation()?;
        project.git_check_destination_cancellable(&destination, &cancelled)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_push(
    state: tauri::State<'_, SharedCore>,
    destination: daena_core::GitDestination,
    force_with_lease: bool,
) -> Result<GitStatus, String> {
    with_core(state, move |core| {
        let _remote = begin_remote_operation()?;
        core.project(trusted_shell())?
            .git_push(&destination, force_with_lease)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_git_restore_from_upstream(
    state: tauri::State<'_, SharedCore>,
    destination: daena_core::GitDestination,
) -> Result<GitResetResult, String> {
    with_core(state, move |core| {
        let _remote = begin_remote_operation()?;
        core.project_mut(trusted_shell())?
            .git_restore_from_upstream(&destination)
    })
    .await
}

#[tauri::command]
pub(super) async fn open_external_url(url: String) -> Result<(), String> {
    if !app_update::allowed_external_url(&url) {
        return Err("external URL is not allowlisted".into());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|error| error.to_string())
}

#[tauri::command]
pub(super) async fn project_open_memory(
    state: tauri::State<'_, SharedCore>,
    jobs: tauri::State<'_, SharedPhysicalJobs>,
    plugins: tauri::State<'_, SharedPluginHost>,
    ai_runtime: tauri::State<'_, ai::SharedAiRuntime>,
    watcher: tauri::State<'_, SharedProjectWatcher>,
) -> Result<(), String> {
    cancel_physical_jobs(jobs.inner())?;
    cancel_external_import_jobs()?;
    stop_project_watcher(watcher.inner())?;
    flush_project_checkpoint(state.clone(), "project lifecycle transition").await?;
    let core = state.inner().clone();
    let plugins = plugins.inner().clone();
    let requests = ai_runtime.inner().clone();
    let result = with_core(state, move |core| {
        ai::cancel_project_work(&requests);
        core.open_memory_without_flush(trusted_shell())?;
        let project = core.project_mut(trusted_shell())?;
        let host = plugins
            .lock()
            .map_err(|_| CoreError::Conflict("plugin host lock poisoned".into()))?;
        apply_relationship_runtime_schemas(project, &host)
    })
    .await;
    if result.is_ok() {
        begin_current_physical_session(jobs.inner(), &core)?;
        schedule_ai_index_refresh(&core, ai_runtime.inner());
    }
    result
}

#[tauri::command]
pub(super) async fn project_open_default(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    jobs: tauri::State<'_, SharedPhysicalJobs>,
    plugins: tauri::State<'_, SharedPluginHost>,
    ai_runtime: tauri::State<'_, ai::SharedAiRuntime>,
    watcher: tauri::State<'_, SharedProjectWatcher>,
) -> Result<(), String> {
    cancel_physical_jobs(jobs.inner())?;
    cancel_external_import_jobs()?;
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let plugins = plugins.inner().clone();
    let core = state.inner().clone();
    let ai_runtime = ai_runtime.inner().clone();
    let sync_plugins = plugins.clone();
    flush_project_checkpoint(state.clone(), "project lifecycle transition").await?;
    let requests = ai_runtime.clone();
    let result = with_core(state, move |core| {
        ai::cancel_project_work(&requests);
        std::fs::create_dir_all(&directory).map_err(|error| CoreError::Io {
            operation: "create app data directory",
            source: error,
        })?;
        let project_directory = directory.join("Daena Archive");
        if let Some(previous_project) = core.info().map(|info| info.root) {
            plugins
                .lock()
                .map_err(|_| CoreError::Conflict("plugin host lock poisoned".into()))?
                .deactivate_project(&previous_project);
        }
        let host = plugins
            .lock()
            .map_err(|_| CoreError::Conflict("plugin host lock poisoned".into()))?;
        open_project_directory(core, &host, project_directory)?;
        Ok(())
    })
    .await;
    if result.is_ok() {
        begin_current_physical_session(jobs.inner(), &core)?;
        sync_project_usage_and_wait(core.clone(), sync_plugins).await?;
        startup_checkpoint(core.clone()).await?;
        schedule_ai_index_refresh(&core, &ai_runtime);
        start_project_watcher(&app, &core, watcher.inner())?;
    }
    result
}

#[tauri::command]
pub(super) async fn project_create_entity(
    state: tauri::State<'_, SharedCore>,
    input: CreateEntity,
    request_id: Option<String>,
) -> Result<Entity, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .create_entity_with_request(input, request_id.as_deref())
    })
    .await
}

#[tauri::command]
pub(super) async fn project_replace_record_string_field(
    state: tauri::State<'_, SharedCore>,
    module_id: String,
    collection: String,
    field: String,
    replacements: Vec<(String, String)>,
) -> Result<usize, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .replace_owned_record_string_field(&module_id, &collection, &field, &replacements)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_list_entities(
    state: tauri::State<'_, SharedCore>,
) -> Result<Vec<Entity>, String> {
    with_read_project(state, daena_core::ProjectStore::list_entities).await
}

#[tauri::command]
pub(super) async fn project_get_entity(
    state: tauri::State<'_, SharedCore>,
    id: String,
) -> Result<Option<Entity>, String> {
    with_read_project(state, move |project| project.get_entity(&id)).await
}

#[tauri::command]
pub(super) async fn project_query_entities(
    state: tauri::State<'_, SharedCore>,
    query: EntityListQuery,
) -> Result<EntityPage, String> {
    with_read_project(state, move |project| project.query_entities(query)).await
}

#[tauri::command]
pub(super) async fn project_search(
    state: tauri::State<'_, SharedCore>,
    query: String,
) -> Result<Vec<Entity>, String> {
    with_read_project(state, move |project| project.search(query)).await
}

#[tauri::command]
pub(super) async fn project_search_map_features(
    state: tauri::State<'_, SharedCore>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<daena_core::MapFeatureSearchResult>, String> {
    with_read_project(state, move |project| {
        project.search_map_features(query, limit.unwrap_or(50))
    })
    .await
}

#[tauri::command]
pub(super) async fn project_update_entity(
    state: tauri::State<'_, SharedCore>,
    id: String,
    name: Option<String>,
    entity_type: Option<String>,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<Entity, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.update_entity_with_options(
            id,
            name,
            entity_type,
            expected_revision.as_deref(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_delete_entity(
    state: tauri::State<'_, SharedCore>,
    id: String,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.delete_entity_with_options(
            id,
            expected_revision.as_deref(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_restore_entity(
    state: tauri::State<'_, SharedCore>,
    id: String,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.restore_entity_with_options(
            id,
            expected_revision.as_deref(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_purge_entity(
    state: tauri::State<'_, SharedCore>,
    id: String,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.purge_entity_with_options(
            id,
            expected_revision.as_deref(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_save_document(
    state: tauri::State<'_, SharedCore>,
    input: SaveDocument,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.save_document_with_options(
            input,
            Some(expected_revision.as_deref().unwrap_or_default()),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_save_entry(
    state: tauri::State<'_, SharedCore>,
    input: SaveEntry,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<daena_core::SavedEntry, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.save_entry_with_options(
            input,
            Some(expected_revision.as_deref().unwrap_or_default()),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_entry_save_receipt(
    state: tauri::State<'_, SharedCore>,
    request_id: String,
) -> Result<Option<daena_core::SavedEntry>, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .entry_save_receipt(&request_id)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_document_backlinks(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<daena_core::DocumentBacklink>, String> {
    with_read_project(state, move |project| project.document_backlinks(&entity_id)).await
}

#[tauri::command]
pub(super) async fn project_list_documents(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<daena_core::Document>, String> {
    with_read_project(state, move |project| project.list_documents(entity_id)).await
}

#[tauri::command]
pub(super) async fn project_set_field(
    state: tauri::State<'_, SharedCore>,
    field: FieldValue,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .set_field_with_request(field, request_id.as_deref())
    })
    .await
}

#[tauri::command]
pub(super) async fn project_list_fields(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<FieldValue>, String> {
    with_read_project(state, move |project| project.list_fields(entity_id)).await
}

#[tauri::command]
pub(super) async fn project_create_relationship(
    state: tauri::State<'_, SharedCore>,
    input: RelationshipInput,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<Relationship, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .create_relationship_with_options(
                input,
                expected_revision.as_deref(),
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_update_relationship(
    state: tauri::State<'_, SharedCore>,
    input: daena_core::RelationshipUpdate,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<Relationship, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .update_relationship_with_options(
                input,
                expected_revision.as_deref(),
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_list_relationships(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<Relationship>, String> {
    with_read_project(state, move |project| project.list_relationships(entity_id)).await
}

#[tauri::command]
pub(super) async fn project_list_map_locations(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<serde_json::Value>, String> {
    with_read_project(state, move |project| {
        project.map_location_details(entity_id)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_upsert_map_location(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
    location: daena_core::maps::LocationReference,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.upsert_map_location(
            entity_id,
            location,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_unlink_map_location(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
    location_id: String,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.unlink_map_location(
            entity_id,
            location_id,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn maps_recovery_list(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<daena_core::maps::MapRecoveryCopy>, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .list_map_recovery_copies(&entity_id)
    })
    .await
}

#[tauri::command]
pub(super) async fn maps_recovery_restore(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
    file_name: String,
    request_id: Option<String>,
) -> Result<daena_core::MapEditApply, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.restore_map_recovery_copy(
            &entity_id,
            &file_name,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_register_asset(
    state: tauri::State<'_, SharedCore>,
    input: AssetInput,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<Asset, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.register_asset_with_options(
            input,
            expected_revision.as_deref(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_register_asset_file(
    state: tauri::State<'_, SharedCore>,
    input: AssetFileInput,
    expected_revision: Option<String>,
    request_id: Option<String>,
) -> Result<Asset, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .register_asset_file_with_options(
                input,
                expected_revision.as_deref(),
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_list_assets(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
) -> Result<Vec<Asset>, String> {
    with_read_project(state, move |project| project.list_assets(entity_id)).await
}

#[tauri::command]
pub(super) async fn project_list_shared_assets(
    state: tauri::State<'_, SharedCore>,
) -> Result<Vec<Asset>, String> {
    with_read_project(state, move |project| project.list_shared_assets()).await
}

#[tauri::command]
pub(super) async fn project_import_image_map_file(
    state: tauri::State<'_, SharedCore>,
    source_path: String,
) -> Result<daena_core::ImportedImageMap, String> {
    let path = PathBuf::from(&source_path);
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("image filename is invalid")?
        .to_string();
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Image map")
        .to_string();
    let mime = match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        _ => return Err("Choose a PNG, JPEG, or SVG image".into()),
    }
    .to_string();
    let bytes = std::fs::read(&path).map_err(|error| format!("read image: {error}"))?;
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .import_image_map(name, bytes, mime, filename, None)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_attach_map_raster_asset(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    source_path: String,
) -> Result<daena_core::AttachedMapRaster, String> {
    let path = PathBuf::from(&source_path);
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("image filename is invalid")?
        .to_string();
    let mime = match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        _ => return Err("Choose a PNG, JPEG, or SVG image".into()),
    }
    .to_string();
    let bytes = std::fs::read(&path).map_err(|error| format!("read image: {error}"))?;
    with_core(state, move |core| {
        core.project(trusted_shell())?.attach_map_raster_asset(
            map_entity_id,
            bytes,
            mime,
            filename,
            None,
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_duplicate_map_raster_asset(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    asset_id: String,
) -> Result<daena_core::AttachedMapRaster, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .duplicate_map_raster_asset(map_entity_id, asset_id, None)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_canvas_maps(
    state: tauri::State<'_, SharedCore>,
) -> Result<Vec<daena_core::maps::canvas::MapSummary>, String> {
    with_read_project(state, |project| project.canvas_maps()).await
}

#[tauri::command]
pub(super) async fn project_preview_canvas_file(
    state: tauri::State<'_, SharedCore>,
    source_path: String,
) -> Result<serde_json::Value, String> {
    with_read_project(state, move |_| {
        daena_core::maps::canvas::preview_file(std::path::Path::new(&source_path))
    })
    .await
}

#[tauri::command]
pub(super) async fn project_validate_canvas_vectors(
    state: tauri::State<'_, SharedCore>,
    descriptor: serde_json::Value,
    layers: serde_json::Value,
    collection: serde_json::Value,
) -> Result<serde_json::Value, String> {
    with_read_project(state, move |_| {
        daena_core::maps::canvas::validate_vectors(descriptor, layers, collection)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_save_map_canvas(
    state: tauri::State<'_, SharedCore>,
    input: daena_core::maps::canvas::Save,
    request_id: String,
) -> Result<FieldValue, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .save_map_canvas(input, Some(&request_id))
    })
    .await
}

#[tauri::command]
pub(super) async fn project_import_vector_map_file(
    state: tauri::State<'_, SharedCore>,
    source_path: String,
) -> Result<daena_core::AcceptedVectorMap, String> {
    let path = PathBuf::from(&source_path);
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Vector map")
        .to_string();
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("geojson" | "json") => {}
        _ => return Err("Choose a GeoJSON (.geojson or .json) file".into()),
    }
    let bytes = std::fs::read(&path).map_err(|error| format!("read GeoJSON: {error}"))?;
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .import_vector_map(name, bytes, None)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_accept_vector_map(
    state: tauri::State<'_, SharedCore>,
    name: String,
    candidate_json: String,
    generation: serde_json::Value,
    request_id: Option<String>,
) -> Result<daena_core::AcceptedVectorMap, String> {
    let bytes = candidate_json.into_bytes();
    with_core(state, move |core| {
        core.project(trusted_shell())?.accept_vector_map(
            name,
            bytes,
            generation,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_replace_vector_source(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
    bytes: Vec<u8>,
    upload_content_hash: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<daena_core::VectorSourceReplace, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.replace_vector_source(
            asset_id,
            bytes,
            upload_content_hash,
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) async fn project_apply_map_edit(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    descriptor: serde_json::Value,
    layers: serde_json::Value,
    bytes: Vec<u8>,
    upload_content_hash: String,
    expected_map_revision: String,
    expected_layers_revision: String,
    expected_source_revision: String,
    link_mutations: Option<Vec<daena_core::MapLinkMutation>>,
    images: Option<Vec<daena_core::maps::canvas::Image>>,
    request_id: Option<String>,
) -> Result<daena_core::MapEditApply, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.apply_map_edit_with_images(
            map_entity_id,
            descriptor,
            layers,
            bytes,
            upload_content_hash,
            &expected_map_revision,
            &expected_layers_revision,
            &expected_source_revision,
            link_mutations.unwrap_or_default(),
            images.unwrap_or_default(),
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_create_vector_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    name: String,
    expected_revision: String,
    style: Option<serde_json::Value>,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.create_vector_layer(
            map_entity_id,
            name,
            &expected_revision,
            request_id.as_deref(),
            style,
        )
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) async fn project_delete_vector_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    layer_id: String,
    expected_revision: String,
    expected_source_revision: String,
    expected_feature_count: i64,
    request_id: Option<String>,
) -> Result<daena_core::VectorLayerDelete, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.delete_vector_layer(
            map_entity_id,
            layer_id,
            &expected_revision,
            &expected_source_revision,
            expected_feature_count,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn maps_recovery_export(
    state: tauri::State<'_, SharedCore>,
    entity_id: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .save_map_recovery_copy(&entity_id, &bytes)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_read_asset_bytes(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
) -> Result<Vec<u8>, String> {
    with_read_project(state, move |project| project.asset_bytes(asset_id)).await
}

#[tauri::command]
pub(super) async fn project_read_asset_bytes_by_path(
    state: tauri::State<'_, SharedCore>,
    path: String,
) -> Result<Vec<u8>, String> {
    with_read_project(state, move |project| project.asset_bytes_by_path(path)).await
}

#[tauri::command]
pub(super) async fn project_get_asset_by_path(
    state: tauri::State<'_, SharedCore>,
    path: String,
) -> Result<Asset, String> {
    with_read_project(state, move |project| project.asset_by_path(path)).await
}

#[tauri::command]
pub(super) async fn project_create_raster_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    name: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.create_raster_layer(
            map_entity_id,
            name,
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_create_semantic_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    name: String,
    expected_revision: String,
    style: Option<serde_json::Value>,
    selector: Option<serde_json::Value>,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.create_semantic_layer(
            map_entity_id,
            name,
            &expected_revision,
            request_id.as_deref(),
            style,
            selector,
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_delete_semantic_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    layer_id: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.delete_semantic_layer(
            map_entity_id,
            layer_id,
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) async fn project_update_map_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    layer_id: String,
    expected_revision: String,
    name: Option<String>,
    order: Option<i64>,
    default_visible: Option<bool>,
    opacity: Option<f64>,
    locked: Option<bool>,
    style: Option<serde_json::Value>,
    selector: Option<serde_json::Value>,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.update_map_layer(
            map_entity_id,
            layer_id,
            daena_core::RasterLayerUpdate {
                name,
                order,
                default_visible,
                opacity,
                locked,
                style,
                selector,
            },
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_delete_raster_layer(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    layer_id: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<daena_core::RasterLayerChange, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.delete_raster_layer(
            map_entity_id,
            layer_id,
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_replace_asset_bytes(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
    bytes: Vec<u8>,
    content_hash: String,
    mime_type: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<Asset, String> {
    let size = bytes.len() as i64;
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .replace_asset_bytes_with_request(
                AssetReplaceInput {
                    asset_id,
                    content_hash,
                    size,
                    mime_type,
                },
                bytes,
                &expected_revision,
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_replace_asset_file(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
    source_path: String,
    mime_type: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<Asset, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .replace_asset_file_with_request(
                AssetFileReplaceInput {
                    asset_id,
                    source_path,
                    mime_type,
                },
                &expected_revision,
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_update_asset_metadata(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
    filename: Option<String>,
    role: Option<String>,
    reference_scope: Option<String>,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<Asset, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .update_asset_metadata_with_request(
                AssetMetadataUpdate {
                    asset_id,
                    filename,
                    role,
                    reference_scope,
                },
                &expected_revision,
                request_id.as_deref(),
            )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_delete_asset(
    state: tauri::State<'_, SharedCore>,
    asset_id: String,
    expected_revision: String,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.delete_asset_with_request(
            asset_id,
            &expected_revision,
            request_id.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub(super) async fn project_map_location_projection(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
) -> Result<Vec<serde_json::Value>, String> {
    with_read_project(state, move |project| {
        project.map_location_projection(map_entity_id)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_query_map_locations(
    state: tauri::State<'_, SharedCore>,
    map_entity_id: String,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) -> Result<Vec<serde_json::Value>, String> {
    with_read_project(state, move |project| {
        project.query_map_locations(map_entity_id, min_x, min_y, max_x, max_y)
    })
    .await
}

async fn backup_directory(app: tauri::AppHandle) -> Result<PathBuf, String> {
    let fallback = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let folder = tokio::task::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
        .await
        .map_err(|error| error.to_string())?;
    match folder {
        Some(folder) => folder.into_path().map_err(|error| error.to_string()),
        None => Ok(fallback),
    }
}

#[tauri::command]
pub(super) async fn project_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
) -> Result<String, String> {
    let directory = backup_directory(app).await?;
    with_core(state, move |core| {
        core.project(trusted_shell())?.portable_backup_to(directory)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_export_markdown(
    state: tauri::State<'_, SharedCore>,
    destination: String,
) -> Result<String, String> {
    with_read_project(state, move |project| {
        project.export_markdown_to(destination)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_export_wiki_page(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    entity_id: String,
    destination: String,
    format: WikiPageExportFormat,
    manifest_id: String,
) -> Result<String, String> {
    let plugins = plugins.inner().clone();
    with_read_project(state, move |project| {
        let host = plugins
            .lock()
            .map_err(|_| CoreError::Conflict("plugin host lock poisoned".into()))?;
        let manifest = effective_module_manifests(project, &host)?
            .into_iter()
            .find_map(|(manifest, enabled)| {
                (enabled && manifest.id == manifest_id).then_some(manifest)
            })
            .ok_or_else(|| CoreError::Validation("wiki manifest is not enabled".into()))?;
        project.export_wiki_page_to(&entity_id, destination, format, &manifest)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_recovery_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
) -> Result<String, String> {
    let directory = backup_directory(app).await?;
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?
            .recovery_backup_to(directory)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_plugin_backups(
    state: tauri::State<'_, SharedCore>,
) -> Result<Vec<daena_core::PluginBackup>, String> {
    with_read_project(state, ProjectStore::plugin_backups).await
}

#[tauri::command]
pub(super) async fn project_restore_plugin_backup_copy(
    state: tauri::State<'_, SharedCore>,
    backup_id: String,
) -> Result<String, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?
            .restore_plugin_backup_copy(&backup_id)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_restore_recovery_copy(
    state: tauri::State<'_, SharedCore>,
    path: String,
) -> Result<String, String> {
    with_core(state, move |core| {
        core.project(trusted_shell())?.restore_recovery_copy(path)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_restore_recovery_backup(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    jobs: tauri::State<'_, SharedPhysicalJobs>,
    ai_runtime: tauri::State<'_, ai::SharedAiRuntime>,
    path: String,
) -> Result<Option<String>, String> {
    let shared = state.inner().clone();
    cancel_physical_jobs(jobs.inner())?;
    cancel_external_import_jobs()?;
    let session = current_session(&shared)?;
    with_core(state, move |core| {
        session
            .read_pool
            .lock()
            .map_err(|_| CoreError::Conflict("read connection pool poisoned".into()))?
            .clear();
        core.project_mut(trusted_shell())?
            .restore_recovery_backup(path)
    })
    .await?;
    let mut warning = begin_current_physical_session(jobs.inner(), &shared).err();
    if let Err(error) = sync_project_usage_and_wait(shared.clone(), plugins.inner().clone()).await {
        warning = Some(error);
    }
    schedule_ai_index_refresh(&shared, ai_runtime.inner());
    Ok(warning)
}

#[tauri::command]
pub(super) async fn project_restore(
    state: tauri::State<'_, SharedCore>,
    path: String,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?.restore(path)
    })
    .await
}

#[tauri::command]
pub(super) async fn project_restore_payload(
    state: tauri::State<'_, SharedCore>,
    payload: String,
    request_id: Option<String>,
) -> Result<(), String> {
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?
            .restore_payload_with_request(&payload, request_id.as_deref())
    })
    .await
}

#[tauri::command]
pub(super) async fn project_rebuild_search(
    state: tauri::State<'_, SharedCore>,
) -> Result<(), String> {
    with_core(state, |core| {
        core.project(trusted_shell())?.rebuild_search()
    })
    .await
}

#[tauri::command]
pub(super) async fn project_seed_example(
    state: tauri::State<'_, SharedCore>,
) -> Result<usize, String> {
    with_core(state, |core| {
        core.project_mut(trusted_shell())?.seed_example()
    })
    .await
}

#[tauri::command]
pub(super) async fn migration_validate(
    state: tauri::State<'_, SharedCore>,
    module_id: String,
    migration: serde_json::Value,
) -> Result<(), String> {
    let migration: Migration =
        serde_json::from_value(migration).map_err(|error| error.to_string())?;
    if migration.module_id != module_id {
        return Err("migration module ID does not match command module ID".into());
    }
    with_core(state, move |core| {
        let project = core.project(trusted_shell())?;
        let current = project.get_module_version(&module_id)?;
        project.validate_migration(&migration, current)
    })
    .await
}

#[tauri::command]
pub(super) async fn migration_apply(
    state: tauri::State<'_, SharedCore>,
    module_id: String,
    migration: serde_json::Value,
) -> Result<(), String> {
    let migration: Migration =
        serde_json::from_value(migration).map_err(|error| error.to_string())?;
    if migration.module_id != module_id {
        return Err("migration module ID does not match command module ID".into());
    }
    with_core(state, move |core| {
        core.project_mut(trusted_shell())?
            .apply_migration(&migration)
    })
    .await
}

pub(super) fn close_project_for_app(
    app: &tauri::AppHandle,
    core: &SharedCore,
    jobs: &SharedPhysicalJobs,
    plugins: &SharedPluginHost,
    ai_runtime: &ai::SharedAiRuntime,
    watcher: &SharedProjectWatcher,
    image_jobs: &image_generation::SharedImageGeneration,
    discard_root: Option<&str>,
) -> Result<(), String> {
    cancel_physical_jobs(jobs)?;
    cancel_external_import_jobs()?;
    cancel_image_generation_jobs(image_jobs)?;
    let session = current_session(core)?;
    let mut service = session
        .core
        .lock()
        .map_err(|_| "core lock poisoned".to_string())?;
    let Some(project_id) = service.info().map(|info| info.root) else {
        if discard_root.is_some() {
            return Err("The project changed. Retry closing the project.".into());
        }
        return Ok(());
    };
    // Hold the writer through teardown. No edit can commit between the
    // final barrier and releasing the project.
    if crate::app_close::require_checkpoint(&project_id, discard_root)? {
        service
            .project(trusted_shell())
            .and_then(|project| project.flush_checkpoint("project lifecycle transition"))
            .map_err(|error| error.to_string())?;
    }
    let plugin_ids = {
        let mut host = plugins
            .lock()
            .map_err(|_| "plugin host lock poisoned".to_string())?;
        stop_project_watcher(watcher)?;
        service
            .close_without_flush(trusted_shell())
            .map_err(|error| error.to_string())?;
        ai::cancel_project_work(ai_runtime);
        ai::detach_project_index(ai_runtime);
        for request_id in host.ai_request_ids_for(&project_id, None) {
            let _ = ai::cancel_ai_request(ai_runtime, &request_id);
            let _ = ai::remove_ai_citations(ai_runtime, &request_id);
            host.remove_ai_request(&request_id);
        }
        host.deactivate_project(&project_id);
        host.catalog
            .list()
            .map(|entry| entry.manifest.id.clone())
            .collect::<Vec<_>>()
    };
    drop(service);
    for plugin_id in plugin_ids {
        close_plugin_webview(app, &plugin_id);
    }
    Ok(())
}
