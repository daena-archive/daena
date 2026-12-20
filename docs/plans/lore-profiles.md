# Lore Profile authoring

[Current behavior](../lore/LORE_PROFILES.md#27-current-product) and
[ADR 0006](../adr/0006-lore-profiles.md) remain authoritative. LP1, LP2 and LP4 share the value editor.
Desktop acceptance for all three remains open. LP3 can build on the
date controls, ordered field transitions and optional highlight rules.
Target LP1–LP4 for the first release. LP5 remains a proposal for author
testing before any change to shipped defaults.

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
- The Wiki summary lists values. LP3 should help authors distinguish a
  high score from a recent gain and decide whether a low number matters.

## LP1 · Create with starting values

[Creation and starting values](../lore/LORE_PROFILES.md#creating-a-profile)
cover optional Profiles on all eligible Lore types. Check that authors can
accept defaults immediately, start with text alone and tell which edits
are local to the new Profile. Test point guidance with both full and
partially allocated budgets. Keep the catalog review below separate from
changes to shipped data.

**Remaining desktop acceptance.** In a disposable Tauri project, create
a default D&D character with live modifiers, redistributed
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

Build from the same dated values as LP2. Start with a compact visual in
the Wiki and a detailed **Overview** in the editor. Selecting a field
opens its history and relevant events. Keep the text list available.

- Use horizontal bars with exact scores and scale endpoints. Group like
  scales together. Show a starting marker and an optional change since a
  chosen date. Give ordered ranks labeled steps. Show resources as separate
  quantities and traits and conditions in words.
- Keep **Strengths** and **Weaknesses** intentional. Offer author-pinned
  highlights and optional preset rules with direction and explicit bands.
  For example, on a custom 0–10 skill, 8–10 can count as a strength and
  0–3 as a weakness. A gain from 1 to 3 is still in the low band. Explain
  each label on inspection. Distinguish author notes from dated calculations.
- Without a rule, show scores neutrally. Exclude unset values, invalid
  ranges, unordered labels and calculated duplicates from automatic
  highlights. Never infer that more corruption is good, low wealth is a
  character weakness or a default score is a population average. Allow
  lower-is-better and neutral fields. Avoid forced winners for ties.
- Use a stepped history plot with dated markers for numeric fields and
  ranks. No invented intermediate scores. Provide the equivalent ordered
  text transitions. Mark history beyond the selected date only on request.

**Verify** equal Fantasy defaults yield no invented weaknesses. Check
zero versus unset, inverse scales, tied scores, an entirely qualitative
Profile and a faction with resources. Test the Mira dates in a narrow
split and with keyboard and screen reader. Labels and changes must remain
legible without color. Ship neutral summaries first if storing rules or
pins needs additional schema work.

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
presets and a canceled reset. Verify all 15 existing bundled definitions
still load and create valid Profiles. Retest OBS-069 and OBS-070.

## LP5 · Review the catalog and project defaults

### Bundled preset review

The current definitions remain unchanged. Field counts include calculated
results. The recommendations below are candidates for author testing.

| Preset | Fields | Finding and recommendation |
| --- | ---: | --- |
| Custom | 0 | Keep universal. Check whether authors understand when to choose an edited Custom over Start blank. |
| D&D Character | 51 | Six abilities start at 10 on a 1–30 scale. Keep modifiers beside their inputs in future summaries. Test ancestry changes near both bounds. |
| D&D Faction | 10 | Explain Wealth as a score and Gold as a quantity. Test whether authors need both. |
| D&D Location | 5 | Keep Danger Level neutral for highlights. Check whether Population needs a unit and a nonnegative bound. |
| Fantasy Character | 59 | Eight scores at 5 use all 40 points. Test redistribution against a zero start before changing defaults. Check whether Reputation and Renown need distinct descriptions. |
| Fantasy Faction | 10 | Overall Power averages military, political and economic scores. Show inputs so authors can see why Stability has no effect. |
| Fantasy Kingdom | 11 | Keep both faction and place suggestions. Explain which scores drive Regional Influence and Economic Output. Clarify units for Food and Territory. |
| Fantasy Place | 7 | Separate the four 0–20 ratings from Population and Garrison counts. Ask which unit authors use for Trade Volume. |
| Fantasy Artifact | 11 | Magical Potency uses Power and Resonance. Keep Durability separate and verify Charges can start empty or at zero. |
| Sci-Fi Character | 59 | Eight scores start at 5 with no pool. Test finding a skill among 36. Try grouping by specialty and making vehicle resources optional. |
| Sci-Fi Faction | 11 | Explain Power Index inputs. Test whether Fleet Size and Research Output need units. |
| Starship | 12 | Keep Cargo in tons and Crew as a count. Show why Speed and Stealth do not contribute to Combat Rating. |
| Colony / Station | 11 | Readiness uses infrastructure, life support and defenses. Clarify what Atmosphere measures before imposing percentage bounds. |
| Culture | 8 | Review zero defaults for the five bounded ratings. Leave values such as Expansionism neutral. |
| Concept | 6 | Separate Influence, Spread and Orthodoxy ratings from counts. Ask whether unknown counts should remain blank. |

All eleven non-character presets other than Custom seed their bounded
ratings at zero. Try unset ratings alongside this convention. Compare
how authors interpret an untouched entity and a genuine zero. Verify
missing inputs leave derived results unknown before changing the defaults.
Try a small **Narrative character** preset with strengths, vulnerabilities
and learned abilities for authors who prefer words. Add it only if testing
shows a gap.

### Project preferences

Distinguish **Edit preset**, **Restore shipped defaults** and **Use by
default for Person**. Propose one project preference per qualified type.
Preselect it without skipping preview or hiding alternatives. If missing,
hidden or no longer eligible, fall back to suggestions. Never override an
explicit choice. Review preference storage and portability before shipping.

**Verify** two entity types with different defaults, an overlay type,
hide, restore, deletion, reopen and checkpoint recovery. A catalog update
must preserve project edits and stable IDs. Test both untouched and edited
bundled copies before changing any seeds.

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
3. Should author highlights change with the story? Start with descriptive
   pins clearly separated from calculated strengths. Explore dated pins
   only if authors need historical interpretations.

**Later work.** Revisit [cross-character comparison](../lore/LORE_PROFILES.md#18-profile-comparison)
after compatible scales can be matched reliably. Verify different dates
and mismatched units. Keep [historical search](../lore/LORE_PROFILES.md#22-search-and-filtering)
and [import and export](../lore/LORE_PROFILES.md#25-import--export) separate.
Verify search against reconstructed values and interchange against stable
IDs and formulas. Advanced progression rules and opt-in migration of existing
Profiles require separate decisions about historical effects and conflict
handling. Never propagate a preset edit silently.
