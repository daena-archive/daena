# Writing Studio isolation

Moves the Writing Studio editor (`daena.writing`) out of the trusted main
webview into an isolated plugin webview. General isolation rules are in
[`PLUGIN_PLATFORM.md`](../plugins/PLUGIN_PLATFORM.md); the Language move in
[`plugin-isolation.md`](plugin-isolation.md) is the precedent.

## Decisions

- **The shell is the only writer.** The webview hosts the editor and hands its
  text to the shell. The shell treats it like typing in its own editor today
  (`updateDocumentBody`, autosave, `persistDocumentSnapshot`), so the document
  and inspector field edits still save in one `saveEntry` call with one
  revision. Conflict handling, recovery copies and the dirty indicator stay in
  the shell. The webview gets no `document.write` capability; the shell accepts
  text only for the entity it gave the webview.
- **What moves:** the content pane for manuscripts and reference pages: the
  editor, its header (title, mode toggle), read mode, the conflict banner, the
  AI rewrite/generate flow, the footer and the empty state.
- **What stays in the shell:** the sidebar, collection tabs, the manuscript
  outline, the create flow, quick open, history, and the inspector (fields,
  relationships, assets, Show on map).
- **AI runs through the broker in the webview.** Writing is the first plugin
  webview to call AI. It needs `ai.text.generate`; the project's AI-enabled
  state, the provider's name and the editor prompt templates reach it in the
  shell's `writing.ai-state` message, not through a broker method.
- **The webview stays mounted across entities.** The shell posts the next
  entity instead of remounting, so outline navigation stays fast.
- **Text larger than a message travels in chunks.** Events and broker calls
  are capped at 256 KiB. Drafts up to a safe inline size go in the state event;
  larger ones go through a chunked hand-off built on the existing transfer
  manager.
- **Leaving flushes, not just asks.** Before any navigation, project close or
  quit, the shell asks the webview for its last text and saves it.

## Protocol

Webview to shell, as `daena.writing/state@1` events (owner-bound, like
Language): `ready`, `draft` (entity id, token, text or a transfer id),
`flush-reply`, `conflict-action` (entity id, token, `reload` | `overwrite` |
`recovery`), `open-link`, `open-entity`, `fullscreen` (entity id, `on`),
`request-rename` and `request-archive` (entity id; the shell checks it is the
selection), `shortcut` (Cmd+K, Cmd+N, Alt+arrows).

Shell to webview, as host messages (capped at 64 KiB): `writing.load` (entity
id, token, revision, editable, placeholder, mode), `writing.flush` (request
id), `writing.saved` (revision), `writing.conflict` (message, canOverwrite),
`writing.save-error`, `writing.editable`, `writing.ai-state` (`enabled`, `providerName`, `templates`),
`writing.fullscreen` (`on`), `writing.title` (entity id, title). A kept webview
(keep-alive tabs) applies `writing.load` with a keep rule: a load for the entity and
revision the editor shows keeps the editor and its undo history (it adopts the new
token, `editable` and `placeholder`); any other load replaces it, except that text
the shell has not received is never discarded (the editor stays and the failure is
reported as a save error). `writing.saved` updates the revision the editor shows
when nothing is unsent. No message was added for hiding: the leave flush has
already run. A pooled Writing instance keeps [active AI requests](../ai/AI_INTEGRATION.md#94-streaming-transport)
until completion, cancellation or teardown. The webview reads
document text itself with `document.list`. The host does not cap broker
responses, but the SDK client does (256 KiB by default), so Writing raises its
client's limit to 96 MiB (`WRITING_RPC_MAX_RESPONSE_BYTES`); only the
webview-to-shell direction needs chunking.

**Tokens.** The shell issues an opaque token with every `writing.load` (a new
entry, or a reload of the same entry after a reload from disk or a conflict
reload). The webview echoes it on every draft and conflict action. The shell
accepts one only if its entity id is the current selection and its token is the
one it last posted; saving never changes the token, and `writing.saved` is
informational.

**Flush.** Before it posts a `writing.load` for the entry the webview already
shows, and from `flushAutoSave` (so every navigation, project close and window
close request), the shell posts `writing.flush` and waits up to 1.5 s for the
`flush-reply`. The reply carries the unsent text as a draft, or null. If it
carries text on a same-entry reload, that text wins and the webview keeps its
editor. Drafts are applied one at a time in arrival order, and a flush returns
only after the ones that arrived before the reply are applied.

**Chunked hand-off.** Text above 128 KiB (UTF-8), or whose JSON encoding exceeds
192 KiB, goes through `text.transfer.begin` / PUT chunks / `text.transfer.commit`
(capability `text.transfer`, at most 32 MiB). The draft names the transfer id and
the shell claims the text once with `plugin_take_text_transfer`.

## Status

The Writing webview is the only editor for manuscripts and reference pages. The
`daena:writing-webview` developer flag is gone. The shell editor still renders
for other entity types in a Writing tab and for Lore and Maps entries.

| Slice | State | Commit |
|---|---|---|
| 1. Platform plumbing | Done | `a228aad` |
| 2. Editing and saving through the shell | Done, not yet tried in the real app | `bb34fc0` |
| 3a. Save before the window closes or the app quits | Done, verified in the real app | `186d149` |
| 3b. Shell integration | Done, not yet tried in the real app | `4212e99` |
| 4. AI through the broker | Done, not yet tried in the real app | `f26afa0` |
| 5. Clean-up and switch-over | Done, not yet tried in the real app | `0ac3332` |

### Done

1. **Platform plumbing.** `daena.writing` is `sandboxed` with the
   `writing-workspace` host-surface view, an owner-bound
   `daena.writing/state@1` event forwarded to the shell as `writing-state`, and
   capabilities for shared assets, asset writes, AI and `text.transfer`. Rust
   serves `writing.js`/`writing.css` with the relaxed inline-style CSP the
   editor needs. Built by `npm run build:writing-ui`, drift-checked by
   `check:writing-ui`. The broker editor host (`src/lib/editor/broker-host.ts`)
   and leave tracker (`src/lib/modules/plugin-leave.ts`) are shared with
   Language. Bundled grants follow the manifest automatically, so existing
   projects get the new capabilities on their next open without a prompt.
2. **Editing and saving.** The webview runs the shared `RichTextEditor` and
   sends drafts; the shell checks entity and token and feeds
   `updateDocumentBody`, so `persistDocumentSnapshot` still saves document and
   fields together. `flushAutoSave` asks the webview first. Conflicts, saves and
   save errors are pushed to the webview. Every transfer now refreshes its
   deadline on each chunk.
3. **Close and quit (3a).** Closing is a handshake (`src-tauri/src/app_close.rs`):
   Rust holds the close, the shell acknowledges, saves and confirms or cancels;
   an 8 s fallback closes only a shell that never acknowledged. On macOS the app
   menu is built in `src-tauri/src/app_menu.rs` (Tauri's default, item for
   item) with a custom Quit so Cmd+Q uses the same handshake. This also fixed
   the old editor, which lost the last second of typing on quit.
4. **Shell integration (3b).**
   - **Guards.** Every path that hides or unmounts the webview, or changes its
     entry, saves first and stops if the save fails. The content-column toggle,
     history back and forward, creating an entry and the Houses tree's person
     link had no flush and now have one. `scripts/writing-shell-guards.test.mjs`
     checks the order for each path; its list is the audit.
   - **Notices.** While the webview shows, `error` and `projectDiagnostics`
     render as a strip above its slot, in normal flow, with the existing message
     styles and dismiss button. The top banner and the toast step aside for it.
   - **Rename and archive.** The header's Rename and double-click post
     `request-rename`, which opens the shell's edit dialog. Archive posts
     `request-archive`, which runs the entry's own archive confirmation and then
     `archiveSelected`. Both check the entry is the selection. A rename that
     leaves the editor in place sends `writing.title`, so the header updates
     without a reload.
   - **Keyboard.** `writingShortcutForKey` maps Cmd/Ctrl+K, Cmd/Ctrl+N and
     Alt+ArrowLeft/Right with the shell's own modifier rules, and the webview
     forwards them as `shortcut`. The shell runs them through `runShellShortcut`,
     which the window listeners use too.
   - **Full screen.** The editor's toggle and Escape publish `fullscreen` with
     the entry id and `on`. The shell keeps `writingFullscreen` out of
     `modalOverlayOpen`, so the webview stays visible, and the content column
     fills the window: the sidebar, top bar, workspace heading, collection,
     inspector and notice strip step aside. The webview sizes its editor to fill.
     The shell ends it with `writing.fullscreen` (`on: false`) on a selection
     change, when the pane is left or unmounted, and on Escape in the shell.
   - **Article and Edit stay webview-owned.** The webview takes its mode from the
     first `writing.load` and keeps its own after that, so switching needs no
     round trip. The open question from the old 3b list is settled this way.
   - **Tests.** `writing-bridge` and `writing-plugin-source` cover the new and
     changed messages, their rejection cases and the shortcut table.
     `writing-shell-guards` (in `test:shell`) covers the flush order and the shell
     wiring.

5. **AI through the broker (4).** The rewrite/generate flow runs in the webview
   when it is shown. The shell's own dialog and handlers stay, because Lore,
   Maps and unhandled Writing types still use them (see slice 5). Field fill
   stays in the shell.
   - **State and templates travel in `writing.ai-state`**, not through a broker
     method. The message is `{enabled, providerName, templates}`; the shell
     posts it after the webview's `ready` (every `ready` counts, so a webview
     that restarted gets it again) and whenever `projectInfo.aiEnabled`, the
     provider's name or `aiPromptTemplates` change. This replaces the planned
     read-only prompt-template method: the shell already holds the merged
     templates, and a push needs no new RPC method, capability or contract
     artifact and updates the webview when settings change. Templates are the
     shell's merged `kind === "editor"` ones with `id`, `label`, `instruction`,
     `requiresSelection`, `enabled` and `kind`. Disabled ones stay in the list,
     because the editor shows its built-in menu when it gets none. The message
     is built by `writingAiStateMessage` and kept under 60 KiB: when the
     templates do not fit, trailing ones are dropped (at most 64 are sent), and
     posting never fails on size. The webview parser rejects the whole message
     on any malformed template, a repeated id or a kind other than `editor`.
   - **Dialog.** `AiRewriteDialog.svelte` is the shell dialog ported (same
     titles and buttons, `AiProposalPreview`, usage line, messages), with the
     errors shown inside it. The rules live in pure modules: `ai-flow.ts`
     (retrieval policy and query, source text, accept guard, event reducer) and
     `ai-run.ts` (the request lifecycle, driven by an injected broker and
     timers). `validateAiProposal` moved to `src/lib/ai/proposal.ts` and the
     shell imports it from there. The editor is read-only while the dialog is
     open. Escape closes it when no request runs.
   - **Start.** The pending draft goes out at once (editor flush, then
     `publishNow`, without waiting for `writing.saved`); the entity, token and
     markdown at that moment are the snapshot. The request is
     `generate_text` with `immediateContext.selection` as in the shell, and a
     `retrievalPolicy` built the way `direct_retrieval_context` builds it:
     `related`, seed = the entity, depth 2, 8 passages, shared fields, no kind
     filter, `query` = name + instruction + plain selection cut to 4000
     characters (`project` mode if there were no entity).
   - **Poll, cancel, release.** `ai.request.poll` every 200 ms, deduped by
     sequence, until a terminal phase. The broker keeps only the last 64 events
     per request, so the run notices a sequence gap and takes the proposal from
     the terminal event's output (or `ai.request.result` when a completed event
     has none). After the end the run calls `ai.request.citations` and ignores
     the answer, so the broker drops its record. Cancel calls
     `ai.request.cancel` and waits for the `cancelled` event. Discard, Escape,
     any new `writing.load` and unmounting the dialog cancel and release a
     running request. Five failed polls in a row end the run. Closing the
     webview (leaving the pane, or closing the project) cancels AI requests
     bound to that webview's broker session and drops them from the host.
     Hiding the webview for an overlay does not. The shell's trusted
     `bundled:<plugin id>` session, and every other plugin, keep running.
   - **Accept** only when entity, token and the editor's markdown still equal
     the snapshot (the shell's message otherwise), then `validateAiProposal`,
     then `insertAiTextAtRequest` or `replaceAiTextWithMarkdown` with the shell's
     messages for a lost position. The new text is sent as a draft at once and
     the dialog closes; saving and conflicts stay with the shell.
   - **Broker fixes this needed.** (a) The sandboxed `/__rpc` path built its AI
     context with no settings store, so `ai.request.start` could never find the
     project's provider ("Configure an AI provider for this project first")
     for any isolated plugin. It now takes the managed `SharedSettings`.
     (b) Retrieval parity: the broker's retrieval is lexical only, while the
     shell's `ai_generate_text` also adds semantic (embedding) passages. The
     plugin protocol handler runs on the main thread, so the embedding call
     cannot run in `ai.request.start`. For `generate_text` with a `related` or
     `project` policy that has a query, and a provider with an embedding model,
     the request's own worker now runs a `ContextPreparation` after `started`:
     it embeds the query, merges the semantic passages with
     `build_retrieval_context_with_semantic` and replaces the request's context
     and citations. It holds no project lease or runtime lock across the network
     call, and every failure (no index, embedding error, project switched, or a
     context that no longer fits the input limit) keeps the lexical context the
     request started with. `semantic_retrieval_passages` was split into a
     blocking function and its async wrapper, and no longer holds the AI
     runtime lock while it embeds (`ai.request.poll` takes that lock on the
     main thread). Capability checks: `generate_text` is authorized by
     `ai.text.generate`, and the Writing manifest's `document.read`,
     `relationship.read`, `field.read:self` and `search.query` satisfy the
     retrieval checks (a broker test sends the webview's exact policy).
   - **Tests.** `writing-plugin-source` covers the `writing.ai-state` shape
     (accepted and rejected), the policy and query mapping, source text, the
     accept guard, the event reducer (dedupe, terminal phases, gaps, usage) and
     the run (polling, cancel, dispose, release, failures) on fake timers.
     `writing-bridge` covers `writingAiStateMessage` (filtering, caps, the size
     budget) and the shell wiring. Rust has tests for the context
     preparation, the deferral conditions and the broker with the Writing
     policy.

6. **Clean-up and switch-over (5).** The webview is on for every project; the
   flag is removed.
   - **Removed.** `writingWebviewEnabled` (the `localStorage` read) and its use
     in `writingWebviewShown`; the manuscripts and reference-page placeholder
     variants of the shell editor (`Write your manuscript…`, `Write this
     reference page…`), which the shell editor can no longer reach for those
     entries. The old assertion that the flag exists in
     `scripts/check-plugin-isolation.mjs` is now one that no `daena:writing-webview`
     appears in `src/`.
   - **One editor per entry.** `writingEntrySelected` (Writing section, entity
     type handled by the webview) decides the content column: the webview slot
     when `writingWebviewShown`, the shell editor only when
     `!writingEntrySelected`. When such an entry is selected but the webview is not
     shown (content pane hidden, or a state where the workspace grid renders without
     it), the column is empty, never the shell editor, so there is no second writer
     next to the webview's drafts. The other states the audit looked at (not
     ready, settings, project home, host view, Lore wiki, Houses tree, projection
     and plugin sandbox views) replace the whole workspace grid earlier in the
     template, so the editor branch is not reached at all.
     `writing-shell-guards.test.mjs` checks the derived, the branch chain and that
     the only `RichTextEditor` sits behind the guard.
   - **Kept, though the plan suggested removing it.** The shell editor
     (`RichTextEditor`, `MarkdownArticle`, Article and Edit, the conflict banner,
     `editorRef`, `editorFullscreen`), the shell AI rewrite dialog
     (`aiRewriteOpen`, `startAiRewrite`, `acceptAiRewrite`, `openAiAction`) and
     field fill: Lore ("Write the canonical story of this entry…"), Maps and any
     Writing type the webview does not handle (custom tabs; `Write this
     {label}…`) still use them. The empty-state variants for the Writing tabs stay
     too: with nothing selected the shell shows them. The outline, create flow,
     quick open, history and inspector are shell by design. The tests that
     inspect `+page.svelte` (`writing-outline`, `async-entity-picker`, `ui-ux`)
     assert only that live shell code (outline, "New in this manuscript"), so they
     needed no change.
   - **`document.write` is not in the Writing manifest.** The create dialog still
     offers an opening note (both Writing templates declare `"document": ""`).
     `createWithOption` keeps one atomic `entities.create({ document })` when the
     template's module declares `document.write` (Lore and Language do; Maps
     templates have no document). Writing
     does not, so the shell creates the entry without a document and, when the
     trimmed note is non-empty, saves it at once through `project.saveEntry`
     (document only, no field changes, no expected revision: a new entity has no
     document row, and any revision conflicts). That save runs before
     `refreshAfterEntityMutation` and selection, so the webview's `document.list`
     sees the note. If the save fails, the entry stays and navigation still
     finishes, and the shell says the entry was created but its opening note was
     not saved. `project_save_entry` runs as `trusted_shell()`. The Writing
     webview calls no document-save method. `writing_plugin_cannot_write_documents`
     shows the real manifest denies `entity.create` with a document and denies
     `document.save`, and still allows `entity.create` without one.
     `writing-shell-guards` pins both create paths, the order, the failure
     message, the trusted save and that the webview sources never save.

### Manual checks

Slices 2, 3b, 4 and 5 have not been tried in the real app. Run these in
windowed mode and in full screen, on macOS. The flag no longer exists, so they
run on the only path: the webview. Also open a Lore entry and a Map note once to
see that the shell editor still works there, and create a manuscript with an
opening note.

1. **Editing and saving.**
   - Type in a manuscript and a reference page; the header shows "Unsaved
     changes", then "Saving…", then "Saved".
   - Switch to another entry, another collection tab, another module and back
     right after typing; nothing typed is lost.
   - Switch between Article and Edit.
2. **Long documents.** Open and edit a manuscript over 256 KiB (about 40,000
   words). It loads (the raised RPC response limit) and saves (drafts over
   128 KiB go through the chunked `text.transfer` hand-off).
3. **Conflicts.** While an entry is open with unsaved typing, change its
   `document.md` on disk. The conflict banner appears in the webview; try
   Reload, Keep mine and the recovery copy, each once.
4. **Shell integration.**
   - Rename from the header (button and double-click) opens the shell's edit
     dialog, and the header updates without losing the caret.
   - Archive from the header asks for confirmation, then archives.
   - Cmd/Ctrl+K, Cmd/Ctrl+N and Alt+Left/Right from inside the editor run the
     shell's quick open, create and history (Alt+arrows go back and forward
     from the editor too, so they do not move by word there).
   - Full screen on and off from the editor toggle and Escape, and ended by
     selecting another entry; the sidebar, inspector and top bar step aside.
   - An error or project diagnostic shows in the strip above the editor and can
     be dismissed. Modal dialogs hide the webview; anchored popovers (project
     switcher, status center) hide it only when they overlap it.
   - The inspector (fields, relationships, assets, Show on map, Fill empty
     fields) still works next to the webview, and field edits save together
     with the document.
5. **AI** (with a provider configured and AI on for the project).
   - Rewrite a selection; generate at the cursor; Custom instruction with a
     selection (rewrites it) and without one (writes at the cursor).
   - Cancel while a request runs; Discard and Escape after it ends; Retry.
   - Accept, then check the text saved.
   - Switch entries while a request runs; the dialog closes.
   - With an embedding model and a built index, the proposal can draw on
     related entries (semantic retrieval).
   - Turning AI off for the project removes the AI menu.
6. **Editor content.** Insert and show images, mention entities, add and open
   entity links (Open button and Cmd/Ctrl+click), and open web links in the
   browser.
7. **Quit.** Type, then press Cmd+Q at once; reopen and the text is there.
   Repeat with the window's close button and with closing the project.

### Known limits

- Remounting is avoided, but a name looked up for an entity link is cached per
  editor; renames show after reopening.
- Non-macOS builds of the new menu and close code have not been compiled here.
- Full screen hides the notice strip, as specified, so an `error` raised while
  it is on waits until full screen ends. Save errors still show in the webview
  header.
- Alt+ArrowLeft and Alt+ArrowRight go back and forward from inside the editor
  too, as they already do from the shell editor, so Option+arrow word movement
  is taken there.
- AI retrieval reads the saved document. The run sends the pending draft at
  once but does not wait for the shell to save it, so the entity's own text in
  the retrieved context can lag the editor by about one autosave interval. The
  selection or cursor context sent with the request is always current.
- Semantic passages are added only to `generate_text` (not
  `generate_structured`), and they arrive after the request starts, so a
  project with an embedding model waits for the embedding call before the first
  token. Without an embedding model, an index or a query the context is
  lexical, as before.
- The webview dialog covers the Writing pane, not the whole window as the
  shell's does. Escape does nothing while a request runs (the shell's window
  handler closed and cancelled even then).
- Fixed during the slice-4 review: "Custom instruction" could never start a run
  in the shell or the webview. Every template but `generate` opened in rewrite
  mode, and templates that do not require a selection dropped it, so the
  dialog had nothing to rewrite. Both now use `aiActionRequest`
  (`src/lib/ai/promptTemplates.ts`): `generate` writes at the cursor, a template
  that requires a selection rewrites it, and any other template rewrites the
  selection when there is one and writes at the cursor when there is none. The
  instruction placeholder follows the mode.
- Creating an entry in a module without `document.write` (Writing) saves the
  opening note in a second step. If that save fails, the entry exists without
  the note.
- Fixed during the follow-up review: issuing a broker session revoked every
  other session of the same plugin and project, and bumped one activation
  generation they all shared. The shell's trusted `bundled:<plugin>` session
  and the plugin's webview session therefore revoked each other: after the
  Writing webview started, the next trusted Writing call in the shell (outline
  refreshes run after every save) re-issued the shell's session and left the
  webview failing every call with `session.revoked` or `session.stale`,
  including loading the next entry and AI polling. Revocation and the
  generation are now per origin (`SessionRegistry::issue`), as the platform
  spec binds a session to its runtime or webview instance; a reloaded webview
  still replaces its own earlier session, and `revoke_plugin` still ends all of
  them. `revoked_webview_sessions_stay_addressable_by_origin` covers it.
- Fixed during the slice-4 review: the plugin RPC client caps responses at
  256 KiB by default, and Writing used the default, so any document whose
  `document.list` answer was over 256 KiB (about 40,000 words) could not be
  opened in the webview. Writing's client now accepts up to 96 MiB, and so does
  the Language webview's (`LANGUAGE_RPC_MAX_RESPONSE_BYTES`). The manual check
  with a long document covers this.
