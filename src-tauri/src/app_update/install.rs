//! Installer handoff is the last step of a confirmed update close. Only
//! the expected version survives exit. A launch can report, never retry.
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::Mutex,
};

use serde::Serialize;

#[cfg(target_os = "macos")]
pub(super) mod macos;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

const MARKER: &str = "pending-app-update";

pub(crate) struct Startup(Mutex<Option<Outcome>>);

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Outcome {
    expected: Option<String>,
    installed: bool,
}

impl Startup {
    pub(crate) fn read(dir: &Path) -> Self {
        Self(Mutex::new(read_outcome(dir, crate::version::current())))
    }
}

fn read_outcome(dir: &Path, running: &str) -> Option<Outcome> {
    let path = dir.join(MARKER);
    let expected = match fs::read_to_string(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Ok(value) if semver::Version::parse(&value).is_ok() => Some(value),
        _ => None,
    };
    let cleared = fs::remove_file(path).is_ok();
    Some(Outcome {
        installed: cleared && expected.as_deref() == Some(running),
        expected,
    })
}

#[tauri::command]
pub(crate) fn app_update_outcome(
    webview: tauri::Webview,
    startup: tauri::State<'_, Startup>,
) -> Result<Option<Outcome>, String> {
    crate::require_settings_shell(&webview)?;
    Ok(startup.0.lock().unwrap().take())
}

// Windows can terminate the process inside install(). Persist before the
// call and leave the marker for the next launch only on a real handoff.
pub(crate) fn handoff<E>(
    dir: &Path,
    version: &str,
    install: impl FnOnce() -> Result<(), E>,
) -> Result<(), ()> {
    fs::create_dir_all(dir).map_err(|_| ())?;
    let path = dir.join(MARKER);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| ())?;
    let saved = file
        .write_all(version.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    if saved.is_err() || install().is_err() {
        let _ = fs::remove_file(path);
        return Err(());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_records_before_exit_and_reports_once_on_exact_match() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let version = "1.0.0-beta.2+3";
        for running in [version, "1.0.0-beta.2+2", "1.0.0"] {
            handoff(&dir, version, || {
                assert_eq!(fs::read_to_string(dir.join(MARKER)).unwrap(), version);
                Ok::<_, ()>(())
            })
            .unwrap();
            assert_eq!(
                read_outcome(&dir, running),
                Some(Outcome {
                    expected: Some(version.into()),
                    installed: version == running,
                })
            );
            assert_eq!(read_outcome(&dir, running), None);
        }
        fs::write(dir.join(MARKER), "../invalid").unwrap();
        assert!(
            handoff::<()>(&dir, version, || panic!("cannot replace a pending record")).is_err()
        );
        assert_eq!(
            read_outcome(&dir, version),
            Some(Outcome {
                expected: None,
                installed: false
            })
        );
        assert!(handoff(&dir, version, || Err("installer failed")).is_err());
        assert_eq!(read_outcome(&dir, version), None);
        fs::remove_dir(dir).unwrap();
    }
}
