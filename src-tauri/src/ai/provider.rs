// AI provider resolution and credentials.
use super::*;

/// Parse once, then connect to the validated literal address without DNS or a proxy.
pub(super) fn parse_loopback_endpoint(endpoint: &str) -> Result<reqwest::Url, String> {
    let mut url = reqwest::Url::parse(endpoint.trim()).map_err(|_| "Invalid local AI endpoint")?;
    if url.scheme() != "http"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Local providers require a loopback HTTP endpoint".into());
    }
    match url.host_str() {
        Some("localhost" | "localhost.localdomain") => {
            url.set_host(Some("127.0.0.1"))
                .map_err(|_| "Invalid loopback host")?;
        }
        Some(host)
            if host
                .trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()) => {}
        _ => return Err("Local providers require a loopback endpoint".into()),
    }
    // URL parsing omits an explicit HTTP default port.
    let authority = endpoint
        .trim()
        .split_once("://")
        .unwrap_or_default()
        .1
        .split('/')
        .next()
        .unwrap_or_default();
    if url.port().is_none() && !authority.ends_with(":80") {
        url.set_port(Some(1234))
            .map_err(|_| "Invalid local AI port")?;
    }
    Ok(url)
}

pub(super) fn endpoint_is_remote(endpoint: &str) -> Result<bool, String> {
    if parse_loopback_endpoint(endpoint).is_ok() {
        Ok(false)
    } else {
        validate_remote_endpoint(endpoint).map(|_| true)
    }
}

/// Validate a remote origin before any credential-bearing request is created.
/// Redirects are disabled on the client as well, so the approved HTTPS origin
/// remains the origin that receives the request.
pub fn validate_remote_endpoint(endpoint: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(endpoint.trim())
        .map_err(|_| "Remote AI endpoint is not a valid URL".to_string())?;
    if url.scheme() != "https" || url.username() != "" || url.password().is_some() {
        return Err("Remote AI endpoints must use HTTPS without embedded credentials".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("Remote AI endpoints cannot contain a query or fragment".into());
    }
    let host = url
        .host_str()
        .ok_or_else(|| "Remote AI endpoint has no host".to_string())?;
    let host_for_ip = host.trim_matches(['[', ']']);
    if host.eq_ignore_ascii_case("localhost")
        || host.ends_with(".localhost")
        || host.eq_ignore_ascii_case("localhost.localdomain")
    {
        return Err("Remote AI endpoints cannot target localhost".into());
    }
    if host_for_ip
        .parse::<IpAddr>()
        .is_ok_and(is_private_or_local_ip)
    {
        return Err("Remote AI endpoints cannot target private or local addresses".into());
    }
    Ok(url)
}

pub(super) fn is_private_or_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_multicast()
                || octets[0] == 100 && (64..=127).contains(&octets[1])
                || octets[0] == 192 && octets[1] == 0 && octets[2] == 0
                || octets[0] == 198 && (18..=19).contains(&octets[1])
                || octets[0] == 203 && octets[1] == 0 && octets[2] == 113
        }
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_private_or_local_ip(IpAddr::V4(mapped));
            }
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || (ip.segments()[0] == 0x2001 && ip.segments()[1] == 0x0db8)
        }
    }
}

pub(super) fn resolve_remote_destination(
    url: &reqwest::Url,
) -> Result<(String, SocketAddr), AiError> {
    let host = url
        .host_str()
        .ok_or(AiError::InvalidProviderResponse)?
        .trim_matches(['[', ']'])
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or(AiError::InvalidProviderResponse)?;
    let mut addresses = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| AiError::ProviderUnavailable)?;
    let address = addresses
        .find(|address| !is_private_or_local_ip(address.ip()))
        .ok_or(AiError::RemoteContextDenied)?;
    Ok((host, address))
}

/// A custom provider ID can be reused across unrelated services. Discovery
/// runs before project consent, so it must never inherit another endpoint's key.
pub(super) fn remote_secret_service(
    provider: &crate::settings::AiProviderSettings,
) -> Result<String, String> {
    let url = validate_remote_endpoint(&provider.endpoint)?;
    let id = provider.id.trim();
    if id.is_empty() {
        return Err("Choose a provider before saving a credential".into());
    }
    let scope = serde_json::json!([id, url.as_str().trim_end_matches('/')]);
    Ok(format!(
        "com.daena.ai.remote.v2.{}",
        hash_text(&scope.to_string())
    ))
}

fn credential_entry(
    provider: &crate::settings::AiProviderSettings,
) -> Result<keyring::Entry, String> {
    let service = remote_secret_service(provider)?;
    let entry = keyring::Entry::new(&service, "daena")
        .map_err(|_| "OS secret storage unavailable".to_string())?;
    #[cfg(target_os = "linux")]
    migrate_session_entry(&service, &entry)?;
    Ok(entry)
}

// Only the previous endpoint-scoped v2 slot is eligible. Never overwrite an
// existing desktop secret or leave a session copy that could undo removal.
#[cfg(target_os = "linux")]
fn migrate_session_entry(service: &str, entry: &keyring::Entry) -> Result<(), String> {
    use keyring::{credential::CredentialApi, keyutils::KeyutilsCredential, Error};
    static MIGRATION: Mutex<()> = Mutex::new(());
    let _guard = MIGRATION
        .lock()
        .map_err(|_| "Credential migration unavailable")?;
    let Ok(session) = KeyutilsCredential::new_with_target(None, service, "daena") else {
        return Ok(());
    };
    let key = match session.get_password() {
        Ok(key) => key,
        Err(Error::NoEntry) => return Ok(()),
        Err(_) => return Err("Cannot access previous session credential".into()),
    };
    match entry.get_password() {
        Ok(_) => (),
        Err(Error::NoEntry) => entry
            .set_password(&key)
            .map_err(|_| "Cannot persist session credential")?,
        Err(_) => return Err("OS secret storage unavailable".into()),
    }
    session
        .delete_credential()
        .map_err(|_| "Cannot retire session credential".into())
}

pub(super) fn read_remote_api_key(
    provider: &crate::settings::AiProviderSettings,
) -> Result<Option<String>, String> {
    let entry = credential_entry(provider)?;
    match entry.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("OS secret storage unavailable".into()),
    }
}

pub(super) fn import_remote_api_key(
    provider: &crate::settings::AiProviderSettings,
    api_key: &str,
) -> Result<(), String> {
    let entry = credential_entry(provider)?;
    entry
        .set_password(api_key)
        .map_err(|_| "OS secret storage rejected the credential".to_string())
}

/// Returns true when an entry was removed, false when none existed.
pub(super) fn delete_remote_api_key(
    provider: &crate::settings::AiProviderSettings,
) -> Result<bool, String> {
    let entry = credential_entry(provider)?;
    match entry.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(_) => Err("OS secret storage unavailable".into()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Protocol {
    OpenAi,
    Anthropic,
    AnthropicCompatible,
}

impl Protocol {
    // Provider IDs also scope keys and grants. Never reinterpret a saved ID
    // under the other API, even if a manually edited file asks us to.
    pub(super) fn for_profile(p: &crate::settings::AiProviderSettings) -> Result<Self, String> {
        match (p.adapter.trim(), p.id.trim()) {
            ("anthropic-compatible", "anthropic") => {
                let url = validate_remote_endpoint(&p.endpoint)?;
                if url.as_str().trim_end_matches('/') != "https://api.anthropic.com/v1" {
                    return Err("Choose Anthropic-compatible for a custom Messages address".into());
                }
                Ok(Self::Anthropic)
            }
            ("anthropic-compatible", "anthropic-compatible") => Ok(Self::AnthropicCompatible),
            ("openai-compatible", "anthropic" | "anthropic-compatible") => {
                Err("Provider protocol mismatch".into())
            }
            ("openai-compatible", _) => Ok(Self::OpenAi),
            _ => Err("Unsupported AI provider protocol".into()),
        }
    }
}

#[derive(Clone)]
pub struct ResolvedAiProvider {
    pub(super) protocol: Protocol,
    pub(super) cancelled: Arc<std::sync::atomic::AtomicBool>,
    pub provider_id: String,
    pub endpoint: String,
    pub model: String,
    pub context_window: u32,
    pub embedding_model: String,
    pub remote: bool,
    pub api_key: Option<String>,
    pub embedding_available: bool,
    pub structured_available: bool,
    pub capability_identity: String,
}

impl std::fmt::Debug for ResolvedAiProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedAiProvider")
            .field("provider_id", &self.provider_id)
            .finish_non_exhaustive()
    }
}

impl ResolvedAiProvider {
    pub(super) fn native_schema<'a>(
        &self,
        schema: Option<&'a serde_json::Value>,
    ) -> Option<&'a serde_json::Value> {
        schema.filter(|s| {
            self.structured_available
                && (self.protocol == Protocol::OpenAi || anthropic::supports_schema(s))
        })
    }

    pub(super) fn embedding_model_or_model(&self) -> String {
        if self.embedding_model.is_empty() {
            self.model.clone()
        } else {
            self.embedding_model.clone()
        }
    }
}

pub(super) fn capability_identity(capabilities: &[String]) -> String {
    let mut capabilities = capabilities
        .iter()
        .map(|capability| capability.trim())
        .filter(|capability| !capability.is_empty())
        .collect::<Vec<_>>();
    capabilities.sort_unstable();
    capabilities.dedup();
    capabilities.join(",")
}

pub(crate) fn resolve_active_provider(
    runtime: &SharedAiRuntime,
    settings: &crate::SharedSettings,
    project: &str,
) -> Result<ResolvedAiProvider, String> {
    let cancelled = runtime
        .lock()
        .map_err(|_| "AI runtime unavailable")?
        .provider_cancel
        .clone();
    let config = settings
        .lock()
        .map_err(|_| "Settings unavailable")?
        .load()?;
    let mut profile = resolve_ai_provider(&config, Some(project), true)?;
    profile.cancelled = cancelled;
    Ok(profile)
}

pub fn resolve_ai_provider(
    settings: &AppSettings,
    project_id: Option<&str>,
    include_project_context: bool,
) -> Result<ResolvedAiProvider, String> {
    resolve_ai_provider_with_credential(settings, project_id, include_project_context, true)
}

pub(super) fn project_provider<'a>(
    settings: &'a AppSettings,
    project_id: Option<&str>,
) -> Result<&'a crate::settings::AiProviderSettings, String> {
    let project_id = project_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "Open a project to configure AI".to_string())?;
    settings
        .ai
        .project_bindings
        .get(project_id)
        .ok_or_else(|| "Configure an AI provider for this project first".to_string())
}

pub(super) fn resolve_ai_provider_with_credential(
    settings: &AppSettings,
    project_id: Option<&str>,
    include_project_context: bool,
    require_credential: bool,
) -> Result<ResolvedAiProvider, String> {
    let mut resolved = provider_profile(settings, project_id, include_project_context)?;
    if resolved.remote {
        if require_credential && resolved.model.is_empty() {
            return Err("Configure an AI provider model first".into());
        }
        resolved.api_key = read_remote_api_key(project_provider(settings, project_id)?)?;
        if require_credential && resolved.api_key.is_none() {
            return Err(AiError::AuthenticationFailed.to_string());
        }
    }
    Ok(resolved)
}

// Status polling and scheduling must never access the credential store.
pub(super) fn provider_profile(
    settings: &AppSettings,
    project_id: Option<&str>,
    include_project_context: bool,
) -> Result<ResolvedAiProvider, String> {
    let provider = project_provider(settings, project_id)?;
    let profile = resolve_profile(provider)?;
    if profile.remote && include_project_context {
        let project_id = project_id.ok_or_else(|| AiError::RemoteContextDenied.to_string())?;
        if !remote_consent_matches(settings, project_id, &provider.id, &profile.endpoint) {
            return Err(AiError::RemoteContextDenied.to_string());
        }
    }
    Ok(profile)
}

pub(super) fn resolve_profile(
    provider: &crate::settings::AiProviderSettings,
) -> Result<ResolvedAiProvider, String> {
    let protocol = Protocol::for_profile(provider)?;
    let endpoint = provider.endpoint.trim().to_string();
    let model = provider.model.trim().to_string();
    if endpoint.is_empty() {
        return Err("Configure an AI provider endpoint first".into());
    }
    let remote = endpoint_is_remote(&endpoint)?;
    Ok(ResolvedAiProvider {
        protocol,
        cancelled: Default::default(),
        provider_id: provider.id.clone(),
        endpoint,
        model,
        context_window: provider.context_window,
        embedding_model: provider.embedding_model.trim().to_string(),
        remote,
        api_key: None,
        embedding_available: protocol == Protocol::OpenAi
            && provider.capabilities.iter().any(|cap| cap == "text.embed"),
        structured_available: provider
            .capabilities
            .iter()
            .any(|cap| cap == "text.generate.structured"),
        // The same model name and dimensions can refer to different weights
        // on another server. Keep endpoint details out of the derived database.
        capability_identity: daena_ai::index::hash_text(
            &serde_json::json!([
                provider.endpoint.trim().trim_end_matches('/'),
                provider.adapter,
                capability_identity(&provider.capabilities),
            ])
            .to_string(),
        ),
    })
}

#[derive(Deserialize)]
pub struct RemoteTarget {
    pub id: String,
    pub endpoint: String,
}

pub(super) fn verify_remote_target(
    provider: &crate::settings::AiProviderSettings,
    expected: &RemoteTarget,
) -> Result<(), String> {
    if provider.id != expected.id.trim()
        || provider.endpoint != expected.endpoint.trim().trim_end_matches('/')
    {
        return Err("AI provider changed. Review the endpoint and try again.".into());
    }
    validate_remote_endpoint(&provider.endpoint)?;
    Ok(())
}

#[tauri::command]
pub fn ai_remote_set_consent(
    webview: tauri::Webview,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
    allowed: bool,
    expected: RemoteTarget,
) -> Result<Vec<crate::settings::RemoteConsent>, String> {
    crate::require_settings_shell(&webview)?;
    ensure_active_project(&core, &project_id)?;
    let store = settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?;
    let active_provider = store.load()?.ai.binding(&project_id);
    verify_remote_target(&active_provider, &expected)?;
    let saved = store.set_remote_consent(
        &project_id,
        &active_provider.id,
        &active_provider.endpoint,
        allowed,
    )?;
    drop(store);
    if !allowed && ensure_active_project(core.inner(), &project_id).is_ok() {
        cancel_project_work(runtime.inner());
    }
    Ok(saved.ai.consents)
}

pub(super) fn remote_consent_matches(
    settings: &crate::settings::AppSettings,
    project_id: &str,
    provider: &str,
    endpoint: &str,
) -> bool {
    settings.ai.consents.iter().any(|consent| {
        consent.project_id == project_id
            && consent.provider == provider
            && consent.endpoint == endpoint
    })
}
