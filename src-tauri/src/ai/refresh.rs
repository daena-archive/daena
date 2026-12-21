//! One debounced worker for the active project. The runtime generation covers
//! every committed mutation, including plugin saves and imports between exports.
use super::*;
use daena_ai::index::{IndexDelta, EMBEDDING_BATCH_SIZE};
use std::time::Instant;

const QUIET_PERIOD: Duration = Duration::from_millis(1500);

#[derive(Clone, PartialEq, Eq)]
pub(super) struct RefreshTarget {
    root: String,
    stamp: String,
    pub(super) binding: crate::settings::AiProviderSettings,
}

impl RefreshTarget {
    pub(super) fn current(
        core: &crate::SharedCore,
        settings: &crate::SharedSettings,
        root: &str,
    ) -> Result<Self, String> {
        let configured = settings
            .lock()
            .map_err(|_| "settings lock poisoned")?
            .load()?;
        let binding = project_provider(&configured, Some(root))?.clone();
        if !provider_profile(&configured, Some(root), true)?.embedding_available {
            return Err("Configure an embedding model and enable embedding support first.".into());
        }
        Ok(Self {
            root: root.to_owned(),
            stamp: current_stamp(core, root)?,
            binding,
        })
    }
}

#[derive(Default)]
pub(super) struct IndexSchedule {
    pub(super) pending: Option<(RefreshTarget, Instant)>,
    blocked: Option<RefreshTarget>,
    pub(super) progress: Option<String>,
    pub(super) failure: Option<String>,
    pub(super) stale: Option<(String, String)>,
}

impl IndexSchedule {
    pub(super) fn failure_for(
        &self,
        settings: &AppSettings,
        root: &str,
        stamp: &str,
    ) -> Option<&str> {
        let target = self.blocked.as_ref()?;
        if target.stamp != stamp || project_provider(settings, Some(root)).ok()? != &target.binding
        {
            return None;
        }
        self.failure.as_deref()
    }

    fn due(&mut self, target: Option<&RefreshTarget>, now: Instant) -> bool {
        if self.blocked.as_ref() == target && target.is_some() {
            return false;
        }
        let Some(target) = target else {
            self.pending = None;
            return false;
        };
        self.failure = None;
        self.blocked = None;
        match &self.pending {
            Some((queued, since)) if queued == target => now.duration_since(*since) >= QUIET_PERIOD,
            _ => {
                self.pending = Some((target.clone(), now));
                false
            }
        }
    }
}

fn automatic_target(
    core: &crate::SharedCore,
    runtime: &SharedAiRuntime,
    settings: &crate::SharedSettings,
    root: &str,
) -> Option<RefreshTarget> {
    let configured = settings.lock().ok()?.load().ok()?;
    let binding = project_provider(&configured, Some(root)).ok()?;
    if !binding.automatic_index || binding.model.is_empty() {
        return None;
    }
    let provider = provider_profile(&configured, Some(root), true).ok()?;
    if !provider.embedding_available {
        return None;
    }
    let stamp = current_stamp(core, root).ok()?;
    let guard = runtime.lock().ok()?;
    if guard.index_root.as_deref() != Some(root)
        || guard.index.is_none()
        || profile_state(&guard, root, &provider, &stamp).ok()? == IndexState::Ready
    {
        return None;
    }
    Some(RefreshTarget {
        root: root.to_owned(),
        stamp,
        binding: binding.clone(),
    })
}

pub(super) fn take_due_refresh(
    core: &crate::SharedCore,
    runtime: &SharedAiRuntime,
    settings: &crate::SharedSettings,
    now: Instant,
) -> Option<(RefreshTarget, Rebuild)> {
    let root = {
        let state = runtime.lock().ok()?;
        if state.index_cancel.is_some() {
            return None;
        }
        state.index_root.clone()?
    };
    let target = automatic_target(core, runtime, settings, &root);
    let mut state = runtime.lock().ok()?;
    if state.index_root.as_deref() != Some(&root)
        || state.index_cancel.is_some()
        || !state.schedule.due(target.as_ref(), now)
        || !state.cancellations.is_empty()
    {
        return None;
    }
    Some((target?, Rebuild::reserve(runtime, &mut state, &root).ok()?))
}

pub(crate) fn start_index_scheduler(
    core: crate::SharedCore,
    runtime: SharedAiRuntime,
    settings: crate::SharedSettings,
) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(750)).await;
            let (c, r, s) = (core.clone(), runtime.clone(), settings.clone());
            // Neither settings I/O nor project locks belong on the async executor.
            let next = tauri::async_runtime::spawn_blocking(move || {
                take_due_refresh(&c, &r, &s, Instant::now())
            })
            .await;
            if let Ok(Some((target, work))) = next {
                let _ = run_refresh(core.clone(), settings.clone(), target, work, true).await;
            }
        }
    });
}

pub(super) fn collect_sources(
    project: &ProjectStore,
    root: &str,
    stamp: &str,
) -> Result<BTreeMap<String, LiveSource>, CoreError> {
    if project_stamp(project, root)? != stamp {
        return Err(CoreError::Conflict(
            "Project changed before indexing".into(),
        ));
    }
    let ids = project.live_entity_names()?.into_keys().collect();
    live_sources(project, &ids, None).map_err(CoreError::Conflict)
}

// Derive a bounded, author-facing preview only when the settings panel asks
// about a new stale generation. No source text is retained in the runtime.
pub(super) fn stale_summary(
    project: &ProjectStore,
    root: &str,
    stamp: &str,
    reader: AiIndex,
) -> Result<String, CoreError> {
    let metadata = reader
        .embedding_metadata()
        .map_err(|e| CoreError::Conflict(e.to_string()))?
        .ok_or_else(|| CoreError::Conflict("Missing index profile".into()))?;
    let mut inventory = reader
        .source_inventory(metadata.dimension)
        .map_err(|e| CoreError::Conflict(e.to_string()))?;
    let names = project.live_entity_names()?;
    let mut changed = 0;
    let mut examples = Vec::new();
    for (id, live) in collect_sources(project, root, stamp)? {
        let old = inventory.remove(&id);
        if (old.is_none() && live.text.trim().is_empty())
            || old.is_some_and(|(stored, _)| stored == live.source)
        {
            continue;
        }
        changed += 1;
        if examples.len() < 3 {
            let name = names
                .get(&live.entity_id)
                .map(String::as_str)
                .unwrap_or("Entry");
            examples.push(format!(
                "{} ({})",
                name.chars().take(50).collect::<String>(),
                live.source.source_kind
            ));
        }
    }
    let removed = inventory.len();
    let mut message = format!("{changed} changed · {removed} removed");
    if !examples.is_empty() {
        message.push_str(" · ");
        message.push_str(&examples.join(", "));
    }
    Ok(message)
}

pub(super) fn plan_changes(
    index: &AiIndex,
    metadata: &EmbeddingMetadata,
    sources: &BTreeMap<String, LiveSource>,
    cancelled: impl Fn() -> bool,
) -> Result<IndexDelta, IndexError> {
    let mut delta = IndexDelta::default();
    let inventory = if index.state()? == IndexState::Ready
        && index.embedding_metadata()?.as_ref() == Some(metadata)
    {
        index.source_inventory(metadata.dimension)?
    } else {
        BTreeMap::new()
    };
    for (id, live) in sources {
        if cancelled() {
            return Err(IndexError::Cancelled);
        }
        if inventory
            .get(id)
            .is_some_and(|(source, _)| source == &live.source)
        {
            delta.retained.insert(id.clone(), live.source.clone());
        } else {
            let chunks =
                daena_ai::index::chunk_markdown(live.source.clone(), &live.text, 16 * 1024);
            if !chunks.is_empty() {
                delta.changed.insert(id.clone(), chunks);
            }
        }
    }
    Ok(delta)
}

pub(super) fn apply_changes<P: EmbeddingProvider>(
    job: &RebuildJob<'_, P>,
    provider: &ResolvedAiProvider,
    sources: BTreeMap<String, LiveSource>,
) -> Result<AiIndexRebuildResult, String> {
    let mut index = job.work.writer()?;
    let cancelled = || job.work.cancel.load(std::sync::atomic::Ordering::Acquire);
    let previous = index.embedding_metadata().map_err(|e| e.to_string())?;
    let known = previous.filter(|meta| *meta == embedding_profile(provider, meta.dimension));
    let mut metadata = known
        .clone()
        .unwrap_or_else(|| embedding_profile(provider, 0));
    let mut delta =
        plan_changes(&index, &metadata, &sources, cancelled).map_err(|e| e.to_string())?;
    // A deletion-only refresh needs no provider call. A manual rebuild probes
    // even an unchanged profile to detect a server-side dimension change.
    if !job.background || known.is_none() || !delta.changed.is_empty() {
        job.work.active()?.schedule.progress = Some("Checking the embedding model…".into());
        let dimension = job
            .embed(&["Daena embedding dimension probe".into()])
            .map_err(|e| e.to_string())?
            .pop()
            .map(|v| v.len())
            .filter(|n| *n > 0)
            .ok_or("Embedding provider returned no probe vector")?;
        if known.is_some() && metadata.dimension != dimension {
            metadata.dimension = dimension;
            delta =
                plan_changes(&index, &metadata, &sources, cancelled).map_err(|e| e.to_string())?;
        }
        metadata.dimension = dimension;
    }
    let total: usize = delta
        .changed
        .values()
        .map(|c| c.len().div_ceil(EMBEDDING_BATCH_SIZE))
        .sum();
    let count = delta.changed.len();
    drop(sources);
    let label = if count == 1 { "source" } else { "sources" };
    let mut done = 0;
    let staged = index
        .stage_delta(&delta, &metadata, job, job.stamp, || {
            if cancelled() {
                return true;
            }
            let Ok(mut state) = job.work.active() else {
                return true;
            };
            state.schedule.progress = Some(if done < total {
                format!("Updating {count} {label} · batch {} of {total}", done + 1)
            } else {
                "Publishing the updated index…".into()
            });
            done += 1;
            false
        })
        .map_err(|e| e.to_string())?;
    job.publish(staged)
}

pub(super) async fn run_refresh(
    core: crate::SharedCore,
    settings: crate::SharedSettings,
    target: RefreshTarget,
    work: Rebuild,
    background: bool,
) -> Result<AiIndexRebuildResult, String> {
    let work = Arc::new(work);
    let task = work.clone();
    let expected = target.clone();
    let result = async {
        let root = target.root.clone();
        let stamp = target.stamp.clone();
        let sources = crate::with_shared_read_project(core.clone(), move |project| {
            collect_sources(project, &root, &stamp)
        })
        .await?;
        tauri::async_runtime::spawn_blocking(move || {
            drop(task.active()?);
            let configured = settings
                .lock()
                .map_err(|_| "settings lock poisoned")?
                .load()?;
            if project_provider(&configured, Some(&expected.root))? != &expected.binding {
                return Err("AI provider changed during the scan".into());
            }
            let mut provider = resolve_ai_provider(&configured, Some(&expected.root), true)?;
            let client = LmStudioEmbeddingProvider {
                endpoint: provider.endpoint.clone(),
                model: provider.embedding_model_or_model(),
                remote: provider.remote,
                api_key: provider.api_key.take(),
            };
            let job = RebuildJob {
                work: &task,
                core: &core,
                root: &expected.root,
                stamp: &expected.stamp,
                settings: &settings,
                binding: &expected.binding,
                client,
                background,
            };
            apply_changes(&job, &provider, sources)
        })
        .await
        .map_err(|err| err.to_string())?
    }
    .await;
    if result.is_err() {
        if let Ok(mut state) = work.runtime.lock() {
            if state
                .index_cancel
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &work.cancel))
            {
                // Do not repeatedly retry a broken provider, or immediately undo Cancel.
                state.schedule.blocked = Some(target);
                state.schedule.failure = Some(
                    if work.cancel.load(std::sync::atomic::Ordering::Acquire) {
                        "Index update cancelled. Retry when ready."
                    } else {
                        "Index update stopped. Check the provider and project, then retry."
                    }
                    .into(),
                );
            }
        }
    }
    result
}
