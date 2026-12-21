# QA handoff for observed issues

Use the [QA backlog](./OBSERVED_ISSUES.md) for reproduction steps and
the [reserved numbers](./OBSERVED_ISSUES.md#reserved-issue-numbers) for
reports that passed desktop retesting. The latest packaged pass used the packaged
macOS debug build at `e5405ad6` with rebuilt Lore and Timeline bundles on
20 December 2026.

## Remaining desktop checks

| ID | Change and regression coverage | Desktop retest |
| --- | --- | --- |
| OBS-003 | Watcher retries and a delayed comparison distinguish transient missing files from external edits in tests. The earlier packaged run passed the rename, archive and House cases. | Check development reloads separately. If a warning recurs, compare the watcher events, review snapshot and on-disk generation before applying recovery. |
| OBS-004 | The macOS Edit menu routes Undo and Redo to the focused editor. A rendered test sends the menu event to one of two editors and checks both histories. | Menu, toolbar and simulated shortcuts passed. Repeat the paste with physical ⌘Z and ⇧⌘Z in standalone and split Writing and Lore. Verify only the focused editor changes. |

## Ready for desktop retest

Rebuild the Writing and Timeline bundles before retesting. The
[macOS WebKit checks](../scripts/split-layout/checks.js) run with
`rtk deno task test:split-layout:macos`. They use real Svelte components,
a one-person Tree with fixed layout coordinates, simulated desktop commands
and the Chronology chart. They check individual group widths of 480, 610
and 740 px in a 1440 px window, then a 480 px Chronology webview.
The packaged app still needs a pass with real projects and native child views.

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
| OBS-100 | Reproduced repeated second labels with Landfall. Selection keeps zoom. Fit restores a week for one date or six hours for one timed point. WebKit compares ticks before and after selection and after three zoom-outs and Fit. | Check both dates at 480 and 522 px, switch tabs and return. Verify ranges and multi-event views still fit together. |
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
