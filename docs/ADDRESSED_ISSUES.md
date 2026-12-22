# QA handoff for observed issues

Use the [QA backlog](./OBSERVED_ISSUES.md) for the two open checks and
the [reserved numbers](./OBSERVED_ISSUES.md#reserved-issue-numbers) for
reports that passed desktop retesting. The packaged AI reports used build `a2bdb9d5`
on 22 December 2026. Use a fresh desktop build with the updated host and
Writing and Timeline bundles for the next pass.

## Remaining desktop checks

| ID | Change and regression coverage | Desktop retest |
| --- | --- | --- |
| OBS-003 | Watcher retries and a delayed comparison distinguish transient missing files from external edits in tests. The earlier packaged run passed the rename, archive and House cases. | Check development reloads separately. If a warning recurs, compare the watcher events, review snapshot and on-disk generation before applying recovery. |
| OBS-004 | The macOS Edit menu routes Undo and Redo to the focused editor. A rendered test sends the menu event to one of two editors and checks both histories. | Menu, toolbar and simulated shortcuts passed. Repeat the paste with physical ⌘Z and ⇧⌘Z in standalone and split Writing and Lore. Verify only the focused editor changes. |

## Ready for desktop retest

The automated checks used controlled provider responses, the Writing broker
and rendered panels. No live prompts were sent. Use the [desktop retest scenarios](#desktop-retest-scenarios)
with synthetic projects and the indicated providers. Keep
project permissions scoped to the test project. The two older checks above
remain open. The watcher, focused Undo and Redo tests still pass.

| ID | Change and regression coverage | Desktop retest |
| --- | --- | --- |
| OBS-100 | WebKit reproduced clipping inside the chart. Minor ticks now show month and day or time. The test checks actual widths as well as distinct text at 480 and 522 px. | Select Landfall, zoom out, Fit and return from another tab. Compare the middle ticks for both date and time, then Fit with multiple events. |
| OBS-102 | Generate inserts after a selection. Rendered editor tests preserve a phrase and a whole document. Selection-based prompts still replace their displayed original. | In both editors try a caret, a phrase and ⌘A. Accept, reopen and compare the saved document. |
| OBS-103 | Acceptance preserves boundary spaces. Tests compare editor text and Markdown with and without a leading space. | Type one leading space before the proposal, accept and compare the saved sentence in both editors. |
| OBS-104 | Hiding a pooled Writing tab keeps its AI session. Host checks cover suspension policy and session closure. A mounted tab returns during a pending poll and again with an edited review, with one submission. | Switch during preparation and streaming. Return to the result. Closing or evicting the tab still cancels the request. |
| OBS-105 | A change to the selected paths cancels generation and restores the prior message. The panel test changes selection before the request ID arrives and during streaming, then delivers a late completion. | Swap Mira for Nightwatch at both stages. Verify the warning and regenerate for the new selection. |
| OBS-106 | Writing, Lore and Snapshots explain missing remote approval inline. Tests distinguish denial from authentication failure. | Try first use and revocation with a saved key. Wait out notifications, check the instruction and follow Project → AI → Allow remote provider. |
| OBS-107 | Field review retains denial and invalid response errors. Tests retry and distinguish an empty successful result from malformed output. | Compare denial, invalid output and empty suggestions. Check that fields stay unchanged and only one Close is shown. |
| OBS-108 | Manual and automatic indexing share prerequisites. Rendered controls cover disabled Embeddings, denied approval and enabled retry. | With Embeddings off, check the explanation and both controls. Configure MiniLM, enable support and rebuild. |
| OBS-109 | Proposals use the editor’s mention parser. Unchanged and modified rewrites preserve the entity ID in Markdown and follow a rename. | Accept both cases in Lore and Writing, reopen, follow the link and rename Selene. |
| OBS-110 | A returning Writing tab rechecks saved source revisions. The rendered inspector sees Changed and retains the cited text without a manual refresh. | Edit the linked document in Lore and return twice. Compare the automatic result with Check again and check proposal edits. |
| OBS-111 | Before sending, Writing explains how World relationships affect retrieval. Dialog tests check that the hint appears. | Compare the bell question and citations with a mention alone and after adding the World relationship. |
| OBS-112 | Blank renames restore the saved name without submitting an invalid overlay. The settings test also checks a valid trimmed rename. | Clear Harbor voice and Tab away. Reopen and compare its instruction, name and menu options. |
| OBS-113 | Creation and rename reject duplicate names within a group. Existing duplicates are numbered. Tests cover matching case variants and a menu with differing selection requirements. | Try both operations and inspect an older duplicate pair with and without a selection. |
| OBS-114 | Cancelled retries retain the edited draft and evidence. Tests exercise Cancel during polling, before the host returns an ID and on a terminal event. | Cancel a retry in both editors and accept the exact edited sentence. |
| OBS-115 | Escape keeps manual edits and explains Discard. Tests cover edited and unchanged reviews. | Tab out of the proposal and press Escape. Check edits, explicitly discard, then compare an untouched proposal. |
| OBS-116 | The shared editor retains the inline Markdown contract. Lists show an explanation and disable acceptance. Tests cover a standalone list and one between paragraphs. | In Lore, remove the list markers, accept the corrected prose and reopen to compare. |

## Desktop retest scenarios

Use the [checklist above](#ready-for-desktop-retest) for acceptance criteria.
Start with OBS-109, OBS-110, OBS-112, OBS-102, OBS-105 and OBS-104 because
they affect saved content, the sources used for review or work in progress.

### Timeline

**OBS-100** — Create Landfall on 1850-12-31 with no end or time. Show it
alone beside Writing at [480 px](./ui/TABS.md#narrow-windows) and 522 px.
Click Fit, select Landfall, zoom out three times, then Fit again. Switch
tabs and return. Repeat with a 12:30 start. Check visible digits on the
middle ticks independently of accessibility text and clipped edge ticks.
Compare the [Fit ranges](./ui/UI_UX.md#timeline) including a second event in 1250.

### AI integration desktop QA

Use a disposable **Quay** project with LM Studio and GPT-OSS 20B. For the
remote cases, use OpenRouter with §openrouter/free§. Follow the
[provider setup](./ai/AI_INTEGRATION.md#101-configuration-ownership),
enable AI in **Project → AI**, choose **Use in project**, set the model
and click **Connect**. Leave remote embeddings off. Grant access only to
the test project for cases that need it and revoke it afterwards. Create
a Lore person **Mira Vale** and a Writing manuscript **Nightwatch**. Save
a sentence in each before starting.

- **OBS-102** — Select §a sound§ in §Mira heard a sound before dawn.§
  Choose **Generate text**. Inspect Original and accept §the bell§. Repeat
  with ⌘A and §A bell rang.§, then with a caret. Reopen and compare the
  result with [Rewrite selection](./ai/AI_INTEGRATION.md#31-assisted-writing).
- **OBS-103** — Generate immediately after §The fog was very thick.§ and
  edit the proposal to § The keeper lit the lamp.§ with one leading space.
  Repeat without it. Compare the editor and §document.md§ after saving.
  A whitespace-only proposal must keep acceptance disabled.
- **OBS-104** — On each provider, ask for a five-paragraph winter storm
  rewrite in Nightwatch. Switch to Project in the same group and back
  during preparation, streaming and after editing the result. Keep the
  settings unchanged and check for a [single request](./ai/AI_INTEGRATION.md#94-streaming-transport).
- **OBS-105** — Give only Mira the phrase §Golden Quay§. Before the first
  snapshot, select just Project settings and Mira. Click **Write with AI**,
  then select Nightwatch and deselect Mira. Include the Writing plugin
  config if needed. Try both providers. Check the title and notes for
  omitted material before and after regenerating. No snapshot is required.
- **OBS-106** — With a saved OpenRouter key and **Model listed**, try
  Generate in both editors and Write with AI in Snapshots before granting
  [project consent](./ai/AI_INTEGRATION.md#103-remote-disclosure-policy)
  and after revoking it. Compare with a missing key.
- **OBS-107** — In Mira’s Details, use **Fill with AI** and Retry with
  access denied. Compare with invalid structured output and a successful
  empty response. Wait for notifications to expire before checking the review.
- **OBS-108** — With GPT-OSS, leave Embedding model blank, disable Embeddings
  and connect. Compare both indexing controls, then enable Embeddings and
  select MiniLM. Check the controls again after disabling Embeddings.

### AI prompts, sources and recovery

Use **Harbor** with local §openai/gpt-oss-20b§ and keyword search only.
Keep **Orchard** disabled with a separate prompt to check project isolation.
See [proposal and source review](./ai/AI_INTEGRATION.md#11-shared-user-experience).

For OBS-109 through OBS-111, start each test with this saved example.

- Create a Lore person **Selene Brook** with the text
  `Selene Brook is the keeper of Lantern Pier. Only the cobalt bell signals low tide.`
- In a Writing manuscript **The Crossing**, enter
  `The boat passed beneath the old pier. Dawn was quiet.` followed by a
  space. Use **Link to lore entry (@)** to insert Selene Brook with the
  automatic label, then type ` heard it.` Leave **World** empty initially.
- To add a World relationship, open **Details → Relationships**, expand
  **Writing Studio**, search **World** for Selene Brook, press Return and
  choose **Done**. Confirm one linked entry.
- For the source tests, place the caret in the manuscript without selecting
  text. Use **Ask AI → Generate text** with `Which bell signals low tide at Lantern Pier? Give only the color from the linked Selene Brook entry.`

### Review and prompt checks

- **OBS-109** — Select all and request `Repeat the original selection exactly. Keep all existing Markdown and punctuation.`
  If needed, paste the original `document.md` into the proposal using
  the real mention ID. Accept, wait for **Saved locally**, reopen and
  inspect the saved token. Repeat in Lore with `Bryn visited`, the
  mention and `at dawn.` separated by spaces. Follow the link and rename Selene.
- **OBS-110** — Add the relationship and open Selene’s source in the
  completed review. Edit the proposal. In another tab change `cobalt` to
  `silver` and wait for save. Return and compare the cited and current lines
  before and after Check again. Retry and repeat with `bronze`.
- **OBS-111** — Start with the original cobalt text. Ask the bell question
  with only a mention, inspect Sources and discard. Repeat with the World
  relationship using the same prose, model and permissions.
- **OBS-112** — Save Harbor voice and Ferry voice with Show in menus enabled.
  Use `Use only these two words: Copper moon.` and `Use only these two words: Golden ferry.`
  respectively. Reopen, clear Harbor voice’s Name with ⌘A and Backspace,
  press Tab and reopen again.
- **OBS-113** — Try giving both templates the name Harbor voice on creation
  and rename. In an older duplicate pair, require selection for only the
  first template. Compare both commands and their instructions in Ask AI.
- **OBS-114** — Generate a sentence in both editors. Change the proposal to
  `Beneath the bridge the third warning bell broke our silence.` Press Tab,
  Retry and Cancel during preparation. Compare the draft and original before acceptance.
- **OBS-115** — Repeat the edit, Tab away and press Escape without retrying.
  Compare with Escape on an untouched proposal and with explicit Discard.
- **OBS-116** — Rewrite a saved Lore document. Enter `- Slate` and `- Silver`
  on separate lines. Repeat between paragraphs. Remove only the bullet prefixes
  and accept. Compare saved line breaks after reopening and confirm that
  Discard leaves the original intact.

## Earlier split-view and Profile checks

OBS-065, OBS-092 through OBS-099 and OBS-101 passed the packaged retest on
20 December 2026. Keep these steps for regression checks.

The [macOS WebKit checks](../scripts/split-layout/checks.js) run with
`rtk deno task test:split-layout:macos`. They use real Svelte components,
a one-person Tree with fixed layout coordinates, simulated desktop commands
and the Chronology chart. They check individual group widths of 480, 610
and 740 px in a 1440 px window, then a Chronology webview at 480 and 522 px.

| ID | Change and regression coverage | Desktop retest |
| --- | --- | --- |
| OBS-065 | The shell no longer closes Fields during Escape capture. The dialog uses the same draft guard as Done. Shell and rendered tests exercise Escape on a new row and Cancel, Save and Discard on edits. | Leave Reason with Tab, then press Escape for a preset and a custom Profile. Cancel must keep both fields. Reopen after Save and Discard to compare the stored scores and reasons. |
| OBS-092 | Layout and tab menus reserve space above the embedded editor. WebKit checks the bounds sent to the host on open, repeat measurement and dismissal. Geometry tests cover the other group. | Open Layout over Writing and Language Samples. Try the compact tab menu at 522 px. Check that prose remains visible below the menu and the original size returns on Escape. |
| OBS-093 | Find and Replace no longer widen the editor grid. The rendered check opens both rows with a query and measures the toolbar, Close and All. | Check More, Replace, All and Close in Writing and Lore at 480 px. Resize while searching and verify the query remains. |
| OBS-094 | Wiki uses the group width. Navigation moves above the article and cards below the prose. WebKit checks home, heading, body and card positions. | Scroll through Mira Vale at 480 and 610 px. Read the heading, date and last line before the cards, then return home. |
| OBS-095 | Wiki and Tree keep room for the view switcher and move actions to a second row. WebKit checks the full button strip after selection. | Switch to Graph from an article and Houses from a selected root using the pointer. |
| OBS-096 | Tree stacks details below a narrow canvas and adjusts the viewport on resize. WebKit fits the root with details closed, opens details and checks the entire card against the canvas edges. | Fit with details open, close and reopen them. Check the name and Root badge without further zooming. |
| OBS-097 | Project uses the group width and Fields & Types uses the panel width. WebKit focuses and opens each tab, selects an item, returns to the list and checks navigation position. | Try Types, Fields, Templates, Status, Advanced and Back at all three widths with the pointer and Tab. |
| OBS-098 | Settings stacks navigation and options in narrow groups. WebKit checks System and Alpha as selected choices. | Inspect both rows at 480 px and resize without changing the preferences. |
| OBS-099 | The guide follows the focused group's button when the empty collection replaces the header action. WebKit relocates New with another group's button present and clicks the highlight center. | Start in Graph and open Timeline in a fresh project. Compare the first guide with replay and verify both open creation. |
| OBS-101 | The folded button uses “1 tab” or “3 tabs”. WebKit checks both accessible labels. | Switch groups and verify the label in Accessibility Inspector after the hidden tab count changes. |

## Desktop regression checklist

The reports below passed the packaged retest. The middle column describes
the separate automated coverage. All 69 tracked files across the three
disposable projects matched their final checkpoints.

- In the empty Maps collection, the full polygon guidance appeared with
  pointer and Tab focus. Canceling vector import after discarding an unlink
  and image import after discarding a new link returned directly to Cobalt.
  After reopening, only Stonebridge was pinned. Eastbank remained in Lore.
- Reason-only edits left no history rows in 1157, 1155 or 1153. In one
  rapid transition the year cleared before entry and had to be re-entered.
  Separately, twice when selecting Trial immediately after **Add Profile**,
  the preview reverted to the default preset before creation. Waiting for
  the picker to settle kept Trial selected. Recheck both timing cases.
- Frost 4 retained its year after clearing Day and reopening. Restoring
  Lunar restored the named month picker without a restart. Dawn showed
  `1 Frost 1 AF` in Lunar and `2010-1-1` in Gregorian.
- Both export formats retained the renamed references, custom label and
  relationship details. Wiki and graph updates appeared in the other pane
  without navigation. Archived names and restore guidance survived reopening.

| ID | Change and regression coverage | Regression steps |
| --- | --- | --- |
| OBS-053 | The empty menu associates help with the button. Shell tests check layout and accessible descriptions. | Check the polygon guidance with pointer and Tab focus in the empty collection and compare the header menu. |
| OBS-060 | Vector and image cancellation tests require exactly one prompt and the same map. | Discard a link or unlink, then cancel import in the same tab. Verify map details and reopen to check the pins. |
| OBS-064 | Saving a score redraws the selected year. Reason changes only update existing history. The rendered test steps in 1158 and immediately checks 1157. | Alternate early years quickly, enter only a reason and reopen. Check that no new row appeared. |
| OBS-066 | Saving a participant refreshes that row alone. The test saves in both orders with new and existing entries. | Save Rowan and Mira in succession and reopen both. |
| OBS-067 | Removal warns about history and deletes the owner's event links, including stale links. Tests retain other participants and unrelated links. | Remove and recreate Rowan’s Profile. Verify both events and Mira’s history after reopening. |
| OBS-068 | Rejected scores revert immediately and identify the field. Rendered tests reject both limits. | Step once after rejection and reopen a valid score without an error. |
| OBS-069 | New and edited presets validate formulas against component IDs. Tests reject `Courage * 2` and accept `{attribute-courage} * 2`. | Check the field name, syntax hint and creation after correction. Switch presets after an error. |
| OBS-070 | Custom requires a first attribute. A rendered test names Courage, creates the sheet and saves a value. | Try Custom and the multi-field preset path. |
| OBS-071 | Add time requires day precision. Tests guard year-only and month-only dates and accept a full date with an hour. | Reopen all three dates. |
| OBS-072 | Month-only dates keep their exact Gregorian start separately. Tests cover clearing Day, serialization and rebuilding without runtime data. | Select Frost 4 and clear the day from 5 Frost 4. Reopen both. Previously saved months missing their start day may need correction. |
| OBS-073 | Incomplete drafts explain the missing part, block form submission and skip autosave. Rendered tests complete the missing parts in either order. | Try Create and edit with a missing year or month, then correct the fields. |
| OBS-074 | Epoch checks cover February 28, 29 and 31 in 2000 and 2001. | Save valid leap days and check that invalid days stay in the form. |
| OBS-075 | Season checks cover both endpoints, the last valid day and shortening a used month. | Change Frost from 36 to 35 days with Winter starting on day 36. |
| OBS-076 | Date tests reject pre-epoch input unless enabled. Existing dates remain stored. | Compare event and era edits with the option off and on. |
| OBS-077 | Chronology uses its selected calendar for the outline, inspector and chart tooltip. Label tests cover both directions at the epoch. | Compare Dawn in Gregorian and Lunar. |
| OBS-078 | Archive changes force the calendar cache to reload before refreshing collections. A routing test checks that order. | Restore Lunar and inspect open and newly opened event tabs immediately. |
| OBS-079 | The header uses the year-filtered list. Tests cover singular and plural counts. | Compare the chart and outline with year, search and combined filters. |
| OBS-080 | Export resolves automatic references and keeps custom prose labels. Both formats were checked after a rename and runtime rebuild. | Compare generated and custom labels in the saved files. |
| OBS-081 | Both formats retain incoming and outgoing details. Tests use separate Creator and Owner records for one person. | Check roles, flags, dates, condition and notes on both pages. |
| OBS-082 | The Wiki reloads article data and results after a pane mutation. The mounted test changes a name, note and link without navigating. | Edit details, rename and unlink beside an open Wiki page. |
| OBS-083 | The visible World graph reloads on collection refresh. A shell test checks the refresh trigger. | Add and remove an affiliation in the other pane. Check counts and relation options without switching tabs. A reload resets graph view state. |
| OBS-084 | Picking a relationship adds once and closes results. A rendered test sends Return twice. | Repeat in Leaders and Headquarters. Verify explicit removal still asks. |
| OBS-085 | References resolve archived names separately from live search. Rendered and export checks cover archived labels, navigation and restoration. | Reopen with both structured and prose targets archived, then restore them. |
| OBS-086 | Picker results, Wiki results and linked rows disambiguate namesakes with short IDs. Rendered tests use two Bayports. | Select by keyboard and pointer, then verify the linked row. |
| OBS-087 | Wiki search matches the current labels of inline references. Rust tests check rename, ID prefixes and rebuild. | Search for the old name, current name, custom label and ID prefix. |
| OBS-088 | Incoming graph labels show the source first. Tests inspect Creator and Owner from each end. | Compare Nora and Lantern with the arrows. |
| OBS-089 | Search matches and published totals are separate. A rendered unmatched query keeps the published count. | Search from home, open a recent page, then clear the search. |
| OBS-090 | The empty Connections message describes incoming links. A rendered page includes an outgoing Origin. | Compare outgoing-only, unlinked and two-way pages. |
| OBS-091 | Visible counts, an empty filter message and Show all are covered in a mounted headless graph. | Hide all types, restore visibility and hide both relations. |

## Desktop retest coverage

- **Fields & Types** — Retired kept its Person-only scope after reopening.
  With a Place value present, review named Stonebridge and blocked the save.
- **Languages** — New and existing notes survived sound changes. Both
  case presets were reusable. Cancel kept Plural checked in both column
  orders. All four forms and a new Accusative value survived reopening.
  Removing Case warned about the competing value, and removing a shared
  source identified the dependent cell. Delete stayed legible while
  scrolling at pane widths of 877 and 751 points.
- **Houses** — Founder and a custom Navigator role persisted. The dialog
  dismissed with Cancel, close and Escape. Parent, child and partner links
  worked with default grants. The Adoptive edge retained its notes, then
  disappeared from Tree and Lore on deletion. Creating Pax Stone linked
  one person on the first attempt. The [rendered retry test](../scripts/rich-text-editor-teardown.test.mjs)
  covered a forced partial failure separately.
- **Maps** — The saved GeoJSON retained four named polygons, typed properties
  and an interior ring. Locked metadata was disabled. Calibration persisted
  at 2.5 metres per unit. Duplicate submission was disabled. Both editors
  supported link history and Discard. Discarding a new link kept its Place.
  Lore named the missing Districts target and counted only the working
  Cobalt pin. Invalid coordinates blocked both link actions. The corrected
  point reopened at `(0.25, 0.6)`.
- **Find Place** — The seed-zero search distinguished 36, 77 and 1,875 km
  against an 80 km preference. The [range test](../crates/daena-physical/src/find_place.rs)
  also passed at 79 and 81 km. Invalid altitude bounds kept both input
  sections open and all 12 previous results visible until correction.

## Earlier retest scope

The Lexicon prompt dismissed and the edited gloss survived reopening.
One Return followed by Escape left the prompt visible until another Escape.
The original persistent overlay over a saved list did not recur. Recovery
checks used disposable copies, including a clean rebuild without `.daena/`
and incomplete copies with missing files or unsafe paths.

## Verification references

- [Profile rules](./lore/LORE_PROFILES.md#27-current-product), [Profile tests](../scripts/lore-profiles.test.mjs), [graph tests](../scripts/lore-graph.test.mjs), [calendar tests](../scripts/timeline-calendar.test.mjs) and [shell integration](../scripts/shell-ui.test.mjs) cover the new cases.

- [Grammar](../scripts/language-grammar.test.mjs), [Language UI](../scripts/language-plugin-source.test.mjs), [mounted map editors](../scripts/maps-atlas-layers.test.mjs), [map history](../scripts/maps-editor-commands.test.mjs) and [Find Place](../crates/daena-physical/src/find_place.rs) cover the authoring cases.
- See [pronoun forms](./language/LANGUAGE_MODULE.md#missing-forms), [House relationships](./houses/HOUSES.md#relationship-ownership), [schema review](./ui/UI_UX.md#impact-and-concurrency) and [map history](./maps/MAPS.md#commands-history-and-saving).

- [Rendered editor and dialog tests](../scripts/rich-text-editor-teardown.test.mjs), [shell routing](../scripts/tab-routing.test.mjs) and [location state](../scripts/location-store.test.mjs) cover the user interactions. Rendered tests use a DOM harness.
- [Field counts](../scripts/schema-workbench.test.mjs), [date checks](../scripts/date-field.test.mjs), [host authorization](../crates/daena-plugin-host/src/tests.rs), [lexeme transfer](../scripts/language-lexeme.test.mjs) and [Language bridge](../scripts/language-bridge.test.mjs) cover the new cases.
- [Watcher tests](../src-tauri/src/tests.rs) and [project storage tests](../crates/daena-core/src/project/tests.rs) exercise the save and recovery boundaries with disposable data.
- See [editor behavior](./ui/UI_UX.md#workspace-layout), [Timeline](./ui/UI_UX.md#timeline), [macOS Undo](./ui/TABS_DESKTOP.md#macos-writing-issue-after-pasting), [source preservation](./import/EXTERNAL_IMPORT_SYSTEM.md#editing-imported-documents) and [portable recovery](./storage/STORAGE.md#6-open-rebuild-and-explicit-import) for the current rules.
