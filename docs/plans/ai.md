# AI remainder

Product and architecture are in [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md).
This plan tracks deferred work and the remaining release checks.

## Text and retrieval priorities

[AI-1 permissions](../ai/AI_INTEGRATION.md#91-capabilities) and
[AI-4 generation](../ai/AI_INTEGRATION.md#53-normalized-events-and-errors)
are the baseline. AI-6 records desktop coverage and the remaining release checks.

### AI-2 — Embedding reliability and index lifecycle

**Deferred until the save-system work finishes.**

- Coordinate with the save-system owner before scheduling updates. Use confirmed
  runtime mutations, including edits, deletes, restores and imports. Watching
  portable files alone misses changes between checkpoints. Coalesce bursts,
  cancel superseded work and reuse only compatible vectors.
- Stage a replacement before publishing it. Today a model change followed by
  cancellation can clear the prior vectors. Preserve the previous generation
  on cancellation, provider failure and restart. Expose progress, incompatible
  profiles, stale sources and recovery actions.
- Verify by indexing a disposable project, editing and deleting sources, changing
  to a same-dimension model and interrupting a rebuild mid-batch. Switch back
  to the old profile and verify the last complete generation is usable.
  Delete only the disposable AI index and rebuild from the runtime database.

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
revision handoff when the save-system changes land.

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

- Before release, exercise the installed editor with real text selections,
  undo, cursor placement and tab switches during a slow generation. Confirm
  late events cannot replace a newer draft. Only a text deadline draft
  should remain reviewable. The harness bypassed the editor's insertion
  callback. Keep the automated late-listener and rendered dialog checks.
- With a dedicated authorized test account, repeat authenticated remote
  discovery, generation and revocation mid-stream using synthetic content.
  Verify redaction and key removal on each supported OS. The public catalog
  and a disposable local key cover separate boundaries.
- After AI-2, repeat the connected-project checks with automatic refresh,
  interruption, profile changes and recovery. Confirm progress beyond the
  current busy indicator and preservation of the last complete generation.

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
