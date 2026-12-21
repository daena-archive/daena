// AI runtime core.
use super::*;

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub sources: Vec<SourceRef>,
    pub excerpts: Vec<String>,
    pub omitted: usize,
    pub omitted_sources: usize,
    pub hybrid: bool,
    pub lexical_fallback: bool,
}
impl From<Vec<SourceRef>> for Evidence {
    fn from(sources: Vec<SourceRef>) -> Self {
        Self {
            sources,
            ..Default::default()
        }
    }
}

pub type SharedAiRuntime = Arc<Mutex<AiRuntime>>;
/// Dropping this future cancels any in-flight query embedding.
pub type ContextPreparation = std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<(String, Evidence), AiError>> + Send>,
>;
pub(super) const MAX_BUFFERED_REQUESTS: usize = 32;
pub(super) const MAX_BUFFERED_EVENTS: usize = 64;
pub(super) const AI_CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(50);
pub(super) const MAX_PROVIDER_FRAME_BYTES: usize = 64 * 1024;
pub(super) const AI_CHUNKER_VERSION: &str = "chunker.v1";
#[derive(Default)]
pub struct AiRuntime {
    // Also covers provider lookups in progress and standalone semantic searches,
    // which don't yet have an individually cancellable stream ID.
    pub(super) provider_cancel: Arc<std::sync::atomic::AtomicBool>,
    pub(super) cancellations: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
    pub(super) events: HashMap<String, VecDeque<AiStreamEvent>>,
    pub(super) request_order: VecDeque<String>,
    pub(super) provider: Option<Arc<dyn AiProvider>>,
    pub(super) citations: HashMap<String, Evidence>,
    pub(super) index: Option<AiIndex>,
    pub(super) index_root: Option<String>,
    pub(super) index_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(super) index_state: Option<IndexState>,
    pub(super) schedule: IndexSchedule,
}

/// Request payload for `AiProvider` implementations. Fields are read by providers,
/// not by this crate's orchestration path.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub request_id: String,
    pub caller: daena_ai::AiCaller,
    pub model: String,
    pub instruction: String,
    pub context: String,
    pub output_contract: Option<serde_json::Value>,
    pub deadline: Duration,
}

pub trait AiProvider: Send + Sync {
    fn generate(
        &self,
        request: ProviderRequest,
        cancelled: Arc<std::sync::atomic::AtomicBool>,
    ) -> Vec<AiStreamEvent>;
}

#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeLoopbackProvider;

#[cfg(test)]
impl AiProvider for FakeLoopbackProvider {
    fn generate(
        &self,
        request: ProviderRequest,
        cancelled: Arc<std::sync::atomic::AtomicBool>,
    ) -> Vec<AiStreamEvent> {
        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            return vec![AiStreamEvent {
                evidence: None,
                sequence: 0,
                request_id: request.request_id,
                phase: "cancelled".into(),
                delta: None,
                output: None,
                error: None,
            }];
        }
        let output = if request.output_contract.is_some() {
            serde_json::json!({"summary": format!("Draft for {}", request.context)}).to_string()
        } else {
            format!("Rewritten: {}", request.context)
        };
        if output.len() > DEFAULT_LIMITS.max_output_bytes {
            return vec![AiStreamEvent {
                evidence: None,
                sequence: 0,
                request_id: request.request_id,
                phase: "failed".into(),
                delta: None,
                output: None,
                error: Some(AiError::OutputValidationFailed.to_string()),
            }];
        }
        let request_id = request.request_id;
        vec![
            AiStreamEvent {
                evidence: None,
                sequence: 0,
                request_id: request_id.clone(),
                phase: "delta".into(),
                delta: Some(output.clone()),
                output: None,
                error: None,
            },
            AiStreamEvent {
                evidence: None,
                sequence: 0,
                request_id,
                phase: "completed".into(),
                delta: None,
                output: Some(output),
                error: None,
            },
        ]
    }
}

impl AiRuntime {
    #[cfg(test)]
    pub fn with_provider(provider: Arc<dyn AiProvider>) -> Self {
        Self {
            provider: Some(provider),
            ..Self::default()
        }
    }
}

/// The single active project is closing or changing its provider, credentials
/// or disclosure permission. New work gets a fresh cancellation flag.
pub fn cancel_project_work(runtime: &SharedAiRuntime) {
    if let Ok(mut runtime) = runtime.lock() {
        std::mem::take(&mut runtime.provider_cancel)
            .store(true, std::sync::atomic::Ordering::Release);
        for flag in runtime
            .cancellations
            .values()
            .chain(runtime.index_cancel.iter())
        {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        // A request ID may still be polled by the shell after a switch.
        // Keep the sequence watermark so live subscribers can receive the
        // worker's final cancellation, but discard all project content now.
        runtime.schedule = IndexSchedule::default();
        runtime.citations.clear();
        for (id, queue) in &mut runtime.events {
            if let Some(last) = queue.pop_back() {
                let mut marker = if is_terminal_phase(&last.phase) {
                    remote_terminal_event(id, false)
                } else {
                    ai_event(id, "started", None)
                };
                marker.sequence = last.sequence;
                queue.clear();
                queue.push_back(marker);
            }
        }
    }
}
