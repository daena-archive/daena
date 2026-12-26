# AI release checks and deferred features

## Text and retrieval priorities

Start with [AI-6 credential checks](#ai-6-checks-before-release) on Windows
and Linux. Repeat the native checks on all three platforms for
[AI-7 and AI-8](#saved-providers-and-anthropic-support). Follow the
[AI contract](../ai/AI_INTEGRATION.md) and
[ADR 0003](../adr/0003-ai-trust-privacy-and-proposals.md).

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

## Saved providers and Anthropic support

### AI-7 — Saved providers and keys

Use two disposable projects and two providers in installed desktop
builds. Add a key without opening a project, cancel
replacement, change targets during discovery and check late results. Verify
that switching stops pending generation and indexing. Revoke one project's
consent and confirm that the other still works. Repeat the
[AI-6 checks](#ai-6-checks-before-release) through an OS reboot, including
the native prompts, a locked store, Linux session-key migration and Windows
entry limits. Confirm synthetic keys never appear in shell IPC, diagnostics
or settings. Keep multiple accounts at the same provider and address
deferred until they have distinct credential identities and a selection UI.

### AI-8 — Anthropic Messages

Repeat the [integrated checks](#integrated-save-and-index-checks)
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

## Integrated save and index checks

Repeat these checks in the shell and embedded Writing editor when changing
storage, retrieval or adapters. Use isolated profiles, disposable projects
and synthetic text.

- **AI-1 and AI-4** Verify scoped access, endpoint changes and cancellation
  during generation. Test malformed streams, model unload, deadlines,
  missing deltas, late listeners, rate limits and project switches.
  Denied or incomplete results must leave no usable draft. Compare local
  streaming, schema output and token counts in LM Studio and Ollama.
- **AI-2** Save, delete, restore and import during an automatic build.
  Verify progress, cancellation and retry. Interrupt staged replacement,
  then reopen with the previous profile. Check the last complete index
  stays searchable. Switch models with matching dimensions and rebuild
  after removing only `.daena/ai/`. Compare chunks and portable bytes.
- **AI-3** Scale beyond 100 linked manuscripts. Compare keyword and hybrid
  hits during an edit and detach the index for fallback. Measure source
  inventory and vector scan time, peak memory and save responsiveness.
  Check conflicting facts, UTF-8 ranges, two-hop scope, stale and private
  records, deduplication and omitted passages. Compare reported input
  counts with the byte allowance for each new adapter or tokenizer.
- **AI-5** Rewrite the second of two identical phrases, undo and insert
  at a cursor. Verify both sides after reopening. Navigate to a citation,
  change it in another view and refresh. Retry, edit, discard and accept
  proposals. Test **Accept all** with two fields and two links, including
  a rejected second link. Check revision handoff, duplicate acceptance,
  tab changes and newer drafts after failure or a competing save.

## Deferred image features

Plan each feature separately from the [local ComfyUI workflow](../ai/AI_IMAGE_GENERATION.md).

- provider-neutral plugin image capabilities
- project visual profiles
- image editing
- reference images
- vision analysis
- image embeddings

## Agentic tools

Not authorized. Before any model can invoke tools or perform multi-step
mutations, write a separate architecture plan and obtain explicit approval.
Cover tool schemas, per-step capabilities, user confirmation policy,
budgets, loop/deadlock prevention, durable audit, transactional rollback,
interruption, and adversarial testing.
