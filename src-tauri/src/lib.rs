// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use daena_core::{
    set_checkpoint_export_status_listener, Asset, AssetFileInput, AssetFileReplaceInput,
    AssetInput, AssetMetadataUpdate, AssetReplaceInput, AuthorityContext, CheckpointHandle,
    CoreError, CoreService, CreateEntity, CreateEntry, CreateEntryField, CreateEntryRelationship,
    Entity, EntityListQuery, EntityPage, EntitySortDirection, EntitySortField,
    ExternalChangeReport, FieldValue, GitLogEntry, GitPreflight, GitRemote, GitResetResult,
    GitStatus, GitToolInfo, Migration, Operation, ProjectDirectoryIntent, ProjectInfo,
    ProjectStore, Relationship, RelationshipInput, SaveDocument, SaveEntry, WikiPageExportFormat,
};
use daena_plugin_api::{
    expand_profile_change_targets, merge_module_manifest, parse_module_overlay,
    supports_schema_overlay, CommandAction, MetadataFieldDefinition, MigrationOperation,
    ModuleSchemaEditorState, ModuleSchemaOverlay, ModuleSchemaOverlayMutationResult,
    PluginManifest, RpcRequest, RpcResponse, SchemaOverlayPreviewResult, ViewComponent,
    SCHEMA_OVERLAY_VERSION,
};
use daena_plugin_host::{
    accepted_plugin_webview_label, label_belongs_to_plugin, parse_plugin_instance_label,
    plugin_instance_label, plugin_window_label, review_manifest, webview_policy, ArchiveLimits,
    DependencyResolver, PluginHost, Session, VerificationPolicy, BUNDLED_TIMELINE_SERVICE_WASM,
};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod ai;
mod app_close;
mod app_menu;
mod app_update;
mod atlas_jobs;
mod atlas_studio;
mod broker;
mod canvas_export;
mod external_import_jobs;
mod host;
mod image_generation;
mod maps_nav;
mod module_commands;
mod physical_commands;
mod physical_jobs;
mod plugin_commands;
mod plugin_registry;
mod plugin_webview;
mod project_commands;
mod settings;
mod transfer;
mod version;
mod watcher;

use self::broker::*;
use self::host::*;
use self::maps_nav::*;
use self::module_commands::*;
use self::physical_commands::*;
use self::physical_jobs::*;
use self::plugin_commands::*;
use self::plugin_registry::*;
use self::plugin_webview::*;
use self::project_commands::*;
use self::transfer::*;
use self::watcher::*;
use settings::{AppSettings, AppSettingsUpdate, SettingsStore};

struct ProjectSession {
    core: Mutex<CoreService>,
    read_pool: Mutex<Vec<ProjectStore>>,
}

type SharedCore = Arc<Mutex<Arc<ProjectSession>>>;
type SharedPluginHost = Arc<Mutex<PluginHost>>;
type SharedBinaryTransfers = Arc<Mutex<BinaryTransferManager>>;
type SharedPhysicalJobs = Arc<Mutex<PhysicalJobManager>>;
type SharedAtlasJobs = Arc<Mutex<crate::atlas_jobs::AtlasJobManager>>;
type SharedAtlasStudio = Arc<Mutex<crate::atlas_studio::AtlasStudioManager>>;
type SharedExternalImports = Arc<Mutex<crate::external_import_jobs::ExternalImportJobManager>>;
type SharedSettings = Arc<Mutex<SettingsStore>>;
type SharedAppearance = Arc<Mutex<daena_plugin_api::PluginAppearance>>;
const READ_CONNECTION_POOL_CAPACITY: usize = 4;
const ATLAS_PROGRESS_EVENT: &str = "atlas-progress";
const ATLAS_STUDIO_PROGRESS_EVENT: &str = "atlas-studio-progress";
static ATLAS_STUDIO: OnceLock<SharedAtlasStudio> = OnceLock::new();
static EXTERNAL_IMPORTS: OnceLock<SharedExternalImports> = OnceLock::new();
#[derive(Clone, Deserialize)]
struct PluginWindowTitle {
    source: String,
    title: String,
}

static PLUGIN_TITLES: Mutex<BTreeMap<String, PluginWindowTitle>> = Mutex::new(BTreeMap::new());
static PLUGIN_LANGUAGE: Mutex<String> = Mutex::new(String::new());
static PLUGIN_APPEARANCE: OnceLock<SharedAppearance> = OnceLock::new();
static CLOSE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);
static PROJECT_COMMANDS_IN_FLIGHT: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static ON_CLOSE_THREAD: Cell<bool> = const { Cell::new(false) };
}

pub(crate) struct ProjectCommandGuard {
    tracked: bool,
}

impl Drop for ProjectCommandGuard {
    fn drop(&mut self) {
        if self.tracked {
            PROJECT_COMMANDS_IN_FLIGHT.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn closing_thread() -> bool {
    ON_CLOSE_THREAD.with(|flag| flag.get())
}

pub(crate) fn begin_project_command() -> Result<ProjectCommandGuard, String> {
    if closing_thread() {
        return Ok(ProjectCommandGuard { tracked: false });
    }
    if CLOSE_IN_PROGRESS.load(Ordering::Acquire) {
        return Err("project is closing".into());
    }
    PROJECT_COMMANDS_IN_FLIGHT.fetch_add(1, Ordering::AcqRel);
    if CLOSE_IN_PROGRESS.load(Ordering::Acquire) {
        PROJECT_COMMANDS_IN_FLIGHT.fetch_sub(1, Ordering::AcqRel);
        return Err("project is closing".into());
    }
    Ok(ProjectCommandGuard { tracked: true })
}

fn wait_for_project_commands() {
    cancel_snapshot_jobs();
    while PROJECT_COMMANDS_IN_FLIGHT.load(Ordering::Acquire) > 0 {
        thread::sleep(Duration::from_millis(5));
    }
}

struct CloseWorkerGuard {
    exit_scheduled: bool,
}

impl Drop for CloseWorkerGuard {
    fn drop(&mut self) {
        ON_CLOSE_THREAD.with(|flag| flag.set(false));
        if !self.exit_scheduled {
            app_close::abandon_close();
        }
    }
}

fn new_shared_core() -> SharedCore {
    Arc::new(Mutex::new(Arc::new(ProjectSession {
        core: Mutex::new(CoreService::new()),
        read_pool: Mutex::new(Vec::new()),
    })))
}

fn cancel_external_import_jobs() -> Result<(), String> {
    if let Some(imports) = EXTERNAL_IMPORTS.get() {
        external_import_jobs::cancel_external_imports(imports)?;
    }
    Ok(())
}

fn cancel_image_generation_jobs(
    jobs: &crate::image_generation::SharedImageGeneration,
) -> Result<(), String> {
    jobs.lock()
        .map_err(|_| "image generation state is unavailable".to_string())?
        .cancel_all();
    Ok(())
}

fn cancel_ai_requests_for(
    plugins: &SharedPluginHost,
    runtime: &ai::SharedAiRuntime,
    project_id: &str,
    plugin_id: Option<&str>,
) -> Result<(), String> {
    let mut host = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?;
    if plugin_id.is_none() {
        ai::cancel_project_work(runtime);
    }
    for request_id in host.ai_request_ids_for(project_id, plugin_id) {
        let _ = ai::cancel_ai_request(runtime, &request_id);
        let _ = ai::remove_ai_citations(runtime, &request_id);
        host.remove_ai_request(&request_id);
    }
    Ok(())
}

/// Cancels AI requests bound to the given broker session ids.
///
/// Lock order matches `cancel_ai_requests_for` and `dispatch_host_rpc`'s
/// poll/cancel path: the plugin host lock is held, then the AI runtime lock
/// is taken inside `cancel_ai_request` and released before the next id.
/// `ai.request.start` drops the host lock before it takes the runtime lock,
/// and releases that lock before it locks the host again.
fn cancel_ai_requests_for_sessions(
    plugins: &SharedPluginHost,
    runtime: &ai::SharedAiRuntime,
    session_ids: &[&str],
) -> Result<(), String> {
    let mut host = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?;
    cancel_locked_ai_requests(&mut host, runtime, session_ids);
    Ok(())
}

fn cancel_locked_ai_requests(
    host: &mut PluginHost,
    runtime: &ai::SharedAiRuntime,
    session_ids: &[&str],
) {
    let mut request_ids = Vec::new();
    for session_id in session_ids {
        request_ids.extend(host.ai_request_ids_for_session(session_id));
    }
    for request_id in request_ids {
        let _ = ai::cancel_ai_request(runtime, &request_id);
        let _ = ai::remove_ai_citations(runtime, &request_id);
        host.remove_ai_request(&request_id);
    }
}

fn cancel_plugin_webview_ai(app: &tauri::AppHandle, origin: &str) {
    let Some(plugins) = app.try_state::<SharedPluginHost>() else {
        return;
    };
    let Some(runtime) = app.try_state::<ai::SharedAiRuntime>() else {
        return;
    };
    let plugins = plugins.inner();
    let runtime = runtime.inner();
    // Copy the ids, then drop the host lock. The helper locks the host again
    // and then the AI runtime, which is the same order as `cancel_ai_requests_for`.
    let session_ids = match plugins.lock() {
        Ok(host) => host.session_ids_for_origin(origin),
        Err(_) => return,
    };
    let session_ids = session_ids.iter().map(String::as_str).collect::<Vec<_>>();
    let _ = cancel_ai_requests_for_sessions(plugins, runtime, &session_ids);
}

fn refresh_ai_index(core: &SharedCore, ai_runtime: &ai::SharedAiRuntime) {
    let Ok(_guard) = begin_project_command() else {
        return;
    };
    ai::detach_project_index(ai_runtime);
    let root = core.lock().ok().and_then(|session| {
        session
            .core
            .lock()
            .ok()
            .and_then(|core| core.info().map(|info| info.root))
    });
    match root {
        Some(root) if !root.is_empty() => ai::attach_project_index(ai_runtime, &root),
        _ => ai::detach_project_index(ai_runtime),
    }
}

fn schedule_ai_index_refresh(core: &SharedCore, ai_runtime: &ai::SharedAiRuntime) {
    let core = core.clone();
    let ai_runtime = ai_runtime.clone();
    std::mem::drop(tauri::async_runtime::spawn_blocking(move || {
        refresh_ai_index(&core, &ai_runtime);
    }));
}
// Child plugin webviews must not keep a usable Tauri IPC bridge. Newer WebKit
// builds may already seal __TAURI_INTERNALS__; throwing here aborts Global Code
// and prevents the Maps shell from loading, so neutralize fail-soft.
const PLUGIN_WEBVIEW_ISOLATION_SCRIPT: &str = r#"(function () {
  try {
    var key = "__TAURI_INTERNALS__";
    var desc = Object.getOwnPropertyDescriptor(window, key);
    if (desc && desc.configurable === false) {
      try { window[key] = undefined; } catch (_) {}
      return;
    }
    Object.defineProperty(window, key, { value: undefined, configurable: false, writable: false });
  } catch (_) {}
})();"#;
const PLUGIN_APPEARANCE_APPLY_JS: &str = r##"(function (appearance) {
  if (!appearance || typeof appearance !== "object" || !appearance.tokens || typeof appearance.tokens !== "object") return;
  var root = document.documentElement;
  if (appearance.resolved === "light" || appearance.resolved === "dark") {
    root.dataset.theme = appearance.resolved;
    root.style.colorScheme = appearance.resolved;
  }
  if (appearance.preference === "light" || appearance.preference === "dark" || appearance.preference === "system") {
    root.dataset.themePreference = appearance.preference;
  }
  var tokens = appearance.tokens;
  var ids = __THEME_TOKEN_IDS__;
  var hex = /^#(?:[0-9A-Fa-f]{3}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})$/;
  for (var i = 0; i < ids.length; i++) {
    var key = ids[i];
    var value = tokens[key];
    if (typeof value === "string" && hex.test(value)) root.style.setProperty("--" + key, value);
    else root.style.removeProperty("--" + key);
  }
  try { window.dispatchEvent(new CustomEvent("daena:appearance", { detail: appearance })); } catch (_) {}
})"##;

fn plugin_appearance_apply_js() -> String {
    PLUGIN_APPEARANCE_APPLY_JS.replace(
        "__THEME_TOKEN_IDS__",
        &serde_json::to_string(daena_plugin_api::THEME_TOKEN_IDS).unwrap_or_else(|_| "[]".into()),
    )
}

fn plugin_appearance_for_theme(
    theme: settings::ThemePreference,
) -> daena_plugin_api::PluginAppearance {
    let (preference, resolved, mode) = match theme {
        settings::ThemePreference::Light => (
            daena_plugin_api::AppearancePreference::Light,
            daena_plugin_api::AppearanceResolved::Light,
            daena_plugin_api::ThemeMode::Light,
        ),
        settings::ThemePreference::Dark => (
            daena_plugin_api::AppearancePreference::Dark,
            daena_plugin_api::AppearanceResolved::Dark,
            daena_plugin_api::ThemeMode::Dark,
        ),
        settings::ThemePreference::System => (
            daena_plugin_api::AppearancePreference::System,
            daena_plugin_api::AppearanceResolved::Light,
            daena_plugin_api::ThemeMode::Light,
        ),
    };
    daena_plugin_api::PluginAppearance {
        preference,
        resolved,
        pack: None,
        tokens: daena_plugin_api::builtin_theme_tokens(mode),
    }
}

fn current_plugin_appearance() -> daena_plugin_api::PluginAppearance {
    PLUGIN_APPEARANCE
        .get()
        .and_then(|state| state.lock().ok().map(|guard| guard.clone()))
        .unwrap_or_else(daena_plugin_api::builtin_plugin_appearance)
}

fn plugin_language_script() -> String {
    let language = PLUGIN_LANGUAGE
        .lock()
        .ok()
        .map(|stored| stored.clone())
        .unwrap_or_default();
    let language = if language.is_empty() { "en" } else { &language };
    let json = serde_json::to_string(language).expect("language serializes as JSON");
    format!(
        r#"(function (language) {{
  window.__DAENA_DISPLAY_LANGUAGE__ = language;
  function apply() {{
    document.documentElement.lang = window.__DAENA_DISPLAY_LANGUAGE__;
    window.dispatchEvent(new Event("daena:language"));
  }}
  if (document.documentElement) apply();
  else document.addEventListener("DOMContentLoaded", apply, {{ once: true }});
}})({json});"#
    )
}

fn valid_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

#[tauri::command]
fn plugin_language_sync(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    language: String,
    menu: Option<std::collections::HashMap<String, String>>,
    window_titles: BTreeMap<String, PluginWindowTitle>,
) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    let _ = menu;
    if webview.label() != "main" {
        return Err("only the main window may change the display language".into());
    }
    if !valid_language_tag(&language) {
        return Err("invalid display language".into());
    }
    *PLUGIN_LANGUAGE
        .lock()
        .map_err(|_| "language lock poisoned".to_string())? = language;
    let script = plugin_language_script();
    for (label, webview) in app.webviews() {
        if label.starts_with("plugin:") {
            let _ = webview.eval(&script);
        }
    }
    let mut errors: Vec<String> = Vec::new();
    #[cfg(target_os = "macos")]
    if let Err(error) = app_menu::sync_language(&app, menu.as_ref()) {
        errors.push(error.to_string());
    }
    let previous = {
        let mut titles = PLUGIN_TITLES
            .lock()
            .map_err(|_| "language lock poisoned".to_string())?;
        std::mem::replace(&mut *titles, window_titles.clone())
    };
    for (id, localized) in &window_titles {
        if let Some(window) = app.get_webview_window(&plugin_window_label(id)) {
            match window.title() {
                Ok(current) => {
                    if current == localized.source
                        || previous.get(id).is_some_and(|old| old.title == current)
                    {
                        if let Err(error) = window.set_title(&localized.title) {
                            errors.push(error.to_string());
                        }
                    }
                }
                Err(error) => errors.push(error.to_string()),
            }
        }
    }
    for (id, old) in &previous {
        if window_titles.contains_key(id) {
            continue;
        }
        if let Some(window) = app.get_webview_window(&plugin_window_label(id)) {
            if window.title().ok().as_deref() == Some(old.title.as_str()) {
                if let Err(error) = window.set_title(&old.source) {
                    errors.push(error.to_string());
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn plugin_webview_init_script(catalogs: Option<&daena_plugin_host::package::PluginCatalogs>) -> String {
    // Parse JSON as data, including message keys such as "__proto__".
    let catalogs = catalogs.map(|catalogs| {
        let json = serde_json::to_string(catalogs).expect("translation catalog serializes");
        let literal = serde_json::to_string(&json).expect("JSON string serializes");
        format!("window.__DAENA_PLUGIN_CATALOGS__ = JSON.parse({literal});")
    }).unwrap_or_default();
    let json = serde_json::to_string(&current_plugin_appearance()).unwrap_or_else(|_| "{}".into());
    format!(
        "{PLUGIN_WEBVIEW_ISOLATION_SCRIPT}\n{catalogs}\n{}\n{}({json});",
        plugin_language_script(),
        plugin_appearance_apply_js()
    )
}

fn push_appearance_to_plugin_webviews(
    app: &tauri::AppHandle,
    appearance: &daena_plugin_api::PluginAppearance,
) {
    let Ok(json) = serde_json::to_string(appearance) else {
        return;
    };
    let script = format!("{}({json});", plugin_appearance_apply_js());
    for (label, webview) in app.webviews() {
        if label.starts_with("plugin:") {
            let _ = webview.eval(&script);
        }
    }
}

/// Set during `setup` so the custom protocol handler (which does not receive
/// an `AppHandle`) can forward plugin state events to the shell.
static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();
static ATLAS_JOBS: OnceLock<SharedAtlasJobs> = OnceLock::new();

fn trusted_shell() -> AuthorityContext {
    AuthorityContext::trusted_shell()
}

fn flush_checkpoint_for_shared_core(core: &SharedCore, reason: &'static str) -> Result<(), String> {
    let session = current_session(core)?;
    let handle = {
        let service = session
            .core
            .lock()
            .map_err(|_| "core lock poisoned".to_string())?;
        if service.info().is_none() {
            return Ok(());
        }
        service
            .project(trusted_shell())
            .map_err(|error| error.to_string())?
            .checkpoint_handle()
            .map_err(|error| error.to_string())?
    };
    handle
        .flush_checkpoint(reason)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

async fn with_core<T, F>(state: tauri::State<'_, SharedCore>, operation: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&mut CoreService) -> Result<T, CoreError> + Send + 'static,
{
    let guard = begin_project_command()?;
    let lifecycle = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let session = lifecycle
            .lock()
            .map_err(|_| CoreError::Conflict("project lifecycle lock poisoned".into()))?
            .clone();
        let mut core = session
            .core
            .lock()
            .map_err(|_| CoreError::Conflict("core lock poisoned".into()))?;
        operation(&mut core)
    })
    .await
    .map_err(|error| format!("core worker failed: {error}"))?
    .map_err(|error| error.to_string())
}

async fn flush_project_checkpoint(
    state: tauri::State<'_, SharedCore>,
    reason: &'static str,
) -> Result<(), String> {
    flush_project_checkpoint_for_shared_core(state.inner().clone(), reason).await
}

async fn startup_checkpoint(core: SharedCore) -> Result<(), String> {
    if let Err(error) =
        flush_project_checkpoint_for_shared_core(core.clone(), "project startup synchronization")
            .await
    {
        // A recorded export failure belongs in the open project's review UI.
        // A failed session or unavailable worker still fails the open command.
        if !current_info(&core)?.is_some_and(|info| info.sync.export_error.is_some()) {
            return Err(error);
        }
    }
    Ok(())
}

async fn flush_project_checkpoint_for_shared_core(
    core: SharedCore,
    reason: &'static str,
) -> Result<(), String> {
    let handle = tauri::async_runtime::spawn_blocking(
        move || -> Result<Option<CheckpointHandle>, String> {
            let session = current_session(&core)?;
            let service = session
                .core
                .lock()
                .map_err(|_| "core lock poisoned".to_string())?;
            if service.info().is_none() {
                return Ok(None);
            }
            Ok(Some(
                service
                    .project(trusted_shell())
                    .map_err(|error| error.to_string())?
                    .checkpoint_handle()
                    .map_err(|error| error.to_string())?,
            ))
        },
    )
    .await
    .map_err(|error| format!("checkpoint handle worker failed: {error}"))??;
    let Some(handle): Option<CheckpointHandle> = handle else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || handle.flush_checkpoint(reason))
        .await
        .map_err(|error| format!("checkpoint worker failed: {error}"))?
        .map(|_| ())
        .map_err(|error| error.to_string())
}

async fn with_read_project<T, F>(
    state: tauri::State<'_, SharedCore>,
    operation: F,
) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&ProjectStore) -> Result<T, CoreError> + Send + 'static,
{
    with_shared_read_project(state.inner().clone(), operation).await
}

async fn with_shared_read_project<T, F>(lifecycle: SharedCore, operation: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&ProjectStore) -> Result<T, CoreError> + Send + 'static,
{
    let guard = begin_project_command()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let session = lifecycle
            .lock()
            .map_err(|_| CoreError::Conflict("project lifecycle lock poisoned".into()))?
            .clone();
        let (root, database_epoch) = {
            let core = session
                .core
                .lock()
                .map_err(|_| CoreError::Conflict("core lock poisoned".into()))?;
            let project = core.project(trusted_shell())?;
            if let Some(info) = project.info() {
                (info.root, project.database_epoch().to_string())
            } else {
                // In-memory project: run operation directly on the session connection (TAURI-04)
                return operation(project);
            }
        };
        let project = {
            let mut pool = session
                .read_pool
                .lock()
                .map_err(|_| CoreError::Conflict("read connection pool poisoned".into()))?;
            pool.retain(|project| project.database_epoch() == database_epoch);
            pool.pop()
        }
        .map_or_else(|| ProjectStore::open_read_only(&root), Ok)?;
        let result = operation(&project);
        let mut pool = session
            .read_pool
            .lock()
            .map_err(|_| CoreError::Conflict("read connection pool poisoned".into()))?;
        if pool.len() < READ_CONNECTION_POOL_CAPACITY {
            pool.push(project);
        }
        result
    })
    .await
    .map_err(|error| format!("read worker failed: {error}"))?
    .map_err(|error| error.to_string())
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {name}! You've been greeted from Rust!")
}

#[tauri::command]
fn app_version() -> String {
    crate::version::current().to_string()
}

fn require_settings_shell<R: tauri::Runtime>(webview: &tauri::Webview<R>) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("Only the application shell can manage settings".into());
    }
    Ok(())
}

#[tauri::command]
fn settings_get(
    webview: tauri::Webview,
    settings: tauri::State<'_, SharedSettings>,
) -> Result<AppSettings, String> {
    require_settings_shell(&webview)?;
    settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .load()
}

#[tauri::command]
fn settings_update(
    webview: tauri::Webview,
    settings: tauri::State<'_, SharedSettings>,
    downloads: tauri::State<'_, app_update::download::Downloads>,
    update: AppSettingsUpdate,
) -> Result<AppSettings, String> {
    require_settings_shell(&webview)?;
    let _guard = begin_project_command()?;
    if let Some(patch) = update.ai.as_ref().and_then(|ai| ai.provider.as_ref()) {
        if patch.expected.is_none()
            || patch.id.is_some()
            || patch.name.is_some()
            || patch.adapter.is_some()
            || patch.endpoint.is_some()
        {
            return Err("Select a saved AI provider before editing its preferences".into());
        }
    }
    if let Some(channel) = update
        .general
        .as_ref()
        .and_then(|general| general.appearance.as_ref())
        .and_then(|appearance| appearance.update_channel)
    {
        downloads.change_channel(channel);
    }
    settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .update(update)
}

#[tauri::command]
fn plugin_appearance_sync(
    app: tauri::AppHandle,
    appearance_state: tauri::State<'_, SharedAppearance>,
    appearance: daena_plugin_api::PluginAppearance,
) -> Result<(), String> {
    let appearance = daena_plugin_api::sanitize_plugin_appearance(appearance)
        .map_err(|error| error.to_string())?;
    {
        let mut stored = appearance_state
            .lock()
            .map_err(|_| "appearance lock poisoned".to_string())?;
        *stored = appearance.clone();
    }
    push_appearance_to_plugin_webviews(&app, &appearance);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let core = new_shared_core();
    let plugins = Arc::new(Mutex::new(
        bundled_plugin_host(core.clone())
            .expect("canonical bundled plugin manifests must validate"),
    ));
    let protocol_core = core.clone();
    let protocol_plugins = plugins.clone();
    let icon_protocol_core = core.clone();
    let icon_protocol_plugins = plugins.clone();
    let transfers = Arc::new(Mutex::new(BinaryTransferManager::default()));
    let protocol_transfers = transfers.clone();
    let physical_jobs = Arc::new(Mutex::new(PhysicalJobManager::default()));
    let atlas_jobs = Arc::new(Mutex::new(atlas_jobs::AtlasJobManager::default()));
    let _ = ATLAS_JOBS.set(atlas_jobs.clone());
    let atlas_studio = Arc::new(Mutex::new(atlas_studio::AtlasStudioManager::default()));
    let _ = ATLAS_STUDIO.set(atlas_studio.clone());
    let external_imports = Arc::new(Mutex::new(
        external_import_jobs::ExternalImportJobManager::default(),
    ));
    let image_jobs = Arc::new(Mutex::new(
        image_generation::ImageGenerationManager::default(),
    ));
    let _ = EXTERNAL_IMPORTS.set(external_imports.clone());
    let protocol_studio = atlas_studio.clone();
    let protocol_studio_core = core.clone();
    let protocol_ai_runtime = Arc::new(Mutex::new(ai::AiRuntime::default()));
    let appearance = Arc::new(Mutex::new(daena_plugin_api::builtin_plugin_appearance()));
    let _ = PLUGIN_APPEARANCE.set(appearance.clone());
    let startup_plugins = plugins.clone();
    let watcher = Arc::new(Mutex::new(ProjectWatcher::default()));
    let ai_runtime = protocol_ai_runtime.clone();
    let index_core = core.clone();
    let index_runtime = ai_runtime.clone();
    let builder = tauri::Builder::default();
    // macOS replaces tauri's default menu so that Quit runs the close handshake (see app_menu.rs).
    // Other platforms have no menu, as before.
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(app_menu::build_macos_menu)
        .on_menu_event(app_menu::on_menu_event);
    builder
        .setup(move |app| {
            app_update::download::setup(app)?;
            #[cfg(target_os = "macos")]
            app_menu::install_move_repeat_filter();
            let _ = APP_HANDLE.set(app.handle().clone());
            set_checkpoint_export_status_listener(Some(Arc::new(|| {
                if let Some(app) = APP_HANDLE.get() {
                    let _ = app.emit("project-checkpoint-export-status", ());
                }
            })));
            let app_data = app
                .path()
                .app_data_dir()
                .map_err(|error| error.to_string())?;
            app.manage(app_update::install::Startup::read(&app_data));
            if let Ok(cache) = app.path().app_cache_dir() {
                let _ = daena_core::cleanup_snapshot_cache(&cache.join("snapshot-readers"));
            }
            let settings_store = SettingsStore::new(&app_data);
            if let Ok(settings) = settings_store.load() {
                if let Some(state) = PLUGIN_APPEARANCE.get() {
                    if let Ok(mut stored) = state.lock() {
                        *stored = plugin_appearance_for_theme(settings.general.appearance.theme);
                    }
                }
            }
            let settings: SharedSettings = Arc::new(Mutex::new(settings_store));
            ai::start_index_scheduler(index_core, index_runtime, settings.clone());
            app.manage(settings);
            let install_root = app_data.join("plugins");
            let state_path = app_data.join("plugin-state.json");
            let rejected = startup_plugins
                .lock()
                .map_err(|_| "plugin host lock poisoned".to_string())?
                .load_installed_packages(
                    &install_root,
                    state_path,
                    ArchiveLimits::default(),
                    VerificationPolicy::from_install_root(&install_root, false)
                        .map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())?;
            for error in rejected {
                eprintln!("ignoring rejected installed plugin package: {error}");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Always held open here. The shell confirms or cancels through app_close_confirm and
                // app_close_cancel; the fallback timer covers a shell that never answers (see app_close.rs).
                api.prevent_close();
                app_close::on_close_requested(window);
            }
        })
        .register_uri_scheme_protocol("plugin", move |ctx, request| {
            plugin_protocol_response(
                ctx.webview_label(),
                &request,
                &protocol_core,
                &protocol_plugins,
                &protocol_transfers,
                &protocol_ai_runtime,
            )
        })
        .register_uri_scheme_protocol("plugin-icon", move |ctx, request| {
            plugin_icon_response(
                ctx.webview_label(),
                &request,
                &icon_protocol_core,
                &icon_protocol_plugins,
            )
        })
        .register_asynchronous_uri_scheme_protocol(
            "atlas-studio",
            move |ctx, request, responder| {
                let studio = protocol_studio.clone();
                let core = protocol_studio_core.clone();
                let label = ctx.webview_label().to_string();
                tauri::async_runtime::spawn_blocking(move || {
                    responder.respond(atlas_studio::protocol_response(
                        &studio, &core, &request, &label,
                    ));
                });
            },
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(core)
        .manage(plugins)
        .manage(transfers)
        .manage(physical_jobs)
        .manage(atlas_jobs)
        .manage(atlas_studio)
        .manage(external_imports)
        .manage(watcher)
        .manage(ai_runtime)
        .manage(image_jobs)
        .manage(appearance)
        .invoke_handler(tauri::generate_handler![
            greet,
            app_version,
            app_update::app_check_update,
            app_update::download::app_download_update,
            app_update::download::app_cancel_update,
            app_update::install::app_update_outcome,
            app_close::app_prepare_update,
            app_close::app_cancel_install,
            app_close::app_install_update,
            settings_get,
            settings_update,
            plugin_appearance_sync,
            plugin_language_sync,
            ai::ai_provider_status,
            ai::ai_provider_models,
            ai::ai_provider_connect,
            ai::connections::ai_save_connection,
            ai::connections::ai_select_connection,
            ai::connections::ai_test_connection,
            ai::connections::ai_connection_key,
            project_set_ai_enabled,
            project_set_theme_pack,
            project_ai_prompts_get,
            project_ai_prompts_set,
            ai::ai_remote_set_consent,
            ai::ai_index_status,
            ai::ai_index_rebuild,
            ai::ai_index_cancel,
            ai::ai_index_search,
            ai::ai_generate_text,
            ai::ai_generate_structured,
            ai::ai_cancel_text,
            ai::ai_poll_text,
            image_generation::image_provider_status,
            image_generation::image_provider_discover,
            image_generation::image_generate_start,
            image_generation::image_generation_status,
            image_generation::image_generation_cancel,
            image_generation::image_candidate_bytes,
            image_generation::image_candidate_accept,
            image_generation::image_candidate_discard,
            image_generation::image_generation_discard,
            git_tool_info,
            open_external_url,
            plugin_bootstrap,
            plugin_rpc,
            plugin_open_webview,
            plugin_mount_webview,
            plugin_webview_post,
            plugin_take_text_transfer,
            focus_tab_group,
            plugin_set_webview_visible,
            plugin_suspend_webview,
            plugin_resize_webview,
            plugin_unmount_webview,
            plugin_host_view_data,
            plugin_host_view_set_field,
            plugin_host_invoke_command,
            plugin_close_webview,
            plugin_close_all_webviews,
            module_list_manifests,
            module_schema_overlay_get,
            module_schema_editor_load,
            module_schema_overlay_preview,
            module_schema_overlay_set,
            module_enable,
            module_disable,
            plugin_install_package,
            plugin_review_package,
            plugin_refresh_registry,
            plugin_registry_catalog,
            plugin_prepare_catalog_package,
            plugin_discard_prepared_package,
            plugin_upgrade,
            plugin_upgrade_plan,
            plugin_rollback,
            plugin_review_uninstall,
            plugin_uninstall_code,
            plugin_delete_data,
            plugin_admin_view,
            plugin_retry,
            trusted_module_rpc,
            project_save_lexicon_json,
            project_open,
            project_inspect_directory,
            project_open_directory,
            project_new,
            project_create_example_copy,
            project_close,
            app_close::app_close_ack,
            app_close::app_close_confirm,
            app_close::app_close_cancel,
            project_info,
            project_import_checkpoint,
            project_review_checkpoint,
            project_resolve_checkpoint,
            project_recover_portable_copy,
            external_import_jobs::project_external_importers,
            external_import_jobs::project_external_import_select_source,
            external_import_jobs::project_external_import_analyze_begin,
            external_import_jobs::project_external_import_analysis_status,
            external_import_jobs::project_external_import_analysis_cancel,
            external_import_jobs::project_external_import_analysis_page,
            external_import_jobs::project_external_import_candidate_plan,
            external_import_jobs::project_external_import_validate,
            external_import_jobs::project_external_import_commit,
            project_save_recovery_copy,
            project_git_status,
            project_git_review_conflict,
            project_git_resolve_conflict,
            project_git_finish_merge,
            project_git_preflight,
            project_git_staging_preview,
            project_git_init,
            project_git_log,
            project_git_open_snapshot,
            project_git_snapshot_map_asset,
            project_git_inspect_snapshot,
            project_git_cancel_snapshot,
            project_git_commit,
            project_git_super_squash,
            project_git_show_tree,
            project_git_show_message,
            project_git_show_changes,
            project_git_show_diff,
            project_git_worktree_diff,
            project_git_show_file,
            project_git_reset_hard,
            project_git_remote_list,
            project_git_remote_add,
            project_git_remote_set_url,
            project_git_remote_remove,
            project_git_check_destination,
            project_git_backup_now,
            project_git_backup_status,
            project_git_set_automatic_backup,
            project_git_run_pending_backup,
            project_git_push,
            project_git_restore_from_upstream,
            project_open_memory,
            project_open_default,
            project_create_entity,
            project_list_entities,
            project_replace_record_string_field,
            project_get_entity,
            project_query_entities,
            project_search,
            project_search_map_features,
            project_update_entity,
            project_delete_entity,
            project_restore_entity,
            project_purge_entity,
            project_save_document,
            project_save_entry,
            project_entry_save_receipt,
            project_list_documents,
            project_document_backlinks,
            project_set_field,
            project_list_fields,
            project_create_relationship,
            project_update_relationship,
            project_list_relationships,
            project_list_map_locations,
            project_upsert_map_location,
            project_unlink_map_location,
            maps_navigation,
            maps_recovery_list,
            maps_recovery_restore,
            project_register_asset,
            project_register_asset_file,
            project_list_assets,
            project_list_shared_assets,
            project_import_image_map_file,
            project_attach_map_raster_asset,
            project_duplicate_map_raster_asset,
            project_import_vector_map_file,
            project_save_map_canvas,
            canvas_export::project_export_map_canvas,
            project_canvas_maps,
            project_preview_canvas_file,
            project_validate_canvas_vectors,
            project_accept_vector_map,
            project_physical_generate,
            project_physical_status,
            project_physical_cancel,
            project_physical_preview,
            project_physical_preview_loaded,
            project_physical_climate,
            project_physical_hydrology,
            project_physical_hazards,
            project_physical_accept,
            project_physical_receipt,
            project_replace_vector_source,
            project_apply_map_edit,
            project_create_vector_layer,
            project_delete_vector_layer,
            maps_recovery_export,
            project_physical_derived_geojson,
            project_physical_derived_climate,
            project_physical_derived_hydrology,
            project_physical_derived_hazards,
            project_physical_derived_epoch,
            project_physical_find_place,
            project_physical_suggest_routes,
            project_physical_propose_region,
            project_physical_materialize_events,
            project_physical_clear_epoch_cache,
            atlas_jobs::project_atlas_capabilities,
            atlas_jobs::project_atlas_preview_begin,
            atlas_jobs::project_atlas_render_begin,
            atlas_jobs::project_atlas_job_status,
            atlas_jobs::project_atlas_job_cancel,
            atlas_jobs::project_atlas_artifact_save,
            atlas_jobs::project_atlas_artifact_discard,
            atlas_studio::project_atlas_studio_open,
            atlas_studio::project_atlas_studio_close,
            atlas_studio::project_atlas_studio_status,
            atlas_studio::project_atlas_studio_regenerate_cache,
            atlas_studio::project_atlas_studio_inspect,
            atlas_studio::project_atlas_studio_propose_region,
            project_read_asset_bytes,
            project_read_asset_bytes_by_path,
            project_get_asset_by_path,
            project_create_raster_layer,
            project_create_semantic_layer,
            project_update_map_layer,
            project_delete_raster_layer,
            project_delete_semantic_layer,
            project_replace_asset_bytes,
            project_replace_asset_file,
            project_update_asset_metadata,
            project_delete_asset,
            project_map_location_projection,
            project_query_map_locations,
            project_backup,
            project_export_markdown,
            project_export_wiki_page,
            project_recovery_backup,
            project_restore_recovery_backup,
            project_restore_recovery_copy,
            project_plugin_backups,
            project_restore_plugin_backup_copy,
            project_restore,
            project_restore_payload,
            project_rebuild_search,
            project_seed_example,
            migration_validate,
            migration_apply,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                app_close::on_exit_requested(app_handle, &api);
            }
        });
}

#[cfg(test)]
mod tests;
