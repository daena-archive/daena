// AI retrieval context builders.
use super::*;

pub(super) fn has_capability(caller: &AiCaller, capability: &str) -> bool {
    matches!(caller.kind, daena_ai::CallerKind::TrustedShell)
        || caller
            .capabilities
            .iter()
            .any(|granted| granted == capability)
}

pub(super) fn has_project_scope(caller: &AiCaller) -> bool {
    matches!(caller.kind, daena_ai::CallerKind::TrustedShell)
        || caller
            .resource_scopes
            .iter()
            .any(|scope| scope == &format!("project:{}", caller.project_id) || scope == "project:*")
}

pub(super) fn source_allowed(policy: &RetrievalPolicy, source_kind: &str) -> bool {
    policy.allowed_source_kinds.is_empty()
        || policy
            .allowed_source_kinds
            .iter()
            .any(|kind| kind == source_kind)
}

pub(super) use daena_ai::index::hash_text;
use daena_plugin_host::NamespaceOwnership;

pub(super) struct RetrievalAccess<'a> {
    caller: &'a AiCaller,
    policy: &'a RetrievalPolicy,
    namespaces: Option<&'a NamespaceOwnership>,
}

impl RetrievalAccess<'_> {
    pub fn allows(&self, kind: &str) -> bool {
        source_allowed(self.policy, kind)
            && match kind {
                "document" => has_capability(self.caller, "document.read"),
                "field" => {
                    self.policy.include_shared_fields
                        && (has_capability(self.caller, "field.read:self")
                            || has_capability(self.caller, "field.read:shared"))
                }
                "relationship" => {
                    has_capability(self.caller, "relationship.read")
                        && (matches!(self.policy.mode, RetrievalMode::Project)
                            || matches!(self.policy.mode, RetrievalMode::Related)
                                && self.policy.relationship_depth > 0)
                }
                _ => false,
            }
    }

    pub fn entity_names(&self, project: &ProjectStore) -> Result<BTreeMap<String, String>, String> {
        if !has_capability(self.caller, "entity.read") {
            return Ok(BTreeMap::new());
        }
        project.live_entity_names().map_err(|e| e.to_string())
    }

    pub fn field(&self, field: &daena_core::FieldValue) -> bool {
        if !self.allows("field") {
            return false;
        }
        let daena_ai::CallerKind::AuthorizedPlugin { plugin_id } = &self.caller.kind else {
            return true;
        };
        let Some(registry) = self.namespaces else {
            return false;
        };
        if registry.owner(&field.namespace) == Some(plugin_id) {
            has_capability(self.caller, "field.read:self")
        } else {
            has_capability(self.caller, "field.read:shared")
                && registry.field_is_shared(&field.namespace, &field.key)
        }
    }
}

pub(super) fn retrieval_entity_ids(
    project: &ProjectStore,
    mode: RetrievalMode,
    seed_ids: &[String],
    relationship_depth: u8,
) -> Result<std::collections::BTreeSet<String>, String> {
    let live = project
        .live_entity_names()
        .map_err(|e| e.to_string())?
        .into_keys()
        .collect::<std::collections::BTreeSet<_>>();
    let mut entity_ids = seed_ids
        .iter()
        .filter(|id| live.contains(*id))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    if matches!(mode, RetrievalMode::Project) {
        return Ok(live);
    } else if matches!(mode, RetrievalMode::Related) {
        for _ in 0..relationship_depth {
            let current = entity_ids.iter().cloned().collect::<Vec<_>>();
            for entity_id in current {
                for relationship in project
                    .list_relationships(entity_id)
                    .map_err(|error| error.to_string())?
                {
                    if !live.contains(&relationship.source_id)
                        || !live.contains(&relationship.target_id)
                    {
                        continue;
                    }
                    entity_ids.insert(relationship.source_id);
                    entity_ids.insert(relationship.target_id);
                }
            }
        }
    }
    Ok(entity_ids)
}

#[cfg(test)]
pub fn build_retrieval_context(
    project: &ProjectStore,
    caller: &AiCaller,
    payload: &AiRetrievalPolicyPayload,
) -> Result<(String, Vec<SourceRef>), String> {
    assemble_context(
        project,
        caller,
        payload,
        None,
        None,
        DEFAULT_LIMITS.max_input_bytes,
    )
}

/// Terms are literal FTS prefixes. Avoid requiring boilerplate from the
/// instruction to occur verbatim in a document. Keep both ends of a long query.
pub(super) fn query_terms(query: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut terms = query
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| t.len() <= 96 && t.chars().any(char::is_alphanumeric))
        .map(str::to_lowercase)
        .filter(|t| {
            !matches!(
                t.as_str(),
                "a" | "an"
                    | "the"
                    | "and"
                    | "is"
                    | "it"
                    | "of"
                    | "in"
                    | "to"
                    | "with"
                    | "for"
                    | "this"
                    | "that"
                    | "please"
                    | "rewrite"
                    | "generate"
                    | "write"
                    | "text"
                    | "selection"
                    | "more"
            )
        })
        .filter(|t| seen.insert(t.clone()))
        .collect::<Vec<_>>();
    if terms.len() > 24 {
        terms.drain(12..terms.len() - 12);
    }
    terms
}

pub(super) fn term_score(text: &str, terms: &[String]) -> usize {
    if terms.is_empty() {
        return 0;
    }
    let lower = text.to_lowercase();
    terms.iter().filter(|t| lower.contains(t.as_str())).count()
}

fn same_source(a: &SourceRef, b: &SourceRef) -> bool {
    a.source_kind == b.source_kind
        && a.entity_id == b.entity_id
        && if a.source_kind == "document" {
            a.document_id == b.document_id
        } else {
            a.canonical_path == b.canonical_path
        }
}

fn overlaps(a: &SourceRef, b: &SourceRef) -> bool {
    same_source(a, b)
        && (a.source_kind != "document" || a.byte_start < b.byte_end && b.byte_start < a.byte_end)
}

/// Fuse evidence at the excerpt level. A semantic hit in a different paragraph
/// of the same manuscript must not promote every paragraph in that manuscript.
fn merge_hybrid_passages(
    mut lexical: Vec<RetrievedPassage>,
    semantic: Vec<RetrievedPassage>,
    seeds: &[String],
    terms: &[String],
    selection: &str,
) -> Vec<RetrievedPassage> {
    let active = |p: &RetrievedPassage| {
        p.source
            .entity_id
            .as_ref()
            .is_some_and(|id| seeds.contains(id))
    };
    let selection = selection.trim();
    let selected = |p: &RetrievedPassage| {
        active(p)
            && !selection.is_empty()
            && p.source.source_kind == "document"
            && (p.text.contains(selection) || selection.contains(p.text.trim()))
    };
    lexical.sort_by_cached_key(|p| {
        (
            !selected(p),
            std::cmp::Reverse(term_score(&p.text, terms)),
            !active(p),
            p.lexical_rank,
        )
    });
    let mut ranked = lexical
        .into_iter()
        .enumerate()
        .map(|(i, p)| (1.0 / (61 + i) as f64, p))
        .collect::<Vec<_>>();
    for (i, p) in semantic.into_iter().enumerate() {
        let score = 1.0 / (61 + i) as f64;
        if let Some((total, _)) = ranked
            .iter_mut()
            .find(|(_, q)| overlaps(&p.source, &q.source))
        {
            *total += score;
        } else {
            ranked.push((score, p));
        }
    }
    ranked.sort_by(|(a, p), (b, q)| selected(q).cmp(&selected(p)).then_with(|| b.total_cmp(a)));
    let mut seen = HashSet::new();
    ranked
        .into_iter()
        .filter(|(_, p)| {
            seen.insert((
                p.source.entity_id.clone(),
                p.source.source_kind.clone(),
                p.source.excerpt_hash.clone(),
            ))
        })
        .enumerate()
        .map(|(rank, (_, mut p))| {
            p.lexical_rank = rank as u32;
            p
        })
        .collect()
}

/// Rank byte ranges first, so a long manuscript doesn't allocate a copy
/// and citation for every paragraph. Keep adjacent paragraphs from the
/// active heading near the selection when their lexical scores are tied.
fn document_passages(
    doc: daena_core::Document,
    terms: &[String],
    selection: &str,
    rank: u32,
    limit: usize,
    matches_only: bool,
    omitted: &mut usize,
) -> Vec<RetrievedPassage> {
    let body = &doc.body;
    let anchor = (!selection.trim().is_empty())
        .then(|| body.find(selection.trim()))
        .flatten();
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut heading = 0;
    let mut active_heading = None;
    let mut offset = 0;
    for line in body.split_inclusive('\n').chain(std::iter::once("")) {
        let title = line.trim_start().starts_with('#');
        if title || line.trim().is_empty() {
            if start < offset {
                let block = body[start..offset].trim_end();
                if !block.is_empty() {
                    let score = term_score(block, terms);
                    let distance = anchor.map_or(usize::MAX, |a| {
                        if (start..offset).contains(&a) {
                            0
                        } else {
                            a.abs_diff(start).min(a.abs_diff(offset - 1))
                        }
                    });
                    if distance == 0 {
                        active_heading = Some(heading);
                    }
                    if !matches_only || score > 0 || distance == 0 {
                        ranges.push((start, block.len(), score, heading, distance));
                    }
                }
            }
            start = if title {
                heading = offset;
                offset
            } else {
                offset + line.len()
            };
        }
        offset += line.len();
    }
    ranges.sort_by_key(|&(start, _, score, heading, dist)| {
        (
            dist != 0,
            std::cmp::Reverse(score),
            active_heading != Some(heading),
            dist,
            start,
        )
    });
    *omitted += ranges.len().saturating_sub(limit);
    let content_hash = hash_text(body);
    ranges
        .into_iter()
        .take(limit)
        .map(|(start, len, _, _, _)| {
            let text = body[start..start + len].to_string();
            RetrievedPassage {
                source: SourceRef {
                    source_kind: "document".into(),
                    summary: None,
                    entity_id: Some(doc.entity_id.clone()),
                    document_id: Some(doc.id.clone()),
                    canonical_path: Some(format!("entities/{}/document.md", doc.entity_id)),
                    revision: doc.revision.clone(),
                    content_hash: content_hash.clone(),
                    byte_start: Some(start as u64),
                    byte_end: Some((start + len) as u64),
                    excerpt_hash: hash_text(&text),
                },
                text,
                lexical_rank: rank,
            }
        })
        .collect()
}

fn authorize(
    caller: &AiCaller,
    payload: &AiRetrievalPolicyPayload,
) -> Result<RetrievalPolicy, String> {
    let mode = match payload.mode {
        AiRetrievalMode::None => RetrievalMode::None,
        AiRetrievalMode::ExplicitOnly => RetrievalMode::ExplicitOnly,
        AiRetrievalMode::Related => RetrievalMode::Related,
        AiRetrievalMode::Project => RetrievalMode::Project,
    };
    if payload.relationship_depth > 2 || payload.passage_count > 32 {
        return Err("retrieval policy exceeds the host bounds".into());
    }
    if !matches!(mode, RetrievalMode::None) && payload.passage_count == 0 {
        return Err("retrieval policy requires passageCount".into());
    }
    if matches!(mode, RetrievalMode::Project) && !has_capability(caller, "search.query") {
        return Err(AiError::RemoteContextDenied.to_string());
    }
    let policy = RetrievalPolicy {
        mode: mode.clone(),
        seed_ids: payload.seed_ids.clone(),
        allowed_source_kinds: payload.allowed_source_kinds.clone(),
        relationship_depth: payload.relationship_depth,
        passage_count: payload.passage_count,
        include_shared_fields: payload.include_shared_fields,
    };
    if matches!(mode, RetrievalMode::None) {
        return Ok(policy);
    }
    if policy.seed_ids.is_empty() && !matches!(mode, RetrievalMode::Project) {
        return Err("retrieval policy requires seedIds".into());
    }
    if !has_capability(caller, "document.read") {
        return Err(AiError::RemoteContextDenied.to_string());
    }
    if !has_project_scope(caller) {
        return Err(AiError::RemoteContextDenied.to_string());
    }
    if matches!(mode, RetrievalMode::Related)
        && policy.relationship_depth > 0
        && !has_capability(caller, "relationship.read")
    {
        return Err(AiError::RemoteContextDenied.to_string());
    }
    Ok(policy)
}

#[cfg(test)]
pub(super) fn assemble_context(
    project: &ProjectStore,
    caller: &AiCaller,
    payload: &AiRetrievalPolicyPayload,
    namespaces: Option<&NamespaceOwnership>,
    semantic: Option<(&SharedAiRuntime, &ResolvedAiProvider, &[f32])>,
    budget: usize,
) -> Result<(String, Vec<SourceRef>), String> {
    retrieve(project, caller, payload, namespaces, semantic, budget, "")
        .map(|(text, e)| (text, e.sources))
}

pub(super) fn retrieve(
    project: &ProjectStore,
    caller: &AiCaller,
    payload: &AiRetrievalPolicyPayload,
    namespaces: Option<&NamespaceOwnership>,
    semantic: Option<(&SharedAiRuntime, &ResolvedAiProvider, &[f32])>,
    budget: usize,
    selection: &str,
) -> Result<(String, Evidence), String> {
    let policy = authorize(caller, payload)?;
    let mode = policy.mode.clone();
    if matches!(mode, RetrievalMode::None) {
        return Ok((String::new(), Evidence::default()));
    }
    let access = RetrievalAccess {
        caller,
        policy: &policy,
        namespaces,
    };
    let entity_ids = retrieval_entity_ids(
        project,
        mode.clone(),
        &policy.seed_ids,
        policy.relationship_depth,
    )?;
    let terms = query_terms(payload.query.as_deref().unwrap_or_default());
    let limit = policy.passage_count as usize;
    let mut evidence = Evidence::default();
    let semantic_passages = if let Some((runtime, provider, vector)) = semantic {
        let live = live_sources(project, &entity_ids, Some(&access))?;
        let result = with_search_index(
            runtime,
            &caller.project_id,
            provider,
            vector.len(),
            |index| semantic_passages(index, vector, &live, limit).map_err(|e| e.to_string()),
        );
        evidence.hybrid = result.as_ref().is_ok_and(|hits| !hits.is_empty());
        result.unwrap_or_default()
    } else {
        vec![]
    };
    let mut passages = Vec::new();
    let project_query = matches!(mode, RetrievalMode::Project)
        && payload
            .query
            .as_deref()
            .is_some_and(|q| !q.trim().is_empty());
    if access.allows("relationship")
        && (!matches!(mode, RetrievalMode::Project) || !terms.is_empty())
    {
        let entity_names = access.entity_names(project)?;
        let mut relationship_ids = std::collections::BTreeSet::new();
        for entity_id in &entity_ids {
            for relationship in project
                .list_relationships(entity_id.clone())
                .map_err(|error| error.to_string())?
            {
                if !entity_ids.contains(&relationship.source_id)
                    || !entity_ids.contains(&relationship.target_id)
                    || !relationship_ids.insert(relationship.id.clone())
                {
                    continue;
                }
                let source_name = entity_names
                    .get(&relationship.source_id)
                    .map(String::as_str)
                    .unwrap_or(&relationship.source_id);
                let target_name = entity_names
                    .get(&relationship.target_id)
                    .map(String::as_str)
                    .unwrap_or(&relationship.target_id);
                let metadata = if relationship.metadata.trim().is_empty() {
                    String::new()
                } else {
                    format!(" Metadata: {}", relationship.metadata)
                };
                let text = format!(
                    "{source_name} --{}--> {target_name}.{metadata}",
                    relationship.relationship_type
                );
                if project_query && term_score(&text, &terms) == 0 {
                    continue;
                }
                let summary = relationship_summary(
                    project,
                    source_name,
                    target_name,
                    &relationship.relationship_type,
                    &relationship.metadata,
                );
                let hash = hash_text(&text);
                passages.push(RetrievedPassage {
                    source: SourceRef {
                        source_kind: "relationship".into(),
                        summary: Some(summary),
                        entity_id: Some(relationship.source_id),
                        document_id: None,
                        canonical_path: Some(format!("relationships/{}.json", relationship.id)),
                        revision: relationship.revision,
                        content_hash: hash.clone(),
                        byte_start: Some(0),
                        byte_end: Some(text.len() as u64),
                        excerpt_hash: hash,
                    },
                    text,
                    lexical_rank: 0,
                });
            }
        }
    }
    let mut retrieved_document_ids = HashSet::new();
    if access.allows("document") && matches!(mode, RetrievalMode::Project | RetrievalMode::Related)
    {
        if !terms.is_empty() {
            for passage in project
                .search_document_passages(terms.join(" "), limit, &entity_ids)
                .map_err(|error| error.to_string())?
            {
                if !source_allowed(&policy, &passage.source_kind)
                    || passage.source_kind != "document"
                    || (matches!(mode, RetrievalMode::Related)
                        && !entity_ids.contains(&passage.entity_id))
                {
                    continue;
                }
                let document = project
                    .list_documents(passage.entity_id.clone())
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .find(|document| document.body == passage.content);
                let Some(document) = document else {
                    continue;
                };
                if retrieved_document_ids.insert(document.id.clone()) {
                    let anchor = if policy.seed_ids.contains(&document.entity_id) {
                        selection
                    } else {
                        ""
                    };
                    passages.extend(document_passages(
                        document,
                        &terms,
                        anchor,
                        passage.lexical_rank as u32,
                        limit * 2,
                        matches!(mode, RetrievalMode::Project),
                        &mut evidence.omitted,
                    ));
                }
            }
        }
    }
    // The document FTS index contains neither fields nor relationships.
    // Search those live, applying the same access checks as vector retrieval.
    let search_fields = access.allows("field") && (!project_query || !terms.is_empty());
    let fallback_rank_start = passages.len() as u32;
    if !project_query || search_fields {
        for (rank, entity_id) in entity_ids.into_iter().enumerate() {
            if !project_query && access.allows("document") {
                for document in project
                    .list_documents(entity_id.clone())
                    .map_err(|error| error.to_string())?
                {
                    if retrieved_document_ids.contains(&document.id) {
                        continue;
                    }
                    let anchor = if policy.seed_ids.contains(&entity_id) {
                        selection
                    } else {
                        ""
                    };
                    passages.extend(document_passages(
                        document,
                        &terms,
                        anchor,
                        fallback_rank_start + rank as u32,
                        limit * 2,
                        false,
                        &mut evidence.omitted,
                    ));
                }
            }
            if search_fields {
                for field in project
                    .list_fields(entity_id.clone())
                    .map_err(|error| error.to_string())?
                {
                    if !access.field(&field) {
                        continue;
                    }
                    let text = format!("{} {} {}", field.namespace, field.key, field.value);
                    if project_query && term_score(&text, &terms) == 0 {
                        continue;
                    }
                    let hash = hash_text(&text);
                    passages.push(RetrievedPassage {
                        source: SourceRef {
                            source_kind: "field".into(),
                            summary: None,
                            entity_id: Some(entity_id.clone()),
                            document_id: None,
                            canonical_path: Some(format!(
                                "entities/{}/fields/{}-{}.json",
                                entity_id, field.namespace, field.key
                            )),
                            revision: field.revision,
                            content_hash: hash.clone(),
                            byte_start: Some(0),
                            byte_end: Some(text.len() as u64),
                            excerpt_hash: hash,
                        },
                        text,
                        lexical_rank: rank as u32 + 1,
                    });
                }
            }
        }
    }
    let passages = merge_hybrid_passages(
        passages,
        semantic_passages,
        &policy.seed_ids,
        &terms,
        selection,
    );
    let identity = |s: &SourceRef| {
        (
            s.source_kind.clone(),
            s.entity_id.clone(),
            s.document_id.clone().or_else(|| s.canonical_path.clone()),
        )
    };
    let mut excluded: HashSet<_> = passages.iter().map(|p| identity(&p.source)).collect();
    evidence.omitted += passages.len();
    let mut built = daena_ai::BuiltContext {
        blocks: vec![],
        total_bytes: 0,
    };
    let mut remaining =
        budget.saturating_sub(append_retrieved_context(String::new(), "x".into()).len() - 1);
    for passage in passages {
        if built.blocks.len() == limit {
            break;
        }
        let block = daena_ai::ContextBlock {
            source: passage.source,
            text: passage.text,
        };
        let bytes = daena_ai::render_context_block(built.blocks.len(), &block.text).len()
            + usize::from(!built.blocks.is_empty());
        if bytes > remaining {
            continue;
        }
        remaining -= bytes;
        evidence.omitted -= 1;
        excluded.remove(&identity(&block.source));
        built.total_bytes += block.text.len();
        evidence.sources.push(block.source.clone());
        evidence.excerpts.push(block.text.clone());
        built.blocks.push(block);
    }
    evidence.omitted_sources = excluded.len();
    Ok((daena_ai::render_context_blocks(&built), evidence))
}

pub(super) fn semantic_passages(
    index: &AiIndex,
    vector: &[f32],
    live: &BTreeMap<String, LiveSource>,
    limit: usize,
) -> Result<Vec<RetrievedPassage>, IndexError> {
    let hits = index.search_ranges(vector, limit, |id, source, start, end, hash| {
        verified_excerpt(live, id, source, start, end, hash).is_some_and(|text| {
            source.source_kind == "document" || text.len() == live[&source.source_id].text.len()
        })
    })?;
    let ids = hits.into_iter().map(|h| h.chunk_id).collect::<Vec<_>>();
    Ok(index
        .chunks_for_ids(&ids)?
        .into_iter()
        .enumerate()
        .filter_map(|(rank, chunk)| {
            let entry = live.get(&chunk.source.source_id)?;
            let text = verified_excerpt(
                live,
                &chunk.id,
                &chunk.source,
                chunk.byte_start,
                chunk.byte_end,
                &chunk.text_hash,
            )?;
            // A prefix of structured JSON is not a usable fact.
            if chunk.source.source_kind != "document" && text.len() != entry.text.len() {
                return None;
            }
            Some(RetrievedPassage {
                source: SourceRef {
                    source_kind: chunk.source.source_kind.clone(),
                    summary: entry.summary.clone(),
                    entity_id: Some(entry.entity_id.clone()),
                    document_id: (chunk.source.source_kind == "document")
                        .then(|| chunk.source.source_id.clone()),
                    canonical_path: Some(entry.path.clone()),
                    revision: chunk.source.revision,
                    content_hash: chunk.source.source_hash,
                    byte_start: Some(chunk.byte_start),
                    byte_end: Some(chunk.byte_end),
                    excerpt_hash: chunk.text_hash,
                },
                text: text.to_string(),
                lexical_rank: rank as u32,
            })
        })
        .collect())
}

pub(super) fn direct_policy(
    entity_id: Option<String>,
    query: Option<String>,
    relationship_depth: Option<u8>,
) -> Option<AiRetrievalPolicyPayload> {
    let entity_id = entity_id.filter(|id| !id.trim().is_empty());
    let has_query = query
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty());
    if entity_id.is_none() && !has_query {
        return None;
    }
    let related = entity_id.is_some();
    let policy = AiRetrievalPolicyPayload {
        mode: if related {
            AiRetrievalMode::Related
        } else {
            AiRetrievalMode::Project
        },
        query,
        seed_ids: entity_id.into_iter().collect(),
        allowed_source_kinds: Vec::new(),
        relationship_depth: if related {
            relationship_depth.unwrap_or(1).min(2)
        } else {
            0
        },
        passage_count: 8,
        include_shared_fields: true,
    };
    Some(policy)
}

/// Capture the project identity before dispatch. Do not hold a project or runtime
/// lock across inference. Read the current source revisions *after* embedding.
#[allow(clippy::too_many_arguments)]
pub(super) fn context_preparation(
    core: crate::SharedCore,
    runtime: SharedAiRuntime,
    caller: AiCaller,
    policy: Option<AiRetrievalPolicyPayload>,
    provider: ResolvedAiProvider,
    selection: String,
    namespaces: Option<NamespaceOwnership>,
    budget: usize,
) -> Result<ContextPreparation, String> {
    if let Some(payload) = &policy {
        authorize(&caller, payload)?;
    }
    let session = crate::current_session(&core)?;
    let service = session.core.lock().map_err(|_| "core lock poisoned")?;
    let project = service
        .project(crate::trusted_shell())
        .map_err(|e| e.to_string())?;
    let epoch = project.database_epoch().to_owned();
    let root = project.info().map(|info| info.root);
    if root.as_ref().is_some_and(|root| root != &caller.project_id)
        || (root.is_none() && !cfg!(test))
    {
        return Err(AiError::RemoteContextDenied.to_string());
    }
    Ok(Box::pin(async move {
        if let Some(root) = root.as_deref() {
            ensure_active_project(&core, root).map_err(|_| AiError::Cancelled)?;
        }
        let query = policy
            .as_ref()
            .filter(|p| matches!(p.mode, AiRetrievalMode::Related | AiRetrievalMode::Project))
            .and_then(|p| p.query.as_deref())
            .filter(|q| !q.trim().is_empty());
        let searched = query.is_some();
        let vector = if let Some(query) = query.filter(|_| {
            runtime.lock().is_ok_and(|guard| {
                compatible_index(&guard, &caller.project_id, &provider, None).is_some()
            })
        }) {
            let embedder = LmStudioEmbeddingProvider {
                endpoint: provider.endpoint.clone(),
                model: provider.embedding_model_or_model(),
                remote: provider.remote,
                api_key: provider.api_key.clone(),
            };
            embedder
                .embed_async(&[query.to_owned()])
                .await
                .ok()
                .and_then(|mut v| v.pop())
        } else {
            None
        };
        // Reuse the read pool, keeping the writer available during a long search.
        let expected = root.clone();
        let expected_epoch = epoch.clone();
        let (prepared, generation) =
            crate::with_shared_read_project(core.clone(), move |project| {
                if project.database_epoch() != expected_epoch
                    || project.info().map(|i| i.root) != expected
                {
                    return Err(CoreError::ProjectNotOpen);
                }
                let generation = if expected.is_some() {
                    Some(project.content_generation()?)
                } else {
                    None
                };
                let (context, mut evidence) = match policy {
                    Some(policy) => retrieve(
                        project,
                        &caller,
                        &policy,
                        namespaces.as_ref(),
                        vector.as_deref().map(|v| (&runtime, &provider, v)),
                        budget,
                        &selection,
                    )
                    .map_err(CoreError::Conflict)?,
                    None => (String::new(), Evidence::default()),
                };
                evidence.lexical_fallback = searched && !evidence.hybrid;
                Ok((
                    (append_retrieved_context(selection, context), evidence),
                    generation,
                ))
            })
            .await
            .map_err(|_| AiError::IndexUnavailable)?;
        // No mixed-generation result may be dispatched, including after a restore
        // that reuses the same project directory.
        let session = crate::current_session(&core).map_err(|_| AiError::Cancelled)?;
        let service = session.core.lock().map_err(|_| AiError::Cancelled)?;
        let project = service
            .project(crate::trusted_shell())
            .map_err(|_| AiError::Cancelled)?;
        if project.database_epoch() != epoch
            || project.info().map(|i| i.root) != root
            || generation.is_some_and(|g| {
                project.content_generation().ok() != Some(g)
                    || !project.ai_enabled().unwrap_or(false)
            })
        {
            return Err(AiError::Cancelled);
        }
        Ok(prepared)
    }))
}

pub(super) fn append_retrieved_context(selection: String, retrieved_context: String) -> String {
    if retrieved_context.is_empty() {
        selection
    } else {
        format!("{selection}\n\n[RETRIEVED_CONTEXT]\n{retrieved_context}\n[/RETRIEVED_CONTEXT]")
    }
}

pub(crate) fn ensure_active_project(
    core: &crate::SharedCore,
    project_id: &str,
) -> Result<(), String> {
    let active = crate::current_info(core)?.ok_or_else(|| "No project is open".to_string())?;
    if active.root != project_id {
        return Err("AI request project does not match the open project".to_string());
    }
    Ok(())
}
