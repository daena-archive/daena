// AI project index management.
use super::*;

pub fn attach_project_index(runtime: &SharedAiRuntime, project_root: &str) {
    let index = if project_root.trim().is_empty() {
        None
    } else {
        AiIndex::open(std::path::Path::new(project_root).join(".daena/ai/index.sqlite")).ok()
    };
    if let Ok(mut runtime) = runtime.lock() {
        runtime.index_root = index.as_ref().map(|_| project_root.to_owned());
        runtime.index = index;
        runtime.index_cancel = None;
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
    if runtime.index.is_none() && runtime.index_cancel.is_some() {
        return AiIndexStatus {
            available: false,
            state: Some(IndexState::Indexing),
            provider: None,
            embedding_available: false,
            message: Some("AI index rebuild is in progress".into()),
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
pub fn ai_index_status(
    project_id: String,
    core: State<'_, crate::SharedCore>,
    runtime: State<'_, SharedAiRuntime>,
    settings: State<'_, Arc<Mutex<SettingsStore>>>,
) -> Result<AiIndexStatus, String> {
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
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
    let configured = settings.lock().ok().and_then(|store| store.load().ok());
    let Some(configured) = configured else {
        status.message = Some("AI provider settings are unavailable".into());
        return Ok(status);
    };
    match resolve_ai_provider_with_credential(&configured, Some(&project_id), false, false) {
        Ok(provider) => {
            status.provider = Some(provider.provider_id.clone());
            status.embedding_available = provider.embedding_available;
            if !provider.embedding_available {
                status.message = Some(format!(
                    "Semantic indexing is unavailable for active provider '{}': embedding capability is not configured",
                    provider.provider_id
                ));
            }
        }
        Err(error) => status.message = Some(error),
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
        && metadata.provider_id == provider.provider_id
        && metadata.model_id == provider.embedding_model_or_model()
        && metadata.capability_identity == provider.capability_identity
        && metadata.normalized
        && metadata.serializer_version
            == format!(
                "{}:{}",
                daena_ai::index::EMBEDDING_SERIALIZER_VERSION,
                AI_CHUNKER_VERSION
            )
        && dimension.is_none_or(|d| metadata.dimension == d))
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
    let configured = settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .load()?;
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
    let provider = resolve_ai_provider(&configured, Some(&project_id), true)?;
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
    let query_vector = embedder
        .embed_async(std::slice::from_ref(&query))
        .await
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

pub(super) fn project_chunks(project: &ProjectStore) -> Result<Vec<TextChunk>, String> {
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

// Reserve before the project scan so even an immediate cancellation or
// revocation is observed. Return the handle on every exit, including read
// failures, unless the project was detached or reopened in the meantime.
pub(super) struct Rebuild {
    runtime: SharedAiRuntime,
    index: Option<AiIndex>,
    pub(super) cancel: Arc<std::sync::atomic::AtomicBool>,
}

impl Rebuild {
    pub(super) fn begin(runtime: &SharedAiRuntime, project_id: &str) -> Result<Self, String> {
        let mut state = runtime
            .lock()
            .map_err(|_| "AI runtime lock poisoned".to_string())?;
        if state.index_root.as_deref() != Some(project_id) {
            return Err(AiError::IndexUnavailable.to_string());
        }
        let index = state
            .index
            .take()
            .ok_or_else(|| "An AI index rebuild is already in progress".to_string())?;
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        state.index_cancel = Some(cancel.clone());
        Ok(Self {
            runtime: runtime.clone(),
            index: Some(index),
            cancel,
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
                state.index = self.index.take();
                state.index_cancel = None;
                state.index_state = None;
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
    let mut rebuild = Rebuild::begin(runtime.inner(), &project_id)?;
    let configured = settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .load()?;
    ensure_active_project(core.inner(), &project_id)?;
    crate::ensure_project_ai_enabled(&project_id)?;
    let provider = resolve_ai_provider(&configured, Some(&project_id), true)?;
    if !provider.embedding_available {
        return Err(format!(
            "Semantic indexing is unavailable for active provider '{}': embedding capability is not configured",
            provider.provider_id
        ));
    }
    let endpoint = provider.endpoint.clone();
    let model = provider.embedding_model_or_model();
    let provider_id = provider.provider_id.clone();
    let remote = provider.remote;
    let api_key = provider.api_key.clone();
    let capability_identity = provider.capability_identity.clone();
    let expected = project_id.clone();
    let chunks = crate::with_read_project(core.clone(), move |project| {
        require_project(project, &expected)?;
        project_chunks(project).map_err(CoreError::Conflict)
    })
    .await?;
    ensure_active_project(core.inner(), &project_id)?;
    let lifecycle = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = &rebuild.cancel;
        let index = rebuild.index.as_mut().expect("reserved index");
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err("AI index rebuild cancelled".into());
        }
        ensure_active_project(&lifecycle, &project_id)?;
        crate::ensure_project_ai_enabled(&project_id)?;
        let provider = LmStudioEmbeddingProvider {
            endpoint,
            model: model.clone(),
            remote,
            api_key,
        };
        let probe_dimension = provider
            .embed(&["Daena embedding dimension probe".into()])
            .map_err(|error| error.to_string())?
            .pop()
            .map(|vector| vector.len())
            .ok_or_else(|| "embedding provider returned no probe vector".to_string())?;
        let mut metadata = EmbeddingMetadata {
            provider_id: provider_id.clone(),
            model_id: model,
            dimension: probe_dimension,
            normalized: true,
            capability_identity,
            serializer_version: format!(
                "{}:{}",
                daena_ai::index::EMBEDDING_SERIALIZER_VERSION,
                AI_CHUNKER_VERSION
            ),
        };
        let mut sources = BTreeMap::<String, Vec<TextChunk>>::new();
        for chunk in chunks {
            sources
                .entry(chunk.source.source_id.clone())
                .or_default()
                .push(chunk);
        }
        let mut chunk_count = 0;
        let mut embedded_count = 0;
        let mut reused_count = 0;
        for source_chunks in sources.values() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("AI index rebuild cancelled".to_string());
            }
            let report = index
                .index_source(source_chunks, &metadata, &provider, || {
                    cancel.load(std::sync::atomic::Ordering::Relaxed)
                })
                .map_err(|error| error.to_string())?;
            chunk_count += report.chunk_count;
            embedded_count += report.embedded_count;
            reused_count += report.reused_count;
            metadata = index
                .embedding_metadata()
                .map_err(|error| error.to_string())?
                .unwrap_or(metadata);
        }
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            return Err("AI index rebuild cancelled".into());
        }
        let live_source_ids: Vec<String> = sources.keys().cloned().collect();
        index
            .prune_missing_sources(&live_source_ids)
            .map_err(|error| error.to_string())?;
        Ok(AiIndexRebuildResult {
            chunk_count,
            embedded_count,
            reused_count,
            state: index.state().map_err(|error| error.to_string())?,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
