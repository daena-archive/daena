//! Machine-local connections. A connection alone grants no project access.
use super::*;
use crate::settings::{AiConnection, AiProviderSettings, AiSettings};

impl AiConnection {
    pub(crate) fn from_profile(p: &AiProviderSettings) -> Result<Self, String> {
        Protocol::for_profile(p)?;
        if p.id.trim().is_empty() {
            return Err("Choose a provider".into());
        }
        let url = parse_loopback_endpoint(&p.endpoint)
            .or_else(|_| validate_remote_endpoint(&p.endpoint))?;
        // URL serialization omits the default HTTP port, but Daena interprets
        // an omitted local port as 1234. Keep explicit :80 stable on reload.
        let endpoint = if url.scheme() == "http" && url.port().is_none() {
            format!(
                "http://{}:80{}",
                url.host_str().ok_or("Missing loopback address")?,
                url.path()
            )
        } else {
            url.to_string()
        };
        Ok(Self {
            id: p.id.trim().into(),
            name: if p.name.trim().is_empty() {
                p.id.trim()
            } else {
                p.name.trim()
            }
            .into(),
            endpoint: endpoint.trim_end_matches('/').into(),
            adapter: p.adapter.trim().into(),
        })
    }

    fn verified(&self, settings: &AiSettings) -> Result<AiProviderSettings, String> {
        let profile = self.profile();
        if !settings.connections.contains(self) || Self::from_profile(&profile)? != *self {
            return Err("Provider changed. Review the saved connection.".into());
        }
        Ok(profile)
    }
}

#[tauri::command]
pub fn ai_save_connection(
    webview: tauri::Webview,
    settings: State<'_, crate::SharedSettings>,
    connection: AiConnection,
) -> Result<AiSettings, String> {
    crate::require_settings_shell(&webview)?;
    let connection = AiConnection::from_profile(&connection.profile())?;
    let store = settings.lock().map_err(|_| "Settings unavailable")?;
    let mut config = store.load()?;
    config.ai.remember(connection)?;
    store.save(&config)?;
    Ok(config.ai)
}

#[tauri::command]
pub fn ai_select_connection(
    webview: tauri::Webview,
    settings: State<'_, crate::SharedSettings>,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    project_id: String,
    connection: AiConnection,
    expected: RemoteTarget,
) -> Result<AiSettings, String> {
    crate::require_settings_shell(&webview)?;
    ensure_active_project(&core, &project_id)?;
    let store = settings.lock().map_err(|_| "Settings unavailable")?;
    let mut config = store.load()?;
    let old = config.ai.binding(&project_id);
    if old.id != expected.id || old.endpoint != expected.endpoint {
        return Err("Project provider changed. Review the current selection.".into());
    }
    connection.verified(&config.ai)?;
    if config.ai.select(&project_id, &connection)? {
        store.save(&config)?;
        drop(store);
        cancel_project_work(&runtime);
    }
    Ok(config.ai)
}

#[tauri::command]
pub async fn ai_test_connection(
    webview: tauri::Webview,
    settings: State<'_, crate::SharedSettings>,
    connection: AiConnection,
) -> Result<AiProviderConnectResult, String> {
    crate::require_settings_shell(&webview)?;
    let config = settings
        .lock()
        .map_err(|_| "Settings unavailable")?
        .load()?;
    let provider = connection.verified(&config.ai)?;
    let mut resolved = resolve_profile(&provider)?;
    if resolved.remote {
        resolved.api_key = read_remote_api_key(&provider)?;
    }
    Ok(discover(resolved).await)
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum KeyAction {
    Status,
    Add,
    Replace,
    Import,
    Remove,
}

fn validate_key(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() || key.len() > 4096 || key.contains(char::is_control) {
        return Err("Enter a single API key of up to 4096 bytes".into());
    }
    Ok(key)
}

// Only one native prompt or mutation at a time. No settings lock while waiting
// for user input or the operating system's credential manager.
static KEY_EDIT: Mutex<()> = Mutex::new(());

#[tauri::command]
pub async fn ai_connection_key(
    webview: tauri::Webview,
    app: AppHandle,
    settings: State<'_, crate::SharedSettings>,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    connection: AiConnection,
    action: KeyAction,
) -> Result<Option<bool>, String> {
    crate::require_settings_shell(&webview)?;
    let settings = settings.inner().clone();
    let core = core.inner().clone();
    let runtime = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _edit = if action != KeyAction::Status {
            Some(
                KEY_EDIT
                    .try_lock()
                    .map_err(|_| "Another key edit is in progress")?,
            )
        } else {
            None
        };
        let load = || settings.lock().map_err(|_| "Settings unavailable")?.load();
        let profile = connection.verified(&load()?.ai)?;
        let original = read_remote_api_key(&profile)?;
        if action == KeyAction::Status {
            return Ok(Some(original.is_some()));
        }
        if original.is_some() != matches!(action, KeyAction::Remove | KeyAction::Replace) {
            return Err("Key status changed. Refresh and try again.".into());
        }
        let new_key = match action {
            KeyAction::Add | KeyAction::Replace => {
                let endpoint = connection.endpoint.clone();
                let (sender, receiver) = std::sync::mpsc::channel();
                app.run_on_main_thread(move || {
                    let _ = sender.send(key_prompt::prompt(&endpoint));
                })
                .map_err(|_| "Cannot open secure key entry")?;
                let Some(value) = receiver.recv().map_err(|_| "Key entry interrupted")?? else {
                    return Ok(None);
                };
                Some(value)
            }
            KeyAction::Import => Some(
                std::env::var("DAENA_REMOTE_API_KEY")
                    .map_err(|_| "DAENA_REMOTE_API_KEY is not set for this import")?,
            ),
            KeyAction::Remove => None,
            KeyAction::Status => unreachable!(),
        };
        connection.verified(&load()?.ai)?;
        if read_remote_api_key(&profile)? != original {
            return Err("Key changed during editing. Refresh and try again.".into());
        }
        if let Some(key) = &new_key {
            import_remote_api_key(&profile, validate_key(key)?)?;
        } else {
            delete_remote_api_key(&profile)?;
        }
        // A desktop runtime has one active project. Other projects resolve
        // the shared entry afresh when opened.
        if original.is_some() {
            if let Some(info) = crate::current_info(&core)? {
                if connection.matches(&load()?.ai.binding(&info.root)) {
                    cancel_project_work(&runtime);
                }
            }
        }
        Ok(Some(new_key.is_some()))
    })
    .await
    .map_err(|_| "Credential operation interrupted")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{AiProviderSettingsUpdate, AiSettingsUpdate, AppSettingsUpdate};

    fn profile(endpoint: &str) -> AiProviderSettings {
        AiProviderSettings {
            id: "custom".into(),
            name: "Writer".into(),
            endpoint: endpoint.into(),
            model: "story".into(),
            embedding_model: "search".into(),
            automatic_index: true,
            capabilities: vec!["text.embed".into()],
            context_window: 8192,
            ..Default::default()
        }
    }

    #[test]
    fn saved_connections_upgrade_and_round_trip_without_sharing_project_preferences() {
        let directory = std::env::temp_dir().join(format!("daena-ai7-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let store = SettingsStore::new(&directory);
        let old = profile("https://EXAMPLE.org:443/v1");
        let fixture = serde_json::json!({
            "formatVersion": 1,
            "general": {},
            "ai": {
                "projectBindings": {
                    "book": old,
                    "notes": { "id":"custom", "endpoint":"https://example.org/v1/", "model":"short" }
                },
                "consents": [{"projectId":"book","provider":"custom","endpoint":old.endpoint}]
            }
        });
        std::fs::write(directory.join("settings.json"), fixture.to_string()).unwrap();
        let mut config = store.load().unwrap();
        let first = config.ai.connections[0].clone();
        assert_eq!(first.endpoint, "https://example.org/v1");
        assert_eq!(config.ai.connections.len(), 1);
        assert_eq!(
            remote_secret_service(&old),
            remote_secret_service(&first.profile())
        );
        assert!(remote_consent_matches(
            &config,
            "book",
            &first.id,
            &first.endpoint
        ));
        assert!(!remote_consent_matches(
            &config,
            "notes",
            &first.id,
            &first.endpoint
        ));
        let second = AiConnection::from_profile(&profile("https://example.org/other")).unwrap();
        assert!(!remote_consent_matches(
            &config,
            "book",
            &second.id,
            &second.endpoint
        ));
        assert_ne!(
            remote_secret_service(&old),
            remote_secret_service(&second.profile())
        );
        assert!(second.verified(&config.ai).is_err());
        config.ai.remember(second.clone()).unwrap();
        config.ai.remember(second.clone()).unwrap();
        assert_eq!(config.ai.connections.len(), 2);
        assert!(config.ai.select("book", &second).unwrap());
        assert_eq!(config.ai.binding("book"), second.profile());
        config.ai.project_bindings.get_mut("book").unwrap().model = "alternative".into();
        store.save(&config).unwrap();
        let stale = store.update(AppSettingsUpdate {
            ai: Some(AiSettingsUpdate {
                project_id: Some("book".into()),
                provider: Some(AiProviderSettingsUpdate {
                    expected: Some(first.clone()),
                    model: Some("stale".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(stale.is_err());
        let mut reopened = SettingsStore::new(&directory).load().unwrap();
        reopened.ai.select("book", &first).unwrap();
        let restored = reopened.ai.binding("book");
        assert_eq!(restored.model, "story");
        assert_eq!(restored.embedding_model, "search");
        assert_eq!(restored.context_window, 8192);
        assert_eq!(restored.capabilities, ["text.embed"]);
        assert!(!restored.automatic_index);
        assert_eq!(reopened.ai.binding("notes").model, "short");
        reopened.ai.select("book", &second).unwrap();
        assert_eq!(reopened.ai.binding("book").model, "alternative");
        assert_eq!(reopened.ai.saved_bindings["book"].len(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn saved_connections_validate_targets_and_redact_keys() {
        assert!(AiConnection::from_profile(&profile("https://user:secret@example.org")).is_err());
        assert!(AiConnection::from_profile(&profile("http://example.org")).is_err());
        let local = AiConnection::from_profile(&profile("http://localhost:80/v1")).unwrap();
        assert_eq!(local.endpoint, "http://127.0.0.1:80/v1");
        assert_eq!(local, AiConnection::from_profile(&local.profile()).unwrap());
        let mut other = local.profile();
        other.adapter = "unknown".into();
        assert!(AiConnection::from_profile(&other).is_err());
        assert!(resolve_profile(&other).is_err());
        assert!(validate_key("   ").is_err());
        assert!(validate_key("a\nb").is_err());
        assert!(validate_key(&"x".repeat(4097)).is_err());
        let mut resolved = resolve_profile(&profile("https://example.org/v1")).unwrap();
        resolved.api_key = Some("test-secret".into());
        assert!(!format!("{resolved:?}").contains("test-secret"));
    }
}
