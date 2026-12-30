//! Close handshake for the main window, and the exit request that follows it.
//!
//! Every close request of the main window is held open. The shell saves what it is editing and then
//! answers. It acknowledges first (`app_close_ack`), which shows it is alive and working on the request.
//! It then ends the request with `app_close_confirm` (close the window now) or `app_close_cancel` (keep it
//! open). Until the shell acknowledges, the request sits on a fallback timer of `CLOSE_CONFIRM_TIMEOUT`,
//! which offers a native decision if the shell never responds. After acknowledgement only a repeated close
//! request can offer the native override, never the timer alone.
//!
//! A request is only pending until the shell answers, so project saves keep working while the shell
//! flushes. `CLOSE_IN_PROGRESS` is raised when the close starts (confirmed by the shell or the author), and from then on
//! project commands are refused, which is what stops a save from racing the project teardown.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use tauri::{ExitRequestApi, Manager};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};
use uuid::Uuid;

use crate::ai::SharedAiRuntime;
use crate::app_update::{
    download::{installed_bundle, Downloads},
    install::handoff,
};
use crate::image_generation::SharedImageGeneration;
use crate::project_commands::close_project_for_app;
use crate::watcher::SharedProjectWatcher;
use crate::{
    wait_for_project_commands, CloseWorkerGuard, SharedCore, SharedPhysicalJobs, SharedPluginHost,
    CLOSE_IN_PROGRESS, ON_CLOSE_THREAD,
};

/// How long a held close request waits for the shell to acknowledge it before asking the author.
pub(crate) const CLOSE_CONFIRM_TIMEOUT: Duration = Duration::from_secs(8);

/// Set just before destroying the main window or requesting a verified
/// installer restart. Neither exit should be routed back into a close.
static EXIT_FROM_CONFIRMED_CLOSE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    PreparingUpdate { id: Uuid, ticket: Uuid },
    Pending,
    InProgress,
}

/// The handshake as plain state, with no clock and no Tauri handles.
///
/// `request` returns the generation that the fallback timer must carry back to `timeout_decision`. Each request
/// gets a new generation, so a timer left over from a cancelled request cannot close a later one.
#[derive(Debug)]
pub(crate) struct CloseHandshake {
    stage: Stage,
    generation: u64,
    acknowledged: bool,
    repeat_ready: bool,
}

impl CloseHandshake {
    pub(crate) const fn new() -> Self {
        Self {
            stage: Stage::Idle,
            generation: 0,
            acknowledged: false,
            repeat_ready: false,
        }
    }

    /// Records a close request. Returns the generation for the fallback timer, or `None` when a close is
    /// already pending or in progress, in which case the caller only keeps the window open.
    pub(crate) fn request(&mut self) -> Option<u64> {
        // A real Quit supersedes an outstanding update prompt/save. Even
        // the native fallback can then authorize only an ordinary exit.
        if !matches!(self.stage, Stage::Idle | Stage::PreparingUpdate { .. }) {
            return None;
        }
        self.generation += 1;
        self.stage = Stage::Pending;
        self.acknowledged = false;
        self.repeat_ready = false;
        Some(self.generation)
    }

    fn prepare_update(&mut self, id: Uuid) -> Option<Uuid> {
        if self.stage != Stage::Idle {
            return None;
        }
        let ticket = Uuid::new_v4();
        self.stage = Stage::PreparingUpdate { id, ticket };
        Some(ticket)
    }

    fn answer_update(&mut self, ticket: Uuid, approved: bool) -> Option<Uuid> {
        let Stage::PreparingUpdate {
            id,
            ticket: pending,
        } = self.stage
        else {
            return None;
        };
        if ticket != pending {
            return None;
        }
        self.stage = if approved {
            Stage::InProgress
        } else {
            Stage::Idle
        };
        approved.then_some(id)
    }

    /// The shell is alive and working on the request for `generation`. The fallback timer is disarmed, so
    /// the request now ends only in confirm or cancel. Returns false for a stale generation or when no
    /// request is pending.
    pub(crate) fn acknowledge(&mut self, generation: u64) -> bool {
        if self.stage == Stage::Pending && self.generation == generation {
            self.acknowledged = true;
            return true;
        }
        false
    }

    /// The generation of the request that is pending, if any.
    pub(crate) fn pending_generation(&self) -> Option<u64> {
        (self.stage == Stage::Pending).then_some(self.generation)
    }

    /// The shell saved and allows the close. Returns true only for the call that starts it.
    pub(crate) fn confirm(&mut self) -> bool {
        self.start_close(self.generation)
    }

    /// The shell keeps the window open. Has no effect once the close has started.
    pub(crate) fn cancel(&mut self) {
        if self.stage == Stage::Pending {
            self.stage = Stage::Idle;
        }
    }

    pub(crate) fn awaiting_shell(&self, generation: u64) -> bool {
        self.pending_generation() == Some(generation) && !self.acknowledged
    }

    // Allow an escape from an editor which acknowledged but then hung.
    // A slow save or a leave prompt must never time out on its own.
    pub(crate) fn timer_fired(&mut self, generation: u64) -> bool {
        if self.pending_generation() == Some(generation) && self.acknowledged {
            self.repeat_ready = true;
        }
        self.awaiting_shell(generation)
    }

    pub(crate) fn repeated_request(&mut self) -> Option<u64> {
        if self.repeat_ready && self.stage == Stage::Pending && self.acknowledged {
            self.repeat_ready = false;
            return Some(self.generation);
        }
        None
    }

    pub(crate) fn repeated_decision(&mut self, generation: u64, discard: bool) -> bool {
        if self.pending_generation() != Some(generation) || !self.acknowledged {
            return false;
        }
        if discard {
            self.start_close(generation)
        } else {
            self.repeat_ready = true;
            false
        }
    }

    // The shell may have acknowledged, cancelled or started a new request
    // while the native dialog was visible.
    pub(crate) fn timeout_decision(&mut self, generation: u64, discard: bool) -> bool {
        if !self.awaiting_shell(generation) {
            self.timer_fired(generation);
            return false;
        }
        if !discard {
            self.cancel();
            return false;
        }
        self.start_close(generation)
    }

    /// The close started but the window could not be destroyed, so requests and saves work again.
    pub(crate) fn abandon(&mut self) {
        if self.stage == Stage::InProgress {
            self.stage = Stage::Idle;
        }
    }

    fn start_close(&mut self, generation: u64) -> bool {
        if self.stage == Stage::Pending && self.generation == generation {
            self.stage = Stage::InProgress;
            return true;
        }
        false
    }

    #[cfg(test)]
    pub(crate) fn is_pending(&self) -> bool {
        self.stage == Stage::Pending
    }

    #[cfg(test)]
    pub(crate) fn is_in_progress(&self) -> bool {
        self.stage == Stage::InProgress
    }

    #[cfg(test)]
    pub(crate) fn is_acknowledged(&self) -> bool {
        self.acknowledged
    }
}

/// Process-wide handshake. Every transition that starts or ends a close goes through the helpers below,
/// so `CLOSE_IN_PROGRESS` always agrees with the stage.
static APP_CLOSE: Mutex<CloseHandshake> = Mutex::new(CloseHandshake::new());

fn handshake() -> MutexGuard<'static, CloseHandshake> {
    APP_CLOSE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn request_close() -> Option<u64> {
    handshake().request()
}

/// Acknowledges the request that is pending now. Returns false when nothing is pending.
pub(crate) fn acknowledge_close() -> bool {
    let mut state = handshake();
    match state.pending_generation() {
        Some(generation) => state.acknowledge(generation),
        None => false,
    }
}

pub(crate) fn confirm_close() -> bool {
    let mut state = handshake();
    let started = state.acknowledged && state.confirm();
    if started {
        CLOSE_IN_PROGRESS.store(true, Ordering::Release);
    }
    started
}

pub(crate) fn cancel_close() {
    handshake().cancel();
}

fn answer_timeout(generation: u64, discard: bool, repeated: bool) -> bool {
    let mut state = handshake();
    let started = if repeated {
        state.repeated_decision(generation, discard)
    } else {
        state.timeout_decision(generation, discard)
    };
    if started {
        CLOSE_IN_PROGRESS.store(true, Ordering::Release);
    }
    started
}

/// Ends a close that did not destroy the window. Also used when the close worker exits without
/// scheduling the destroy.
pub(crate) fn abandon_close() {
    let mut state = handshake();
    state.abandon();
    CLOSE_IN_PROGRESS.store(false, Ordering::Release);
    EXIT_FROM_CONFIRMED_CLOSE.store(false, Ordering::Release);
}

/// Called from the window event handler after `prevent_close`. Holds the request open and arms the
/// fallback unless the request is already pending or closing.
pub(crate) fn on_close_requested(window: &tauri::Window) {
    let (generation, repeated) = match request_close() {
        Some(generation) => (generation, false),
        None => match handshake().repeated_request() {
            Some(generation) => (generation, true),
            None => return,
        },
    };
    let app = window.app_handle().clone();
    let window = window.clone();
    thread::spawn(move || {
        if !repeated {
            thread::sleep(CLOSE_CONFIRM_TIMEOUT);
            if !handshake().timer_fired(generation) {
                return;
            }
        } else if handshake().pending_generation() != Some(generation) {
            return;
        }
        const QUIT: &str = "Quit without drafts";
        let answer = app.dialog()
            .message("The editor has not confirmed that your drafts are saved. Quitting can lose unsaved text and plugin edits.")
            .parent(&window)
            .title("Editor not responding")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::YesNoCancelCustom(
                if repeated {"Keep waiting"} else {"Keep open"}.into(),
                QUIT.into(),
                "Cancel".into(),
            ))
            .blocking_show_with_result();
        let discard =
            answer == MessageDialogResult::No || answer == MessageDialogResult::Custom(QUIT.into());
        if answer_timeout(generation, discard, repeated) {
            if let Err(error) = run_confirmed_close(app.clone(), window.clone(), None) {
                app.dialog()
                    .message(error)
                    .parent(&window)
                    .title("Window kept open")
                    .blocking_show();
            }
        }
    });
}

pub(crate) fn project_folder_missing(root: &str) -> bool {
    let path = std::path::Path::new(root);
    path.is_absolute() && matches!(path.try_exists(), Ok(false))
}

pub(crate) fn require_checkpoint(root: &str, discard_root: Option<&str>) -> Result<bool, String> {
    match (project_folder_missing(root), discard_root) {
        (true, Some(confirmed)) if confirmed == root => Ok(false),
        (_, Some(_)) => Err("The project folder changed. Retry closing the project.".into()),
        (true, None) => Err(format!("The project folder is missing at {root}.")),
        (false, None) => Ok(true),
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum CloseAction {
    Retry,
    Recovery,
    DiscardMissing(String),
    Cancel,
}

pub(crate) fn finish_close(
    failed_save_root: Option<&str>,
    mut close: impl FnMut(Option<&str>) -> Result<(), String>,
    mut decide: impl FnMut(&str) -> CloseAction,
    recover: impl FnOnce() -> Result<String, String>,
) -> Result<(), String> {
    // A failed draft must go back through the editor guards after restoration.
    // Only explicit abandonment of the same absent project can end this request.
    if let Some(root) = failed_save_root {
        let error = "A draft could not be saved. Restore the project folder and try closing again.";
        return match decide(error) {
            CloseAction::DiscardMissing(confirmed) if confirmed == root => close(Some(root)),
            _ => Err(error.into()),
        };
    }
    while let Err(error) = close(None) {
        match decide(&error) {
            CloseAction::Retry => continue,
            CloseAction::DiscardMissing(root) => return close(Some(&root)),
            CloseAction::Cancel => return Err(error),
            CloseAction::Recovery => {
                let message = match recover() {
                    Ok(path) => format!(
                        "A recovery copy of committed changes was saved at {path}. The project remains open."
                    ),
                    Err(reason) => format!(
                        "Recovery copy failed: {reason}. Original close error: {error}"
                    ),
                };
                return Err(message);
            }
        }
    }
    Ok(())
}

fn start_close_worker() -> CloseWorkerGuard {
    ON_CLOSE_THREAD.with(|flag| flag.set(true));
    let worker = CloseWorkerGuard {
        exit_scheduled: false,
    };
    wait_for_project_commands();
    worker
}

fn teardown(app: &tauri::AppHandle, discard_root: Option<&str>) -> Result<(), String> {
    close_project_for_app(
        app,
        app.state::<SharedCore>().inner(),
        app.state::<SharedPhysicalJobs>().inner(),
        app.state::<SharedPluginHost>().inner(),
        app.state::<SharedAiRuntime>().inner(),
        app.state::<SharedProjectWatcher>().inner(),
        app.state::<SharedImageGeneration>().inner(),
        discard_root,
    )
}

/// Runs on a blocking worker. Only successful teardown permits destruction.
fn run_confirmed_close(
    app: tauri::AppHandle,
    window: tauri::Window,
    failed_save_root: Option<String>,
) -> Result<(), String> {
    let mut close_worker = start_close_worker();
    let core = app.state::<SharedCore>();
    finish_close(
        failed_save_root.as_deref(),
        |discard_root| teardown(&app, discard_root),
        |error| {
            const RETRY: &str = "Retry";
            const QUIT: &str = "Quit without saving";
            let missing = crate::current_session(core.inner())
                .ok()
                .and_then(|session| {
                    let service = session.core.lock().ok()?;
                    let root = service.info()?.root;
                    project_folder_missing(&root).then_some(root)
                });
            if failed_save_root.is_some() && failed_save_root != missing {
                return CloseAction::Cancel;
            }
            let alternative = if missing.is_some() {
                QUIT
            } else {
                "Save recovery copy"
            };
            let message = if let Some(root) = &failed_save_root {
                format!(
                    "A draft could not be saved because the project folder is missing at {root}. Keep the window open, restore the folder and try closing again.\n\nQuitting without saving discards all unsaved drafts and plugin edits. Daena cannot make a recovery copy."
                )
            } else if let Some(root) = &missing {
                format!(
                    "The project folder is missing at {root}. Restore it to this location and retry.\n\nDaena cannot save a recovery copy from the missing folder. Quitting without saving may permanently lose changes."
                )
            } else {
                format!(
                    "{error}\n\nRetry closing or save a recovery copy and keep working. Recovery includes committed data only."
                )
            };
            let answer = app
                .dialog()
                .message(message)
                .parent(&window)
                .title("Could not close the project")
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::YesNoCancelCustom(
                    if failed_save_root.is_some() {
                        "Keep open"
                    } else {
                        RETRY
                    }
                    .into(),
                    alternative.into(),
                    if failed_save_root.is_some() {
                        "Cancel"
                    } else {
                        "Keep open"
                    }
                    .into(),
                ))
                .blocking_show_with_result();
            if answer == MessageDialogResult::Yes
                || answer == MessageDialogResult::Custom(RETRY.into())
            {
                CloseAction::Retry
            } else if answer == MessageDialogResult::No
                || answer == MessageDialogResult::Custom(alternative.into())
            {
                missing.map_or(CloseAction::Recovery, CloseAction::DiscardMissing)
            } else {
                CloseAction::Cancel
            }
        },
        || {
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|error| error.to_string())?;
            let session = crate::current_session(core.inner())?;
            let mut service = session
                .core
                .lock()
                .map_err(|_| "core lock poisoned".to_string())?;
            service
                .project_mut(crate::trusted_shell())
                .and_then(|p| p.recovery_backup_to(dir))
                .map_err(|error| error.to_string())
        },
    )?;
    let (send, receive) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        EXIT_FROM_CONFIRMED_CLOSE.store(true, Ordering::Release);
        let _ = send.send(window.destroy().map_err(|error| error.to_string()));
    })
    .map_err(|error| error.to_string())?;
    receive.recv().map_err(|error| error.to_string())??;
    close_worker.exit_scheduled = true;
    Ok(())
}

/// Whether an exit request should be turned into a close of the main window. Every stage qualifies: while a
/// close is pending the close is just held, and while one is in progress the exit must wait for the teardown
/// to finish. Only an exit that this module started, or one with no main window left, is allowed through.
pub(crate) fn should_intercept_exit(initiated_by_us: bool, main_window_exists: bool) -> bool {
    !initiated_by_us && main_window_exists
}

/// Routes `RunEvent::ExitRequested` through the close handshake.
///
/// Tauri 2.11.6 raises `ExitRequested` from two places only: when the last window is destroyed
/// (`tauri-runtime-wry`, `TaoWindowEvent::Destroyed` with an empty window store), and when the app asks to
/// exit (`RequestExit`, including an updater restart). The macOS Quit menu item does not reach it.
/// The predefined Quit item (`muda`) sends
/// `terminate:` to `NSApp`, and tao 0.35.3 implements no `applicationShouldTerminate:`, so Cmd+Q raises
/// neither `ExitRequested` nor `CloseRequested`.
pub(crate) fn on_exit_requested(app: &tauri::AppHandle, api: &ExitRequestApi) {
    // The main window can own several webviews, even with the plugin hidden.
    let main = app.get_window("main");
    let initiated_by_us = EXIT_FROM_CONFIRMED_CLOSE.load(Ordering::Acquire);
    if !should_intercept_exit(initiated_by_us, main.is_some()) {
        return;
    }
    api.prevent_exit();
    if let Some(window) = main {
        if let Err(error) = window.close() {
            eprintln!("could not route the exit request through the window close: {error}");
        }
    }
}

fn require_main_window(window: &tauri::Window) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("only the main window answers its close request".into())
    }
}

/// The shell has started on the held close request, so the request no longer needs the fallback timer.
/// The shell cannot name the request before its first call, so this acknowledges the request that is
/// pending now. That is the request the handler was started for: a new request can only become pending
/// once the previous one has been cancelled or has ended, and the shell acknowledges first in its handler.
#[tauri::command]
pub(crate) fn app_close_ack(window: tauri::Window) -> Result<(), String> {
    require_main_window(&window)?;
    acknowledge_close()
        .then_some(())
        .ok_or_else(|| "Close request expired".to_string())
}

/// A failed save permits only the missing-folder decision, never a normal close.
#[tauri::command]
pub(crate) async fn app_close_confirm(
    window: tauri::Window,
    app: tauri::AppHandle,
    failed_save_root: Option<String>,
) -> Result<(), String> {
    require_main_window(&window)?;
    if failed_save_root
        .as_deref()
        .is_some_and(|root| !project_folder_missing(root))
    {
        cancel_close();
        return Ok(());
    }
    if confirm_close() {
        return tauri::async_runtime::spawn_blocking(move || {
            run_confirmed_close(app, window, failed_save_root)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    Err("Close request is no longer active".into())
}

/// The shell keeps the window open, either because a save failed or because a leave guard refused.
#[tauri::command]
pub(crate) fn app_close_cancel(window: tauri::Window) -> Result<(), String> {
    require_main_window(&window)?;
    cancel_close();
    Ok(())
}

#[derive(Debug, serde::Serialize, PartialEq)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub(crate) enum InstallError {
    Interrupted,
    #[cfg(target_os = "windows")]
    OtherInstance,
    Stale,
    Close(String),
    Handoff,
}

fn check_install_ready<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), InstallError> {
    if !installed_bundle(app) {
        return Err(InstallError::Stale);
    }
    #[cfg(target_os = "windows")]
    if !crate::app_update::install::windows::can_install() {
        return Err(InstallError::OtherInstance);
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn app_prepare_update<R: tauri::Runtime>(
    webview: tauri::Webview<R>,
    downloads: tauri::State<'_, Downloads>,
    id: Uuid,
) -> Result<Uuid, InstallError> {
    crate::require_settings_shell(&webview).map_err(|_| InstallError::Stale)?;
    if !downloads.verified(id) {
        return Err(InstallError::Stale);
    }
    check_install_ready(webview.app_handle())?;
    handshake()
        .prepare_update(id)
        .ok_or(InstallError::Interrupted)
}

#[tauri::command]
pub(crate) fn app_cancel_install<R: tauri::Runtime>(
    webview: tauri::Webview<R>,
    ticket: Uuid,
) -> Result<(), InstallError> {
    crate::require_settings_shell(&webview).map_err(|_| InstallError::Stale)?;
    handshake().answer_update(ticket, false);
    Ok(())
}

fn finish_update(
    reviewed_root: Option<&str>,
    current_root: Option<&str>,
    close: impl FnOnce() -> Result<(), String>,
    install: impl FnOnce() -> Result<(), ()>,
) -> Result<(), InstallError> {
    if reviewed_root != current_root {
        return Err(InstallError::Interrupted);
    }
    if current_root.is_some() {
        // No recovery, discard or retry can substitute for a clean checkpoint.
        close().map_err(InstallError::Close)?;
    }
    install().map_err(|_| InstallError::Handoff)
}

fn run_update(
    app: tauri::AppHandle,
    id: Uuid,
    reviewed_root: Option<String>,
) -> Result<(), InstallError> {
    let mut worker = start_close_worker();
    let downloads = app.state::<Downloads>();
    // The installation can move or become read-only during the save prompts.
    if !downloads.verified(id) {
        return Err(InstallError::Stale);
    }
    check_install_ready(&app)?;
    let root = crate::current_info(app.state::<SharedCore>().inner())
        .map_err(InstallError::Close)?
        .map(|info| info.root);
    finish_update(
        reviewed_root.as_deref(),
        root.as_deref(),
        || teardown(&app, None),
        || {
            let package = downloads.take_verified(id).ok_or(())?;
            let version = package.version().to_owned();
            let dir = app.path().app_data_dir().map_err(|_| ())?;
            handoff(&dir, &version, || package.install())
        },
    )?;
    // Windows hands restart to the installer and exits inside install().
    // Other desktop targets return and deliver ExitRequested to our run loop.
    worker.exit_scheduled = true;
    EXIT_FROM_CONFIRMED_CLOSE.store(true, Ordering::Release);
    app.request_restart();
    Ok(())
}

#[tauri::command]
pub(crate) async fn app_install_update(
    webview: tauri::Webview,
    ticket: Uuid,
    project_root: Option<String>,
) -> Result<(), InstallError> {
    crate::require_settings_shell(&webview).map_err(|_| InstallError::Stale)?;
    let app = webview.app_handle().clone();
    let id = {
        let mut state = handshake();
        let id = state
            .answer_update(ticket, true)
            .ok_or(InstallError::Interrupted)?;
        CLOSE_IN_PROGRESS.store(true, Ordering::Release);
        id
    };
    tauri::async_runtime::spawn_blocking(move || run_update(app, id, project_root))
        .await
        .map_err(|_| InstallError::Interrupted)?
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn app_update_requires_fresh_intent_and_quit_never_installs() {
        let mut state = CloseHandshake::new();
        let id = Uuid::new_v4();
        let first = state.prepare_update(id).unwrap();
        assert!(!state.confirm());
        assert!(state.prepare_update(id).is_none());
        assert!(state.answer_update(first, false).is_none());
        let second = state.prepare_update(id).unwrap();
        assert!(state.answer_update(first, true).is_none());
        let quit = state.request().unwrap();
        assert!(state.answer_update(second, true).is_none());
        assert!(state.prepare_update(id).is_none());
        assert!(state.timeout_decision(quit, true));
        assert!(state.answer_update(second, true).is_none());
        state.abandon();
        let ticket = state.prepare_update(id).unwrap();
        assert_eq!(state.answer_update(ticket, true), Some(id));
        assert!(state.answer_update(ticket, true).is_none());
        assert!(state.request().is_none());
        assert!(!state.repeated_decision(quit, true));
    }

    #[test]
    fn app_update_requires_clean_teardown_and_skips_absent_project() {
        let root = Some("active");
        let mut starts = 0;
        let mut install = || {
            starts += 1;
            Ok(())
        };
        for error in [
            "missing folder",
            "external edit",
            "saved recovery copy",
            "teardown failed",
        ] {
            let result = finish_update(root, root, || Err(error.into()), &mut install);
            assert_eq!(result, Err(InstallError::Close(error.into())));
        }
        for other in [None, Some("switched")] {
            assert_eq!(
                finish_update(root, other, || panic!(), &mut install),
                Err(InstallError::Interrupted)
            );
        }
        assert_eq!(starts, 0);
        let mut steps = Vec::new();
        finish_update(
            root,
            root,
            || {
                steps.push("closed");
                Ok(())
            },
            || {
                starts += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(steps, ["closed"]);
        assert_eq!(starts, 1);
        assert_eq!(
            finish_update(None, None, || panic!(), || Err(())),
            Err(InstallError::Handoff)
        );
        finish_update(
            None,
            None,
            || panic!(),
            || {
                starts += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(starts, 2);
    }
}
