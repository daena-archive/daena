# Tabs: walkthrough for the remaining work

This walkthrough covers keep-alive webviews and side-by-side tabs. Each
checkpoint should leave the app building and the checks green.

Read this whole file before you start. Where it disagrees with an older plan
document, this file wins. Update the older document to match what you build.

**[5.7d verification](#57d-verification) is in progress.** The split layout,
native views, shortcuts and Duplicate Tab are on `main` through `6ee5ac3`.
The eight audit findings are addressed in 5.7a–c on `tabs-remaining`.
Native Windows, Linux and physical macOS keyboard checks remain open.

## Completion plan

Use section 5 for the detailed requirements. Work through these checkpoints
in order. Keep the app usable with one group through 5.4b.

| Step | Deliverable | Proof before moving on |
| --- | --- | --- |
| 5.2 | Extract one accessible `LocationView` and its scoped styles. | Render the existing surfaces at wide and narrow sizes. The strip controls the panel and stays outside it. |
| 5.3 | Isolate section defaults and measure the workbench within its pane. | Two stores in Lore retain different filters, scroll and widths across section changes and history restores. |
| 5.4a | Add the two-group reducer, entry guard and v1 → v2 persistence. | Migrate v1, round-trip v2 and test moves, pinning, close, reopen, pruning and conflicting active entries. |
| 5.4b | Bind callbacks, map sessions, navigation and close guards to their owning group. | With two stores, cancel a leave on either side and verify both drafts and histories survive. |
| 5.4c | Enable the split toolbar, divider, folded layout, menus and drag targets. Keep the one-webview limit for this step. | Split, resize, fold, switch, widen and restart. Verify focus, both histories, saved edits and the divider. |
| 5.5 | Route native focus, events, visibility, retention and teardown per instance. | Edit two manuscripts in the desktop app. Switching or hiding one leaves the other editor and its undo history intact. |
| 5.6 | Finish shortcuts, native menus, plugin bundles and user docs. | Check each chord from both shell and plugin focus, run the full suite and record the desktop results. |
| 5.7a | Fix fallback Home IDs, modal history, group capacity and archive handling. | Open Writing from a fallback tab, save an identity edit after Alt+Left, round-trip a full group and archive duplicate entries. |
| 5.7b | Open graph entries in tabs and forward plugin history shortcuts. | Inspect and open nodes, reuse open entries and exercise Back and Forward in Language, World graph and Chronology. |
| 5.7c | Restore inactive location trails and complete compact tab menus. | Check tooltips after switching and restoring, then manage tabs at the minimum desktop width with one or two groups. |
| 5.7d | Verify the platform behavior, run the full suite and update the plans. | Record fullscreen, overlay, focus, keyboard and memory results separately for each desktop platform. |

The branch report records the quit, conflict, hidden focus and shared
Language storage checks. Keep the current unsent-text hold behaviour
while the recovery-copy decision remains open.

## 0. Ground rules

- **Branch.** Use the existing `tabs-remaining` worktree. Check
  `rtk git worktree list` and `rtk git status --short --branch` first.
  Keep each checkpoint independently reviewable. Follow `AGENTS.md` for
  staging, commits and pushes. Leave `main` unchanged.
- **Leave alone:** the World engine commits and files (`9db8aa3` and its
  parents), and the untracked `docs/plans/world-engine-handoff.md`. Never stage
  that file. Stage paths explicitly (`git add <paths>`), not `git add -A`.
- **Repo rules** (`AGENTS.md`): prefix every shell command with `rtk`. Prefer
  the codebase-memory graph tools (`search_graph`, `trace_path`,
  `get_code_snippet`) for code discovery, and `rg` for literals.
  For `src/routes/+page.svelte`, locate functions with the graph and read
  the relevant ranges.
- **Formatting:** run `rtk npx prettier --write` on every changed TS, JS and
  Svelte file. Docs (`.md`) are not prettier-governed. `rtk cargo fmt --all`
  also reformats files you did not touch (for example
  `crates/daena-plugin-api/src/theme.rs`): revert those with
  `rtk git checkout -- <file>` before committing.
- **Plugin bundles:** `src-tauri/plugin-assets/*` are built from
  `packages/modules/*`. After any change under `packages/modules/writing`,
  `language`, `lore`, `timeline` or `packages/plugin-sdk`, rebuild
  (`rtk npm run build:writing-ui`, `build:language-ui`, `build:lore-ui`,
  `build:timeline-ui`, `build:plugin-sdk`) and commit the rebuilt bundles in
  the same commit. Drift checks fail otherwise.
- **Desktop checks.** Use rendered checks for layout and the Tauri app for
  native focus, bounds, lifecycle and quit behaviour. Record unverified
  cases in the report (section 6) per step.
- **When stuck, stop.** If a step needs a decision this file does not settle,
  or touches the plugin security boundary in a way not described here, do not
  guess: write the question in the report, leave the step uncommitted or on a
  clearly marked WIP commit, and stop.

### Checks (the "full suite")

Run all of these before every commit. All must pass, with 0 errors and 0
warnings from `check`.

```bash
rtk npm run check
```

```bash
rtk npm run test:shell
```

```bash
rtk npm run test:plugins
```

```bash
rtk npm run test:unit
```

```bash
rtk npm run test:maps
```

```bash
rtk npm run test:ui-ux
```

```bash
rtk npm run test:entity-lifecycle
```

```bash
rtk node --experimental-strip-types scripts/language-bridge.test.mjs
```

```bash
rtk npm run build
```

```bash
rtk cargo test -p daena-plugin-host -p daena --locked --offline
```

Add every new `scripts/*.test.mjs` to the matching `package.json` script
(`test:shell` for shell code, `test:plugins` or `test:plugin-transport` for
plugin code), so the suite runs it.

## 1. Read first

In this order:

1. `docs/plans/tabs.md`: the shipped tabs feature, its decisions and shortcut
   rules.
2. `docs/plans/keep-alive-webviews.md`: the keep-alive design. Slices 1 and 2
   are done. Read Behaviour, Pool, Writing, Language, Visibility and bounds,
   Leave and close, and slices 3 and 4.
3. `docs/plans/side-by-side.md`: the side-by-side design (layout A chosen).
4. `docs/plans/side-by-side-inventory.md`: the per-location state of
   `+page.svelte`, with line numbers from an earlier tree (they have drifted
   by up to about 60 lines; search by name).
5. `docs/plugins/PLUGIN_PLATFORM.md`, sections on plugin webviews, sessions and
   the Writing and Language surfaces.
6. Code: `src/lib/navigation/tabs.ts`, `src/lib/plugins/SandboxView.svelte`,
   `src-tauri/src/plugin_webview.rs`, `src/lib/modules/writing-bridge.ts`,
   `src/lib/modules/language-bridge.ts`,
   `packages/modules/writing/src/WritingWorkspace.svelte` (`startLoad` near
   line 117, the message switch near line 292),
   `packages/modules/language/src/plugin-main.ts`.

### Historical baseline before keep-alive slice 3

This section describes the original starting point. See the branch report
for the pooling and store changes already in place.

- Tabs: one group of tabs in the topbar; only the active tab is live. Switching
  runs `flushAutoSave`, then `canLeaveLanguageSection`, then makes the target
  active (`shellTabs = activateTab(...)`), then `restoreShellLocation`, with
  `shellNavigationBusy` true during the restore (`switchToTab`,
  `applyTabsChange`).
- Plugin webviews: each embedded webview's label is
  `plugin:<plugin id with . as />:<tab id>` (`plugin_instance_label` in
  `crates/daena-plugin-host/src/runtime.rs`). Every identity check uses
  `label_belongs_to_plugin`. Forwarded `writing-state`, `language-state`,
  `maps-state` and `maps-selection` events carry `instanceId` taken from the
  session's label. The shell drops events from instances it is not showing
  (`foreignWebviewInstance`). The instance on screen is
  `shownWebviewInstance = activeTab(shellTabs).id`.
- `SandboxView` takes `instanceId` and `holdMount`. The shell passes
  `holdMount={shellNavigationBusy}`, so no webview is created for a tab while
  a tab switch is still restoring it. Every embedded view sits in
  `{#key shownWebviewInstance}`. `trackWritingMount` and `trackLanguageMount`
  use a generation counter, because Svelte 5 runs the new `{#key}` branch's
  setup before the old branch's cleanup.
- The Rust mount (`plugin_mount_webview`) still closes every other embedded
  `plugin:` webview and always recreates its own label. So at most one
  embedded webview exists, and leaving a tab destroys it.
- Plugin sessions expire after 15 minutes; the SDK renews them once per failed
  call (`packages/plugin-sdk/src/index.ts`).

## 2. Decisions settled for this branch

The plans list open questions. Build these answers; the owner may revisit
them at review.

Keep-alive:

1. Pool size N = 3 embedded webviews, including the one on screen.
2. Slice 3 pools **Writing only**. Language joins in slice 4, together with
   `language.resume`, so a Language view is never shown stale. World graph,
   Chronology and Maps never pool in this branch.
3. No new Writing "hold" message. Hiding a Writing instance happens only
   after a successful flush (the leave guards), so it has no unsent text and
   no armed retry timer. On hide the host cancels that label's AI requests.
4. Before hiding the webview that was on screen, the host focuses the `main`
   webview, so a hidden WKWebView cannot keep keyboard focus.

Side-by-side:

5. At most two groups, side by side. The same entry may not be live on both
   sides: opening it to the side focuses the other side's tab, and a switch or
   move that would make both live tabs show one entry focuses the existing
   one instead. Inactive tabs may show the same entry.
6. Minimum pane width 480px. Below `2 × 480px + rail width` the split folds:
   only the focused group is shown, with a toggle in the topbar (a two-pane
   icon plus the other group's tab count) that switches groups. Groups never
   merge on their own.
7. Dragging a tab onto the right half of the content area creates the right
   group. While a tab is dragged over it, the right half shows a drop
   highlight. Dragging onto the other strip moves the tab there.
8. `⌘\` (Ctrl+\\) moves the focused tab to the other side.
   `⌘⌥←` / `⌘⌥→` (Ctrl+Alt+←/→) focus the left or right group.
   `⌥`-click (Alt-click) and `⌥↵` in Quick Open open to the side.

## 3. Keep-alive slice 3: pool Writing webviews

**Goal.** Leaving a Writing tab hides its webview instead of destroying it.
Returning shows the same webview. Up to 3 embedded webviews stay alive. The
editor still reloads its document on return (`writing.load` replaces the
editor), so undo is not kept yet; slice 4 does that.

### Rust (`src-tauri/src/plugin_webview.rs`)

1. `EmbeddedPluginWebviewState` gains `mount_key: String`: the plugin, view
   id and every mount param (`map_entity_id`, `link_id`, `entity_id`,
   `module_state`), joined unambiguously (for example a JSON array).
2. `plugin_mount_webview` gains two parameters:
   - `reuse: bool`. When true, the label already exists and its stored
     `mount_key` equals the new one, set its bounds, show it, and return
     `MountOutcome::Reused`. Otherwise (re)create it as today and return
     `MountOutcome::Created`. Return the outcome to the shell as
     `"reused" | "created"`.
   - `retain: Vec<WebviewInstanceRef>`, where each item is
     `{ pluginId, instanceId }`. Build each label with
     `plugin_instance_label`, which validates it. The loop that closes other
     embedded webviews now skips labels in `retain`, and cancels AI for every
     label it closes, as it does now. So the shell decides which instances
     survive, and Rust closes everything else on every mount: no leaks.
3. `plugin_set_webview_visible(..., visible: false)`: when that webview had
   focus or was the last shown one, focus the `main` webview first. Use
   `app.get_webview("main")` then `set_focus()`, ignoring errors. Hiding
   must not close anything.
4. New command `plugin_suspend_webview(plugin_id, instance_id)`: hide it,
   cancel its label's AI requests (`cancel_plugin_webview_ai`), and keep it
   alive. Register it in the invoke handler list (`src-tauri/src/lib.rs`)
   and in the capability or permission files, wherever
   `plugin_set_webview_visible` is registered. Find them with
   `rg -n plugin_set_webview_visible src-tauri`.
5. Tests in `src-tauri/src/tests.rs`. The `AppHandle` parts may not be
   testable, so factor the decisions into pure functions and test those:
   - mount-key equality (a different `entity_id` means recreate);
   - `retain` filtering (labels kept, labels closed);
   - a bad `instanceId` in `retain` rejected.

### Shell

6. New pure module `src/lib/plugins/webview-pool.ts`, with unit tests in
   `scripts/webview-pool.test.mjs` (add to `test:shell`).
   - Entries: `{ pluginId, instanceId, mountKey, ready, lastUsedAt }`, keyed
     by `(instanceId, pluginId)`.
   - Functions:
     - `touch(pool, ref, mountKey, now)`;
     - `markReady(pool, ref, ready)`;
     - `retainSet(pool, shownRef, limit)`: the shown entry plus the most
       recently used others, up to `limit`;
     - `evicted(pool, retain)`;
     - `pruneTabs(pool, liveTabIds)`;
     - `prunePlugins(pool, enabledPluginIds)`.

   Keep it immutable, like `tabs.ts`.
7. `SandboxView.svelte` gains `pooled?: boolean` and `retain?: () => WebviewInstanceRef[]`,
   plus an `onmounted?: (outcome: "reused" | "created") => void` callback.
   When `pooled`:
   - the mount does not unmount its own label first;
   - it calls mount with `reuse: true` and the current retain list;
   - on `"reused"` it sets `hostMounted` and calls `onmounted("reused")`;
   - teardown calls `plugin_suspend_webview` instead of unmount.

   Unpooled views behave exactly as today.
8. `+page.svelte`:
   - A `webviewPool` `$state`.
   - The Writing `SandboxView` is `pooled`, with `retain` = the pool's
     `retainSet` (N = 3) and `onmounted`, which:
     - on `"reused"`, marks the shell's `writingWebview.ready` from the
       pool's `ready` flag;
     - bumps `writingReadyCount`;
     - leaves `writingLoad = null`, so the existing load effect posts
       `writing.load` to the reused instance.
   - The Writing `ready` state event marks the pool entry ready. Read
     `instanceId` from the raw payload before parsing, as
     `foreignWebviewInstance` does.
   - An `$effect` on the set of live tab ids prunes the pool and unmounts
     pruned instances (`unmountPluginWebview(pluginId, instanceId)`). This
     one effect covers every way a tab disappears: close, close others, close
     to the right, close all, `closeTabsForEntity` (archive),
     `pruneUnavailableShellTabs` (plugin disabled) and project switch.
   - `resetProjectSessionState` clears the pool. Project close already calls
     `closeAllPluginWebviews`.
   - Fullscreen: the effect that ends Writing fullscreen when the Writing
     view goes away posts `writing.fullscreen` false. Make it post to the
     instance that is being hidden (capture it), not to
     `shownWebviewInstance`, which already names the new tab.
   - The visibility effect (`setPluginWebviewVisibleQuietly`) addresses only
     the shown instance. Hidden pool members are never shown by it, so
     closing an overlay cannot reveal one.
9. `scripts/window-close.test.mjs`: add a source check that quit still calls
   `closeAllPluginWebviews` and project close still clears the pool.
10. `docs/plans/keep-alive-webviews.md`: status line (slice 3 done, Writing
    only) and the Pool section updated to the `reuse` / `retain` /
    `suspend` design.

**Hard cases.**

- A tab switch away from Writing while Writing's leave flush fails: the
  switch is refused, nothing is suspended.
- Closing the shown Writing tab: its instance is unmounted, not suspended
  forever.
- Closing a hidden Writing tab: its instance is unmounted.
- A fourth Writing tab: the least recently used hidden one is closed by the
  next mount's `retain`.
- Disabling Writing: `close_plugin_webview` closes every label, and the pool
  prunes.
- Reopening a closed tab: a fresh instance, not a stale reuse.
- Two Writing tabs on the same manuscript each have their own instance.

**Exit criteria.**

- The full suite passes.
- New tests cover the pool module and the Rust pure functions.
- A source test asserts that the Writing `SandboxView` is `pooled` and the
  Language, graph, Chronology and sandbox views are not.
- One commit: `Keep-alive webviews, slice 3: pool Writing webviews.`

**For the owner (manual, in the app).**

- Switch between two Writing tabs and a Lore tab, many times: the right
  text each time, the bounds right, no flash.
- A tab menu over Writing hides it; closing the menu shows the shown one
  only.
- Typing after a switch goes to the visible editor only.
- Open four Writing tabs: the oldest reloads when revisited.
- Disable Writing: no webview remains.
- Quit from a Writing tab: nothing lost.

## 4. Keep-alive slice 4: keep the editor, pool Language

**Goal.** Returning to a Writing tab keeps the editor and its undo history
when the document has not changed meanwhile. Language joins the pool and
re-reads its data when shown.

### Writing (`packages/modules/writing/src/`)

1. The editor keeps `shownRevision`: set from each applied `writing.load`
   (`message.revision`), and updated on `writing.saved` for its entity when
   nothing is unsent. Today `writing.saved` (`WritingWorkspace.svelte` near
   line 305) clears the conflict banner and ignores the revision.
2. Keep rule in `startLoad`: if the new load names the same entity and
   `revision === shownRevision`, keep the editor, its undo history and its
   selection. Adopt the new load token, re-apply `editable`, `placeholder`
   and `mode` from the message, and do not call `sync.reset()`. Otherwise
   replace the editor as today.
3. Unsent text must never be discarded by a load. Same entity, same revision
   and unsent text: keep the editor and publish the text again. Different
   entity or revision with unsent text, which should not happen because the
   leave flush ran: keep the editor, publish the text, and report it through
   the existing save-error path. Do not reset.
4. Tests in `scripts/writing-plugin-source.test.mjs`, which is source-level;
   add pure helpers if that makes it testable:
   - keep on the same entity and revision;
   - replace on a different revision;
   - replace on a different entity;
   - `writing.saved` updates `shownRevision`;
   - unsent text survives every path.

   Then rebuild the bundle (`build:writing-ui`) and run `check:writing-ui`.

### Language (`packages/modules/language/src/`)

5. New host message `language.resume` with `{ entityId, pane }`. The webview
   re-runs `loadLanguage(entityId)` and the active pane's load. If
   `entityId` differs from what it shows, it loads that entity. Add the type
   to `plugin-protocol.ts`, the handler to `plugin-main.ts` or
   `LanguageWorkspace.svelte`, and a source test in
   `scripts/language-plugin-source.test.mjs`. Rebuild with
   `build:language-ui`, then run `check:language-ui`.
6. Shell: the Language `SandboxView` becomes `pooled`. On `"reused"`, mark
   `languageWebview.ready` from the pool and post `language.resume` with the
   selected id and `languagePane`. Language's `{#key selected?.id}` stays: a
   different language in the same tab is a different `mountKey`, so that
   instance is recreated.
7. Document `language.resume` in `docs/plugins/PLUGIN_PLATFORM.md` beside the
   other Language host messages. Also document the Writing keep rule beside
   `writing.load`, and in `docs/plans/writing-isolation.md` if it lists host
   messages.
8. `docs/plans/keep-alive-webviews.md`: status (all slices done), and close
   or answer its open questions. Questions 2 and 3 stay open for the owner,
   to check in the app. `docs/plans/tabs.md`: mark "Keep-alive webviews"
   under Later as done, and update the "Cost" paragraph in Approach.

**Hard cases.** These are the slice 4 manual cases in
`keep-alive-webviews.md`. In tests:

- the same manuscript in two tabs, edited in one: the other is replaced on
  return;
- an external edit: replaced;
- an AI rewrite running when the tab was left: the suspend cancelled it, and
  the dialog shows the cancellation, with no surprise insert;
- fullscreen does not follow to the next tab.

**Exit criteria.**

- The full suite passes, including the rebuilt bundles' drift checks.
- New tests cover the keep rule, unsent text and `language.resume`.
- One commit: `Keep-alive webviews, slice 4: keep the editor, pool Language.`

**For the owner.**

- Type, undo a few steps, switch to Language and back, then undo again: it
  works.
- Same manuscript in two tabs: an edit in one shows in the other with a
  fresh editor.
- Edit a lexicon in one Language tab: another Language tab shows it on
  return.
- Cancel a Language leave dialog: you stay on the tab.
- Activity Monitor: memory with three live webviews (this answers open
  question 1).

## 5. Side-by-side

Build in the order of `side-by-side.md` → Slices. Steps 5.1 to 5.3 change no
behaviour; they are refactors that must keep every existing test passing
untouched. Only update a test whose assertion is about where code lives (a
source test that greps `+page.svelte`), never one about what it does. Say in
the commit which tests you re-pointed and why.

### 5.1 Location store (slice 1)

**Goal.** All per-location state and the functions that load, save, navigate
and tear it down live in one `LocationStore`. The page creates exactly one.
No visible change.

**Approach.**

- Create `src/lib/location/location-store.svelte.ts`: a class with
  `$state` fields for the per-location state. Section 1 of the inventory
  lists it, category (a): section and views, selection and load tokens,
  document body, fields, revisions, dirty tracking, autosave timers and save
  queue, conflict, selection AI dialog state, collection query, expanded
  groups, collection scroll, pane visibility and widths, the map editor
  session, and the Writing and Language bridge state (`writingWebview`,
  `writingLoad`, `writingFlush`, `languageWebview`, `languageLeave`, …).
- Shell-global state stays on the page: the project, entity cache, modules,
  settings, theme, rail, dialogs, Quick Open, the create dialog, toasts and
  tabs.
- Dependencies come in through one `LocationContext` object of getters and
  callbacks that the page builds: the project client, `entities`, `modules`,
  `projectInfo`, `projectDiagnostics`, `confirmDialog`, `setError`,
  `recordShellDeparture`, …. The store never imports `+page.svelte`.
- Effects. The store's `$effect`s (the collection query reload, the
  workbench layout reload, the Writing load, editable, conflict and AI-state
  effects, collection fetch) must run inside a component's effect scope.
  Construct the store during the page script's initialisation, so effects
  created in the constructor attach to the page. Alternatively use
  `$effect.root` with an explicit `destroy()` that the page calls on
  teardown. Pick one and say which.
- The template keeps working through `loc.<field>`. `bind:` works on class
  `$state` fields.
- Move in sub-steps, keeping the suite green at each: the selection and
  document (with `selectEntity`, `loadSelectedState`, `clearSelection`, the
  dirty, autosave and save functions and the conflict functions), then the
  collection and panes, then the views and surfaces (`switchSection`,
  `openPluginView`, `leavePluginView`, `currentShellLocation`,
  `restoreShellLocation`), then the Writing and Language bridges, then the
  map editor session and the selection AI. A sub-step may be its own commit
  (`Side-by-side, slice 1 (selection): …`).
- Keep function names. A moved function becomes a method; leave a one-line
  page wrapper only where many template call sites would otherwise change.
- Plain `let` tokens (`selectedLoadToken`, `saveInFlight`, `writingLoad`, …)
  become plain class fields, not `$state`, matching today's reactivity.
  Changing what is reactive changes behaviour.

**Hard cases.**

- `selectEntity`'s same-id early return.
- The autosave timer and `saveInFlight` serialisation.
- `persistDocumentSnapshot`'s stale-result guards (`documentRevision`,
  `selected.id`).
- The generation guards in `trackWritingMount` and `trackLanguageMount`.
- `beforeunload` reads `hasUnsavedChanges` and `editorRef`; it must read
  them through the store.

**Exit criteria.**

- The full suite passes with behaviour tests unchanged.
- `rg` shows no per-location `$state` left on the page: list any you kept
  and why in the report.
- A new `scripts/location-store.test.mjs` unit-tests the store's pure parts:
  dirty marking, the save queue, conflict state and location capture and
  restore round trip. Use fakes for the context. If the store cannot be
  constructed outside a component, test the extracted pure helpers.

### 5.2 Location view (slice 2)

**Goal.** The template chain under the topbar moves into
`src/lib/location/LocationView.svelte`, which takes a store. It covers
settings, project center, home, host view, wiki, tree, sandbox views and the
workbench, from the first workspace branch to the end of the workbench
(inventory, section 3). The page renders one `LocationView` inside
`.app-main`, after `GlobalToolbar`.

**Details.**

- The `LocationView` root element is the tab panel: `role="tabpanel"`,
  `id="shell-tabpanel-<group id>"`, labelled by its group's active tab.
  `TabStrip`'s `panelId` follows. Remove `id`, `role` and `aria-labelledby`
  from `.app-main`. This fixes the panel that contains the topbar. Check
  every CSS rule that targets `.app-main >` children: the old attempt broke
  the flex column in the `sandbox-active`, `language-surface`,
  `writing-surface` and `map-surface-open` modes. Give the root the same
  flex column there, and never `display: contents`. Move Svelte-scoped rules
  for the extracted markup with it. Check the native plugin bounds after
  resizing, including after a pooled editor returns.
- `scripts/writing-shell-guards.test.mjs` matches template branch markers at
  a fixed indent (`/^ {8}\{(?:#|:else )if/`). Re-point it at the new file and
  make it indent-agnostic.
- Make document-level ids and radio names inside the view unique per view
  (`sortField`, `pageSize`, `ai-rewrite-title`, and the others the inventory
  lists in its hazards section).
- Quick Open, the create dialog, `DialogHost`, toasts, `EntityHoverCard` and
  the `HostGuide`s stay on the page.

**Exit criteria.**

- The full suite passes.
- `+page.svelte` loses about 1,900 template lines.
- One tab panel exists, and it no longer contains the topbar (source test).

### 5.3 Store-local slots (slice 3)

**Goal.** Nothing a store keeps is shared through a section-keyed global
slot, so a second store cannot reset the first.

- Step 5.1b already moved the query, expanded groups, scroll maps, panes
  and reload effects into `LocationStore`. Before 5.3 the constructor
  reloaded shared defaults and cleared expanded groups on section changes.
- Seed each store's section state from `daena:collection-query:<section>`
  and `daena:workbench-layout:<section>` on first entry. Keep last-used
  defaults for new stores. On return prefer that store's own values, with
  explicit `ShellLocation` snapshots taking precedence during restore.
- Measure the panel for pane sizing and breakpoints. A divider drag changes
  available space without resizing the window. Preserve the last usable
  measurement when a pane folds.

**Exit criteria.**

- The full suite passes.
- A unit test constructs two stores (or their slot helpers) in one section
  and shows that changing one does not change the other.

### 5.4 Two groups (slice 4)

**Goal.** The user can split: two groups side by side, each with its own
strip, live location and history. This step covers shell-editor locations
(lore, timeline, houses, settings, home). Plugin webviews remain single:
while one side shows a webview, the other side may not open one; it shows a
short notice with a button to move that tab to the focused side.

**Tab model (`src/lib/navigation/tabs.ts`, plus tests in
`scripts/shell-tabs.test.mjs`).**

- New functions:
  - `moveTabToGroup(state, tabId, targetGroupId | "new-right", now)`;
  - `focusGroup(state, groupId, now)`;
  - `setSplitRatio(state, ratio)`.
- Existing behaviour that must stay:
  - closing the last tab of a group removes the group (it already does when
    other groups exist);
  - at most two groups;
  - invariants in `assertTabsInvariants`.
- Storage version 2 adds `splitRatio` and keeps `activeGroupId` as the
  focused group. `parseTabsState` reads v1 as one group.
- The "same entry live on both sides" rule (decision 5) is a pure function
  over the proposed active locations. Compare non-null entity IDs across
  views. `tabIdentity` includes the view or plugin key and can miss a
  collision. Test direct navigation, history, a move exposing a neighbour,
  close, reopen, pruning and startup restore as well as explicit tab opens.

**Shell.**

- One `LocationStore` per group (at most two), keyed by group id.
  Creating the right group creates a second store and restores the moved
  tab's location into it. Removing a group destroys its store, after
  flushing it. Folding keeps both stores alive and hides the inactive
  group's native surface without dropping its draft.
- Bind each `LocationContext` to its group. Dialog completions, history,
  delayed saves and restore callbacks keep their initiating owner across
  focus changes. Scope `registerNativeVectorSession` and its cleanup to
  the owning editor. Test saving one map after the other editor unmounts.
- Compare both groups before applying a transition. The current
  `applyTabsChange` fast path checks only the focused tab ID and can skip a
  departing background editor. Run affected guards before changing groups
  or destroying views. A focus-only change leaves both editors mounted.
- Limit `leavePluginView` cleanup to its instance before enabling the
  split. Today a full-surface view can call `closeAllPluginWebviews` even
  when the only webview belongs to the opposite group. Reserve global
  teardown for shell-wide operations.
- `shownWebviewInstance` becomes per store: that group's active tab id.
- Focus. `pointerdown` (capture) inside a `LocationView` focuses its group.
  The focused group's active tab gets the accent outline in its strip, as in
  layout A. Every global entry point uses the focused store:
  - Back and Forward;
  - `shellNavigationHistory` (the focused group's active tab);
  - the rail, Quick Open, `setShellEntityOpener`;
  - `handleHistoryKey` and `handleTabKey`;
  - tab shortcuts, which act within the focused group.
- Topbar (layout A). `GlobalToolbar` renders the left group's strip from
  after Back and Forward up to the divider's x position, and the right
  group's strip from the divider to before Quick Open. Measure the divider
  position from the content area so the two line up. With one group the
  topbar is unchanged.
- Divider. A vertical resize handle between the views (reuse
  `PaneResizeHandle`). It sets `splitRatio`, clamped by the 480px minimum,
  and double-click resets it to 0.5.
- Narrow fold (decision 6). Fold when the content width is under
  `2 × 480px`, measured with a `ResizeObserver` on `.app-main`.
- Entry points:
  - tab context menu: "Move to other side" and "Close other side" (closes
    the other group's unpinned tabs);
  - drag to split (decision 7), extending `tab-drag.ts`;
  - "Open to the side" in the rail menu (`RailContextMenu`) and the row menu
    (`EntityRowActions`);
  - `OpenIntent` gains `"side"`; `openIntent()` maps Alt-click to it, and
    its tests cover that;
  - `openInNewTab` gains `{ group: "same" | "other" }`.
- Every mutation fans out. `refreshAfterEntityMutation` runs per store whose
  selection the mutation touches. Rename refreshes both strips' titles.
- Close and unload
  - On project switch, project close and window close, flush and run leave
    guards serially for both stores, including a folded one. Stop on the
    first refusal. Defer teardown until all guards succeed.
  - `persistShellTabs` snapshots both stores without prompting on routine
    saves. `beforeunload` blocks if either store is dirty.

  Update `scripts/window-close.test.mjs`.
- Popover overlap. `measureAnchoredPopovers` measures every
  `.sandbox-view-container`. When any overlaps, it hides only the instances
  whose container it overlaps. Tag containers with
  `data-plugin-id` / `data-instance-id`.

**Exit criteria.**

- The full suite passes.
- The tabs reducer tests cover moving, creating and removing a group, v1 to
  v2 storage, focus and the same-entry rule.
- Source tests show both strips rendered from `shellTabs.groups`, global
  handlers reading the focused store, and the close paths iterating stores.
- `docs/ui/UI_UX.md` "Shell chrome" describes the split, and `tabs.md`
  shortcuts list the new ones.

**For the owner.**

- Split, edit an entry on each side: both save. Quit, reopen: both groups,
  the divider and the focused side come back.
- A leave dialog on one side leaves the other alone.
- Narrow the window and widen it again: nothing is lost.
- Renaming on one side updates the other.

### 5.5 Webviews on both sides (slice 5)

**Goal.** Each side may show its own plugin webview: Writing beside Lore,
two different manuscripts, Writing beside Language.

- Each store owns at most one shown instance. The pool's `retainSet` keeps
  every store's shown instance plus the most recent hidden ones. N becomes 3
  hidden plus the shown ones, with a hard cap of 5.
- Exercise simultaneous pooled and unpooled mounts, late ready events and
  eviction while both sides are live. Keep both active instances protected
  from eviction during a narrow-window fold.
- Routing. Plugin events go to the store whose shown instance matches
  `instanceId`. Events with a `null` `instanceId` go to the focused store.
  Each store has its own Writing and Language bridge state (moved in 5.1).
- Verify focus inside native child webviews. DOM pointer capture alone
  cannot establish which child has focus. `hide_embedded_webview` currently
  focuses `main` unconditionally, and Lore and Timeline forward
  `shell-shortcut` as a bare string. Test clicking either child and invoking
  a shortcut immediately, then hiding its neighbour while typing. Preserve
  host-derived identity and publisher checks for any routing changes.
- Overlays. `modalOverlayOpen` hides every shown instance. Anchored popovers
  hide only the instances they overlap (5.4).
- The same document never shows on both sides (decision 5), so two Writing
  webviews never edit one entry.
- Remove the 5.4 "one webview side" notice.

**Exit criteria.**

- The full suite passes.
- Tests cover event routing by instance across two stores, and the
  retain set with two shown instances.

**For the owner.**

- Two manuscripts side by side: typing in each saves its own document.
- A modal hides both webviews. A tab menu over the left side hides only the
  left one.
- Switching tabs on one side leaves the other side's editor and undo
  untouched.

### 5.6 Shortcuts and polish (slice 6)

- Duplicate tab copies the location and navigation history into the same
  group, subject to the same live-entry guard. See `tabs.md` for placement,
  singleton tabs and group limits.
- Shortcuts (decision 8): `⌘\`, `⌘⌥←` / `⌘⌥→`, `⌥`-click and `⌥↵`.
  - Add them to `src/lib/navigation/tab-shortcuts.ts` and its checked copies
    in the Writing, Language, Lore and Timeline packages, and to
    `TAB_SHORTCUT_IDS` in `src-tauri/src/transfer.rs`. The test in
    `scripts/tab-shortcuts.test.mjs` keeps all six lists in step.
  - Add the macOS menu items to the Window menu in `src-tauri/src/app_menu.rs`,
    with Rust tests, following the existing tab items.
  - Rebuild all four plugin bundles.
- Docs:
  - `docs/plans/side-by-side.md`: status line, the decisions from section 2,
    open questions closed or moved to the report;
  - `docs/plans/tabs.md`: the "Later" section marked done, plus the
    shortcuts table;
  - `docs/ui/UI_UX.md`.

**Exit criteria.**

- The full suite passes.
- The shortcut lists agree (test).
- The menu items are tested.

## 6. Report

When work finishes or pauses, append a dated update to the branch report.
Include the following items.

- each commit, with one line on what it did;
- deviations from this walkthrough, and why;
- tests added, and tests re-pointed in the refactor steps;
- the full-suite results at the last commit;
- anything unfinished or uncertain, and every question from "When stuck,
  stop";
- the combined manual checklist for the owner: every "For the owner" item
  above, plus anything your changes added, ordered by risk.

## Branch report

Written on 2026-11-22, when `tabs-remaining` was merged into `main`. The
work was done by subagents, one step each, and reviewed before each commit:
full diff read, moved code compared token by token with the original, full
suite re-run. Nothing on this branch has been run in the desktop app yet.

### Commits

| Commit | Step | What it did |
| --- | --- | --- |
| `7c75cfb` | — | This walkthrough. |
| `7fe6531` | Keep-alive 3 | Writing webviews pooled: hidden and suspended on leave, reused on return, 3 at most, pruned when their tab or plugin goes. |
| `698f0e7` | Keep-alive 4 | Writing keeps its editor and undo when the entry and revision are unchanged; Language pooled, refreshed by `language.resume`. |
| `eb4c1a5` | 5.1a | `LocationStore` created: selection, document, fields, revisions, dirty tracking, autosave, save queue, conflicts, selection dialogs, mutation controller. |
| `30ca781` | 5.1b | Collection, paging, scroll, panes, manuscript outline and houses summaries in the store, with five effects. |
| `e60f503` | 5.1c | Section, view flags, surfaces, home and settings flags, Houses tree location, `currentShellLocation` / `restoreShellLocation`, the view switches, seven more effects. |
| `0320b52` | 5.1d | Writing and Language bridge state, functions and six Writing effects in the store; four context bridges removed. Done by grok, reviewed. |
| `df8474a` | 5.1e | Map editor session, map listener bodies, rewrite dialog, AI field fill and `writingEditable` in the store; last seven bridges removed; step 5.1 complete. Done by grok, reviewed. Merged into `main` with the merge after it. |

`30ca781` fails `test:unit` (`houses-management.test.mjs` still looked for
moved code on the page). The suite used then did not run `test:unit`;
`e60f503` fixes the test, and section 0 now lists `test:unit` and
`test:maps`.

### Resume point at the November merge

Next is **5.2** (Location view), then 5.3 to 5.6 as written above. Step 5.1
is complete.

- **5.1d, Writing and Language bridges (done).** Moved `languagePaneRequest`,
  `languageWebview`, `languageLeave`, `writingWebview`, `writingReadyCount`,
  `writingFullscreen`, `writingFullscreenInstance`, `writingLoadKey`,
  `writingLoad`, `writingFlush`, `writingDraftQueue`,
  `writingEditablePosted`, and the per-store pool hooks
  (`writingHostedInstance`, `languageHostedInstance`, the mount prior-ready
  and retained fields), with their functions (`canLeaveLanguageSection`,
  `requestLanguagePane`, `postLanguageMessage`, `handleLanguageStateEvent`,
  `trackLanguageMount`, `postWritingMessage`, `applyWritingDraft`,
  `enqueueWritingDraft`, `flushWritingWebview`, `postWritingLoad`,
  `notifyWritingSaved`, `handleWritingStateEvent`, `trackWritingMount`,
  `endWritingFullscreen`, `beginPooledWritingMount` / `writingMounted` and
  the Language pair) and the Writing effects (load, AI state, editable,
  conflict, save error, fullscreen reset). The pool itself (`webviewPool`,
  `languageCreatedState`, the prune effect) is shell-global: in 5.5 it keeps
  every store's shown instance, so it stays on the page.
  `shownWebviewInstance` stays on the page until 5.4 makes it per store.
  As built: the pool wrappers (`beginPooledWritingMount`, `writingMounted`
  and the Language pair) stay on the page and write the moved fields as
  `loc.*`; `writingEditable` stays a page `$derived` (it reads the AI
  dialog state) and the store reads it through the context. The bridges'
  calls out to the shell go through new context callbacks:
  `markShownWebviewReady`, `openExternal`, `openEntityFromWebview`,
  `runShellShortcut`, `openEntityEditDialog`, `confirmWritingArchive`.
  Ordering found: when Writing reports ready, the load and AI-state posts
  now start before the visibility effect shows the webview; both are
  independent IPC calls, so the end state is the same.
- **5.1e, map editor session and selection AI (done).** Moved the map
  session state (editor mode and key, focus, pick, save states, recovery,
  notices) with its functions, the bodies of the `maps-navigation`,
  `maps-state` and `maps-selection` listeners (`handleMapsNavigation`,
  `handleMapsState`, `handleMapsSelection`; the listeners and their
  foreign-instance checks stay on the page), the rewrite dialog and the AI
  field fill with their functions, `aiUsage` (only the rewrite dialog uses
  it, although the inventory filed it under settings), and `writingEditable`
  (now a store `$derived`). `resetProjectSessionState` calls
  `loc.resetMapEditorSession()`. The store reaches the Tauri event API and
  the native vector map session through `ctx.listenAiStream` and
  `ctx.nativeVectorSession`, so it still loads in the Node tests. The
  settings-side AI and the saved-maps cache stay on the page. Two behaviours
  kept as they were, worth knowing: closing the rewrite dialog while its
  stream subscription is still being set up cancels the request but leaves
  that subscription in place until the next one replaces it; and
  `handleAiEvent` does not check the request id, because each subscription
  is already per request (`ai-stream:<id>`).
- **5.1 exit check (done).** No per-location `$state` or plain `let` is left
  at the top level of `+page.svelte`. Per-location `$derived` values that
  also read shell state stay there: `languagePaneShown`,
  `writingWebviewShown`, `writingFullscreenShown`, `workspaceViewNavShown`,
  `embeddedPluginWebviewIds`, and `modalOverlayOpen` (which spans shell and
  location dialogs). `savedMapsCache` and `savedMapsRequest` stay on
  purpose: one project-wide map list.

How the sub-steps were checked, worth keeping:

- For each moved function, compare a normalised token stream (strip `this.`,
  `this.ctx.`, `ctx.`, `loc.`, comments and whitespace) of the store method
  against `git show <parent>:src/routes/+page.svelte`. Every difference must
  be explained. Expected ones so far: shell writes that now go through a
  context callback (`error` → `setError`, `globalQuery` →
  `clearGlobalQuery`, `entities` → `appendEntityToCache`, the restore flag,
  the map session), shorthand properties expanded, trailing commas.
- For each moved effect, read it against the original, and check ordering:
  effects in the store's `$effect.root` flush before the page's effects and
  before child components' effects, where before they ran in page order.
- Filter the page diff to hunks that are more than a `loc.` rename or a line
  rewrap, and read those.

### Changes from this walkthrough

Keep-alive slice 3:

- `SandboxView` takes `prepareMount(self, mountKey) => { retain, reuse }`
  instead of a `retain` callback, plus `pooled` and `onmounted`.
- Unpooled embedded views (the graph, Chronology, other sandbox views) also
  pass a retain list (`prepareUnpooledMount`): the mounting view plus the
  most recently used pooled instances that fit. Without it, visiting Lore or
  Chronology closed every hidden Writing webview.
- A pooled view asks for `reuse` only when the pool already knew that
  instance with the same mount key. A closed tab's entry is pruned at once
  but its unmount may still be in flight; a reopened tab (same id) must not
  adopt that label, or it waits forever for a `ready` that already came.
- The host keeps a `hidden` flag per embedded webview, so a document that
  finishes loading while hidden stays hidden.
- The visibility effect does not show a pooled Writing or Language instance
  until its own mount finished (`writingHostedInstance`,
  `languageHostedInstance`). Otherwise the old bounds flash over the tab
  being restored.
- A `ready` from a hidden instance still marks its pool entry ready
  (`noteHiddenWebviewReady`).

Keep-alive slice 4:

- **Hold, not publish.** A load for another entry or revision while the
  editor has unsent text keeps the editor and shows a save error ("Your
  text is still here but was not saved. Copy it, then close this tab to
  continue."). It does not publish, because that would overwrite a revision
  the editor never saw. The leave flush should make this unreachable. A
  recovery action, beyond copying, is an open decision.
- The reading mode (Article / Edit) is not re-applied on a kept load once
  the user chose one.
- A kept editor re-reads the entry name (`refreshTitle`), because a rename
  in another tab is not announced to a hidden editor.
- An open AI dialog survives a kept load, with its tokens rebased to the new
  load token, so a run the suspend cancelled shows its cancellation.
- Language: a pooled instance is mounted with the pane it was created with
  (`languageCreatedState`, `languageMountState`). The pane is part of the
  mount key; following the current pane would recreate the webview on every
  return. The current pane reaches it through `language.resume`.
- The Overview pane reloads on resume (`refreshToken`) unless it has
  unsaved edits.

Side-by-side 5.1:

- Store effects run in `$effect.root` created in the constructor, stopped by
  `destroy()`, which the page calls on teardown. Step 5.4 creates and
  destroys stores at runtime, so effects must not depend on the page's init
  scope.
- The store gets the project client through `LocationContext`, not by
  import, so `scripts/location-store.test.mjs` can load the runes class in
  Node (module hooks compile it with `compileModule`;
  `scripts/location-store-reactive.svelte.ts` drives reactive context
  values).
- Moving the effects changed their order. Found: one extra collection
  fetch pass that is cancelled before it sends, when the Language list
  refresh or the Writing / Timeline tab clamp fires; and one fewer
  transient webview visibility toggle when leaving Lore with the wiki open.
  End states are the same.

Temporary context bridges, to remove when their state moves:

- 5.1d (removed in 5.1d): `canLeaveLanguageSection`, `flushWritingWebview`,
  `requestLanguagePane`, `notifyWritingSaved`.
- 5.1e (removed in 5.1e): `resolveDirtyMapSession`, `currentMapId`,
  `setMapsEditorMode`, `setMapsEditorKey`, `clearMapFocus`,
  `closeAiRewrite`, `closeAiFieldFill`, and the `writingEditable` getter.

No temporary bridges are left. The context still carries real shell
dependencies (project client, entity cache, settings AI, dialogs, tabs and
history callbacks, the webview pool's ready mark); 5.4 has to decide, for
each one that acts on "the" location, which store it targets.

Left on the page on purpose (they mix location and shell state, and read
or write `loc.*`):

- `openSettings`, `openProjectCenter`, `closeSettings`, `dismissSettings`
  (install summary, schema editor, admin refresh).
- `openTreePerson`, `openEntityById`, `openEntityWithIntent`.
- Gates that also read `ready` or `modules`: `languagePaneShown`,
  `writingWebviewShown`, `workspaceViewNavShown`, `writingFullscreenShown`,
  `embeddedPluginWebviewIds`; and `workbenchSupportsInspector`,
  `workspaceGridStyle`.
- The relationship and fields dialogs: `openRelationshipMetadata`,
  `saveRelationshipMetadata`, `openFieldsDialog`, `entityFieldsTabs`, the
  fields-dialog effect, `backlinkRelationships`, `selectedCalendarId`,
  `definitionForDateField`.
- `entityEditDialog` and its functions (one modal, category (c)).
- `loadEraContexts` (the create dialog uses it too).
- `PROJECTION_ICONS` (icon components do not load in the Node harness; the
  table is in `src/lib/location/projection-sandboxes.ts`).

In 5.4 each of these needs a target store: the focused one, or the one that
opened the dialog.

### Tests

Added:

- `scripts/webview-pool.test.mjs` (pool module) and
  `scripts/webview-pool-source.test.mjs` (only Writing and Language are
  pooled, unpooled views keep the pool alive, reuse only for known
  instances, prune and reset wiring).
- Rust, `src-tauri/src/tests.rs`: mount key, reuse decision, retain labels
  (a bad instance id fails the mount), close list.
- `scripts/writing-plugin-source.test.mjs`: the keep rule, held text,
  `writing.saved` revision; `scripts/language-plugin-source.test.mjs` and
  `scripts/language-bridge.test.mjs`: `language.resume`.
- `scripts/location-store.test.mjs`: dirty marking, save queue, stale-result
  guards, conflicts, `selectEntity`; collection capture and apply, scroll,
  panes, section-driven effects; location round trips for every kind;
  the `switchSection` leave sequence and each refusal.

Re-pointed from `+page.svelte` to the store (meaning unchanged):
`writing-shell-guards`, `writing-bridge`, `window-close`,
`check-plugin-isolation`, `webview-pool-source`, `sandbox-view-resync`,
`entity-lifecycle`, `async-entity-picker`, `tree-interaction`,
`houses-management`, `writing-outline`.

### Suite at merge

At `e60f503` on the branch, every command in section 0 passed:
svelte-check 0 errors and 0 warnings, `test:shell`, `test:plugins`,
`test:unit`, `test:maps`, `test:ui-ux`, `test:entity-lifecycle`, the
Language bridge test, `npm run build` (only the known OpenLayers
unused-import warnings), and 288 Rust tests.

Merged into `main` at `fc76d0d` (World engine, Maps E2 to E8, Atlas 1 to
3b) without conflicts. The merged tree passed the same commands before the
merge was committed, with 295 Rust tests passed and 3 ignored.

5.1d and 5.1e were merged into `main` on 2026-11-22. `main` had no new
commits since the first merge, so the merged code is exactly `df8474a`,
which passed every command in section 0 (295 Rust tests passed, 3
ignored; svelte-check 0 errors and 0 warnings).

### Open questions for the owner

1. Writing hold (above): is copying the text enough, or should the editor
   offer to save it as a recovery copy, as the shell's conflict path does?
2. Keep-alive open questions 1 to 3 (`keep-alive-webviews.md`): memory with
   three live webviews, whether a hidden WKWebView keeps keyboard focus, and
   whether two Language webviews share `localStorage`.

### Manual checklist, by risk

1. Quit from a Writing tab, and from a Language tab with unsaved edits:
   nothing lost.
2. Edit an entry, wait for autosave, switch tabs, switch back; force a
   revision conflict with an external edit; reload from disk and overwrite.
   (5.1a moved this code.)
3. Back and Forward across workspace, home, settings, project, plugin and
   Houses tree locations: each restores its section, view, entry,
   collection query, scroll and pane widths. Restart restores tabs. (5.1c.)
4. Switch between two Writing tabs and a Lore tab many times: the right
   text, the right bounds, no flash; typing goes to the visible editor only.
5. Type in Writing, undo a few steps, switch to Language and back, undo
   again: it works.
6. Same manuscript in two tabs: an edit in one shows in the other with a
   fresh editor; a rename in one updates the other's title.
7. Open four Writing tabs: the oldest reloads when revisited. Close a
   Writing tab and reopen it: fresh text, no hang.
8. Start an AI rewrite, switch away before it finishes: on return the
   dialog shows the cancellation, nothing is inserted.
9. Fullscreen in Writing, switch tabs: the next tab is not fullscreen.
10. A tab menu or popover over Writing or Language hides it; closing it
    shows only the shown instance.
11. Edit a lexicon in one Language tab, return to another: it shows the
    change and the right pane. Cancel a Language leave dialog: you stay.
12. Disable Writing: no webview remains. Close a Language tab: its webview
    goes.
13. Collection: filter, sort, page, group, scroll in one section, switch
    section and back: restored. Resize and hide panes per section.
14. Leave Lore with the wiki open; open the World graph and Chronology.
15. Keyboard focus never stays in a hidden webview (open question 2).
16. Activity Monitor with three live webviews (open question 1).

### 2026-12-16 · 5.2 location view

The page renders one `LocationView` after `GlobalToolbar`. The extraction
removed 1,912 template lines from the route. The store still owns the live
location. The page passes reactive project data and groups its callbacks by
responsibility. Map cache updates and schema revision changes go through
page callbacks. The view keeps the four native surface layouts in a flex
column and scopes control names and the AI dialog title to its panel.

The shell UI tests now check panel ownership, tab linkage and scoped IDs.
Source assertions for plugin isolation, the webview pool, overlay visibility,
mounts, editors, collection, inspector, maps, Houses and guides follow the
moved markup. The Writing guard checks the same branch order at any indent.

All ten checks in section 0 passed. Svelte reported zero errors and warnings.
The build emitted the two existing OpenLayers unused-import warnings. Rust
reported 295 passed and 3 ignored. The plugin packaging tests needed access
to the npm cache and the Rust image generation test needed a local socket.

An offscreen WKWebView fixture compared the original and extracted shell
at 700, 1190 and 1440 px across welcome, home, settings, Lore, graph,
chronology, Writing, Language, a return to Writing and Maps. All 30 sets
of measured layout bounds matched. Mocked plugin mount and resize calls
matched the rendered slots after settling, including a reused Writing view.
The fixture used a timer for offscreen animation frames. Verify actual
child webview placement, focus, editor retention and quit in Tauri.

### 2026-12-16 · 5.3 store-local workbench state and sizing

Each location reads the shared query and layout defaults on first entry
to a section. Returning brings back its filters, page, expanded groups,
scroll, visibility and widths. An explicit history snapshot overrides the
local values when restored. Pane dimensions still require a width match
within two pixels. The storage keys and snapshot format are unchanged.

The two-store tests in `scripts/location-store.test.mjs` cover independent
Lore state, first entry to Timeline, history precedence, project reset
and folded measurements. The Writing guard tests use the first window
listener as their end marker because the resize handler moved out of the
page. Their keyboard and fullscreen assertions are unchanged.

An offscreen WKWebView compared 5.2 and 5.3 across the same ten surfaces
and three widths as above. With CSS transitions disabled in both fixtures,
all 30 layouts matched, including the narrow welcome screen. Mocked native
bounds matched all 15 rendered plugin slots. With the window fixed at
1440 px, narrowing the panel hid the handles and moved the inspector at
1180 px, then stacked the columns at 760 px. Folding kept the last visible
measurements, including after resizing the collection from 245 to 282 px.
Widening restored the original grid.

The app still renders one location. The fixture simulated a narrower panel
and used mock plugin calls. Verify the real divider and folding in 5.4c
and native child webview placement, focus and retention in Tauri.

All ten checks in section 0 passed. Svelte reported zero errors and
warnings. Rust reported 295 passed and 3 ignored. The production build
reported the two existing OpenLayers unused imports. Prettier and
`git diff --check` passed.

### 2026-12-17 · 5.4a two-group reducer and tab storage

The reducer now moves tabs between two groups, tracks focus and keeps a
split ratio. A move checks both resulting active locations before changing
either group. The entry guard compares non-null entity IDs across workspace
views and plugin keys. Navigation and history proposals can check the same
guard before changing a store. Conflicts redirect focus without applying
the proposed location or history.

Closing or pruning a tab can expose an entry already open on the other
side. The surviving editor stays active. On startup the focused editor
wins. The affected group selects another safe neighbour or opens Home
if all remaining tabs conflict. The inactive tabs keep their histories.

The storage key is unchanged. Version 1 loads into one group with a ratio
of 0.5. Version 2 saves the groups in display order, the focus and the
ratio. Invalid ratios fall back to 0.5 on load. The reducer accepts finite
fractions between zero and one. The divider will apply the 480 px minimum
using the available width in 5.4c.

The shell tab tests cover migration, round trips, moves, pinning, history,
close, discard, reopen, pruning and startup conflicts. A separate check
used three Node processes sharing a temporary localStorage file. The 5.3
reducer wrote v1, the new reducer migrated and saved a split, and a fresh
process restored both groups and their metadata. A seeded run checked
30,000 transitions and storage round trips. The 15,000 single-group steps
also matched the 5.3 reducer after accounting for the storage fields.

The shell still displays one group. Step 5.4b will bind live store callbacks
and leave guards to their groups. Native split, focus and restart checks
remain for the desktop work in 5.4c.

All ten checks in section 0 passed. Svelte reported zero errors and
warnings. Rust reported 295 passed and 3 ignored. The build emitted the
two existing OpenLayers unused-import warnings. Prettier and
`git diff --check` passed.

### 2026-12-17 · 5.4b group ownership and leave guards

`LocationGroups` keeps an editor for each group. Changing focus keeps both
stores alive. Callbacks for navigation, saves, dialogs and history use the
initiating store. Each store owns a vector map session. A late unmount
cannot clear a newer registration, and a delayed prompt cannot save a
replacement editor. Full-surface plugin cleanup targets the outgoing
plugin and tab instance.

Tab changes compare both groups, including a departing background tab.
All affected editors must pass their guards before the shell detaches
any surface. Project changes and window close check every store. Unload
flushes pending input and checks both stores for unsaved changes. Routine
persistence reads both live locations together without prompting.

The store tests cover a refusal on either side of a move, unchanged
drafts and histories, a refused background close, a delayed save and
restore, live entry conflicts and independent map sessions. A temporary
offscreen WKWebView ran the compiled Svelte page with mocked project
calls. The fixture exercised both groups through the coordinator while
rendering one panel. All 18 checks passed, including cancelled history
navigation, Back and Forward, dialog ownership across focus changes and
project reset. Reset initially exposed an outgoing panel looking up a
removed store. The page now publishes the editor and its tabs together.

The 5.4b review found three more cases. The coordinator now carries
history changes made during saves or webview cleanup into both open and
closed tabs by ID. It dismisses an approved Fields & Types panel after
all guards pass so the destination does not ask again. Wiki links check
entry ownership before opening a tab and again after the save finishes.

Regression tests cover these cases, including an entry becoming live
during a pending save. An offscreen WKWebView with mocked project calls
also verified a wiki middle-click, a delayed background close, and both
answers to the discard prompt using the New tab button.

A second review reproduced competing selections during delayed saves.
Direct selection checks the target again before recording history or
changing the selection. Tab switches, history and new tabs recheck entry
ownership after leave guards and hold the target through teardown and
restore. Entity rows, editor links, plugin links and Quick Open now pass
the target ID to the same check as wiki links.

The two-store tests delay saves and native cleanup, check that the losing
editor keeps its previous selection and history, and verify that a failed
lookup releases its target. The offscreen WKWebView also verified delayed
direct selection, switching tabs and opening an entry from a row or Quick
Open. In each case the existing owner kept the entry and the initiating
group kept its tab count.

The native Tauri quit handshake, save conflicts, hidden keyboard focus
and child webview lifecycle still need desktop verification. The split
toolbar, divider, folding and split controls remain in 5.4c.

All ten checks in section 0 passed. Svelte reported zero errors and
warnings. Rust reported 295 passed and 3 ignored. The build emitted the
two existing OpenLayers unused-import warnings. Prettier and
`git diff --check` passed.

### 2026-12-17 · 5.4c split layout

`80a34b9` added the two-group model, migration, entry guard and editor
ownership in 5.4a–b. The 5.4c changes are uncommitted on `tabs-remaining`.

Both groups now render their own linked strip and panel. The divider
aligns the strips, accepts drag and arrow keys and resets on double-click.
Below 960px of content width the topbar switches between the two mounted
panels. Focus selects the navigation and shortcut target. The saved ratio
survives temporary width constraints. Tab menus and drag targets move tabs
between groups. The rail, rows, wiki and Quick Open can open to the side.
The destination runs its leave guards and rechecks entry ownership after
a delayed save. The source editor stays in place.

One native plugin view can be hosted at a time. Its instance stays with
its tab across focus changes and folds. The other group offers to move
its tab if it also needs a webview. A pending Language leave prompt
temporarily reveals a folded child. Simultaneous native views and native
focus routing follow in 5.5. Move and focus shortcuts follow in 5.6.

The native conflict check exposed a pre-existing save bug. Tauri ignored
the snake_case revision argument and a stale draft overwrote a newer
document. The entry and document save calls now send top-level
`expectedRevision` and `requestId`. Nested document fields are unchanged.
Scoping search to the owning rich text editor required rebuilding the
Writing and Language bundles.

Regression tests cover side opens, refused and delayed saves, duplicate
targets, folded Language prompts, save arguments, Alt intent, drop zones
and divider limits. Shell, overlay, Writing and pool source checks now
follow the group-specific controls, visibility, navigation and awaited
leave decision. All ten section 0 checks passed. Svelte reported zero
errors and warnings. Rust reported 295 passed and 3 ignored. The build
emitted the two existing OpenLayers warnings. Plugin drift, Prettier and
`git diff --check` passed.

A temporary offscreen WKWebView fixture ran 30 checks on the compiled
shell with mocked project calls. These covered tab and panel linkage,
dragging, focus, resizing, fold and restore, menus, Quick Open, duplicate
entry handling and visibility of the single plugin view.

A Tauri debug fixture used a temporary project and real project commands.
The native close button triggered acknowledgement and confirmation with
two pending Lore drafts. Restart restored both bodies, the focused group
and the divider. Conflicts blocked stale saves, reload read the external
body and explicit overwrite saved the draft. Renaming updated both
strips. Back and Forward on the left preserved Writing on the right.
Writing kept the same ready instance through folding and widening.
Language opened and closed cleanly. The fixture varied the content width
at 960px and 959px. A separate AppKit probe checked focus release on hide.

Add these cases to the manual checklist above, in risk order.

1. Quit with unsent Writing input or a dirty folded Language editor. Cancel
   a leave prompt, check both drafts and retry the close.
2. Type into a native editor, fold it away and type on the visible side.
   Check keyboard focus and undo when returning.
3. Resize the actual window and repeat in macOS fullscreen. Check native
   bounds and popover overlap while dragging and switching groups.
4. In 5.5, edit two manuscripts at once. Check each document's undo history,
   modal and popover visibility, and teardown of just one editor.

### 2026-12-17 · 5.4c review fixes

A side open now stops if the destination receives more input during a
save or cleanup. The existing tab stays open with the new draft. Backups
and Markdown export flush both groups and stop on a failed save. Houses
and Tree check ownership before revealing a retained entry or committing
a new root. The hover card carries the originating tab through the click.

At 610px the stacked grid measured both side panes as 576px. History
reused those measurements as desktop column widths. It now captures the
preferred collection and inspector widths and ignores out-of-range
values from older snapshots. The native app restored the 245px and 290px
defaults after returning to one group, then preserved custom widths of
268px and 334px through another split and restore.

Store tests exercise delayed edits, folded drafts, failed saves, retained
Houses and Tree selections, and default and custom pane sizing. Shell
and tree checks cover callback routing and ownership around async loads.
The unload check follows the shared draft check. The offscreen WKWebView
reproductions passed with mocked project calls, including both backup
commands and hover-card Alt-click. All 30 prior split checks passed.
The Tauri fixture exported both pending edits to separate Markdown files
and saved both drafts on close. The native backup folder pickers were
not exercised.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
Rust reported 295 passed and 3 ignored. The build retained the two existing
OpenLayers warnings. Prettier and `git diff --check` passed.

### 2026-12-17 · 5.4c follow-up review

A moved entry reloads its document, fields and revisions even when Home
covered the same selection. Saving also refreshes a clean selection behind
another surface so returning through the sidebar sees the latest edit.
Tab changes check for late input after plugin teardown and restore the
previous surfaces if the move stops. Quick Open shows the chosen House.
Moving a tree onto another tree keeps its root and session. Clicking the
active Tree button still returns to the landing page.

Store regressions cover both return paths, a delayed read, the next save's
expected revision, typing during unmount, retrying the move, House ownership
and the incoming tree session. All 30 rendered split checks and the delayed
unmount scenario passed in an offscreen WKWebView.

In Tauri, moving an entry back preserved the first saved text through a
second edit. Closing the side tab and returning through the sidebar showed
the latest text and the revision on disk. Quick Open showed Birch beside
Oak, and moving the Oak tree onto the Birch tree retained Oak. A test
fixture delayed the real graph unmount and injected an edit during that
wait. Both tabs stayed open, the graph remounted, the edit autosaved and
retrying the move preserved it. Both native test windows closed cleanly.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
Rust reported 295 passed and 3 ignored. The build retained the two existing
OpenLayers warnings. Prettier and `git diff --check` passed.

### 2026-12-17 · 5.4c close and navigation regressions

Project and window close now share a leave check. Once the prompts finish,
the shell stops accepting input, closes the native views and drains pending
edits in both groups. A late draft cancels the close and the plugin mounts
again. Archiving clears retained selections and roots in both groups.
Selection changes leave portable-file diagnostics in place.

Quick Open leaves Wiki and respects the Settings leave prompt. Entry
creation and search both open Houses in the entry view. A row menu waits
for focus changes before deciding whether to return focus to its trigger.

The store tests exercise late debounced input and retry, an archived entry
under Home, Wiki navigation, a refused Settings leave and a retained tree
owned by the peer. Shell and lifecycle checks cover the close sequence,
diagnostics, creation and row focus. All 30 rendered split checks passed.

In temporary Tauri projects, the fixture injected a draft while the real
graph closed. Project close and window close both stopped, remounted the
graph and autosaved the late edit. Both retries succeeded. Reopening the
project restored the text. Returning from Home after archive showed no
editor for the deleted entry. Quick Open left Wiki and Settings, creating
Elm showed it beside Oak, and all three row open actions focused the
existing editor. A simulated portable-file change kept both editors
read-only through a side open.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
Rust reported 295 passed and 3 ignored. The build retained the two existing
OpenLayers warnings. Prettier and `git diff --check` passed.

### 2026-12-17 · 5.5 · Native plugin instances

- `c2589a2` completed 5.4c with the split layout, folded groups and group navigation.
- The 5.5 changes are uncommitted on `tabs-remaining`. The next checkpoint is 5.6.

Each active group can host one native child. The host derives the plugin and
tab from the child label or authorized session. Lore and Timeline shortcuts
and map navigation now carry their source. The service worker receives
origin metadata separately from the service payload. Bare windows still
target the focused group. The host captures trusted child focus events
without giving plugins Tauri permissions.

The shell orders native mount and teardown requests, protects both active
labels across folds and keeps three more hidden documents. Recency includes
the time a document leaves the screen. A long-lived neighbour therefore
keeps its undo history when it finally becomes hidden. Each attachment
sets its own bounds before showing. Late ready messages update only
existing pool entries when their tabs are hidden.

Desktop testing exposed two related issues. In stacked Writing layouts the
collection and inspector could use all the available height, leaving a
zero-height editor. The two panels now each use at most 23% of the stacked
workspace. New Tab and the plus button now always open Home in the target
group, even if Home is open across the divider.

**Verification.** All ten section 0 checks passed. Svelte reported zero
errors and warnings. Rust reported 297 passed and 3 ignored. The build
retained the two existing unused OpenLayers imports. The offline desktop
build, scoped rustfmt, Prettier and `git diff --check` passed. Tests cover
routing across two stores, stale and external senders, host-derived
shortcut and service identity, focus ownership, hidden readiness, eviction,
ordering across failed teardown, and both sides of the native cap. Updated
shell and isolation checks cover per-instance visibility and stacked sizing.

A temporary macOS Tauri fixture used AppKit clicks and key events in isolated
test projects. Both Writing editors saved separate text. Hiding the left
child left the right one typing and able to undo. Switching the left tab
past the five-view cap, folding and widening preserved the right editor's
undo history. Clicking each editor and sending ⌘T opened Home in its own
group. Returning to the right manuscript reused the native child. In one
typing sequence the first click away accepted macOS capitalization in the
previous editor. The next click focused the target, and the fixture checked
the native focus and saved bodies.

The fixture started Lore and Writing together, displayed Lore beside
Chronology, then opened two Languages and switched both to Writing. A
left tab menu hid only Lore. Quick Open hid both manuscripts and restored
only those two. Both Language instances read a shared localStorage test
value. Current uses are IPA recents and grammar hint preferences.

Summed resident sizes of the Writing WebContent processes were about
257 MiB for three children and 423 MiB for five with small test documents.
These snapshots exclude the shell renderer and can count shared pages more
than once. They do not measure private memory.

**Owner checks, in risk order.** Keep the earlier storage, recovery, tab
and split checks. Include the following in the next desktop pass.

1. Quit with edits in both groups, cancel a folded Language leave prompt,
   then retry and reopen. Check conflict handling and unsent Writing input.
2. Repeat typing and undo with input methods and autocorrection enabled.
   Follow a Lore or Timeline map link while changing focus. The host tests
   cover service identity. The real map link was not exercised end to end.
3. Repeat the fold, overlap and keyboard checks in macOS fullscreen,
   on Windows and on Linux. Compare memory on larger documents and WebView2.
4. Complete the new chords, menu items and Duplicate Tab work in 5.6.

### 2026-12-17 · 5.5 review fixes

Project close now waits for leave prompts, stops shell and native input,
then asks both loaded Writing editors for a final draft before detaching
either one. A missing reply or failed save keeps the project open. A failed
pooled mount preserves readiness for the next adoption of the same document.

The host reports trusted pointer down, focus and blur separately. Clicking a
visible child dismisses anchored menus. Focus received during navigation is
applied once navigation ends if the child is still visible and has not lost
focus. Entity links from external Writing and Language windows can reach
the focused group from Home. Embedded links still require a visible owner.

**Desktop verification.** A temporary macOS Tauri fixture delayed the
right group's save while AppKit typed into the left manuscript. The shell
still had an empty body immediately before the final flush. Reading back
the saved document after close preparation returned the new text.
Suppressing one final reply canceled close and restored both native views.
The same editor then accepted more input and saved it on retry.

After a deliberately rejected mount, the next adoption connected to the
live editor and persisted new typing. A click during navigation directed
the next ⌘T to the clicked group. Clicking Writing dismissed a menu over
Lore and restored the covered graph. The fixture sent null-instance events
through Tauri for both plugins and checked same-tab and new-tab navigation
from Home. It did not launch separate external plugin windows.

### 2026-12-17 · 5.5 follow-up review

Tab moves and project close now stop input in departing native editors
and wait for a final check before detaching them. Language runs its usual
interactive guard first. The hidden check can save new edits but cannot
approve a discard, a timeout or a disconnected editor. A refusal restores
the panes. The bundled Language UI was rebuilt.

Writing retains a rejected current draft, including text already claimed
from a single-use transfer. A later empty reply cannot silently release it.
When external changes block checkpoint import, the user can save the held
draft as a separate Markdown recovery copy. Only a successful copy of that
version clears the block. The existing rule for an editor holding text for
a different load is unchanged.

Visibility and bounds use the native operation queue. Failed commands
retry with increasing delays up to one second. A child waiting for a
successful resize stays hidden. A new visibility request supersedes the
old retry, and teardown cancels it.

**Verification.** Regression tests and all ten section 0 checks passed.
Svelte reported no errors or warnings. Rust reported 297 passed and
3 ignored. The production build still reports the two unused OpenLayers
imports. The offline desktop build, formatting and diff checks passed.

The macOS Tauri fixture verified the late manuscript edit on disk after
moving a tab across groups. A Language name changed during the peer save
persisted on close. An invalid name instead canceled close and both
editors returned. A portable-file change blocked repeated close attempts
until the draft was recovered. The fixture verified the Markdown file
and the original document. With injected IPC failures, both children
hid under Quick Open and the delayed child reappeared at x=977 after its
resize succeeded. Windows and Linux still need desktop checks.

### 2026-12-17 · 5.5 · Recovery and teardown checks

Both plugin disable actions now run the final edit check on affected
groups and keep their native children hidden through deactivation. A
reused Writing editor stays hidden until the host accepts its current
load. A rejected load retries while the attachment is current. Recovery
copies cover the pending native text and the preceding unsaved body.
Newer edits and independently changed fields still block departure.

A failed suspension now hides the child and retries before the lifecycle
queue allows another adoption. If release fails again, the shell requests
unmount of that instance. An already visible child whose resize fails
stays hidden until its bounds are synchronized.

The macOS Tauri fixture injected IPC delays and failures in a temporary
project. It verified the last edit on disk after plugin disable, blocked
close during a failed reload, saved typing after reconnection, and
verified the recovery file and completed checkpoint import. Native
visibility checks covered a failed suspension on Home and a failed resize
of a visible split. Windows and Linux remain unverified.

The frontend checks, plugin tests, production build, formatting and diff
checks passed. Svelte reported zero errors and warnings. The build still
reports two unused OpenLayers imports. The offline Rust workspace suite
passed with 984 tests and 25 ignored.

### 2026-12-17 · 5.6 · Move and focus shortcuts

The shell and four bundled plugin views share the group shortcut mapping.
The macOS Window menu owns all three accelerators. Windows and Linux
use keydown. Moving uses the existing tab action, including its save and
leave guards. Focus follows the physical order of the groups, including
after collapse and re-split. The shell waits for the folded panel's
visibility update before transferring keyboard focus. Older native focus
reports cannot override the shortcut. Duplicate Tab is deferred at the
owner's request.

The shortcut matrix checks modifiers, repeats, menu ownership and parity
with the plugin and Rust lists. Rust tests check the new menu mappings
and focus report format. The focus router test covers delayed reports.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
The desktop and plugin host suites passed with 298 tests and 3 ignored.
All four rebuilt bundles passed drift checks. Formatting and diff checks
passed. The production build still reports the two unused OpenLayers
imports.

The macOS Tauri fixture exercised the three accelerators from the shell
and Writing, two editors with distinct saved text, folding, moving both
ways, reversed group ids, Quick Open and a subsequent New Tab. Simulated
Windows keydown on the divider left its position unchanged. Native
Windows and Linux checks are still outstanding. On macOS, after typing
an unfinished word, the first simulated arrow chord sometimes reached
neither the Window menu nor the editor. Retrying or finishing the word
first worked. Repeat that check with a physical keyboard and text
suggestions enabled.

### 2026-12-17 · 5.6 · Shortcut review fixes

The shell keeps the latest focus request until its child takes focus or
the user changes targets. A successful native reveal retries a pending
request. The host updates its focused child on keyboard transfers and
rejects older reports before they can change which child owns focus.
An app-local macOS key monitor filters repeated Move accelerators. The
shell and all four plugin views consume held group chords on Windows
and Linux.

Added regression coverage for delayed requests, reveal timing, cancelled
retries, stale native focus and blur reports, and repeated keys. All ten
section 0 checks passed with zero Svelte errors or warnings, 299 Rust
tests passed and 3 ignored. Bundle drift and formatting checks passed.
The build still reports the two unused OpenLayers imports.

The macOS Tauri fixture delayed Left past Right and moved the selected
manuscript both ways. Only the intended document received the edits.
Focus recovered after four consecutive failed reveals in a folded pane.
Holding Move split once. Simulated Windows arrow repeats left the
focused divider at 610 px.

Native Windows and Linux checks and the physical keyboard check above
remain open. With the native queue deliberately blocked for 1.35 seconds,
a keystroke sent before focus transferred did not reach either document.
Typing after the transfer worked. The changes remain uncommitted.

### 2026-12-17 · 5.6 · Focus ordering and first use

The host now checks the original shortcut time before moving focus.
The shell accepts clicks made after the shortcut even when their reports
arrive after the native reply. Visible panes can take focus while unrelated
webview work is queued. The divider hands focus back to the selected
pane, and Writing focuses an untouched editor after its document loads.
Controls inside the pane keep their own focus.

The router and Rust tests cover delayed replies, clicks, cancelled work
and a blocked lifecycle queue. The rendered Writing test loads an
untouched manuscript, verifies its editable surface has focus and checks
that a later focus request leaves a focused control alone.

The macOS Tauri fixture retained the first character during the 1.35 s
queue delay. A click reported after the shortcut reply selected the right
manuscript for both typing and Move. Some simulated clicks produced no
pointer report. With delivery independently confirmed in the webview,
all 12 delayed-shortcut trials kept the clicked pane active. Focus from
the divider, first use, folded reveal retries, held keys and moving in
both directions also passed.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
The desktop and plugin host suites passed 299 tests with 3 ignored.
Rebuilt all four bundles and verified drift, formatting and the diff.
The two existing OpenLayers warnings remain. Native Windows and Linux
and the physical macOS keyboard check above remain unverified.
Duplicate Tab remains deferred. No commit was made.

### 2026-12-17 · Duplicate tab

The 5.6 shortcuts landed in `99254e6`. Duplicate tab is a separate,
uncommitted menu action. It opens an unpinned copy in the same group
with independent Back and Forward stacks. Settings and the project
center keep their singleton behaviour.

Reducer, store and menu tests cover placement, nested state, persistence,
capacity, cancelled saves and entry ownership. The macOS Tauri fixture
verified a pinned Writing tab with a pending edit, duplication from an
inactive tab, Back in the copy, and keyboard focus when the other pane
already owned the entry or acquired it during a save. A 720 px test
window exercised the narrow menu and the disabled Settings action.

During review, returning to the original Writing tab after an edit in
the copy triggered a false conflict. Tiptap now changes editability
without reporting a document edit. Rendered tests cover saved edits in
both directions and protection of a genuine unsent draft. The macOS
Tauri fixture confirmed that both tabs showed each other's saved edits
after switching. Rebuilt the Writing and Language bundles.

The macOS fixture also verified Back and Forward in a copy of an
inactive Lore tab after switching Writing to Reference. History now
compares collection choices only for the workspace being restored.
Returning to the Wiki homepage releases the article and keeps it in
Back history. Both the original and the duplicate stayed on the
homepage, and Back and Forward restored the article and homepage.
Store tests cover a refused save, a delayed Home request, persisted
copies and the other pane opening the released article.

All ten section 0 checks passed. Svelte reported zero errors and warnings.
The desktop and plugin host suites passed 299 tests with 3 ignored.
Formatting and diff checks passed. After changing the OpenLayers polygon
imports to type-only imports, the production build completed without
warnings. The native vector map checks and Svelte checks passed again.
Native Windows and Linux checks remain open.

### 2026-12-17 · 5.7a tab fixes

The macOS Tauri fixture opened Writing from a Home tab created when a
close exposed another copy of the other pane's entry. The parser also
repairs old `home` and `home-N` IDs in open and closed tabs. With Edit
identity open, Alt+Left and a forwarded Back command kept the original
entry selected. Saving the new name dismissed the dialog.

At 100 tabs, Reopen focused an existing copy when possible. When it
needed another slot, the active tab and closed stack survived a save
and reload. Opening to the side produced groups of 100 and 1.

Archiving a Lore entry closed both copies and restored the neighbour.
Reopening showed the workspace without the archived entry. Archiving
the last entry left Home. The fixture also verified Writing teardown.
Store and reducer tests cover pinned tabs, covered selections, removal
of an empty group and reopening a missing tree root.

The follow-up checks delayed project reads during archive and Back.
The pane stopped accepting edits during archive, and restoring the
entry recovered the text typed immediately before archive. Edit
identity stayed closed during Back and worked again after navigation.
Tests also cover a save completing after the selection changes.

With 100 tabs, opening an existing inactive entry now switches to its
tab. The macOS fixture verified that Reopen uses the live location
after navigation within a tab. When loading an oversized legacy group,
the active tab stays open and displaced tabs go on the existing
ten-entry closed stack. Migration tests verify pins and history across
save, reload and reopen.

The section 0 checks passed. Svelte reported zero errors and warnings.
The desktop and plugin host suites passed 299 tests with 3 ignored.
Atlas initially exceeded its five-second amplification budget. The
Maps suite passed with `RUST_TEST_THREADS=3` and the original budget.
Native Windows and Linux checks remain open.

### 2026-12-17 · 5.7b navigation

The macOS Tauri fixture dispatched mouse and keyboard events inside the
native child webviews. A plain click selected the World graph node.
Command-click opened its Library entry in a new tab. Middle-click reused
that tab. Opening an entry already visible in the other group kept one
tab per group. Leaving the graph during a delayed lookup cancelled the
open. A subsequent event from that graph was ignored.

Back and Forward worked in Language, World graph and Chronology.
Option+Left in an input stayed in the field. In a split, Back from the
graph acted on its own tab while the other group held focus.

After review, the macOS fixture also verified Back and Forward with
focus on the Language pane tabs. Plain Left still wrapped from Overview
to Samples. Both history keys left Sound charts open when focus stayed
on View charts. Reopening the graph in the same tab invalidated a
pending lookup. Middle-click ignored the empty corner of a rounded
node and opened the entry from its centre.

The section 0 checks passed with 0 Svelte errors or warnings, 300 Rust
tests passed and 3 ignored. Maps ran with `RUST_TEST_THREADS=3`. The
Ctrl-click mapping has automated coverage. Native Windows and Linux
checks remain open.

### 2026-12-17 · 5.7c tab tooltips and compact menus

The compact tabs button appears at 1180px and below. The desktop
minimum remains 1100px. At that width the macOS Tauri fixture exercised
pinning, reordering, duplication, close, bulk close and reopen. It also
managed an inactive tab using Shift+F10 and right-click. With 100 tabs
the list scrolled independently and the commands fit in the window.

The fixture switched folded groups and managed two visible groups with
the rail collapsed. Widening the window with a menu open dismissed it
and returned focus to the active tab. Opening the compact menu over
World graph hid its webview. Escape restored the webview and focused
the tabs button. The graph kept its full location trail in the inactive
list row and on the wide strip.

The follow-up macOS check moved a tab to the right, opened its menu
from the keyboard and reopened a closed tab in that group. Resizing
between 1180px and 1179px with the right menu open cleared the menu
in both directions and restored focus. The first Back command worked
after folding. With 100 tabs, the last active row was focused and
visible. The other group disabled moves into the full group. A House
tree kept its root name in active and inactive tooltips after a
different house was selected in the entry view.

The section 0 checks passed, including the new rendered menu tests.
Svelte reported zero errors and warnings. The desktop and plugin host
suites passed 300 tests with 3 ignored. Maps ran with
`RUST_TEST_THREADS=3`. Native Windows and Linux checks remain open.

### 5.7d verification

**2026-12-17 · Partial desktop coverage.** The checkout tested was
`tabs-remaining` at `43a6f58` (5.7a–b) with the 5.7c working tree changes
present. This was a verification pass. The fixtures and test projects
were temporary. No product code or plugin bundles changed in this step.

**Automated checks.** `npm run check` reported zero Svelte errors and
warnings. The production build passed. `npm test` passed the unit,
plugin and Maps suites, including the shell, UI, entity lifecycle and
Language bridge checks from section 0. The offline Rust workspace run
(`cargo test --workspace --locked --offline`) passed 987 tests with 25
ignored, including the desktop and plugin-host suites. Both test runs
used `RUST_TEST_THREADS=3`.

**Native macOS, Apple silicon, 27.2.1.** The Tauri fixture started two
Writing manuscripts with the rail expanded. The split folded at 1120px.
Entering macOS fullscreen restored both panes at 1512px. Both native
editors matched their 612 × 402 px content areas to the nearest pixel.
The left tab menu hid only the left editor. Escape restored it. Quick
Open hid both and closing it restored both. Leaving fullscreen returned
to the folded right group. Focusing left, typing and widening to 1440px
preserved the separate saved text in both manuscripts.

**Writing memory.** With five 33,000-word manuscripts loaded, the
five WebContent processes had a combined physical footprint of about
416 MiB. Opening a sixth manuscript on the right evicted the oldest
hidden editor and kept the left manuscript open. See the [measurements and test
procedure](keep-alive-webviews.md#writing-memory-check) for the three-
and five-view comparisons and the limits of the measurements.

**Open macOS keyboard issue.** In fullscreen, after typing `aa` in the
left editor and `bb` in the right, the first AppKit-generated
`⌘⌥→` and `⌘⌥←` respectively left focus in the original editor. No
Window menu command arrived. A space followed by the same chord worked
in each direction. A separate windowed probe confirmed that system
spelling correction, text completion and inline prediction were enabled
and reproduced the first missed chord. These were synthetic events.
The cause and behavior with a physical keyboard are still unknown.

**Simulated Windows and Linux key events.** A temporary WKWebView fixture
set the platform string before loading each plugin. Synthetic
`Ctrl+Alt+Left` events from Writing, Language, World graph and Chronology
focused the left group. `Ctrl+Alt+Right` from Writing returned to the
right group. `Ctrl+T` in Writing created a tab there. `Ctrl+\` in
Chronology moved the last right tab into the left group. This covers
the key handlers and host routing. OS accelerators, native focus delivery,
WebView2 and WebKitGTK still need checks on their respective desktops.

#### Remaining desktop checks

Use a disposable project and record the OS, keyboard layout, webview
runtime, window size and results for each run.

1. **Physical macOS keyboard.** Put a different manuscript in each pane.
   With inline predictions enabled, type part of a word and press
   `⌘⌥→` once. Type a marker immediately. Repeat with `⌘⌥←` and with a
   completed word followed by a space, in a window and in fullscreen.
   Check the focus outline, the editor receiving each marker and both
   saved documents. Record any visible suggestion and whether the
   first chord or only a retry transfers focus.
2. **Native Windows and Linux.** Repeat with `Ctrl+Alt+←/→` from the
   shell and from Writing, Language, World graph and Chronology. Check
   whether the desktop intercepts the chord. Move with `Ctrl+\`, then
   open, close and reopen a tab. Each action should run once in the
   intended group. Check Alt+Left and Alt+Right outside editable controls.
3. **Layout on both desktops.** With two manuscripts visible, resize
   across 960px of usable space and enter and leave fullscreen. A tab
   menu should hide only the overlapping child. Quick Open should hide
   both. Dismiss the overlay, type and undo, then restart and verify the
   saved contents, divider and focused group.
4. **Windows WebView2 memory.** Repeat the sampling procedure in the
   [keep-alive plan](keep-alive-webviews.md#writing-memory-check).
   Record the runtime version, process counts and memory metric. Check
   that opening a sixth document evicts the oldest hidden editor.
