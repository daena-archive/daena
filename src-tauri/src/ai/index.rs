// AI project index management.
use super::*;

pub fn attach_project_index(runtime: &SharedAiRuntime, project_root: &str) {
    let index = if project_root.trim().is_empty() {
        None
    } else {
        AiIndex::open(std::path::Path::new(project_root).join(".daena/ai/index.sqlite")).ok()
    };
    if let Ok(mut runtime) = runtime.lock() {
        if let Some(cancel) = &runtime.index_cancel {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        runtime.index_root = index.as_ref().map(|_| project_root.to_owned());
        runtime.index = index;
        runtime.index_cancel = None;
        runtime.schedule = IndexSchedule::default();
        runtime.index_state = if runtime.index.is_some() {
            None
        } else {
            Some(IndexState::Failed)
        };
    }
}

pub fn detach_project_index(runtime: &SharedAiRuntime) {
    if let Ok(mut runtime) = runtime.lock() {
        if let Some(cancel) = runtime.index_cancel.as_ref() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        runtime.index_root = None;
        runtime.index = None;
        runtime.index_cancel = None;
        runtime.schedule = IndexSchedule::default();
        runtime.index_state = None;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiIndexStatus {
    pub available: bool,
    pub state: Option<IndexState>,
    pub provider: Option<String>,
    pub embedding_available: bool,
    pub message: Option<String>,
}

pub fn index_status(runtime: &SharedAiRuntime) -> AiIndexStatus {
    let Ok(runtime) = runtime.lock() else {
        return AiIndexStatus {
            available: false,
            state: None,
            provider: None,
            embedding_available: false,
            message: Some("AI index runtime is unavailable".into()),
        };
    };
    if runtime.index_cancel.is_some() {
        return AiIndexStatus {
            available: false,
            state: Some(IndexState::Indexing),
            provider: None,
            embedding_available: false,
            message: Some(
                runtime
                    .schedule
                    .progress
                    .clone()
                    .unwrap_or_else(|| "Scanning project sources…".into()),
            ),
        };
    }
    let Some(index) = runtime.index.as_ref() else {
        return AiIndexStatus {
            available: false,
            state: runtime.index_state,
            provider: None,
            embedding_available: false,
            message: Some("No AI index is attached to the open project".into()),
        };
    };
    match index.state() {
        Ok(state) => AiIndexStatus {
            available: true,
            state: Some(state),
            provider: None,
            embedding_available: true,
            message: None,
        },
        Err(_) => AiIndexStatus {
            available: false,
            state: Some(IndexState::Failed),
            provider: None,
            embedding_available: false,
            message: Some("AI index status could not be read".into()),
        },
    }
}

#[tauri::command]
pub fn ai_index_cancel(
    runtime: State<'_, SharedAiRuntime>,
    project_id: String,
) -> Result<(), String> {
    cancel_rebuild(runtime.inner(), &project_id)
}

pub(super) fn cancel_rebuild(runtime: &SharedAiRuntime, project_id: &str) -> Result<(), String> {
    let runtime = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    if runtime.index_root.as_deref() != Some(project_id) {
        return Err(AiError::IndexUnavailable.to_string());
    }
    if let Some(cancel) = runtime.index_cancel.as_ref() {
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_index_status(
    project_id: String,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
) -> Result<AiIndexStatus, String> {
    let stamp = current_stamp(core.inner(), &project_id)?;
    if runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned")?
        .index_root
        .as_deref()
        != Some(&project_id)
    {
        return Err(AiError::IndexUnavailable.to_string());
    }
    let mut status = index_status(runtime.inner());
    let mut preview = None;
    let configured = settings.lock().ok().and_then(|store| store.load().ok());
    let Some(configured) = configured else {
        status.message = Some("AI provider settings are unavailable".into());
        return Ok(status);
    };
    match provider_profile(&configured, Some(&project_id), false) {
        Ok(provider) => {
            status.provider = Some(provider.provider_id.clone());
            status.embedding_available = provider.embedding_available;
            if status.state == Some(IndexState::Ready) && provider.embedding_available {
                let guard = runtime.lock().map_err(|_| "AI runtime lock poisoned")?;
                status.state = Some(profile_state(&guard, &project_id, &provider, &stamp)?);
                status.message = match status.state {
                    Some(IndexState::Incompatible) => Some("Build the semantic index for this provider and model. Keyword search remains available.".into()),
                    Some(IndexState::PartiallyStale) => {
                        if let Some((_, message)) = guard.schedule.stale.as_ref().filter(|(key, _)| key == &stamp) {
                            Some(message.clone())
                        } else {
                            if guard.schedule.pending.is_none() {
                                if let Some(reader) = guard.index.as_ref().and_then(|idx| idx.read_snapshot().ok().flatten()) {
                                    preview = Some(reader);
                                }
                            }
                            Some("Project data has changed. Rebuild to include the latest sources.".into())
                        }
                    },
                    _ => None,
                };
            }
            if !provider.embedding_available {
                status.message = Some(format!(
                    "Semantic indexing is unavailable for active provider '{}': embedding capability is not configured",
                    provider.provider_id
                ));
            }
        }
        Err(error) => status.message = Some(error),
    }
    if let Some(reader) = preview {
        let root = project_id.clone();
        let expected = stamp.clone();
        if let Ok(message) = crate::with_shared_read_project(core.inner().clone(), move |project| {
            stale_summary(project, &root, &expected, reader)
        })
        .await
        {
            let mut guard = runtime.lock().map_err(|_| "AI runtime lock poisoned")?;
            if guard.index_root.as_deref() == Some(&project_id) && guard.index_cancel.is_none() {
                guard.schedule.stale = Some((stamp.clone(), message.clone()));
                status.message = Some(message);
            }
        }
    }
    if let Ok(guard) = runtime.lock() {
        if guard.index_root.as_deref() != Some(&project_id) {
            return Err(AiError::IndexUnavailable.to_string());
        }
        if let Some(message) = guard.schedule.failure_for(&configured, &project_id, &stamp) {
            status.state = Some(IndexState::Failed);
            status.message = Some(message.to_owned());
        } else if guard.schedule.pending.is_some() {
            status.message = Some("Waiting for edits and active requests to finish…".into());
        }
    }
    Ok(status)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiIndexRebuildResult {
    pub chunk_count: usize,
    pub embedded_count: usize,
    pub reused_count: usize,
    pub state: IndexState,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiHybridMatch {
    pub chunk_id: String,
    pub source_id: String,
    pub source_kind: String,
    pub score: f32,
}

pub(super) fn profile_state(
    runtime: &AiRuntime,
    root: &str,
    provider: &ResolvedAiProvider,
    stamp: &str,
) -> Result<IndexState, String> {
    let Some(index) = compatible_index(runtime, root, provider, None) else {
        return Ok(IndexState::Incompatible);
    };
    let indexed = index.generation_stamp().map_err(|err| err.to_string())?;
    Ok(if indexed.as_deref() == Some(stamp) {
        IndexState::Ready
    } else {
        IndexState::PartiallyStale
    })
}

pub(super) fn compatible_index<'a>(
    runtime: &'a AiRuntime,
    root: &str,
    provider: &ResolvedAiProvider,
    dimension: Option<usize>,
) -> Option<&'a AiIndex> {
    if !provider.embedding_available || runtime.index_root.as_deref() != Some(root) {
        return None;
    }
    let index = runtime.index.as_ref()?;
    let metadata = index.embedding_metadata().ok()??;
    (index.state().ok()? == IndexState::Ready
        && metadata.dimension > 0
        && metadata == embedding_profile(provider, dimension.unwrap_or(metadata.dimension)))
    .then_some(index)
}

/// Never hold the runtime lock during a disk-backed vector scan. Cancellation,
/// event polling and project changes must stay responsive while it runs.
pub(super) fn with_search_index<T>(
    runtime: &SharedAiRuntime,
    root: &str,
    provider: &ResolvedAiProvider,
    dimension: usize,
    search: impl FnOnce(&AiIndex) -> Result<T, String>,
) -> Result<T, String> {
    let guard = runtime
        .lock()
        .map_err(|_| "AI runtime lock poisoned".to_string())?;
    let index = compatible_index(&guard, root, provider, Some(dimension))
        .ok_or_else(|| AiError::IndexUnavailable.to_string())?;
    if let Some(snapshot) = index.read_snapshot().map_err(|e| e.to_string())? {
        drop(guard);
        search(&snapshot)
    } else {
        search(index)
    }
}

#[tauri::command]
pub async fn ai_index_search(
    project_id: String,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
    query: String,
    limit: usize,
) -> Result<Vec<AiHybridMatch>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 32);
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
    let provider = resolve_active_provider(&runtime, &settings, &project_id)?;
    if !provider.embedding_available {
        return Err(format!(
            "Semantic indexing is unavailable for active provider '{}': embedding capability is not configured",
            provider.provider_id
        ));
    }
    let runtime = runtime.inner().clone();
    if !runtime
        .lock()
        .is_ok_and(|rt| compatible_index(&rt, &project_id, &provider, None).is_some())
    {
        return Err(AiError::IndexUnavailable.to_string());
    }
    let embedder = LmStudioEmbeddingProvider {
        endpoint: provider.endpoint.clone(),
        model: provider.embedding_model_or_model(),
        remote: provider.remote,
        api_key: provider.api_key.clone(),
    };
    let cancelled = provider.cancelled.clone();
    let query_vector = tokio::select! {
        biased;
        _ = cancellation_requested(&cancelled) => return Err(AiError::Cancelled.to_string()),
        result = embedder.embed_async(std::slice::from_ref(&query)) => result,
    }
    .map_err(|e| e.to_string())?
    .pop()
    .ok_or_else(|| "embedding provider returned no query vector".to_string())?;
    let expected = project_id.clone();
    let (chunks, epoch, generation) = crate::with_read_project(core.clone(), move |project| {
        require_project(project, &expected)?;
        let generation = project.content_generation()?;
        let ids = project.live_entity_names()?.into_keys().collect();
        let sources = live_sources(project, &ids, None).map_err(CoreError::Conflict)?;
        Ok((sources, project.database_epoch().to_owned(), generation))
    })
    .await?;
    ensure_active_project(core.inner(), &project_id)?;
    let expected = project_id.clone();
    let matches = tauri::async_runtime::spawn_blocking(move || {
        with_search_index(
            &runtime,
            &expected,
            &provider,
            query_vector.len(),
            |index| {
                let terms = query_terms(&query);
                let mut lexical: Vec<(String, usize)> = Vec::new();
                let mut sources = HashMap::new();
                let semantic = index
                    .search_ranges(&query_vector, limit, |id, source, start, end, hash| {
                        let Some(text) = verified_excerpt(&chunks, id, source, start, end, hash)
                        else {
                            return false;
                        };
                        let score = term_score(text, &terms);
                        if score > 0 {
                            let position = lexical.partition_point(|(other, n)| {
                                *n > score || *n == score && other.as_str() < id
                            });
                            if position < limit {
                                lexical.insert(position, (id.to_string(), score));
                                lexical.truncate(limit);
                            }
                        }
                        true
                    })
                    .map_err(|e| e.to_string())?;
                for (rank, (_, value)) in lexical.iter_mut().enumerate() {
                    *value = rank;
                }
                let fused = daena_ai::index::reciprocal_rank_fusion(&lexical, &semantic, limit);
                let ids = fused.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
                for c in index.chunks_for_ids(&ids).map_err(|e| e.to_string())? {
                    sources.insert(c.id, c.source);
                }
                Ok(fused
                    .into_iter()
                    .filter_map(|(chunk_id, score)| {
                        let source = sources.remove(&chunk_id)?;
                        Some(AiHybridMatch {
                            chunk_id,
                            source_id: source.source_id,
                            source_kind: source.source_kind,
                            score,
                        })
                    })
                    .collect())
            },
        )
    })
    .await
    .map_err(|error| error.to_string())??;
    // A scan no longer holds the runtime lock, so reject changes made
    // while scoring, including a restore at the same path.
    crate::with_read_project(core, move |project| {
        require_project(project, &project_id)?;
        if cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return Err(CoreError::Conflict(AiError::Cancelled.to_string()));
        }
        if project.database_epoch() != epoch || project.content_generation()? != generation {
            return Err(CoreError::Conflict(
                "Project changed during AI search. Run the query again.".into(),
            ));
        }
        Ok(matches)
    })
    .await
}

pub(super) fn display_metadata_value(value: &serde_json::Value) -> String {
    let rendered = match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Bool(value) => value.to_string(),
        serde_json::Value::Number(value) => value.to_string(),
        _ => value.to_string(),
    };
    let normalized = rendered.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let display = chars.by_ref().take(160).collect::<String>();
    if chars.next().is_some() {
        format!("{display}...")
    } else {
        display
    }
}

pub(super) fn relationship_summary(
    project: &ProjectStore,
    source_name: &str,
    target_name: &str,
    relationship_type: &str,
    raw_metadata: &str,
) -> String {
    let mut summary = format!("{source_name} --{relationship_type}--> {target_name}");
    let Ok(serde_json::Value::Object(metadata)) = serde_json::from_str(raw_metadata) else {
        return summary;
    };
    let labels = project
        .relationship_metadata_fields_for_type(relationship_type)
        .map(|fields| {
            fields
                .iter()
                .map(|field| (field.key.as_str(), field.label.as_str()))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let metadata_summary = metadata
        .iter()
        .filter(|(_, value)| !value.is_null() && value.as_str() != Some(""))
        .take(8)
        .map(|(key, value)| {
            format!(
                "{}: {}",
                labels.get(key.as_str()).copied().unwrap_or(key),
                display_metadata_value(value)
            )
        })
        .collect::<Vec<_>>();
    if !metadata_summary.is_empty() {
        summary.push_str(" · ");
        summary.push_str(&metadata_summary.join(" · "));
    }
    summary
}

fn require_project(project: &ProjectStore, expected: &str) -> Result<(), CoreError> {
    if project
        .info()
        .is_none_or(|info| info.root != expected || !info.ai_enabled)
    {
        return Err(CoreError::Conflict("AI project changed or disabled".into()));
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn project_chunks(
    project: &ProjectStore,
) -> Result<Vec<daena_ai::index::TextChunk>, String> {
    let ids = project
        .live_entity_names()
        .map_err(|e| e.to_string())?
        .into_keys()
        .collect();
    Ok(live_sources(project, &ids, None)?
        .into_values()
        .flat_map(|s| daena_ai::index::chunk_markdown(s.source, &s.text, 16 * 1024))
        .collect())
}

pub(super) struct LiveSource {
    pub source: ChunkSource,
    pub text: String,
    pub entity_id: String,
    pub path: String,
    pub summary: Option<String>,
}

/// Verify against live bytes, never against the copy of the text in the index.
pub(super) fn verified_excerpt<'a>(
    live: &'a BTreeMap<String, LiveSource>,
    id: &str,
    source: &ChunkSource,
    start: u64,
    end: u64,
    hash: &str,
) -> Option<&'a str> {
    let entry = live.get(&source.source_id)?;
    if &entry.source != source || start >= end || end - start > 16 * 1024 {
        return None;
    }
    let text = entry.text.get(start as usize..end as usize)?;
    (daena_ai::index::chunk_id(source, start, end, hash) == id && hash_text(text) == hash)
        .then_some(text)
}

/// Serialize once per allowed source. Only indexing builds Markdown chunks.
pub(super) fn live_sources(
    project: &ProjectStore,
    ids: &std::collections::BTreeSet<String>,
    access: Option<&RetrievalAccess<'_>>,
) -> Result<BTreeMap<String, LiveSource>, String> {
    let mut chunks = BTreeMap::new();
    let allow = |kind| access.is_none_or(|a| a.allows(kind));
    let names = match access {
        Some(access) if allow("relationship") => access.entity_names(project)?,
        _ => BTreeMap::new(),
    };
    for id in ids {
        let mut add = |source: ChunkSource, text: String, path: String, summary: Option<String>| {
            chunks.insert(
                source.source_id.clone(),
                LiveSource {
                    source,
                    text,
                    entity_id: id.clone(),
                    path,
                    summary,
                },
            );
        };
        if allow("document") {
            for doc in project
                .list_documents(id.clone())
                .map_err(|e| e.to_string())?
            {
                if doc.format != "markdown" && doc.format != "plain-text" {
                    continue;
                }
                let source = ChunkSource {
                    source_id: doc.id,
                    source_kind: "document".into(),
                    revision: doc.revision,
                    source_hash: hash_text(&doc.body),
                };
                add(source, doc.body, format!("entities/{id}/document.md"), None);
            }
        }
        if allow("field") {
            for field in project.list_fields(id.clone()).map_err(|e| e.to_string())? {
                if access.is_some_and(|a| !a.field(&field)) {
                    continue;
                }
                let value = serde_json::json!({"entityId":field.entity_id,"namespace":field.namespace,"key":field.key,"value":field.value});
                let source = ChunkSource {
                    source_id: format!("field:{id}:{}:{}", field.namespace, field.key),
                    source_kind: "field".into(),
                    revision: field.revision,
                    source_hash: hash_text(&value.to_string()),
                };
                add(
                    source,
                    daena_ai::index::canonical_json(&value),
                    format!(
                        "entities/{id}/fields/{}-{}.json",
                        field.namespace, field.key
                    ),
                    None,
                );
            }
        }
        if allow("relationship") {
            for rel in project
                .list_relationships(id.clone())
                .map_err(|e| e.to_string())?
            {
                if rel.source_id != *id || !ids.contains(&rel.target_id) {
                    continue;
                }
                let value = serde_json::json!({"id":rel.id,"sourceId":rel.source_id,"targetId":rel.target_id,"type":rel.relationship_type,"metadata":rel.metadata});
                let source = ChunkSource {
                    source_id: format!("relationship:{}", rel.id),
                    source_kind: "relationship".into(),
                    revision: rel.revision,
                    source_hash: hash_text(&value.to_string()),
                };
                let summary = access.map(|_| {
                    relationship_summary(
                        project,
                        names.get(id).unwrap_or(id),
                        names.get(&rel.target_id).unwrap_or(&rel.target_id),
                        &rel.relationship_type,
                        &rel.metadata,
                    )
                });
                add(
                    source,
                    daena_ai::index::canonical_json(&value),
                    format!("relationships/{}.json", rel.id),
                    summary,
                );
            }
        }
    }
    Ok(chunks)
}

pub(super) fn embedding_profile(
    provider: &ResolvedAiProvider,
    dimension: usize,
) -> EmbeddingMetadata {
    EmbeddingMetadata {
        provider_id: provider.provider_id.clone(),
        model_id: provider.embedding_model_or_model(),
        dimension,
        normalized: true,
        capability_identity: provider.capability_identity.clone(),
        serializer_version: format!(
            "{}:{}",
            daena_ai::index::EMBEDDING_SERIALIZER_VERSION,
            AI_CHUNKER_VERSION
        ),
    }
}

pub(super) fn project_stamp(project: &ProjectStore, root: &str) -> Result<String, CoreError> {
    require_project(project, root)?;
    Ok(format!(
        "{}:{}",
        project.database_epoch(),
        project.content_generation()?
    ))
}

pub(super) fn current_stamp(core: &crate::SharedCore, root: &str) -> Result<String, String> {
    let session = crate::current_session(core)?;
    let service = session.core.lock().map_err(|_| "core lock poisoned")?;
    let project = service
        .project(crate::trusted_shell())
        .map_err(|err| err.to_string())?;
    project_stamp(project, root).map_err(|err| err.to_string())
}

// Reserve before scanning. Leave the committed reader attached throughout.
pub(super) struct Rebuild {
    pub(super) runtime: SharedAiRuntime,
    pub(super) cancel: Arc<std::sync::atomic::AtomicBool>,
}

impl Rebuild {
    pub(super) fn begin(runtime: &SharedAiRuntime, project_id: &str) -> Result<Self, String> {
        let mut state = runtime
            .lock()
            .map_err(|_| "AI runtime lock poisoned".to_string())?;
        Self::reserve(runtime, &mut state, project_id)
    }

    pub(super) fn reserve(
        runtime: &SharedAiRuntime,
        state: &mut AiRuntime,
        project_id: &str,
    ) -> Result<Self, String> {
        if state.index_root.as_deref() != Some(project_id) {
            return Err(AiError::IndexUnavailable.to_string());
        }
        if state.index_cancel.is_some() {
            return Err("An AI index rebuild is already in progress".into());
        }
        if state.index.is_none() {
            return Err(AiError::IndexUnavailable.to_string());
        }
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        state.index_cancel = Some(cancel.clone());
        state.schedule = IndexSchedule::default();
        Ok(Self {
            runtime: runtime.clone(),
            cancel,
        })
    }

    pub(super) fn active(&self) -> Result<std::sync::MutexGuard<'_, AiRuntime>, String> {
        let state = self
            .runtime
            .lock()
            .map_err(|_| "AI runtime lock poisoned")?;
        if self.cancel.load(std::sync::atomic::Ordering::Acquire)
            || !state
                .index_cancel
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
        {
            return Err(IndexError::Cancelled.to_string());
        }
        Ok(state)
    }

    pub(super) fn writer(&self) -> Result<AiIndex, String> {
        self.active()?
            .index
            .as_ref()
            .ok_or_else(|| AiError::IndexUnavailable.to_string())?
            .generation_writer()
            .map_err(|err| err.to_string())
    }
}

pub(super) struct RebuildJob<'a, P> {
    pub(super) work: &'a Rebuild,
    pub(super) core: &'a crate::SharedCore,
    pub(super) root: &'a str,
    pub(super) stamp: &'a str,
    pub(super) settings: &'a Mutex<SettingsStore>,
    pub(super) binding: &'a crate::settings::AiProviderSettings,
    pub(super) client: P,
    pub(super) background: bool,
}

impl<P: EmbeddingProvider> EmbeddingProvider for RebuildJob<'_, P> {
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, IndexError> {
        // Do not send the next batch after a save, revocation or endpoint
        // switch. Release all project and settings locks before network I/O.
        while self.background
            && !self
                .work
                .active()
                .map_err(|_| IndexError::Cancelled)?
                .cancellations
                .is_empty()
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        self.while_current(|| Ok(()))
            .map_err(IndexError::Serialization)?;
        self.client.embed(inputs)
    }
}

impl<P> RebuildJob<'_, P> {
    // Serialize publication with saves, project switches, provider edits
    // and cancellation. Never run the scan or embedding under these locks.
    fn while_current<T>(&self, operation: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let root = self.root;
        let binding = self.binding;
        let session = crate::current_session(self.core)?;
        let service = session.core.lock().map_err(|_| "core lock poisoned")?;
        let project = service
            .project(crate::trusted_shell())
            .map_err(|err| err.to_string())?;
        if project_stamp(project, root).map_err(|err| err.to_string())? != self.stamp {
            return Err(
                "Project changed during indexing. Rebuild to include the latest sources.".into(),
            );
        }
        let settings = self.settings.lock().map_err(|_| "settings lock poisoned")?;
        let current = settings.load()?;
        if project_provider(&current, Some(root))? != binding
            || (endpoint_is_remote(&binding.endpoint)?
                && !remote_consent_matches(&current, root, &binding.id, &binding.endpoint))
        {
            return Err(
                "AI provider settings changed during indexing. Rebuild with the current settings."
                    .into(),
            );
        }
        let _active = self.work.active()?;
        operation()
    }

    pub(super) fn publish(
        &self,
        staged: daena_ai::index::StagedGeneration<'_>,
    ) -> Result<AiIndexRebuildResult, String> {
        let report = self.while_current(|| staged.publish().map_err(|err| err.to_string()))?;
        Ok(AiIndexRebuildResult {
            chunk_count: report.chunk_count,
            embedded_count: report.embedded_count,
            reused_count: report.reused_count,
            state: IndexState::Ready,
        })
    }
}

impl Drop for Rebuild {
    fn drop(&mut self) {
        if let Ok(mut state) = self.runtime.lock() {
            if state
                .index_cancel
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
            {
                state.index_cancel = None;
                state.index_state = None;
                state.schedule.progress = None;
            }
        }
    }
}

#[tauri::command]
pub async fn ai_index_rebuild(
    project_id: String,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
) -> Result<AiIndexRebuildResult, String> {
    let work = Rebuild::begin(runtime.inner(), &project_id)?;
    let target = RefreshTarget::current(core.inner(), settings.inner(), &project_id)?;
    run_refresh(
        core.inner().clone(),
        settings.inner().clone(),
        target,
        work,
        false,
    )
    .await
}
