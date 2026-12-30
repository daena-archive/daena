use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use tauri::{ipc::Channel, utils::config::BundleType, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::{oneshot, Notify};
use uuid::Uuid;

use super::{parse_version, AppUpdateCheck, UpdateChannelPreference, DOWNLOAD_PAGE};

const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;
const MAX_MANIFEST: u64 = 128 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Availability {
    Unsupported,
    Missing,
    Available { id: String },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Failure {
    Stale,
    Busy,
    Network,
    Verification,
    Missing,
    Cancelled,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Progress {
    received: u64,
    total: Option<u64>,
    verifying: bool,
}

pub(crate) fn setup(app: &tauri::App) -> tauri::Result<()> {
    let config = app.config().plugins.0.get("updater").and_then(|value| {
        serde_json::from_value::<tauri_plugin_updater::Config>(value.clone()).ok()
    });
    let configured = config.is_some_and(|c| {
        c.require_signed_version
            && !c.allow_downgrades
            && !c.dangerous_accept_invalid_certs
            && !c.dangerous_accept_invalid_hostnames
            && !c.dangerous_insecure_transport_protocol
            && decode(&c.pubkey).is_some_and(|key| minisign_verify::PublicKey::decode(&key).is_ok())
    });
    let target = if configured
        && !cfg!(debug_assertions)
        && app.package_info().version.to_string() == crate::version::current()
        && installed_bundle(app.handle())
    {
        app.handle()
            .plugin(tauri_plugin_updater::Builder::new().build())?;
        tauri_plugin_updater::target()
    } else {
        None
    };
    app.manage(Downloads {
        target,
        slot: Mutex::default(),
    });
    Ok(())
}

// Both installers rename the current package before writing its replacement.
// The file's mode alone says nothing about the user's access to its parent.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn replaceable(path: &std::path::Path) -> bool {
    use rustix::fs::{access, Access};
    let Some(parent) = path.parent() else {
        return false;
    };
    path.is_absolute()
        && path.symlink_metadata().is_ok_and(|meta| {
            let expected_kind = if cfg!(target_os = "macos") {
                meta.is_dir()
            } else {
                meta.is_file()
            };
            expected_kind && !meta.permissions().readonly()
        })
        && access(path, Access::WRITE_OK).is_ok()
        && access(parent, Access::WRITE_OK | Access::EXEC_OK).is_ok()
}

#[cfg(target_os = "macos")]
fn installed_app_path() -> Option<std::path::PathBuf> {
    let exe = tauri::utils::platform::current_exe().ok()?;
    let bundle = tauri_plugin_updater::extract_path_from_executable(&exe).ok()?;
    (bundle.extension().is_some_and(|ext| ext == "app")
        && !bundle.starts_with("/Volumes")
        && !bundle.iter().any(|part| part == "AppTranslocation")
        && replaceable(&bundle))
    .then_some(bundle)
}

pub(crate) fn installed_bundle<R: tauri::Runtime>(_app: &tauri::AppHandle<R>) -> bool {
    use tauri::utils::platform::bundle_type;
    #[cfg(target_os = "macos")]
    {
        bundle_type() == Some(BundleType::App) && installed_app_path().is_some()
    }
    #[cfg(target_os = "linux")]
    {
        bundle_type() == Some(BundleType::AppImage)
            && _app
                .env()
                .appimage
                .is_some_and(|path| replaceable(std::path::Path::new(&path)))
    }
    #[cfg(target_os = "windows")]
    {
        bundle_type() == Some(BundleType::Nsis)
    }
}

fn decode(encoded: &str) -> Option<String> {
    String::from_utf8(STANDARD.decode(encoded).ok()?).ok()
}

#[derive(Clone)]
struct Offer {
    current: String,
    version: String,
    target: String,
    filename: String,
    size: u64,
}

impl Offer {
    fn new(check: &AppUpdateCheck, target: &str) -> Result<Self, Availability> {
        let suffix = match target {
            "darwin-aarch64" => "macos-aarch64.app.tar.gz".to_string(),
            "windows-x86_64" | "windows-aarch64" => format!("{target}.exe"),
            "linux-x86_64" | "linux-aarch64" => format!("{target}.AppImage"),
            _ => return Err(Availability::Unsupported),
        };
        let tag = &check.latest;
        let version = parse_version(tag).ok_or(Availability::Missing)?;
        let current = parse_version(&check.current).ok_or(Availability::Unsupported)?;
        if !super::compare_update(&current, &version)
            || tag != &format!("v{version}")
            || check.html_url != format!("{DOWNLOAD_PAGE}/tag/{tag}")
        {
            return Err(Availability::Missing);
        }
        let size = |name: &str, limit| {
            check
                .assets
                .iter()
                .find(|asset| {
                    asset.name == name
                        && asset.state == "uploaded"
                        && (1..=limit).contains(&asset.size)
                })
                .map(|asset| asset.size)
                .ok_or(Availability::Missing)
        };
        size("updater.json", MAX_MANIFEST)?;
        let filename = format!("updater-{tag}-{suffix}");
        Ok(Self {
            current: check.current.clone(),
            version: version.to_string(),
            target: target.to_string(),
            size: size(&filename, MAX_PAYLOAD)?,
            filename,
        })
    }

    fn url(&self, name: &str) -> String {
        format!("{DOWNLOAD_PAGE}/download/v{}/{name}", self.version)
    }

    fn validate(&self, update: &Update) -> Result<(), Failure> {
        let asset = &update.raw_json["platforms"][&self.target];
        let expected = self.url(&self.filename);
        // The signed filename binds the platform as well as the version. Tauri
        // authenticates this same signature and trusted comment during download.
        let signature = decode(&update.signature)
            .and_then(|text| minisign_verify::Signature::decode(&text).ok())
            .ok_or(Failure::Verification)?;
        let fields = signature.trusted_comment().split('\t').skip(1);
        if update.current_version != self.current
            || update.version != self.version
            || update.target != self.target
            || update.raw_json["version"] != self.version
            || asset["url"] != expected
            || update.download_url.as_str() != expected
            || asset["signature"] != update.signature
            || !fields.eq([
                format!("file:{}", self.filename),
                format!("version:{}", self.version),
            ])
        {
            return Err(Failure::Verification);
        }
        Ok(())
    }
}

// Each check (including a channel change back to a previous channel) owns a
// fresh handle. Replacing the slot drops any cancellation sender or payload.
pub(crate) struct Downloads {
    target: Option<String>,
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    id: Uuid,
    channel: UpdateChannelPreference,
    offer: Option<Offer>,
    phase: Phase,
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Running(oneshot::Sender<()>),
    Verified(VerifiedUpdate),
}

pub(crate) struct VerifiedUpdate {
    update: Box<Update>,
    bytes: Vec<u8>,
}

impl VerifiedUpdate {
    pub(crate) fn version(&self) -> &str {
        &self.update.version
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn install(self) -> std::io::Result<()> {
        let bundle = installed_app_path().ok_or_else(|| std::io::Error::other("App moved"))?;
        super::install::macos::install(&bundle, &self.bytes)
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn install(self) -> tauri_plugin_updater::Result<()> {
        self.update.install(self.bytes)
    }
}

impl Downloads {
    pub(crate) fn verified(&self, id: Uuid) -> bool {
        let slot = self.slot.lock().unwrap();
        slot.id == id && matches!(slot.phase, Phase::Verified(_))
    }

    pub(crate) fn take_verified(&self, id: Uuid) -> Option<VerifiedUpdate> {
        let mut slot = self.slot.lock().unwrap();
        if slot.id != id || !matches!(slot.phase, Phase::Verified(_)) {
            return None;
        }
        let Phase::Verified(package) = std::mem::take(&mut *slot).phase else {
            unreachable!()
        };
        Some(package)
    }

    pub(super) fn begin_check(&self, channel: UpdateChannelPreference) -> Uuid {
        let id = Uuid::new_v4();
        *self.slot.lock().unwrap() = Slot {
            id,
            channel,
            ..Default::default()
        };
        id
    }

    pub(crate) fn change_channel(&self, channel: UpdateChannelPreference) {
        let mut slot = self.slot.lock().unwrap();
        if slot.channel != channel {
            *slot = Slot {
                channel,
                ..Default::default()
            };
        }
    }

    pub(super) fn offer(
        &self,
        id: Uuid,
        check: &AppUpdateCheck,
        installed: bool,
    ) -> Option<Availability> {
        let mut slot = self.slot.lock().unwrap();
        if slot.id != id || slot.channel != check.update_channel_preference {
            return None;
        }
        let Some(target) = self.target.as_deref().filter(|_| installed) else {
            return Some(Availability::Unsupported);
        };
        match Offer::new(check, target) {
            Ok(offer) => {
                slot.offer = Some(offer);
                Some(Availability::Available { id: id.to_string() })
            }
            Err(reason) => Some(reason),
        }
    }

    fn start(&self, id: Uuid) -> Result<(Offer, oneshot::Receiver<()>), Failure> {
        let mut slot = self.slot.lock().unwrap();
        if slot.id != id {
            return Err(Failure::Stale);
        }
        if !matches!(slot.phase, Phase::Idle) {
            return Err(Failure::Busy);
        }
        let offer = slot.offer.clone().ok_or(Failure::Stale)?;
        let (tx, rx) = oneshot::channel();
        slot.phase = Phase::Running(tx);
        Ok((offer, rx))
    }

    fn cancel(&self, id: Uuid, retry: bool) -> Option<String> {
        let mut slot = self.slot.lock().unwrap();
        if slot.id != id {
            return None;
        }
        if let Phase::Running(tx) = std::mem::take(&mut slot.phase) {
            let _ = tx.send(());
        }
        // Rotate even if cancellation raced the command's first poll.
        slot.id = Uuid::new_v4();
        if !retry {
            slot.offer = None;
        }
        slot.offer.as_ref().map(|_| slot.id.to_string())
    }

    fn finish(
        &self,
        id: Uuid,
        result: Result<(Update, Vec<u8>), Failure>,
    ) -> Result<String, Failure> {
        let mut slot = self.slot.lock().unwrap();
        if slot.id != id || !matches!(slot.phase, Phase::Running(_)) {
            return Err(Failure::Cancelled);
        }
        match result {
            Ok((update, bytes)) => {
                let tag = format!("v{}", update.version);
                slot.phase = Phase::Verified(VerifiedUpdate {
                    update: Box::new(update),
                    bytes,
                });
                Ok(tag)
            }
            Err(error) => {
                slot.phase = Phase::Idle;
                if error != Failure::Network {
                    slot.offer = None;
                }
                Err(error)
            }
        }
    }
}

fn delivery(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
}

fn classify(error: tauri_plugin_updater::Error) -> Failure {
    use tauri_plugin_updater::Error::*;
    match error {
        TargetNotFound(_) | TargetsNotFound(_) | ReleaseNotFound => Failure::Missing,
        Network(_) => Failure::Network,
        Reqwest(e) if !e.is_redirect() => Failure::Network,
        _ => Failure::Verification,
    }
}

async fn transfer<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    offer: &Offer,
    progress: Channel<Progress>,
) -> Result<(Update, Vec<u8>), Failure> {
    let endpoint = offer
        .url("updater.json")
        .parse()
        .map_err(|_| Failure::Verification)?;
    let mut update = app
        .updater_builder()
        .target(offer.target.clone())
        .endpoints(vec![endpoint])
        .map_err(classify)?
        .timeout(Duration::from_secs(15))
        .configure_client(|client| {
            client
                .https_only(true)
                .connect_timeout(Duration::from_secs(12))
                .read_timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() == 1 && delivery(attempt.url()) {
                        attempt.follow()
                    } else {
                        attempt.error("Unexpected release redirect")
                    }
                }))
        })
        .build()
        .map_err(classify)?
        .check()
        .await
        .map_err(|error| match error {
            // reqwest also labels truncated payload streams as decode errors.
            // Only a malformed manifest is terminal here.
            tauri_plugin_updater::Error::Reqwest(e) if e.is_decode() => Failure::Verification,
            other => classify(other),
        })?
        .ok_or(Failure::Verification)?;
    offer.validate(&update)?;
    update.timeout = Some(Duration::from_secs(15 * 60));
    let bytes = download(&update, offer.size, |event| {
        let _ = progress.send(event);
    })
    .await?;
    Ok((update, bytes))
}

async fn download(update: &Update, size: u64, send: impl Fn(Progress)) -> Result<Vec<u8>, Failure> {
    let mut received = 0;
    let mut last = None;
    let mismatch = Notify::new();
    let transfer = update.download(
        |count, total| {
            received += count as u64;
            if received > size || total.is_some_and(|n| n != size) {
                mismatch.notify_one();
                return;
            }
            let now = Instant::now();
            if last.is_none_or(|time| now.duration_since(time) >= Duration::from_millis(100))
                || received == size
            {
                send(Progress {
                    received,
                    total,
                    verifying: false,
                });
                last = Some(now);
            }
        },
        || {
            send(Progress {
                received: size,
                total: Some(size),
                verifying: true,
            })
        },
    );
    let bytes = tokio::select! {
        biased;
        _ = mismatch.notified() => return Err(Failure::Verification),
        result = transfer => result.map_err(classify)?,
    };
    if bytes.len() as u64 != size {
        return Err(Failure::Verification);
    }
    Ok(bytes)
}

#[tauri::command]
pub(crate) async fn app_download_update<R: tauri::Runtime>(
    webview: tauri::Webview<R>,
    downloads: tauri::State<'_, Downloads>,
    id: Uuid,
    progress: Channel<Progress>,
) -> Result<String, Failure> {
    crate::require_settings_shell(&webview).map_err(|_| Failure::Stale)?;
    if !installed_bundle(webview.app_handle()) {
        return Err(Failure::Stale);
    }
    let (offer, cancelled) = downloads.start(id)?;
    tokio::select! {
        biased;
        _ = cancelled => Err(Failure::Cancelled),
        result = transfer(webview.app_handle(), &offer, progress) => downloads.finish(id, result),
    }
}

#[tauri::command]
pub(crate) fn app_cancel_update<R: tauri::Runtime>(
    webview: tauri::Webview<R>,
    downloads: tauri::State<'_, Downloads>,
    id: Uuid,
    retry: bool,
) -> Result<Option<String>, Failure> {
    crate::require_settings_shell(&webview).map_err(|_| Failure::Stale)?;
    Ok(downloads.cancel(id, retry))
}

#[cfg(test)]
mod tests;
