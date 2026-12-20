// AI request orchestration.
use super::*;

struct RequestCleanup {
    runtime: SharedAiRuntime,
    request_id: String,
}

impl Drop for RequestCleanup {
    fn drop(&mut self) {
        if let Ok(mut runtime) = self.runtime.lock() {
            runtime.cancellations.remove(&self.request_id);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderStatus {
    pub endpoint: String,
    pub model: String,
    pub available: bool,
    pub model_available: bool,
    pub embedding_available: bool,
    pub credential_available: bool,
    pub error: Option<String>,
}

pub(super) fn record_event(runtime: &SharedAiRuntime, event: &mut AiStreamEvent) -> bool {
    if let Ok(mut runtime) = runtime.lock() {
        // A response can become readable between the transport cancellation
        // check and this lock. Never let that race publish a proposal.
        if runtime
            .cancellations
            .get(&event.request_id)
            .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire))
        {
            *event = remote_terminal_event(&event.request_id, false);
        }
        if matches!(event.phase.as_str(), "completed" | "deadline_exceeded") {
            event.evidence = runtime.citations.get(&event.request_id).cloned();
        }
        let queue = runtime.events.entry(event.request_id.clone()).or_default();
        if queue
            .iter()
            .any(|recorded| is_terminal_phase(&recorded.phase))
        {
            return false;
        }
        event.sequence = queue.back().map_or(0, |last| last.sequence + 1);
        if queue.len() >= MAX_BUFFERED_EVENTS {
            queue.pop_front();
        }
        queue.push_back(event.clone());
        return true;
    }
    false
}

pub(super) fn emit_ai_event(
    app: Option<&AppHandle>,
    event_name: &str,
    runtime: &SharedAiRuntime,
    mut event: AiStreamEvent,
) {
    if !record_event(runtime, &mut event) {
        return;
    }
    if let Some(app) = app {
        let _ = app.emit_to("main", event_name, event);
    }
}

pub(super) fn register_request(
    runtime: &SharedAiRuntime,
    request_id: &str,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), AiError> {
    let mut runtime = runtime.lock().map_err(|_| AiError::QueueFull)?;
    if runtime.cancellations.len() >= DEFAULT_LIMITS.max_concurrent_requests {
        return Err(AiError::QueueFull);
    }
    if runtime.events.len() >= MAX_BUFFERED_REQUESTS {
        // A slow request may still be streaming while the other worker
        // finishes many short runs. Keep its sequence and evidence intact.
        let expired = runtime
            .request_order
            .iter()
            .position(|id| !runtime.cancellations.contains_key(id))
            .and_then(|i| runtime.request_order.remove(i))
            .ok_or(AiError::QueueFull)?;
        runtime.events.remove(&expired);
        runtime.citations.remove(&expired);
    }
    runtime.request_order.push_back(request_id.to_string());
    runtime
        .events
        .insert(request_id.to_string(), VecDeque::new());
    runtime
        .cancellations
        .insert(request_id.to_string(), cancellation);
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct ModelPage {
    pub(super) data: Vec<ModelInfo>,
    #[serde(default)]
    has_more: bool,
    last_id: Option<String>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub(super) struct ModelInfo {
    id: String,
    #[serde(default)]
    capabilities: serde_json::Value,
}

pub(super) fn parse_models(bytes: &[u8]) -> Result<ModelPage, String> {
    let page: ModelPage =
        serde_json::from_slice(bytes).map_err(|_| AiError::InvalidProviderResponse.to_string())?;
    if page.error.is_some() || page.data.iter().any(|m| m.id.trim().is_empty()) {
        return Err(AiError::InvalidProviderResponse.to_string());
    }
    Ok(page)
}

async fn model_catalog(provider: &ResolvedAiProvider) -> Result<Vec<ModelInfo>, String> {
    let mut cursor = None;
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    let mut remaining = 8 * 1024 * 1024usize;
    for _ in 0..10 {
        let (code, body) = provider_json_request(
            &provider.endpoint,
            provider.remote,
            provider.api_key.as_deref(),
            JsonRequest::Models(provider.protocol, cursor.as_deref()),
        )
        .await?;
        if matches!(code, 404 | 405 | 501) && provider.protocol == Protocol::AnthropicCompatible {
            return Err("Model listing unavailable. Enter a chat model ID manually.".into());
        }
        if let Some(error) = remote_status_error(code) {
            return Err(error.to_string());
        }
        remaining = remaining
            .checked_sub(body.len())
            .ok_or_else(|| AiError::InvalidProviderResponse.to_string())?;
        let page = parse_models(&body)?;
        models.extend(page.data);
        if provider.protocol == Protocol::OpenAi || !page.has_more {
            return Ok(models);
        }
        let last = page
            .last_id
            .filter(|id| !id.is_empty() && id.len() <= 1024 && seen.insert(id.clone()))
            .ok_or_else(|| AiError::InvalidProviderResponse.to_string())?;
        cursor = Some(last);
    }
    Err(AiError::InvalidProviderResponse.to_string())
}

pub(super) async fn discover(provider: ResolvedAiProvider) -> AiProviderConnectResult {
    // All pages share one deadline and destination. Only the cursor may change.
    let result = tokio::time::timeout(DEFAULT_LIMITS.default_deadline, model_catalog(&provider))
        .await
        .unwrap_or_else(|_| Err(AiError::DeadlineExceeded.to_string()));
    discovery_result(provider, result)
}

pub(super) fn discovery_result(
    provider: ResolvedAiProvider,
    result: Result<Vec<ModelInfo>, String>,
) -> AiProviderConnectResult {
    let mut models = Vec::new();
    let mut structured_models = Vec::new();
    let mut status = AiProviderStatus {
        endpoint: provider.endpoint,
        model: provider.model,
        available: result.is_ok(),
        model_available: false,
        embedding_available: provider.embedding_available,
        credential_available: !provider.remote || provider.api_key.is_some(),
        error: None,
    };
    match result {
        Ok(list) => {
            for model in list {
                if provider.protocol != Protocol::OpenAi
                    && model.capabilities["structured_outputs"]["supported"] == true
                {
                    structured_models.push(model.id.clone());
                }
                models.push(model.id);
            }
            models.sort();
            models.dedup();
            status.model_available = models.contains(&status.model);
        }
        Err(error) => {
            if error == AiError::AuthenticationFailed.to_string() {
                status.available = true;
                status.credential_available = false;
            }
            status.error = Some(error);
        }
    }
    AiProviderConnectResult {
        status,
        models,
        structured_models,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderConnectResult {
    pub status: AiProviderStatus,
    pub models: Vec<String>,
    pub structured_models: Vec<String>,
}

#[tauri::command]
pub async fn ai_provider_status(
    webview: tauri::Webview,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
) -> Result<AiProviderStatus, String> {
    Ok(ai_provider_connect(webview, settings, project_id)
        .await?
        .status)
}

#[tauri::command]
pub async fn ai_provider_models(
    webview: tauri::Webview,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
) -> Result<Vec<String>, String> {
    let result = ai_provider_connect(webview, settings, project_id).await?;
    if let Some(error) = result.status.error {
        return Err(error);
    }
    Ok(result.models)
}

#[tauri::command]
pub async fn ai_provider_connect(
    webview: tauri::Webview,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
) -> Result<AiProviderConnectResult, String> {
    crate::require_settings_shell(&webview)?;
    let configured = settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .load()?;
    let provider =
        resolve_ai_provider_with_credential(&configured, Some(&project_id), false, false)?;
    Ok(discover(provider).await)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_generate_text(
    app: AppHandle,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
    instruction: String,
    selection: String,
    entity_id: Option<String>,
    retrieval_query: Option<String>,
    retrieval_depth: Option<u8>,
    include_retrieval: bool,
) -> Result<String, String> {
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
    // Even with retrieval off, the immediate context is project data.
    let provider = resolve_active_provider(&runtime, &settings, &project_id)?;
    let policy = if include_retrieval {
        direct_policy(entity_id, retrieval_query, retrieval_depth)
    } else {
        None
    };
    start_project_request(
        Some(app),
        Some(core.inner().clone()),
        runtime.inner().clone(),
        AiCaller::trusted_shell(project_id, "pending"),
        provider,
        instruction,
        selection,
        None,
        DEFAULT_GENERATION_DEADLINE,
        policy,
        None,
    )
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn ai_generate_structured(
    app: AppHandle,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    project_id: String,
    instruction: String,
    context: String,
    output_contract: serde_json::Value,
    entity_id: Option<String>,
    retrieval_query: Option<String>,
    retrieval_depth: Option<u8>,
    include_retrieval: bool,
) -> Result<String, String> {
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
    // Even with retrieval off, the immediate context is project data.
    let provider = resolve_active_provider(&runtime, &settings, &project_id)?;
    let policy = if include_retrieval {
        direct_policy(entity_id, retrieval_query, retrieval_depth)
    } else {
        None
    };
    start_project_request(
        Some(app),
        Some(core.inner().clone()),
        runtime.inner().clone(),
        AiCaller::trusted_shell(project_id, "pending"),
        provider,
        instruction,
        context,
        Some(output_contract),
        DEFAULT_GENERATION_DEADLINE,
        policy,
        None,
    )
}

/// Reserve 25% for output and 10% for provider framing/safety. The
/// byte estimate is deliberately conservative for unfamiliar tokenizers.
pub(super) fn retrieval_budget(
    profile: &ResolvedAiProvider,
    instruction: &str,
    selection: &str,
    schema: Option<&serde_json::Value>,
) -> Result<usize, String> {
    let (system, user) = build_generation_prompt(instruction, selection, schema);
    let cap = if profile.context_window == 0 {
        DEFAULT_LIMITS.max_input_bytes
    } else {
        DEFAULT_LIMITS
            .max_input_bytes
            .min(profile.context_window as usize * 65 / 100)
    };
    let extra = profile
        .native_schema(schema)
        .map_or(0, |s| s.to_string().len());
    cap.checked_sub(system.len() + user.len() + extra)
        .ok_or_else(|| AiError::ContextTooLarge.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn start_project_request(
    app: Option<AppHandle>,
    core: Option<crate::SharedCore>,
    runtime: SharedAiRuntime,
    caller: AiCaller,
    provider: ResolvedAiProvider,
    instruction: String,
    selection: String,
    contract: Option<serde_json::Value>,
    deadline: Duration,
    policy: Option<AiRetrievalPolicyPayload>,
    namespaces: Option<daena_plugin_host::NamespaceOwnership>,
) -> Result<String, String> {
    if let Some(schema) = &contract {
        validate_structured_schema(schema)?;
    }
    let budget = retrieval_budget(&provider, &instruction, &selection, contract.as_ref())?;
    let prepare = match core {
        Some(core) => Some(context_preparation(
            core,
            runtime.clone(),
            caller.clone(),
            policy,
            provider.clone(),
            selection.clone(),
            namespaces,
            budget,
        )?),
        None if policy.is_some() => return Err("AI retrieval requires an open project".into()),
        None => None,
    };
    start_ai_request_prepared(
        app,
        runtime,
        caller,
        provider,
        instruction,
        selection,
        contract,
        deadline,
        Vec::new(),
        prepare,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn start_ai_request_mode(
    app: Option<AppHandle>,
    runtime: SharedAiRuntime,
    caller: daena_ai::AiCaller,
    endpoint: String,
    model: String,
    instruction: String,
    selection: String,
    output_contract: Option<serde_json::Value>,
    deadline: Duration,
    citations: Vec<SourceRef>,
    remote: bool,
    api_key: Option<String>,
) -> Result<String, String> {
    start_ai_request_prepared(
        app,
        runtime,
        caller,
        ResolvedAiProvider {
            protocol: Protocol::OpenAi,
            cancelled: Default::default(),
            endpoint,
            model,
            remote,
            api_key,
            provider_id: "test".into(),
            context_window: 0,
            embedding_model: String::new(),
            embedding_available: false,
            structured_available: false,
            capability_identity: String::new(),
        },
        instruction,
        selection,
        output_contract,
        deadline,
        citations,
        None,
    )
}

fn apply_context_preparation(
    runtime: &SharedAiRuntime,
    request_id: &str,
    instruction: &str,
    selection: String,
    prepared: Option<(String, Evidence)>,
) -> String {
    let Some((prepared_selection, citations)) = prepared else {
        return selection;
    };
    // The request was admitted with the smaller context; if the richer one does not fit, keep the original.
    if instruction.len() + prepared_selection.len() > DEFAULT_LIMITS.max_input_bytes {
        return selection;
    }
    match runtime.lock() {
        Ok(mut runtime) => {
            let Some(active) = runtime.citations.get_mut(request_id) else {
                return selection;
            };
            *active = citations;
            prepared_selection
        }
        Err(_) => selection,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn start_ai_request_prepared(
    app: Option<AppHandle>,
    runtime: SharedAiRuntime,
    mut caller: daena_ai::AiCaller,
    profile: ResolvedAiProvider,
    instruction: String,
    selection: String,
    output_contract: Option<serde_json::Value>,
    deadline: Duration,
    citations: Vec<SourceRef>,
    prepare: Option<ContextPreparation>,
) -> Result<String, String> {
    if instruction.trim().is_empty() {
        return Err("An AI instruction is required".to_string());
    }
    let provider = runtime
        .lock()
        .ok()
        .and_then(|runtime| runtime.provider.clone());
    if profile.model.trim().is_empty() {
        if profile.remote {
            return Err("A remote AI model ID is required".to_string());
        }
        if provider.is_none() {
            return Err("A loaded local AI provider model is required".to_string());
        }
    }
    if instruction.len() + selection.len() > DEFAULT_LIMITS.max_input_bytes {
        return Err(AiError::ContextTooLarge.to_string());
    }
    if provider.is_none() && !profile.remote {
        parse_loopback_endpoint(&profile.endpoint)?;
    }
    if profile.remote {
        validate_remote_endpoint(&profile.endpoint)?;
        if profile.api_key.as_deref().is_none_or(str::is_empty) {
            return Err(AiError::AuthenticationFailed.to_string());
        }
    }
    let request_id = Uuid::new_v4().to_string();
    caller.request_id.clone_from(&request_id);
    let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    register_request(&runtime, &request_id, cancelled.clone())
        .map_err(|error| error.to_string())?;
    // A switch during key lookup precedes registration, so the ordinary
    // cancellation sweep could not have seen this request.
    if profile.cancelled.load(std::sync::atomic::Ordering::Acquire) {
        cancelled.store(true, std::sync::atomic::Ordering::Release);
    }
    {
        let mut state = runtime
            .lock()
            .map_err(|_| "AI runtime lock poisoned".to_string())?;
        if !cancelled.load(std::sync::atomic::Ordering::Acquire) {
            state.citations.insert(request_id.clone(), citations.into());
        }
    }
    let event_name = format!("ai-stream:{request_id}");
    let id = request_id.clone();
    let expires = tokio::time::Instant::now() + deadline;
    tauri::async_runtime::spawn(async move {
        let _cleanup = RequestCleanup {
            runtime: runtime.clone(),
            request_id: id.clone(),
        };
        let emit = |event: AiStreamEvent| emit_ai_event(app.as_ref(), &event_name, &runtime, event);
        emit(ai_event(&id, "started", None));
        let selection = if let Some(prepare) = prepare {
            let prepared = tokio::select! {
                biased;
                _ = cancellation_requested(&cancelled) => {
                    emit(remote_terminal_event(&id, false));
                    return;
                }
                _ = tokio::time::sleep_until(expires) => {
                    emit(remote_terminal_event(&id, true));
                    return;
                }
                result = prepare => match result {
                    Ok(value) => value,
                    Err(AiError::Cancelled) => {
                        emit(remote_terminal_event(&id, false));
                        return;
                    }
                    Err(error) => {
                        emit(ai_event(&id, "failed", Some(error)));
                        return;
                    }
                }
            };
            apply_context_preparation(&runtime, &id, &instruction, selection, Some(prepared))
        } else {
            selection
        };
        let remaining = expires.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() || cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            emit(remote_terminal_event(&id, remaining.is_zero()));
            return;
        }
        if let Some(provider) = provider.filter(|_| !profile.remote) {
            let request = ProviderRequest {
                request_id: id.clone(),
                caller,
                model: profile.model,
                instruction,
                context: selection,
                output_contract: output_contract.clone(),
                deadline: remaining,
            };
            let flag = cancelled.clone();
            let events = tokio::select! {
                biased;
                _ = cancellation_requested(&cancelled) => {
                    emit(remote_terminal_event(&id, false));
                    return;
                }
                _ = tokio::time::sleep_until(expires) => {
                    emit(remote_terminal_event(&id, true));
                    cancelled.store(true, std::sync::atomic::Ordering::Release);
                    return;
                }
                result = tauri::async_runtime::spawn_blocking(move || provider.generate(request,flag)) => result.unwrap_or_default(),
            };
            let mut streamed = 0usize;
            for event in events {
                if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                    emit(remote_terminal_event(&id, false));
                    return;
                }
                if event.phase == "started" {
                    continue;
                }
                streamed = streamed.saturating_add(event.delta.as_ref().map_or(0, String::len));
                if streamed.max(event.output.as_ref().map_or(0, String::len))
                    > DEFAULT_LIMITS.max_output_bytes
                {
                    emit(ai_event(
                        &id,
                        "failed",
                        Some(AiError::OutputValidationFailed),
                    ));
                    return;
                }
                let terminal = is_terminal_phase(&event.phase);
                if let Some(event) = validated_event(event, output_contract.as_ref()) {
                    emit(event);
                }
                if terminal {
                    return;
                }
            }
            emit(ai_event(
                &id,
                "failed",
                Some(AiError::InvalidProviderResponse),
            ));
            return;
        }
        generate_stream(
            app.as_ref(),
            &runtime,
            &event_name,
            profile,
            instruction,
            selection,
            output_contract,
            &id,
            &cancelled,
            remaining,
        )
        .await;
    });
    Ok(request_id)
}

#[tauri::command]
pub fn ai_cancel_text(
    runtime: State<'_, SharedAiRuntime>,
    request_id: String,
) -> Result<(), String> {
    let runtime = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    if let Some(cancelled) = runtime.cancellations.get(&request_id) {
        cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn ai_poll_text(
    runtime: State<'_, SharedAiRuntime>,
    request_id: String,
) -> Result<Vec<AiStreamEvent>, String> {
    poll_ai_events(runtime.inner(), &request_id)
}

pub fn poll_ai_events(
    runtime: &SharedAiRuntime,
    request_id: &str,
) -> Result<Vec<AiStreamEvent>, String> {
    let runtime = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    // An empty buffer means "registered, no events yet". Treating an
    // expired request the same way would keep the Writing poller alive.
    runtime
        .events
        .get(request_id)
        .map(|events| events.iter().cloned().collect())
        .ok_or_else(|| "AI request expired or does not exist".to_string())
}

pub fn cancel_ai_request(runtime: &SharedAiRuntime, request_id: &str) -> Result<(), String> {
    let runtime = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    if let Some(cancelled) = runtime.cancellations.get(request_id) {
        cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    } else {
        Err("AI request does not exist".into())
    }
}

pub fn ai_request_result(runtime: &SharedAiRuntime, request_id: &str) -> Result<String, String> {
    let events = poll_ai_events(runtime, request_id)?;
    let terminal = events.iter().rev().find(|event| {
        matches!(
            event.phase.as_str(),
            "completed" | "cancelled" | "failed" | "deadline_exceeded"
        )
    });
    match terminal {
        Some(event) if event.phase == "completed" => event
            .output
            .clone()
            .ok_or_else(|| "AI result is empty".into()),
        Some(event) if event.phase == "cancelled" => Err("AI request was cancelled".into()),
        Some(event) => Err(event
            .error
            .clone()
            .unwrap_or_else(|| "AI request failed".into())),
        None => Err("AI request is still running".into()),
    }
}

pub fn ai_request_citations(
    runtime: &SharedAiRuntime,
    request_id: &str,
) -> Result<Vec<SourceRef>, String> {
    let runtime = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    Ok(runtime
        .citations
        .get(request_id)
        .map(|e| e.sources.clone())
        .unwrap_or_default())
}

pub fn remove_ai_citations(runtime: &SharedAiRuntime, request_id: &str) -> Result<(), String> {
    runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?
        .citations
        .remove(request_id);
    Ok(())
}

pub fn validate_structured_output(
    schema: &serde_json::Value,
    value: &serde_json::Value,
) -> Result<(), String> {
    validate_schema_node(schema, value, 0)
}

pub fn validate_structured_schema(schema: &serde_json::Value) -> Result<(), String> {
    if serde_json::to_vec(schema)
        .map_err(|_| "structured output contract is invalid".to_string())?
        .len()
        > 16 * 1024
    {
        return Err("structured output contract is too large".into());
    }
    validate_schema_shape(schema, 0)
}

pub(super) fn validate_schema_shape(
    schema: &serde_json::Value,
    depth: usize,
) -> Result<(), String> {
    if depth > 8 {
        return Err("structured schema exceeds maximum depth".into());
    }
    let kind = schema
        .get("type")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "structured schema requires type".to_string())?;
    if !matches!(
        kind,
        "object" | "array" | "string" | "boolean" | "number" | "integer"
    ) {
        return Err("structured schema uses an unsupported type".into());
    }
    // Only accept constraints the host also checks on returned JSON.
    // Native schema support is optional and cannot substitute for validation.
    for (key, value) in schema
        .as_object()
        .ok_or("structured schema requires an object")?
    {
        let supported = match key.as_str() {
            "type" | "enum" => true,
            "title" | "description" => value.is_string(),
            "properties" | "required" | "additionalProperties" => kind == "object",
            "items" | "maxItems" | "uniqueItems" => kind == "array",
            "maxLength" => kind == "string",
            _ => false,
        };
        if !supported {
            return Err("unsupported structured schema constraint".into());
        }
    }
    if schema
        .get("enum")
        .is_some_and(|v| v.as_array().is_none_or(Vec::is_empty))
        || schema.get("uniqueItems").is_some_and(|v| !v.is_boolean())
        || schema.get("required").is_some_and(|v| !v.is_array())
        || ["maxItems", "maxLength"]
            .iter()
            .any(|key| schema.get(key).is_some_and(|v| !v.is_u64()))
    {
        return Err("invalid structured schema constraint".into());
    }
    if let Some(max) = schema.get("maxLength").and_then(serde_json::Value::as_u64) {
        if max > 4000 {
            return Err("structured schema string limit is too large".into());
        }
    }
    if let Some(max) = schema.get("maxItems").and_then(serde_json::Value::as_u64) {
        if max > 64 {
            return Err("structured schema array limit is too large".into());
        }
    }
    if kind == "object" {
        let properties = schema
            .get("properties")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| "structured object schema requires properties".to_string())?;
        if schema
            .get("additionalProperties")
            .and_then(serde_json::Value::as_bool)
            != Some(false)
        {
            return Err("structured object schema must reject unknown fields".into());
        }
        if let Some(required) = schema.get("required").and_then(serde_json::Value::as_array) {
            if required.iter().any(|item| {
                item.as_str()
                    .is_none_or(|name| !properties.contains_key(name))
            }) {
                return Err("structured schema required field is not declared".into());
            }
        }
        for child in properties.values() {
            validate_schema_shape(child, depth + 1)?;
        }
    }
    if kind == "array" {
        validate_schema_shape(
            schema
                .get("items")
                .ok_or_else(|| "structured array schema requires items".to_string())?,
            depth + 1,
        )?;
    }
    Ok(())
}

pub(super) fn validate_schema_node(
    schema: &serde_json::Value,
    value: &serde_json::Value,
    depth: usize,
) -> Result<(), String> {
    if depth > 8 {
        return Err("structured schema exceeds maximum depth".into());
    }
    let kind = schema
        .get("type")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "structured schema requires type".to_string())?;
    if schema
        .get("enum")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|options| !options.contains(value))
    {
        return Err("structured value is outside its declared options".into());
    }
    let valid = match kind {
        "object" => {
            let object = value
                .as_object()
                .ok_or_else(|| "structured output must be an object".to_string())?;
            let properties = schema
                .get("properties")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
            for required in schema
                .get("required")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
            {
                if !object.contains_key(required) {
                    return Err(format!("structured output is missing {required}"));
                }
            }
            if schema
                .get("additionalProperties")
                .and_then(serde_json::Value::as_bool)
                == Some(false)
            {
                if let Some(key) = object.keys().find(|key| !properties.contains_key(*key)) {
                    return Err(format!("structured output contains unknown field {key}"));
                }
            }
            for (key, child) in properties {
                if let Some(actual) = object.get(&key) {
                    validate_schema_node(&child, actual, depth + 1)?;
                }
            }
            true
        }
        "array" => {
            let array = value
                .as_array()
                .ok_or_else(|| "structured output must be an array".to_string())?;
            if let Some(max) = schema.get("maxItems").and_then(serde_json::Value::as_u64) {
                if array.len() as u64 > max {
                    return Err("structured output array is too large".into());
                }
            }
            if schema
                .get("uniqueItems")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
            {
                let mut seen = HashSet::new();
                if array.iter().any(|item| !seen.insert(item)) {
                    return Err("structured array contains duplicate values".into());
                }
            }
            if let Some(items) = schema.get("items") {
                for item in array {
                    validate_schema_node(items, item, depth + 1)?;
                }
            }
            true
        }
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        _ => return Err("structured schema uses an unsupported type".into()),
    };
    if !valid {
        return Err(format!("structured output does not match type {kind}"));
    }
    if kind == "string" {
        if let Some(max) = schema.get("maxLength").and_then(serde_json::Value::as_u64) {
            if value
                .as_str()
                .is_some_and(|text| text.chars().count() as u64 > max)
            {
                return Err("structured output string is too long".into());
            }
        }
    }
    Ok(())
}
