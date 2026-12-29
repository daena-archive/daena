# Lore Profile authoring

[Current behavior](../lore/LORE_PROFILES.md#current-product) and
[ADR 0006](../adr/0006-lore-profiles.md) remain authoritative. Desktop
acceptance for LP1–LP5 remains open. The shared editor and Wiki use the
same dated values for [Overview and progression](../lore/LORE_PROFILES.md#overview-and-progression).
[LP5](#lp5--review-the-catalog-and-project-defaults) covers the catalog,
upgrade checks and per-type project preferences. Prioritize the desktop
checks below before expanding the catalog again.

## A character across three scenes

Mira starts with Agility 7 and Presence 3. In 1158 she finishes an
apprenticeship. The author records Agility 9 and Presence 5 together and
links the event. Later, while writing an earlier chapter, the author adds
an injury that sets Agility to 4 in 1156.

| View | Agility | Presence | What the author sees |
| --- | ---: | ---: | --- |
| Starting values | 7 | 3 | The values chosen for Mira at creation |
| 1156 | 4 | 3 | Injury · Agility 7 → 4 |
| 1158 | 9 | 5 | Apprenticeship · Agility 4 → 9 and Presence 3 → 5 |
| Latest | 9 | 5 | The same result until a later change applies |

This is the end-to-end acceptance example. Backdating changes the *before*
value of the apprenticeship. Its authored result stays 9. All four views
must agree wherever the editor, Wiki and Timeline show the same date after
reopening the project.

## Priorities for acceptance

- Check [dated editing](../lore/LORE_PROFILES.md#data-integrity) against
  the old failure modes. Separate edits after 1158 must never create
  1159 and 1160 automatically. Verify actual transitions on each row.
- Check that [field customization](../lore/LORE_PROFILES.md#customizing-fields)
  works without memorizing IDs or entering comma-separated preset ranks.
- Check that authors can distinguish a high score from a recent gain
  and explain why a low number receives a label or stays neutral.

## LP1 · Create with starting values

[Creation and starting values](../lore/LORE_PROFILES.md#creating-a-profile)
cover optional Profiles on all eligible Lore types. Check that authors can
accept defaults immediately, start with text alone and tell which edits
are local to the new Profile. Test point guidance with both full and
partially allocated budgets.

**Remaining desktop acceptance.** In a disposable Tauri project, create
a D&D character using the suggested scores with live modifiers, redistributed
Fantasy values, a blank Profile with a rank and a trait, and a custom Lore
type with no matching preset. Reopen each. Check cancellation and a failed
save. Reproduce the picker timing case
by selecting a custom preset immediately on open and again after the list settles. A late load must never
replace the explicit selection or typed values.

## LP2 · Read and change a Profile through time

Check the [Timeline flow](../lore/LORE_PROFILES.md#timeline) using LP1's
value controls. Verify **Starting values**, **As of** and
**Latest** above Overview, Values and History. Changing the viewing date
only reads. Always display the active calendar and date when applicable.

- From Latest, require a date or event. Check that an explicit viewing
  date or event preselects the right day, no year advances automatically
  and existing generated years survive. Starting values should lock
  after history begins pending the correction decision below.
- Review a draft across groups. Verify **Save 2 changes**, date and field
  differences. Reopen the same manual entry for a second change that day.
  Check separate event rows, collision order and final values. Compare
  each edit with the state immediately before that row. Preserve unrelated
  same-day patches and later results.
- Test reason-only edits, empty new entries and confirmation before
  removing the last patch. Check downstream previews for backdating,
  removal and unlinking. Verify history transitions, reasons, event links
  and a return path from the Timeline participant editor.
- Move an event and check its effects move too. Exclude unresolved events
  and invalid rows from calculations. Check independent participant saves
  and Save, Discard and Cancel on Escape, navigation, date changes and
  close. A conflicting revision must preserve the draft and identify
  changed saved values.

**Desktop acceptance.** Verify the Mira example, two steppers plus a typed edit in a single
save, two events and a manual entry on one date, invalid days, custom
calendars, rapid date changes during saves, event moves, unlinking and
deletion. Check reason-only edits, conflicting tabs and Cancel after Escape.
Repeat the timing and participant regressions.

- **OBS-064** Alternate years quickly, including 1158 and 1157. Keep the
  selected year visible during entry. Changing only a reason must never
  create a new history row.
- **OBS-065** Tab out of Reason and press Escape on new and edited scores
  in preset and custom Profiles. Cancel retains both fields. Reopen after
  Save and Discard and check both scores and reasons.
- **OBS-066** Save two participants in either order. Only the saved row
  should refresh. Reopen and compare both.
- **OBS-067** Remove and recreate one participant’s Profile. Verify both
  events survive, only that participant's history and links disappear,
  and the other participant's scores stay intact.
- **OBS-068** Reject out-of-range scores at both limits. The field must
  explain the error and revert. Step once and reopen a valid score.

## LP3 · Show strengths, weaknesses and development

Use the [overview and progression contract](../lore/LORE_PROFILES.md#overview-and-progression)
to check that the compact Wiki and detailed editor agree with LP2's dates
and LP4's rules. Preserve a neutral summary for older Profiles without pins
or rules.

**Desktop acceptance.** Repeat the Mira example at full width and 480 px.
Check the starting marker, exact scores, scale endpoints and the difference
between a gain of 2 from starting values and 5 from the injury. Confirm
that selecting a field opens its ordered steps, transitions and events.
Verify that later changes remain hidden until requested. Check a missing
score between two known dates and two events on one day. Compare the graph
with the text list using only the keyboard, then a screen reader. Verify
that color alone carries no meaning and that long charts scroll.

Ask authors to explain a rise from 1 to 3 within a 0–3 weakness band and
an inverse scale. Check zero versus unset, tied scores, equal Fantasy
defaults, invalid ranges, unordered labels and calculated duplicates.
Corruption and wealth must stay neutral without explicit interpretation.
Check labeled rank steps, a faction with resources and a Profile consisting
only of descriptive traits and conditions. Verify pin and note persistence
after reopening, their separation from calculated labels at earlier dates
and their exclusion from **Save as Preset**.

## LP4 · Edit the Profile or the project preset

Check [field customization](../lore/LORE_PROFILES.md#customizing-fields) and
[reusable defaults](../lore/LORE_PROFILES.md#user-defined-presets).
Verify **Customize this Profile** alongside
**Manage presets**. Show the target and scope in the title and save action.
Make the library reachable without first creating a Profile. Opening it
from setup preserves the in-progress draft.

Compare a local edit, a new preset, a duplicate, **Save as Preset**,
**Save as copy** and a bundled reset. Verify the scope, confirmation
and fallback defaults against the [preset rules](../lore/LORE_PROFILES.md#presets).
Check that removing a referenced field explains the dependency and
offers hiding it instead.

Check the grouped list, field editor and sample at narrow widths.
Test keyboard reordering, duplication and draft undo. Edit ordered
ranks as rows, defaults with the value control and pools beside totals.
Check band boundaries, overlaps and out-of-range thresholds. Enter
formula references by name and verify stable IDs, missing inputs,
cycles, sample results and incompatible defaults. A scale change must
never silently clamp an authored default.

**Desktop acceptance.** Duplicate Fantasy Character, rename Magic, add Dreamwalking,
edit a rank scale, create a formula by name and change the budget. Create
two characters across a preset edit and restore. Only future copies should
reflect each revision. Check invalid formulas, missing origins, hidden
presets and a canceled reset. Verify all 16 bundled definitions
load and create valid Profiles after adding a field to empty Custom. For OBS-069, reject `Courage * 2`, explain the field ID
syntax and accept `{attribute-courage} * 2`. Switch presets after a failure.
For OBS-070, require a first attribute in Custom and check both single-field
and multi-field creation.

## LP5 · Review the catalog and project defaults

**Desktop acceptance remains open.** In a disposable Tauri project,
verify the [catalog](../lore/LORE_PROFILES.md#preset-catalog)
and [project preferences](#project-preferences) at full width and 480 px.
Check that authors can predict which setup, type and project each action
will affect. Run the regression cases before considering further changes
to the templates.

### Regression checks

- **Ancestry.** Enter Strength 30 and Speed 45. Select Mountain Dwarf,
  then Custom. Expect 30 and 45. Repeat with Strength unset, 1, 28 and 29.
  Switch ancestry, edit a score by hand, save and reopen. Check the manual
  value survives in setup, starting corrections and dated changes.
- **Large libraries.** Exercise 99, 100, 101 and 200+ rows, including 101
  alphabetically earlier user presets. Place a hidden bundled preset and
  the preferred preset beyond the first 100 rows. Reopen the library.
  Expect no duplicate records, unchanged visibility and the right default.
- **Catalog upgrades.** Verify unchanged, hidden, customized and divergent
  copies against the [upgrade policy](../lore/LORE_PROFILES.md#preset-compatibility).
  Rename Strength to Might on unmarked legacy D&D, Fantasy and Sci-Fi
  copies. Confirm each edit survives alongside unchanged IDs and history.
- **Suggestions.** Hide Custom on an unmatched overlay. Check that Colony /
  Station requires explicit selection. A universal preset named AAA Rules
  must never displace a sole exact match without a saved preference.

### Bundled preset review

Verify all 16 shipped templates and 274 fields. Add a field to empty
Custom and accept the other 15 as supplied. Ratings count bounded numeric
inputs. Calculated fields count only toward the field total. Use the last
column for author testing before changing units, scales or grouping.

| Preset | Fields | Ratings × default | Recommendation for author testing |
| --- | ---: | ---: | --- |
| Custom | 0 | — | Keep universal. Distinguish the editable project template from **Start blank**, especially when both are empty. |
| D&D Character | 51 | 6 × 10 | Retain the 1–30 scale. Pair modifiers with abilities. Check ancestry in a duplicate and ask whether authors expect the picker when ability IDs survive renames. |
| Narrative Character | 3 | — | Test the three text traits against a blank start. Check whether authors distinguish trait names from pinned highlights. |
| D&D Faction | 10 | 5 × unset | Explain Wealth as a rating and Gold as a quantity. Check whether both are useful. |
| D&D Location | 5 | 3 × unset | Keep Danger Level neutral. Ask whether Population needs a unit and a nonnegative bound. |
| Fantasy Character | 59 | 8 × 5 | Keep the advisory 40-point pool and the reversible zero start. Compare redistribution with starting at zero and all 40 points available. Distinguish Reputation from Renown before considering a merge. |
| Fantasy Faction | 10 | 5 × unset | Show the military, political and economic inputs to Overall Power. Stability and Intelligence have no effect. |
| Fantasy Kingdom | 11 | 5 × unset | Retain both faction and place suggestions. Show Military Power and Stability for Regional Influence, Infrastructure and Technology for Economic Output. Ask about Food and Territory units. |
| Fantasy Place | 7 | 4 × unset | Preserve the distinction between 0–20 ratings and Population and Garrison counts. Check the Trade Volume unit. |
| Fantasy Artifact | 11 | 3 × unset | Explain that Power and Resonance determine Magical Potency. Durability stands alone. Keep unset Charges distinct from zero. |
| Sci-Fi Character | 59 | 8 × 5 | Keep the unbudgeted start. Test finding Field Medicine among 36 skills and whether vehicle resources should be optional. |
| Sci-Fi Faction | 11 | 5 × unset | Show Military Strength, Technological Advancement and Economic Power beside Power Index. Check Fleet Size and Research Output units. |
| Starship | 12 | 6 × unset | Keep Cargo in tons. Test Crew as a count. Combat Rating uses Firepower, Hull Strength and Maneuverability, excluding Speed, Stealth and Sensor Capability. |
| Colony / Station | 11 | 5 × unset | Show Infrastructure, Life Support and Defenses beside Readiness. Clarify what Atmosphere measures before enforcing percentage bounds. |
| Culture | 8 | 5 × unset | Compare unknown ratings with zero. Keep Expansionism neutral. |
| Concept | 6 | 3 × unset | Separate Influence, Spread and Orthodoxy from counts. Verify that unknown counts stay unset. |

**Zero and unknown.** The eleven non-character templates leave 49
ratings and seven calculated results unset. Ask authors to distinguish
unknown from intentional zero in Overview. Have them enter Military Power
90 for Fantasy Faction, name both missing inputs and predict the result
once both are zero. Expect 30. Clear each required input across all 13
bundled formulas and check that the corresponding result becomes unset.
Verify existing Profiles retain zeroes and authored project defaults.

**Highlights.** Verify that [rules and pins](../lore/LORE_PROFILES.md#overview-and-progression)
remain opt-in. A bottom-quarter cutoff would label all eight starting
scores of 5/20 in both Fantasy and Sci-Fi as weaknesses. Ask authors to
try their own thresholds and confirm that danger, wealth and expansionism
remain neutral unless explicitly interpreted.

**Long lists.** All 98 bundled skills are unbounded. They support numeric
progression, while bars and thresholds require bounds. At 480 px, find
Summoning and Field Medicine using **Search fields**, then clear
the filter and verify edits in other groups. Consider specialty groups
only if authors still struggle. Avoid imposing a single range.

### Project preferences

1. Set Fantasy Character for Person, Starship for Artifact and a user
   preset for an overlay type. Check the [selection order](../lore/LORE_PROFILES.md#project-defaults)
   after reopening and switching projects. Confirm that preview and
   alternatives remain available before creation.
2. Edit a draft, change a default and refresh the library. Keep the
   draft intact. Try **Use this preset** and cancel the discard prompt.
   Repeat with **Start blank**. Verify **Clear default** affects only
   future setups for the selected type.
3. Rename, duplicate, hide, show and reset the preferred template.
   Disable and re-enable the overlay. Verify that the original ID still
   wins when eligible. Delete a user preset, recreate its name and check
   the stale reference notice. Replace or clear the saved choice.
4. Save competing changes from two editors. The second editor must see
   the current preferences before retrying. Check the 64 KiB limit and
   [checkpoint recovery](../storage/STORAGE.md#2-portable-project-format),
   including an older manifest and a cleared map. Existing Profiles,
   history and edited templates must survive every preference change.

## Delivery checks and decisions

Keep the [storage contract](../storage/STORAGE.md), one Profile per eligible
owner, independent project presets and separate history records. Calculate
summaries and formulas on read. New persisted settings need compatible
defaults for old projects, record size checks and preservation on round
trip. For storage changes verify canonical rebuild after deleting only the
disposable project's `.daena/`, including missing references and malformed
external edits. Update the product spec when a phase ships.

Start with [Profile tests](../../scripts/lore-profiles.test.mjs), focused
rendered editor checks, type checks and build. Retest in Tauri at full
width and 480 px, including keyboard-only use. Ask authors to create Mira,
record the apprenticeship, backdate the injury and customize a preset for
the next character without coaching. Check whether they can predict the
affected date and scope before each save. Treat wrong-year writes, lost
drafts and accidental edits to other characters as release blockers.

**Decisions for review**

1. Should authors be able to correct starting values after history exists?
   A correction could affect every earlier chapter. Defer until a preview
   can show affected dates and the history policy is agreed.
2. Should a project enforce a starting budget? Keep it advisory initially.
   Test hard limits separately with rule-driven authors.
3. Should author highlights change with the story? Pins currently apply
   at every date. Explore dated pins only if authors need historical
   interpretations.

## Deferred features

- **Cross-character comparison.** Define how to match fields, scales and
  units first. Compare two entities at the same date and at different
  dates. Flag mismatched units and missing scores.
- **Historical search.** Once comparison rules are stable, test numeric
  ranges, ordered ranks and trait text against reconstructed values. A
  search for factions with Military Power above 80 in 500 AE must ignore
  changes from 501 AE.
- **Interchange.** Define how to resolve missing events and ID conflicts.
  Round-trip an individual Profile without the original preset. Preserve
  origin, customizations, values, history, Timeline links, formulas,
  scales, traits and resources.
- **Progression and event rules.** Agree on limits, increments, permitted
  gains or losses and allowed event effects before offering automatic
  calculations. Test multiple participants, conditions and resources
  against backdated entries. Keep the cause author-controlled.
- **Formula extensions.** Check the supported operations before expanding
  them. For any new aggregates, rounding or conditions, specify missing
  inputs and cycle handling and test old formulas unchanged.
- **Preset migration.** Require explicit selection and a preview of
  historical effects before applying a template revision to existing
  Profiles. Test local customizations and concurrent changes. A preset
  edit on its own must never migrate existing Profiles.
