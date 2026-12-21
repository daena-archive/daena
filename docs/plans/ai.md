# AI remainder

Product and architecture are in [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md).
This plan tracks [provider improvements](#saved-providers-and-anthropic-support),
deferred work and the remaining release checks.

## Text and retrieval priorities

Text generation, proposal review and semantic indexing are integrated with
the save system. The macOS AI-6 checks passed for the existing flow. Keep
the [Windows and Linux checks](#ai-6-checks-before-release) open and repeat
the native checks on all three platforms for the [new credential flow](#ai-7--saved-providers-and-keys).

| Phase | Status | What authors can use |
| --- | --- | --- |
| [AI-1 — Permissions](../ai/AI_INTEGRATION.md#91-capabilities) | Implemented | The host checks project access, plugin grants and source visibility. Remote context requires consent for the project, provider and endpoint. |
| [AI-2 — Index lifecycle](#ai-2--embedding-reliability-and-index-lifecycle) | Implemented | Opt-in automatic updates follow runtime changes. Authors can inspect progress, cancel and retry while the last complete index remains available. |
| AI-3 — Retrieval | Implemented | Queries combine authorized keyword matches with compatible vectors. Excerpts fit the model budget and disclose omissions. |
| [AI-4 — Generation](../ai/AI_INTEGRATION.md#53-normalized-events-and-errors) | Implemented | Text streams are cancellable. Structured suggestions require a complete validated result. Active requests retain their evidence when older results expire. |
| AI-5 — Proposal review | Implemented | Authors can inspect sources, edit drafts and accept changes through revision-checked saves. |
| AI-6 — Desktop verification | macOS verified | Both editor paths, integrated saves and indexing, two local providers and authenticated OpenRouter requests were exercised. Windows and Linux credential checks remain open. |
| [AI-7 — Saved providers](#ai-7--saved-providers-and-keys) | Implemented | Authors can manage keys on this computer and choose a connection per project. Native platform verification remains open. |
| [AI-8 — Anthropic Messages](#ai-8--anthropic-messages) | Implemented | Authors can use Anthropic and compatible servers for text generation with keyword retrieval. Live-provider checks remain open. |

Focused verification passed for host and broker behavior, retrieval, streaming,
rendered Writing proposals, snapshot scope and save conflicts. The Writing
bundle matched its source. Desktop and frontend builds and Svelte type checks
also passed. Keep the rendered editor, late-listener and conflict cases in
the regression suite.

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
Repeat the [integrated checks](#integrated-save-and-index-checks)
when changing storage or provider adapters.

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
and a rejected second link. Earlier fields and links remain visible.
The [integrated checks](#integrated-save-and-index-checks) also cover
successful revision handoff with the desktop save system.

### AI-6 — Desktop and live-provider evidence

The macOS checks used disposable projects and isolated settings. The
installed test bundles were instrumented debug builds. A native driver
operated the rendered shell and the embedded Writing webview, including
the real editor insertion callbacks. Writing used its authorized broker.
A controlled loopback provider supplied repeatable outputs and delays.
The live-provider checks below cover separate transport boundaries.

| Boundary | Verified behavior |
| --- | --- |
| LM Studio with GPT-OSS 20B and MiniLM-L6-v2 | Rewrite and generation in both surfaces, streaming, schema output, token counts, cancellation and reopen. An unloaded chat model returned HTTP 400 while embedding remained available. Reloading the model restored generation. |
| Ollama with Qwen 2.5 0.5B and all-minilm | The same text and embedding flows, including fallback before indexing and hybrid retrieval after rebuilding. |
| Connected project | A 2,501-chunk rebuild showed busy state and honored early cancellation. Rebuilding again, repeating searches, saving during a search and generating with and without embeddings succeeded. |
| Provider failures and lifecycle | Malformed and interrupted local streams failed without a final draft. Disabling AI or switching projects during a stalled stream cancelled the request and removed buffered project content. Regression tests cover deadlines and redacted embedding failures. |
| Editor insertion | In both editors, rewriting the second of two identical phrases preserved the first. Undo restored the original text. Generation at a cursor preserved the text on either side and the exact insertion survived save and reopen. |
| Competing changes | Switching tabs during a delayed Writing request left the newer shell draft intact. A competing document save prevented acceptance in both editors without changing the displayed text or overwriting the saved revision. |
| Terminal states | Cancellation after a delta produced no final output. Incomplete structured output failed validation without exposing a partial result. Host and rendered tests cover marked text deadlines, failures and cancellation. |
| Remote privacy | Public discovery works without claiming a credential. Changing endpoints prevents key reuse, stale writes and unapproved disclosure. |
| Authenticated OpenRouter | With an isolated provider binding and synthetic text, `openrouter/free` passed discovery and generation. Revoking consent during streamed reasoning cancelled the request, cleared buffered content and denied the next request. A separate free model returned a normalized rate-limit error. Diagnostics disclosed no prompt or key. The temporary Keychain entry was removed and absence verified. |

### Integrated save and index checks

**Accept all** saved two fields and two relationships on one entry. Both
fields and both links survived reopening. The shell and Writing rechecked
stored revisions before replacing the selection.

On a connected project, an edit and a Markdown import each superseded a
running automatic build. The driver supplied a fixture path in place of
the native file picker. The normal analysis, validation and commit commands
handled the import. Batch progress was visible through the host status API.
After cancellation during a model switch, reopening with the previous
profile returned searchable results. Retrying the new model succeeded.
Rebuilding with only `.daena/ai/` removed recovered all 409 chunks,
including the edit and import. All 20 portable files matched byte for byte.

## Saved providers and Anthropic support

### AI-7 — Saved providers and keys

[Provider setup and key sharing](../ai/AI_INTEGRATION.md#101-configuration-ownership)
apply to OpenAI-compatible services and Anthropic Messages. The shell uses a native
prompt under [ADR 0003](../adr/0003-ai-trust-privacy-and-proposals.md).
Settings and rendered checks cover adopting existing bindings, restoring
per-project preferences, stale changes, endpoint-specific revocation,
cancelled input and unavailable stores. The native macOS check covers independent keys, replacement,
endpoint isolation and removal.

**Release checks still open.** Use two disposable projects and two providers
in installed desktop builds. Add a key without opening a project, cancel
replacement, change targets during discovery and check late results. Verify
that switching stops pending generation and indexing. Revoke one project's
consent and confirm that the other still works. Repeat the
[AI-6 checks](#ai-6-checks-before-release) through an OS reboot, including
the native prompts, a locked store, Linux session-key migration and Windows
entry limits. Confirm synthetic keys never appear in shell IPC, diagnostics
or settings. Keep multiple accounts at the same provider and address
deferred until they have distinct credential identities and a selection UI.

### AI-8 — Anthropic Messages

[Anthropic and Anthropic-compatible connections](../ai/AI_INTEGRATION.md#anthropic-messages)
use AI-7's saved keys and project-specific permissions. Existing connections
keep their OpenAI-compatible default. The [structured output rules](../ai/AI_INTEGRATION.md#65-structured-output)
apply to both JSON prompts and native schemas.

Controlled checks cover request paths and headers, paginated and missing
discovery, fragmented text and thinking blocks, usage, authentication and
rate limits, malformed suggestions, interruption, cancellation and the
revocation path. A disposable project with a previous index retained
keyword evidence after switching. Rendered settings checks cover both
presets, manual model entry and capability controls.

**Release checks still open.** Repeat the [integrated checks](#integrated-save-and-index-checks)
in installed builds. Exercise rewrite, structured suggestions and snapshot
messages, including the embedded Writing flow where applicable. With an
authorized test account and synthetic text, verify official Anthropic and
a compatible endpoint, including [revocation during streaming](#ai-6-checks-before-release).
Compare reported input counts with the conservative byte budget for
English, multilingual and schema-constrained prompts. Check that no
incomplete result can be accepted and that switching back restores the
OpenAI-compatible model and compatible search index.

A separate embedding provider remains deferred. It needs explicit routing,
its own disclosure consent and verification that no content crosses to it
when permission is missing or revoked.

## Pending evidence

### AI-6 checks before release

**Windows and Linux credential stores.** Run the following explicit check
in an interactive session on each OS. It writes two unique synthetic keys,
checks replacement and endpoint isolation, deletes both and verifies absence. It
requires no provider account or network. It passed on macOS.

```sh
rtk cargo test -p daena --lib --locked --offline native_ai_credential_round_trip_and_removal -- --ignored
```

Repeat the authenticated check when changing adapters or credential handling.
Use a dedicated authorized account, synthetic content and the
[credential setup](../ai/AI_INTEGRATION.md#101-configuration-ownership).
Verify discovery, generation, revocation during streaming, denial of the next
request, redacted diagnostics and removal of the temporary credential.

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
