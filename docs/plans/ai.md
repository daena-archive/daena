# AI remainder

Product and architecture are in [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md).
This plan tracks deferred work and the remaining release checks.

## Text and retrieval priorities

Text generation, proposal review and semantic indexing are integrated with
the save system. **Next, verify the installed editors** and complete the
[AI-6 release checks](#ai-6-checks-before-release).

| Phase | Status | What authors can use |
| --- | --- | --- |
| [AI-1 — Permissions](../ai/AI_INTEGRATION.md#91-capabilities) | Implemented | The host checks project access, plugin grants and source visibility. Remote context requires consent for the project, provider and endpoint. |
| [AI-2 — Index lifecycle](#ai-2--embedding-reliability-and-index-lifecycle) | Implemented | Opt-in automatic updates follow runtime changes. Authors can inspect progress, cancel and retry while the last complete index remains available. |
| AI-3 — Retrieval | Implemented | Queries combine authorized keyword matches with compatible vectors. Excerpts fit the model budget and disclose omissions. |
| [AI-4 — Generation](../ai/AI_INTEGRATION.md#53-normalized-events-and-errors) | Implemented | Text streams are cancellable. Structured suggestions require a complete validated result. Active requests retain their evidence when older results expire. |
| AI-5 — Proposal review | Implemented | Authors can inspect sources, edit drafts and accept changes through revision-checked saves. |
| AI-6 — Desktop verification | Local flows verified | Two local providers passed the native harness. Installed-editor and authenticated remote checks remain open. |

Focused verification passed for host and broker behavior, retrieval, streaming,
rendered Writing proposals, snapshot scope and save conflicts. The Writing
bundle matched its source. Desktop and frontend builds and Svelte type checks
also passed. Repeat the native save and conflict cases with the integrated
desktop app before release.

### AI-2 — Embedding reliability and index lifecycle

[Index updates and recovery](../ai/AI_INTEGRATION.md#85-incremental-indexing-and-model-changes)
cover manual builds, per-project automatic refresh and atomic replacement.
The host tracks confirmed runtime changes between checkpoints. An edit
burst schedules one refresh. A competing save or import prevents obsolete
work from publishing. Unchanged sources retain their vectors and rows.
Changing provider or endpoint resets automatic indexing.

Regression coverage includes desktop-host saves, deletes, restores, imports,
interactive priority, queued work on close, profile changes with matching
dimensions, cancellation, a failed loopback provider and manual retry.
A separate process exited with a replacement staged. Reopening recovered
the previous searchable generation. Removing only the disposable index
and rebuilding recovered the restored document. The rendered settings
panel covers consent, batch progress, cancellation and retry.

Refresh still reads the live source inventory to find changes. Include
that scan in the [AI-3 scale checks](#ai-3--retrieval-quality-and-scale).
Repeat the [installed-app checks](#integrated-save-and-index-checks)
before release, particularly when changing the storage or provider adapters.

### AI-3 — Retrieval quality and scale

[Retrieval and ranking](../ai/AI_INTEGRATION.md#82-retrieval-methods) and
[context budgeting](../ai/AI_INTEGRATION.md#64-context-budgeting) are implemented.
Regression coverage includes long manuscripts, conflicting facts, UTF-8
ranges and hashes, two-hop scope, stale and private records, duplicate
hybrid hits, missing indexes, keyword matches on permitted fields and links,
oversized passages and concurrent edits.

AI-6 exercised repeated queries on 100 linked manuscripts during an edit.
The regression fixture compares lexical and hybrid results within each mode,
then detaches the index and checks lexical fallback. Source validation still
reads live text and scans vectors. Recheck latency, peak memory and edit
responsiveness when increasing the corpus size or changing the ranker.
Investigate if scans start to block interactive saves.

Provider-reported input counts for the tested English, multilingual and
schema-constrained prompts fit the conservative byte allowance. Keep the
estimate for unfamiliar tokenizers. Changing models clears the configured
window. Repeat the comparison when introducing a new adapter or tokenizer.

### AI-5 — Evidence and proposal review

[Proposal review](../ai/AI_INTEGRATION.md#11-shared-user-experience) is implemented
in the shell and embedded Writing flow. In-place source navigation keeps the
draft open. Automated checks cover the rendered Writing dialog, stale excerpts,
fallback and omission notices, late listeners, concurrent destination changes,
invalid targets, rejected writes and duplicate acceptance. They also cover
clearing and retyping a proposal, closing during draft preparation and
preserving a newer draft after a failed save.

Native checks covered source navigation, changing a cited document from
another view, refreshing the highlight, retrying, editing, accepting and
discarding. The store tests exercise **Accept all** with concurrent edits
and a rejected second link. Earlier fields and links remain visible. Recheck
revision handoff in both installed editors with the integrated save system.

### AI-6 — Desktop and live-provider evidence

A macOS Tauri harness used isolated settings and disposable projects. It
exercised shell IPC and rendered proposal, source and settings controls.
The embedded Writing webview used its authorized broker. The harness saved
the accepted callbacks through normal document commands and checked the
text after reopening the project.

| Boundary | Verified behavior |
| --- | --- |
| LM Studio with GPT-OSS 20B and MiniLM-L6-v2 | Rewrite and generation in both surfaces, streaming, schema output, token counts, cancellation and reopen. An unloaded chat model returned HTTP 400 while embedding remained available. Reloading the model restored generation. |
| Ollama with Qwen 2.5 0.5B and all-minilm | The same text and embedding flows, including fallback before indexing and hybrid retrieval after rebuilding. |
| Connected project | A 2,501-chunk rebuild showed busy state and honored early cancellation. Rebuilding again, repeating searches, saving during a search and generating with and without embeddings succeeded. |
| Provider failures and lifecycle | Malformed and interrupted local streams failed without a final draft. Disabling AI or switching projects during a stalled stream cancelled the request and removed buffered project content. Regression tests cover deadlines and redacted embedding failures. |
| Remote privacy | Public OpenRouter discovery worked without claiming a credential. A disposable macOS Keychain entry was stored and removed. Switching endpoints blocked key reuse, stale writes and unapproved disclosure. Revocation denied subsequent generation. No remote generation was sent. |

## Pending evidence

### AI-6 checks before release

1. **Installed editors.** Use a disposable project in the installed desktop
   app. In both the shell and Writing, select the second of two identical
   phrases, rewrite it and accept. Verify only that occurrence changes.
   Undo, generate at a cursor, accept, save and reopen. Check the exact
   insertion position and text. The harness bypassed the editor insertion
   callback. Keep the rendered dialog and late-listener regressions in the
   automated checks.
2. **Slow requests and conflicts.** Switch tabs while generating, then start
   another draft. Confirm late events cannot replace it. Save a competing
   edit from another pane before acceptance and confirm it survives. A text
   deadline may retain a marked partial draft. Cancellation, failure and
   incomplete structured output must leave nothing to accept.
3. **Authenticated remote provider.** Use a dedicated authorized account and
   synthetic content. Follow the [credential setup](../ai/AI_INTEGRATION.md#101-configuration-ownership)
   for the intended endpoint. Check discovery, generation and revocation
   mid-stream. Confirm the next request is denied, diagnostics contain no
   secrets or prompt text and the test key can be removed on each supported
   OS. Public discovery and a disposable local key covered separate parts
   of this flow.

### Integrated save and index checks

Recheck AI-5 revision handoff for document, field and multi-link acceptance.
In an installed build, enable [automatic updates](#ai-2--embedding-reliability-and-index-lifecycle)
on a disposable connected project. Edit and import during indexing, check
progress and interrupt a model change mid-batch. Reopen with the old profile,
confirm the last complete index is searchable, then retry. Compare portable
files before and after rebuilding only the disposable AI index. The rendered
panel and host tests exercise these boundaries separately.

V1 ComfyUI image generation remains separate from the text workflow.

## Later gated image slices

Not part of V1. Each needs its own delivery:

- provider-neutral plugin image capabilities;
- project visual profiles;
- image editing;
- reference images;
- vision analysis;
- image embeddings.

## Agentic tools

Not authorized. Before any model can invoke tools or perform multi-step
mutations, write a separate architecture plan and obtain explicit approval.
Minimum scope: tool schemas, per-step capabilities, user confirmation policy,
budgets, loop/deadlock prevention, durable audit, transactional rollback,
interruption, and adversarial testing.
