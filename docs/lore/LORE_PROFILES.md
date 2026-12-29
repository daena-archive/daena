# Lore Profiles

A Profile tracks what a Lore entity can do, what it holds and how it
changes over time. A person can gain a skill, a faction can lose territory
and a starship can use fuel. Any enabled Lore type, including a custom
overlay type, can have one optional Profile. A portrait is a separate asset.

See [ADR 0006](../adr/0006-lore-profiles.md) for ownership and storage,
the [preset catalog](#preset-catalog) for starting points and the
[authoring plan](../plans/lore-profiles.md) for pending checks and proposals.

<a id="27-current-product"></a>

## Current product

### Creating a Profile

In **Add Profile**, select a preset or **Start blank**. Set values before
saving or accept the preset defaults immediately. The first field group
and calculated results open automatically. Expand other groups as needed.
Counts show how many fields have values. Zero, No and unset are distinct.
Type a number, step it up or down, or clear it. **Restore** returns an
edited preset field to its original value. Calculated fields list their
inputs and mark missing values. Formulas update as inputs change.
For sheets with more than 12 fields, **Search fields** opens matching
groups in the shared value editor. Filtering leaves other edits intact.

**Add field** adds an attribute, skill, ranked proficiency, text trait,
resource, yes/no condition or tag to this Profile alone. Enter ranks from
lowest to highest, separated by commas. At least one field is required.
A Profile may contain only descriptive fields and values may be left unset.
New fields can be removed before saving. No project preset is required.

The optional point budget counts numeric attributes with both bounds.
Fantasy Character begins with 40 of 40 points assigned. Lower a score to
free points or choose **Distribute from zero** if all counted fields allow
zero. **Undo redistribution** restores their previous values. Exceeding the
budget is allowed. Invalid scores and resource amounts block creation.
The setup budget applies only to starting values.

Switching starting points or closing with edits offers **Keep editing**
and **Discard**. A failed save leaves the draft available for correction.
**Create Profile** saves one independent starting state without history and
opens **Overview**. Use the section tabs to edit the saved Profile.

### Customizing fields

**Customize this Profile** changes one entity. The project preset editor
uses the same field controls and adds editable starting defaults and type
suggestions. Search by name, select a field, move it within its group,
duplicate it or undo a draft edit. Define ranks in order from lowest to
highest. Insert a formula reference by field name. A formula uses a stable ID such
as `{attribute-courage} * 2`. Renaming Courage preserves the reference.
A bare display name such as `Courage * 2` is invalid. The preview reports
the calculated result or missing inputs.
Out-of-range defaults, duplicate ranks and circular references block saving.

Hide a field to omit it from the value list and summary while keeping
its data available to formulas and History. A field used by a formula
or history cannot be removed. On an individual Profile, recorded fields
keep their bounds, units and scale. Existing formulas are locked once
history begins. Add a separate field for a new calculation.

Highlight rules are optional. For a bounded score or ordered rank, choose
which direction is favorable and two inclusive thresholds. On a 0–10
scale where higher is better, 0–3 can indicate a weakness and 8–10 a
strength. Reversing the direction swaps these labels. Rank positions start
at 1. The editor previews the rule. Unset values and fields without a rule
stay neutral. Changing a rule on this Profile affects how every date is
interpreted. The scores and history stay intact.

### Overview and progression

The Wiki shows a compact Profile at the selected date. **Overview** in the
editor shows the same scores with more detail. Bounded numeric ratings
and calculated results remain visible as **Unset** until supplied.
**Show all fields** also includes other unset fields. Hidden fields stay
out of both views. **Text list** shows
values grouped by kind, including descriptive traits and conditions.

Bars group fields with the same kind, units and scale. The endpoints give
the range, and the tick marks the starting value when known. Ordered ranks
have one segment per rank. Resource amounts retain their units and
capacities. Unbounded scores appear as numbers. In the editor, **Compare
with** shows changes since starting values or a chosen date up to the
current view. A comparison changes only the displayed differences.

**Strengths** and **Weaknesses** follow explicit [score rules](#customizing-fields).
Select a label to see its thresholds and direction. A score that rose from
1 to 3 still counts as a weakness if the low band extends through 3 and
higher is better. All matching fields qualify, including ties. Unordered
labels, derived results and resources receive no automatic classification.
Bundled presets start neutral.

For an author's interpretation, select a field in Overview and edit its
pin, or use **Customize this Profile**. Choose Strength or Weakness and
optionally add a note. **Author pins** apply to the individual Profile at
every date, independently of score rules. A pin can describe a qualitative
field. Choose **No pin** to remove the pin and note.

Select a field in either view to see dated transitions, reasons and linked
events. The editor can open the exact entry for correction. Numeric and
rank charts use one step per relevant entry, including separate entries
at the same date. Horizontal spacing represents order. A gap means the
score was unset. Calculated fields follow changes in their results.
**Show later entries** reveals later history with dashed steps and labels
while keeping the selected score and highlights unchanged. See
[Data integrity](#data-integrity) for ordering and event-date rules.

### Timeline

Choose **Starting values**, **As of** or **Latest** for Overview and
Values. History lists all dates, field transitions, reasons and sources.
Select a date to inspect its result or an event name to edit that
participant's entry. **Back to Profile** returns to the Profile.

**Record change** starts at the selected date in As of. Otherwise choose
a date or find a dated Timeline event. Edit several values and an optional
reason together. Review the same-day order, end-of-date values, affected
later entries and latest result. Saving writes one change. A second manual
edit at the same calendar date opens the existing manual entry. Each event
keeps its own entry. A new entry requires a value change. See
[Data integrity](#data-integrity) for ordering and correction rules.

Moving an event moves its effects. **Unlink** keeps the change at the
event's current date as a manual entry, preserving its order. Resolve an
existing manual entry at that date first. Removing a change or reverting
its last assignment requires confirmation.

In a [Timeline event](../ui/UI_UX.md#timeline), **Save changes** applies
to one participant. Other drafts stay open. Switching tabs, pressing Escape
or choosing **Done** offers Save, Discard and Cancel for remaining edits.
Cancel keeps scores and reasons in the dialog.

Removing a Profile deletes its history and associated event links, leaving
the events and other participants' changes intact. A replacement Profile
starts with its own history.

### Data integrity

**Edit starting values** changes the baseline until the first history
entry. After that, starting values are read-only. **Record change** requires
an explicit date or dated event. Previously generated dates remain in the
project. Selecting a view never creates or updates a record.

A dated view includes every applicable entry through the selected date.
Entries with equal effective dates apply in creation order, then by record
ID for ties. Each assignment replaces the previous value of that field.
Derived results use the inputs at the chosen point in history.

**Edit entry** starts with the values immediately after that particular
entry. A correction compares against the values just before it. For
example, a manual change sets Agility to 4, training sets it to 9 and a
feast sets it to 10 on the same date. Editing training shows 9. Changing
it to 8 makes the feast read 8 → 10. The end-of-date score remains 10.
A reason-only edit retains explicit assignments even when an earlier
correction has made the before and after scores equal.

Invalid dates, scores outside their bounds, resources over capacity and
invalid formulas block saving. Correct the highlighted problem in the
draft. Unreadable records, incompatible assignments and links to missing,
deleted or undated events are listed separately and excluded from calculated
values. Saving checks for changed revisions and moved events. A conflict
keeps the draft open so the author can compare saved values before
discarding and reopening. Profile, preset and change records each have
a 64 KiB limit.

## Presets

Choose a starting template by searching names, descriptions, genres or
entity types. **Suggested** includes exact type matches and universal
presets. **All presets** groups the remaining choices by genre. Each
choice shows intended types, field count and any point pool. **Start
blank** is always available, even if Custom is hidden or has been edited.

Open **Presets** during creation or **Manage presets** on a saved Profile.
**New preset** and **Duplicate** open unsaved drafts. **Save as copy**
switches an edit to a separate draft. **Use this preset** returns to setup.
Switching presets asks before replacing an edited starting draft. A preset
edit affects future copies only. **Reset** shows the differences and asks
before restoring the shipped definition and visibility. Only user presets
can be deleted.

### Project defaults

Choose a suggestion in **Project default** during setup or in **Manage
presets**. The manager also lets you switch between enabled types.

| Action | What changes |
| --- | --- |
| **Use by default for Person** | Future Person setups in this project open with the chosen template. Other types and open drafts keep their choices. |
| **Clear default** | Future setups for this type use automatic suggestions. The templates stay in the library. |
| **Use this preset** | Replace only the open setup draft. Daena asks before discarding edits. |
| **Create Profile** | Save an independent Profile for this entity. The project preference stays unchanged. |

**Automatic suggestions.** A fresh setup uses the saved default if it is
visible and suggested for the enabled type. Universal presets qualify.
Otherwise, setup preselects the sole exact type match. When several
presets match, choose a starting point. For example, the bundled catalog
offers four character templates for Person and one exact match for Culture.
Without an exact match, setup selects visible Custom, offers any remaining
universal choices, or starts blank if none are available. Presets under
**All presets** always require an explicit choice. Refreshing the library
preserves an open choice, including **Start blank**, and typed values.

**When a preset changes.** Preferences follow IDs through renames and
resets. A duplicate has its own ID. Hiding a preset, restricting it to
other types or disabling the type suspends the preference. Removing all
type restrictions makes a preset universal. When the original becomes
eligible again, its preference resumes unless replaced or cleared.
A missing or ineligible preset triggers a notice and automatic suggestions.
You can replace or clear the preference even after deletion. A new preset
with the same name never inherits it.

**Saving a preference.** If another editor saves first, review the
reloaded defaults and retry. Unreadable preferences leave manual setup
available and are never silently overwritten. Before sharing a project
with an older client, check [checkpoint compatibility](../storage/STORAGE.md#2-portable-project-format).
Clearing every default leaves a preferences record in the project.

### User-defined presets

**Save as Preset** opens a draft containing the field definitions, visibility,
highlight rules, formulas, point pool and starting defaults. The author's
personal scores, overrides, pins, notes, reasons, dated changes and event
links stay with the entity. For example, raising Agility from the Fantasy default of 5 to 7
at creation and later to 9 still produces a preset default of 5.

New Profiles retain a copy of each supplied default even if the source is
later edited or deleted. For older Profiles without a saved default, a
matching field in the current source preset supplies it when the value type
matches. Otherwise numeric fields with a minimum use that minimum and other
values start unset. Review the defaults before saving. A default outside
the current scale needs an explicit correction.

### Preset compatibility

The picker starts from a copy of the stored project template. Preset
updates leave existing Profiles intact.
The manager groups all presets by genre, including hidden ones.
D&D, Fantasy, and Sci-Fi come first, then other genre labels, then presets
with no genre. That last group has no invented genre name. Each row shows an
entity-type badge, or Universal when the preset declares no types. The manager
edits name, description, icon (`custom`, `dnd`, `fantasy`, or `scifi`), genre,
entity types, and components. An unknown stored icon displays as `custom`
until a known icon is saved. A blank start leaves `presetOrigin` unset.
`presetOrigin` stores the preset record ID. Legacy `"custom"`, `"dnd"`,
`"fantasy"`, and `"scifi"` values are accepted on read and rewritten to the
Character and Custom record IDs.

**Bundled presets** ship with Daena and are seeded as `profile-preset`
records. When the library opens, missing definitions are added and copies
that exactly match a known earlier shipped definition can be upgraded in
place. This includes the original D&D, Fantasy and Sci-Fi names. Visibility
survives an upgrade. A renamed field, changed default, unknown property or
explicit customization protects the project copy. **Reset** is the way to
replace a divergent bundled copy with the current definition.

Hide a bundled preset to remove it from the picker while keeping it in
the library. Deleting a user preset requires confirmation and leaves
existing Profiles intact.

## Preset catalog

Each project has its own library of bundled and user presets. The picker
copies the project's stored template. The [bundled catalog](../../src/lib/lore/profilePresetSeed.ts)
supplies new templates and the values used by **Reset**.

Presets and [project defaults](#project-defaults) belong to the project.
Deleting an entity removes its Profile and history while leaving the
library and preferences intact. The [portable project format](../storage/STORAGE.md#2-portable-project-format)
defines ownership, checkpoint compatibility and how portrait assets
differ from Profile records.

Bundled presets have stable record IDs.

| Preset | Record ID |
| --- | --- |
| Custom | `ef2bce76-ca39-59f5-ab9d-28a0b665eb15` |
| D&D Character | `9771b70b-04c4-506e-949b-b26ea5b61235` |
| Fantasy Character | `1b2c999f-65b5-57b6-9d02-6ce2c40cc977` |
| Sci-Fi Character | `d9ff8d59-1cd3-52ae-8adb-5700fbff6ba1` |
| Narrative Character | `cb6365dc-8e1a-42e5-9998-cc3e0053caaf` |
| D&D Faction | `e4baa36f-9591-5eb3-aa6c-96728fe77e61` |
| D&D Location | `f7f1d532-b04f-5ef6-b440-eb4e21ab6283` |
| Fantasy Faction | `b324c23c-aba7-5734-9a21-84894ffa93c5` |
| Fantasy Kingdom | `c1b642b3-f218-53e7-a8c5-db41c327ec51` |
| Fantasy Place | `a8d73270-c9a6-5e5a-8ed7-3bd22704b725` |
| Fantasy Artifact | `e9757343-bf50-5326-ae6f-915cd6894ab6` |
| Sci-Fi Faction | `25dae462-323c-5e93-8322-d7d42d2a9733` |
| Starship | `6f753e3f-342c-583d-88dc-9cdc55cb42ef` |
| Colony / Station | `3aa17fe2-dd28-50ba-b54a-2e7da9c4a65d` |
| Culture | `6fefd437-d376-5772-a5c4-7ebf00da0a69` |
| Concept | `26bf13cb-1970-5bfc-a728-69cabc9b47f0` |

Custom is the only universal bundled preset. It has no fields until
the author adds one. Any visible template can be used for any eligible
Lore entity. The suggested types below determine automatic selection
and eligibility as a project default. Users can give a preset their own
genre or leave it ungrouped.

The D&D abilities start at 10. Fantasy and Sci-Fi character attributes
start at 5. Other bundled numeric inputs start unset. A zero is an
explicit rating. For example, entering Military Power 90 for a Fantasy
Faction leaves Overall Power unset until Political Influence and Economic
Power are supplied. Entering zero for both gives 30. Existing Profiles
retain their original ratings, including zeroes.

### Character templates

All four are suggested for Person. Skills are unbounded numeric scores.
Proficiency ranks are ordered. The tables below summarize the bundled
definitions before project edits.

| Template | Scores and traits | Additional fields |
| --- | --- | --- |
| D&D Character | Strength, Dexterity, Constitution, Intelligence, Wisdom and Charisma, each 1–30. Each modifier is `floor((Score - 10) / 2)`. | Skills, proficiencies, Level, Experience, Class, Subclass, Species, Background, Alignment, Inspiration, Hit Points, Armor Class, Initiative, Speed, Proficiency Bonus, Passive Perception and Spellcasting Ability. |
| Fantasy Character | Strength, Agility, Endurance, Intelligence, Willpower, Perception, Presence and Magic, each 0–20. Advisory pool of 40. | Skills, proficiencies, Wealth, Reputation, Influence, Mana, Renown and Political Power. |
| Sci-Fi Character | Strength, Agility, Endurance, Intelligence, Awareness, Willpower, Presence and Technical Aptitude, each 0–20. No point pool. | Skills, proficiencies, Credits, Reputation, Influence, Energy, Ammunition, Fuel and Data. |
| Narrative Character | Strength, Vulnerability and Learned ability start as unset text traits. | No point pool or automatic highlights. The name Strength does not pin the trait. |

D&D ranks run from Untrained through Proficient and Expert to Master.
Fantasy and Sci-Fi use Untrained, Novice, Competent, Skilled, Expert,
Master and Legendary.

For D&D Character, **Ancestry** adjusts abilities and Speed in setup, starting corrections
and dated edits. Choosing **Custom** restores prior numbers, unset values
and custom Species text, even after a save. A score clipped at 30 returns
to its precise starting value. An intervening manual change to an adjusted
field takes priority. The Species value carries the original and applied
numbers through history. Older selections without that information retain
their numeric values on clearing. Duplicates with the original Species,
Speed and six ability IDs retain the picker.

### Other templates

Each calculated result in this table is the arithmetic mean of the listed
inputs. The scale applies to ratings only. Counts and resources keep their
own units and limits.

| Template | Suggested type | Ratings | Other fields | Calculated results and inputs |
| --- | --- | --- | --- | --- |
| D&D Faction | Faction | 0–20 · Influence, Military Strength, Wealth, Secrecy, Reach | Gold, Members, Strongholds, Allies, Specialization | — |
| D&D Location | Place | 0–20 · Danger Level, Accessibility, Magical Saturation | Treasure in gold, Population | — |
| Fantasy Faction | Faction | 0–100 · Military Power, Political Influence, Economic Power, Intelligence, Stability | Treasury, Population, Territory, Armies | Overall Power uses Military Power, Political Influence and Economic Power. |
| Fantasy Kingdom | Faction or Place | 0–100 · Stability, Technology, Infrastructure, Military Power, Administrative Capacity | Population, Treasury in gold, Food, Territory | Regional Influence uses Military Power and Stability. Economic Output uses Infrastructure and Technology. |
| Fantasy Place | Place | 0–20 · Strategic Value, Defensibility, Prosperity, Magical Resonance | Population, Trade Volume, Garrison | — |
| Fantasy Artifact | Artifact | 0–20 · Power, Durability, Resonance | Binding, Manipulation, Protection, Destruction, Divination, Communication, Charges | Magical Potency uses Power and Resonance. |
| Sci-Fi Faction | Faction | 0–100 · Military Strength, Technological Advancement, Economic Power, Intelligence Network, Diplomatic Influence | Credits, Fleet Size, Population, Territory, Research Output | Power Index uses Military Strength, Technological Advancement and Economic Power. |
| Starship | Artifact | 0–20 · Speed, Maneuverability, Hull Strength, Sensor Capability, Firepower, Stealth | Fuel, Ammunition, Crew, Cargo in tons, Shield Strength | Combat Rating uses Firepower, Hull Strength and Maneuverability. |
| Colony / Station | Place | 0–100 · Infrastructure, Life Support, Defenses, Research Capacity, Trade Hub | Population, Power Supply in MW, Food, Water, Atmosphere in % | Readiness uses Infrastructure, Life Support and Defenses. |
| Culture | Culture | 0–100 · Technological Level, Military Tradition, Artistic Achievement, Religious Devotion, Expansionism | Population, Territory, Sacred Sites | — |
| Concept | Concept | 0–100 · Influence, Spread, Orthodoxy | Adherents, Institutions, Texts | — |
