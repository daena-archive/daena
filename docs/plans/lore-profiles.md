# Lore Profile authoring

[Current behavior](../lore/LORE_PROFILES.md#27-current-product) and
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

- Check [dated editing](../lore/LORE_PROFILES.md#24-data-integrity) against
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
save. Reproduce the [reported picker timing case](../ADDRESSED_ISSUES.md)
by selecting a custom preset immediately on open. A late load must never
replace the explicit selection or typed values.

## LP2 · Read and change a Profile through time

Check the [Timeline flow](../lore/LORE_PROFILES.md#timeline) using LP1's
value controls. Verify **Starting values**, **As of** and
**Latest** above Overview, Values and History. Changing the viewing date
only reads. Always display the active calendar and date when applicable.

| Intent | Author action | Result |
| --- | --- | --- |
| Fix setup before history | Edit starting values | Save the baseline, with no dated row. |
| Show growth or loss | Record change | Choose a date or dated event, edit multiple fields, review before → after, add an optional reason and save once. |
| Fix a recorded mistake | Edit the history entry | Show the original date, source and affected fields. Update only that entry. |
| Inspect a past chapter | Select a date or history entry | Reconstruct the values and derived results. Offer a clear return to Latest. |

Preselect an explicit viewing date, or use the event's date. From Latest,
require a date or event. **Retire automatic year advancement** for new
edits. Preserve every existing row, including previously generated years.
Keep starting values read-only after history begins pending the correction
decision below. No silent switch between an initial correction and growth.

Use one draft per change across groups. Show **Save 2 changes** with the
date and field diffs. A second manual change on the same date opens the
existing manual entry. Keep event entries separate. For collisions on the
same field, show the order and final effective value before saving. Compute
edits against the state just before the target row, preserving unrelated
same-day patches and later results. Offer a reason-only edit on an existing
entry. Prevent empty new entries. Explicitly confirm removal of the final
patch. Preview downstream effects of backdating, removal and unlinking.

Show date, field transitions, reason and event link in History. An event
change uses the Timeline participant editor with a return path to the
same Profile. Moving an event moves its effects. Identify unresolved
events and invalid rows and keep them out of calculated values. Preserve
independent participant saves and the existing Save, Discard and Cancel
guard across Escape, navigation, date changes and closing. On a conflicting
revision, preserve the draft and show which saved values changed.

**Desktop acceptance.** Verify the Mira example, two steppers plus a typed edit in a single
save, two events and a manual entry on one date, invalid days, custom
calendars, rapid date changes during saves, event moves, unlinking and
deletion. Check reason-only edits, conflicting tabs and Cancel after Escape.
Recheck [OBS-064 through OBS-068](../ADDRESSED_ISSUES.md), including
removing and recreating one participant's Profile.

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
[reusable defaults](../lore/LORE_PROFILES.md#14-user-defined-presets).
Verify **Customize this Profile** alongside
**Manage presets**. Show the target and scope in the title and save action.
Make the library reachable without first creating a Profile. Opening it
from setup preserves the in-progress draft.

| Action | Scope and safeguards |
| --- | --- |
| Customize this Profile | Add, rename, reorder or hide fields locally. Preserve IDs on rename. Show dependent formulas and history before removal. Block incompatible changes to referenced fields and offer hiding instead. |
| New preset or Duplicate | Open an unsaved draft from blank or a copy. Name, choose suggested types or universal, set genre and preview before saving. Offer **Use this preset** on return. |
| Save as Preset | Copy structure and starting defaults. Review defaults explicitly if the origin changed or disappeared. Exclude personal progress, history, event links and reasons. |
| Edit project preset | Preview the effect on future Profiles. Offer **Save as copy**. Existing Profiles retain all of their values, structure and rules. |
| Restore bundled preset | Show differences from shipped defaults and confirm. Restore visibility. Bundled presets may be hidden. Only user presets may be deleted, with confirmation. |

Use a searchable grouped field list, a focused editor for one field and
a live sample Profile. Stack them at narrow widths. Support keyboard
reordering, duplication and undo within a draft. Reveal relevant settings
by kind. Edit ordered ranks as rows, defaults using the real value control,
and point pools beside the calculated total. Let authors set optional
strength and weakness bands with examples at each boundary. Flag overlapping
bands and out-of-range thresholds. Insert formula references by
field name while retaining stable IDs. Show sample results, missing inputs,
cycles and incompatible defaults at the affected fields. Never silently
clamp an authored default during a scale change.

**Desktop acceptance.** Duplicate Fantasy Character, rename Magic, add Dreamwalking,
edit a rank scale, create a formula by name and change the budget. Create
two characters across a preset edit and restore. Only future copies should
reflect each revision. Check invalid formulas, missing origins, hidden
presets and a canceled reset. Verify all 16 bundled definitions
load and create valid Profiles after adding a field to empty Custom. Retest OBS-069 and OBS-070.

## LP5 · Review the catalog and project defaults

**Desktop acceptance remains open.** In a disposable Tauri project,
verify the [catalog](../lore/LORE_PROFILES.md#81-preset-architecture)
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
  copies against the [upgrade policy](../lore/LORE_PROFILES.md#82-bundled-and-user-presets).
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

**Later work.** Revisit [cross-character comparison](../lore/LORE_PROFILES.md#18-profile-comparison)
after compatible scales can be matched reliably. Verify different dates
and mismatched units. Keep [historical search](../lore/LORE_PROFILES.md#22-search-and-filtering)
and [import and export](../lore/LORE_PROFILES.md#25-import--export) separate.
Verify search against reconstructed values and interchange against stable
IDs and formulas. Advanced progression rules and opt-in migration of existing
Profiles require separate decisions about historical effects and conflict
handling. Never propagate a preset edit silently.
