# Lore Profiles

See [Current product](#27-current-product) for the features available today,
[Presets](#8-presets) and [User-defined presets](#14-user-defined-presets)
for template behavior, and [ADR 0006](../adr/0006-lore-profiles.md) for the
architectural decisions. The [Profile authoring plan](../plans/lore-profiles.md)
tracks desktop acceptance, author testing and deferred work.

## 1. Overview

**Profiles** are an optional structured capability of the **Lore** module that allows any Lore entity to have measurable attributes, skills, traits, proficiencies, resources, and other characteristics.

Profiles are designed for RPG-like character sheets, but are **not tied to characters or RPG rules**. Any entity can have a Profile:

- Person
- Creature
- Faction
- Organization
- Kingdom
- Culture
- Settlement
- Artifact
- Building
- Ship
- Weapon
- Deity
- Concept
- Custom entity types

Profiles use a generic schema and can be configured through presets or completely customized by the user.

The [bundled catalog](#81-preset-architecture) groups templates by D&D,
Fantasy and Sci-Fi. Custom, Narrative Character, Culture and Concept have
no genre. Custom is universal. Each other template suggests one or more
Lore types. Authors can [choose a project default](#project-defaults)
for each enabled type.

Profiles integrate directly with **Timeline**, allowing values to change throughout history and allowing users to inspect an entity's Profile at a specific point in time.

---

# 2. Goals

Profiles should:

- Provide an RPG-style structured representation of Lore entities.
- Allow users to allocate points to predefined or custom characteristics.
- Support both numeric and qualitative progression.
- Work with every entity type rather than only People.
- Provide useful presets without locking users into a particular ruleset.
- Allow presets to be modified after creation.
- Integrate with Timeline to represent historical development.
- Preserve historical values rather than overwriting previous states.
- Support derived values calculated from other Profile values.
- Allow users to define their own categories, scales, formulas, and progression rules.
- Remain useful for worldbuilding even when no RPG mechanics are being used.

Profiles should **not** attempt to become a full tabletop RPG engine.

---

# 3. Core Model

A Profile consists of reusable **Profile Components**.

```text
Profile
├── Attributes
├── Skills
├── Proficiencies
├── Traits
├── Resources
├── Derived Values
├── Conditions
├── Tags
└── Metadata
```

Not every Profile needs every component.

A Profile may contain any combination of these.

## 3.1 Attributes

Attributes represent broad capabilities or characteristics.

Examples:

- Strength
- Intelligence
- Agility
- Technology
- Resolve
- Authority
- Military Power
- Wealth

Attributes normally use numeric values but may optionally use another defined scale.

Example:

```text
Strength: 14
Intelligence: 12
Resolve: 8
```

Attributes can have:

- Name
- Description
- Value
- Minimum
- Maximum
- Starting value
- Allocation cost
- Category
- Display order
- Icon
- Tags
- Optional formula
- Optional Timeline history

---

## 3.2 Skills

Skills represent learned, specialized, or practiced capabilities.

Examples:

- Swordsmanship
- Diplomacy
- Medicine
- Sailing
- Engineering
- Investigation
- Stealth
- Arcane Theory

Skills are independent Profile components and may optionally reference an Attribute.

Example:

```text
Strength
  Swordsmanship
  Athletics

Intelligence
  Medicine
  Arcana
  Investigation
```

The relationship is informational by default. It does not automatically impose a game mechanic.

A preset may define formulas using the relationship.

---

## 3.3 Proficiencies

Proficiencies indicate competence with a specific field, object, technology, weapon, language, profession, or discipline.

Examples:

```text
Longswords
Heavy Armor
Elvish
Plasma Weapons
Ancient Runes
Navigation
```

Proficiency may be represented as:

- Boolean
- Rank
- Numeric value
- Custom scale

Example:

```text
Swordsmithing: Expert
Elvish: Fluent
Plasma Rifles: 4/5
```

Proficiencies should remain separate from Skills because a character may be skilled in a broad discipline while having proficiency with a particular tool or domain.

---

## 3.4 Traits

Traits are qualitative characteristics rather than conventional numerical statistics.

Examples:

- Brave
- Ambitious
- Ruthless
- Diplomatic
- Immortal
- Telepathic
- Wealthy
- Cursed
- Mechanically Augmented

Traits may contain:

- Name
- Description
- Optional severity/rank
- Optional tags
- Start date
- End date
- Timeline history

Traits do not require a numerical value.

---

## 3.5 Resources

Resources represent quantities or pools that an entity possesses.

Examples:

- Gold
- Wealth
- Reputation
- Influence
- Mana
- Energy
- Ammunition
- Population
- Military Strength
- Political Capital

Resources may have:

- Current value
- Maximum value
- Unit
- Regeneration/change rules
- Timeline history

Resources are especially useful for non-character entities.

Example:

```text
Kingdom
Population: 2.4M
Treasury: 820,000 gold
Military Strength: 74
Political Influence: 61
```

---

## 3.6 Derived Values

Derived Values are calculated from other Profile values.

Examples:

```text
Strength Modifier = floor((Strength - 10) / 2)

Combat Rating = Strength + Swordsmanship

Political Influence = Reputation + Diplomacy + Wealth

Ship Integrity = Hull Strength × Structural Integrity
```

A Derived Value contains:

- Name
- Formula
- Dependencies
- Unit
- Formatting
- Optional minimum/maximum

Derived Values are read-only unless explicitly overridden by the user.

Changing an input automatically recalculates dependent values.

---

## 3.7 Conditions

Conditions represent temporary or persistent states.

Examples:

- Injured
- Poisoned
- Exhausted
- Blessed
- Cursed
- Captured
- Disgraced
- Missing

Conditions may have:

- Start date
- End date
- Severity
- Description
- Tags
- Timeline origin

Conditions are inherently historical and should integrate closely with Timeline.

---

## 3.8 Tags

Tags provide lightweight categorization without requiring a structured value.

Examples:

```text
Human
Noble
Military
Magic User
Artificial Intelligence
Ancient
```

Tags may be used for filtering, searching, formulas, and preset-specific behavior.

---

# 4. Values and Scales

Profile components should support multiple value types.

## Numeric

```text
Strength: 14
```

Supports:

- Integer
- Decimal
- Minimum
- Maximum
- Points
- Units

## Ranked

```text
Swordsmanship: Expert
```

A ranked field references a predefined ordered scale.

Example:

```text
Untrained
Novice
Apprentice
Adept
Expert
Master
Legendary
```

## Boolean

```text
Immortal: Yes
```

## Enumerated

```text
Faction Alignment: Neutral
```

## Text

Used for custom descriptive properties where measurement is inappropriate.

## Resource

Numeric value with optional maximum and unit.

---

# 5. Point Allocation

Profiles may optionally define a point-allocation system.

A Profile template can specify:

- Available points
- Cost per point
- Starting value
- Minimum
- Maximum
- Point refund rules
- Category-specific costs
- Prerequisites

Example:

```text
Fantasy Profile

Starting Points: 40

Strength        5
Agility         7
Intelligence    8
Resolve         6
```

The user can allocate remaining points through the Profile editor.

Point allocation is **optional**.

A Profile may instead be freely edited or populated exclusively through Timeline events.

---

# 6. Progression

Progression describes how Profile values change over time.

Progression can occur through:

1. Direct editing
2. Point allocation
3. Timeline events
4. Manual adjustments attached to Timeline
5. Derived calculations
6. Custom progression rules

Example:

```text
Swordsmanship

Age 12    Novice
Age 16    Apprentice
Age 22    Adept
Age 31    Expert
Age 48    Master
```

The Profile should preserve the historical changes.

The current value is simply the latest applicable state.

---

# 7. Timeline Integration

Timeline is the authoritative mechanism for **historical Profile state**.

Profile changes may be attached to Timeline events.

Example:

### Event

**Battle of Red Vale — 247 AE**

Effects:

```text
Swordsmanship +2
Leadership +1
Reputation +3
Condition: Injured
```

Another event:

**Three-year apprenticeship — 239–242 AE**

Effects:

```text
Alchemy +3
Herbalism +2
Arcane Theory +1
```

The Profile should not store only the latest value. It should retain the changes necessary to reconstruct historical state.

---

## 7.1 Historical Profile View

Users can select a date on the Timeline and view:

> **Profile — Year 247**

The Profile displays values as they existed at that point.

Moving the selected date changes the displayed values.

Example:

```text
Year 240
Swordsmanship: 3

Year 250
Swordsmanship: 6

Year 270
Swordsmanship: 8
```

This should work for:

- Attributes
- Skills
- Proficiencies
- Resources
- Traits
- Conditions
- Derived values

---

## 7.2 Profile Change History

Each historical change should display:

- Previous value
- New value
- Date
- Event
- Optional reason
- Optional author/editor

Example:

```text
Swordsmanship
3 → 5
Battle of Red Vale
247 AE
```

Users may manually create a change without creating a full Timeline event when appropriate.

However, manually dated changes should still participate in historical reconstruction.

---

# 8. Presets

Presets are Profile templates stored as data.

## 8.1 Preset Architecture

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

A preset defines:

- Name
- Description
- Icon
- Entity types (qualified runtime ids, such as `daena.lore:person` or an overlay `daena.lore:…` id)
- Genre (grouping label: D&D, Fantasy, Sci-Fi, or user-defined; omit for ungenred presets)
- Components
- Default values
- Scales
- Derived formulas
- Optional allocation rules

Declared entity types are matched against the entity's qualified type. A
visible preset with no declared entity types is universal and always suggested.
Custom is the only bundled universal preset. Narrative Character, Culture
and Concept also omit genre, each with a specific type.

The D&D abilities start at 10. Fantasy and Sci-Fi character attributes
start at 5. Other bundled numeric inputs start unset. A zero is an
explicit rating. For example, entering Military Power 90 for a Fantasy
Faction leaves Overall Power unset until Political Influence and Economic
Power are supplied. Entering zero for both gives 30. Existing Profiles
retain their original ratings, including zeroes.

The three text fields in [Narrative Character](#124-narrative-character)
are part of the template. Other trait lists in sections 9–12 are examples.
Skill lists, proficiency lists, attribute tables, resources and derived
formulas are components unless a section says otherwise.

Authors can apply any visible preset to any eligible Lore entity. The
declared types control suggestions and eligibility as a project default.

## 8.2 Bundled and User Presets

**Bundled presets** ship with Daena and are seeded as `profile-preset`
records. When the library opens, missing definitions are added and copies
that exactly match a known earlier shipped definition can be upgraded in
place. This includes the original D&D, Fantasy and Sci-Fi names. Visibility
survives an upgrade. A renamed field, changed default, unknown property or
explicit customization protects the project copy. **Reset** is the way to
replace a divergent bundled copy with the current definition.

Bundled presets:

- May be edited (the project's copy diverges from the shipped default).
- May be reset to the shipped default.
- May not be deleted (they may be hidden).

**User presets** are created by the author:

- From scratch (blank).
- By duplicating a bundled or user preset.
- By using "Save as Preset" from an existing entity's Profile.

User presets may be renamed, edited, and deleted.

## 8.3 Copy-on-Create

Presets are **templates, not restrictions**.

Creating a Profile from a preset copies the preset's components into a new
independent Profile instance. The instance retains a `presetOrigin`
reference (the preset record ID) to identify the source. New copies retain
the original defaults for [Save as Preset](#14-user-defined-presets).

After creation, the user can:

- Add components
- Remove components
- Rename components
- Change scales
- Change values
- Add formulas
- Hide fields without breaking references

Preset updates never overwrite existing Profile instances.

## 8.4 Preset Picker

When creating a Profile on an entity, the picker shows:

**Suggested** — presets whose declared entity types include the current
entity's qualified type, plus universal presets. Custom is here because it
declares no types. **Start blank** is always available independently of
preset records, including when Custom is hidden or has been customized.

**All Presets** — every other preset, grouped by genre. Presets with no genre
appear together. Do not invent a genre to hold them.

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

## 8.5 Preset Management

Authors may manage presets through a dedicated surface:

- Browse all presets grouped by genre with entity-type badges.
- Create a new preset or duplicate an existing one.
- Edit name, description, icon, genre, entity types, and components.
- Preview a preset before applying.
- Reset a bundled preset to its shipped default, including making it visible again.
- Hide or unhide a bundled preset. Hidden presets stay in the project and do not appear in the picker.
- Delete user presets (with confirmation). Deletion does not change existing Profile instances.

---

# 9. D&D Presets

The D&D genre provides presets for character, faction, and location entities.
These presets should provide recognizable tabletop-RPG structures without
making the entire Profile system dependent on D&D rules.

## 9.1 D&D Character

Entity types: `daena.lore:person`.

### Attributes — Core Ability Scores

| Attribute    | Default Scale |
| ------------ | ------------- |
| Strength     | 1–30          |
| Dexterity    | 1–30          |
| Constitution | 1–30          |
| Intelligence | 1–30          |
| Wisdom       | 1–30          |
| Charisma     | 1–30          |

Each ability starts at 10.

**Ancestry** adjusts abilities and Speed in setup, starting corrections
and dated edits. Choosing **Custom** restores prior numbers, unset values
and custom Species text, even after a save. A score clipped at 30 returns
to its precise starting value. An intervening manual change to an adjusted
field takes priority. The Species value carries the original and applied
numbers through history. Older selections without that information retain
their numeric values on clearing. Duplicates with the original Species,
Speed and six ability IDs retain the picker.

Default derived modifier:

```text
Modifier = floor((Score - 10) / 2)
```

The implementation should allow users to modify the formula.

### Skills

Default skill set:

- Acrobatics
- Animal Handling
- Arcana
- Athletics
- Deception
- History
- Insight
- Intimidation
- Investigation
- Medicine
- Nature
- Perception
- Performance
- Persuasion
- Religion
- Sleight of Hand
- Stealth
- Survival

Each skill may reference its default governing ability.

Example:

```text
Stealth → Dexterity
History → Intelligence
Persuasion → Charisma
```

### Proficiencies

Default categories:

- Armor
- Weapons
- Tools
- Languages
- Saving Throws
- Skills

Ranks:

```text
Untrained
Proficient
Expert
Master
```

The exact game-specific meaning may be customized.

### Character Properties

Optional predefined properties:

- Level
- Experience
- Class
- Subclass
- Species
- Background
- Alignment
- Inspiration

These should be ordinary Profile fields rather than special hard-coded properties.

### Combat Values

Optional Derived Values / Resources:

- Hit Points
- Maximum Hit Points
- Armor Class
- Initiative
- Speed
- Proficiency Bonus
- Passive Perception
- Spellcasting Ability

These should be implemented using the generic value system.

## 9.2 D&D Faction

Entity types: `daena.lore:faction`.

### Attributes

| Attribute         | Scale | Purpose                         |
| ----------------- | ----- | ------------------------------- |
| Influence         | 0–20  | Political and social reach      |
| Military Strength | 0–20  | Combat capability and readiness |
| Wealth            | 0–20  | Economic resources              |
| Secrecy           | 0–20  | Ability to operate covertly     |
| Reach             | 0–20  | Geographic or institutional scope |

### Resources

- Gold
- Members
- Strongholds
- Allies

### Traits

Example traits (not seeded):

- Lawful
- Chaotic
- Good
- Evil
- Secretive
- Militant
- Mercantile
- Religious
- Criminal
- Noble

### Specialization

One optional text field. Example values, not seeded components: Assassination,
Espionage, Trade, War, Diplomacy.

## 9.3 D&D Location

Entity types: `daena.lore:place`.

### Attributes

| Attribute          | Scale | Purpose                     |
| ------------------ | ----- | --------------------------- |
| Danger Level       | 0–20  | Threat to visitors          |
| Accessibility      | 0–20  | Ease of reaching or entering |
| Magical Saturation | 0–20  | Ambient magical energy      |

### Resources

- Treasure (resource with unit: gold)
- Population (numeric, optional for settlements)

### Traits

Example traits (not seeded):

- Dungeon
- Wilderness
- Urban
- Planar
- Cursed
- Sacred
- Fortified
- Ruined
- Hidden

---

# 10. Fantasy Presets

The Fantasy genre provides system-neutral presets suitable for original
fantasy worlds. Presets cover characters, factions, kingdoms, places, and
artifacts.

## 10.1 Fantasy Character

Entity types: `daena.lore:person`.

Point allocation: 40 points. Default starting value: 5.

### Attributes

| Attribute    | Scale | Purpose                                       |
| ------------ | ----- | --------------------------------------------- |
| Strength     | 0–20  | Physical power                                |
| Agility      | 0–20  | Speed, coordination, reflexes                 |
| Endurance    | 0–20  | Physical resilience                           |
| Intelligence | 0–20  | Reasoning and knowledge                       |
| Willpower    | 0–20  | Mental resilience                             |
| Perception   | 0–20  | Awareness and senses                          |
| Presence     | 0–20  | Social force and personality                  |
| Magic        | 0–20  | Capacity to interact with supernatural forces |

### Skills

#### Physical

- Athletics
- Acrobatics
- Endurance
- Riding
- Swimming
- Climbing

#### Combat

- Swordsmanship
- Archery
- Polearms
- Unarmed Combat
- Shield Fighting
- Tactics

#### Knowledge

- History
- Politics
- Geography
- Theology
- Naturalism
- Arcana

#### Social

- Diplomacy
- Deception
- Intimidation
- Persuasion
- Leadership
- Etiquette

#### Practical

- Smithing
- Crafting
- Cooking
- Hunting
- Herbalism
- Medicine
- Survival
- Navigation

#### Magic

- Spellcraft
- Ritualism
- Enchantment
- Alchemy
- Divination
- Summoning

Users may remove or rename any of these.

### Proficiencies

Examples:

- Weapons
- Armor
- Tools
- Languages
- Magical Schools
- Professions
- Scholarly Disciplines

Default proficiency scale:

```text
Untrained
Novice
Competent
Skilled
Expert
Master
Legendary
```

### Traits

Example traits (not seeded):

- Brave
- Cunning
- Ambitious
- Compassionate
- Ruthless
- Honorable
- Curious
- Superstitious
- Immortal
- Blessed
- Cursed

These are examples, not preset components.

### Resources

Optional:

- Wealth
- Reputation
- Influence
- Mana
- Renown
- Political Power

## 10.2 Fantasy Faction

Entity types: `daena.lore:faction`.

### Attributes

| Attribute          | Scale | Purpose                           |
| ------------------ | ----- | --------------------------------- |
| Military Power     | 0–100 | Armed strength and readiness      |
| Political Influence| 0–100 | Ability to affect governance      |
| Economic Power     | 0–100 | Trade, production, wealth         |
| Intelligence       | 0–100 | Information gathering and secrecy |
| Stability          | 0–100 | Internal cohesion and loyalty     |

### Resources

- Treasury (resource with unit)
- Population (numeric)
- Territory (numeric)
- Armies (numeric)

### Traits

Example traits (not seeded):

- Expansionist
- Isolationist
- Religious
- Militaristic
- Mercantile
- Democratic
- Tyrannical
- Feudal
- Nomadic

### Derived Values

```text
Overall Power = avg(Military Power, Political Influence, Economic Power)
```

The result stays on the 0–100 scale. Do not sum the attributes.

## 10.3 Fantasy Kingdom

Entity types: `daena.lore:faction`, `daena.lore:place`.

Suggested for both types. A tavern or dungeon that is a place will see this
beside Fantasy Place. That is a hint, not a claim that the place is a kingdom.

### Attributes

| Attribute              | Scale | Purpose                          |
| ---------------------- | ----- | -------------------------------- |
| Stability              | 0–100 | Resistance to internal unrest    |
| Technology             | 0–100 | Advancement of tools and methods |
| Infrastructure         | 0–100 | Roads, cities, logistics         |
| Military Power         | 0–100 | Defensive and offensive strength |
| Administrative Capacity| 0–100 | Governance effectiveness         |

### Resources

- Population (numeric)
- Treasury (resource with unit: gold)
- Food (numeric)
- Territory (numeric)

### Traits

Example traits (not seeded):

- Feudal
- Imperial
- Theocratic
- Republic
- Magocratic
- Declining
- Rising
- At War
- Prosperous

### Derived Values

```text
Regional Influence = avg(Military Power, Stability)
Economic Output = avg(Infrastructure, Technology)
```

Both results stay on the 0–100 scale.

## 10.4 Fantasy Place

Entity types: `daena.lore:place`.

### Attributes

| Attribute        | Scale | Purpose                                 |
| ---------------- | ----- | --------------------------------------- |
| Strategic Value  | 0–20  | Military and political importance       |
| Defensibility    | 0–20  | Natural and constructed defenses        |
| Prosperity       | 0–20  | Economic health and trade activity      |
| Magical Resonance| 0–20  | Ambient supernatural energy             |

### Resources

- Population (numeric)
- Trade Volume (resource with unit)
- Garrison (numeric)

### Traits

Example traits (not seeded):

- Fortified
- Sacred
- Cursed
- Contested
- Ruined
- Hidden
- Port
- Capital
- Frontier
- Ancient

## 10.5 Fantasy Artifact

Entity types: `daena.lore:artifact`.

### Attributes

| Attribute  | Scale | Purpose                                |
| ---------- | ----- | -------------------------------------- |
| Power      | 0–20  | Raw magical or physical potency        |
| Durability | 0–20  | Resistance to damage and degradation   |
| Resonance  | 0–20  | Sensitivity to magical interaction     |

### Skills

Artifact capabilities:

- Binding
- Manipulation
- Protection
- Destruction
- Divination
- Communication

### Resources

- Charges (resource with max)

### Traits

Example traits (not seeded):

- Cursed
- Sentient
- Ancient
- Blessed
- Legendary
- Dormant
- Corrupting
- Bonded

### Derived Values

```text
Magical Potency = avg(Power, Resonance)
```

The result stays on the 0–20 scale.

---

# 11. Sci-Fi Presets

The Sci-Fi genre provides presets for characters, factions, starships,
and colonies or stations.

## 11.1 Sci-Fi Character

Entity types: `daena.lore:person`.

Default starting value: 5.

### Attributes

| Attribute          | Scale | Purpose                               |
| ------------------ | ----- | ------------------------------------- |
| Strength           | 0–20  | Physical force                        |
| Agility            | 0–20  | Coordination and reaction             |
| Endurance          | 0–20  | Physical resilience                   |
| Intelligence       | 0–20  | Reasoning and analysis                |
| Awareness          | 0–20  | Perception and sensory capability     |
| Willpower          | 0–20  | Mental resilience                     |
| Presence           | 0–20  | Social influence                      |
| Technical Aptitude | 0–20  | Ability to work with advanced systems |

### Skills

#### Combat

- Firearms
- Melee Combat
- Tactical Combat
- Marksmanship
- Heavy Weapons
- Defense
- Zero-G Combat

#### Technical

- Engineering
- Electronics
- Robotics
- Cybernetics
- Programming
- Systems Maintenance
- Fabrication

#### Science

- Physics
- Biology
- Chemistry
- Astronomy
- Xenobiology
- Medicine

#### Spaceflight

- Piloting
- Navigation
- Astrogation
- Flight Operations
- Ship Handling

#### Social

- Diplomacy
- Negotiation
- Leadership
- Intimidation
- Espionage
- Command

#### Survival

- Survival
- Scavenging
- Exploration
- Tracking
- Field Medicine

### Proficiencies

Examples:

- Weapon Systems
- Vehicle Types
- Starship Classes
- Operating Systems
- Programming Languages
- Cybernetics
- Industrial Equipment
- Alien Technologies

### Traits

Example traits (not seeded):

- Genetically Modified
- Cybernetically Augmented
- Telepathic
- Artificial Intelligence
- Enhanced
- Clone
- Alien
- Synthetic
- Immune
- Psionic

### Resources

- Credits
- Reputation
- Influence
- Energy
- Ammunition
- Fuel
- Data

## 11.2 Sci-Fi Faction

Entity types: `daena.lore:faction`.

### Attributes

| Attribute                | Scale | Purpose                                 |
| ------------------------ | ----- | --------------------------------------- |
| Military Strength        | 0–100 | Fleet and ground force capability       |
| Technological Advancement| 0–100 | Research and engineering sophistication  |
| Economic Power           | 0–100 | Industrial output and trade volume      |
| Intelligence Network     | 0–100 | Espionage and information capability    |
| Diplomatic Influence     | 0–100 | Standing in interstellar relations      |

### Resources

- Credits (resource with unit)
- Fleet Size (numeric)
- Population (numeric)
- Territory (numeric — systems or sectors)
- Research Output (numeric)

### Traits

Example traits (not seeded):

- Expansionist
- Isolationist
- Corporate
- Military Junta
- Democratic
- Theocratic
- Hive Mind
- Federation
- Empire
- Rebel Alliance

### Derived Values

```text
Power Index = avg(Military Strength, Technological Advancement, Economic Power)
```

The result stays on the 0–100 scale. Do not sum the attributes.

## 11.3 Starship

Entity types: `daena.lore:artifact`.

### Attributes

| Attribute          | Scale | Purpose                              |
| ------------------ | ----- | ------------------------------------ |
| Speed              | 0–20  | Sublight and FTL velocity            |
| Maneuverability    | 0–20  | Agility in combat and navigation     |
| Hull Strength      | 0–20  | Structural integrity and armor       |
| Sensor Capability  | 0–20  | Detection and scanning range         |
| Firepower          | 0–20  | Offensive weapon systems             |
| Stealth            | 0–20  | Ability to avoid detection           |

### Resources

- Fuel (resource with max)
- Ammunition (resource with max)
- Crew (resource with max)
- Cargo (resource with max and unit: tons)
- Shield Strength (resource with max)

### Traits

Example traits (not seeded):

- Damaged
- Veteran Crew
- Experimental
- Stealth-Capable
- Decommissioned
- Flagship
- Prototype
- Salvaged
- Alien Design

### Derived Values

```text
Combat Rating = avg(Firepower, Hull Strength, Maneuverability)
```

The result stays on the 0–20 scale. Do not mix Speed with Fuel; those are different quantities.

## 11.4 Colony / Station

Entity types: `daena.lore:place`.

### Attributes

| Attribute         | Scale | Purpose                             |
| ----------------- | ----- | ----------------------------------- |
| Infrastructure    | 0–100 | Built environment and facilities    |
| Life Support      | 0–100 | Environmental sustainability        |
| Defenses          | 0–100 | Military and shield installations   |
| Research Capacity | 0–100 | Scientific and engineering output   |
| Trade Hub         | 0–100 | Commercial activity and connections |

### Resources

- Population (numeric)
- Power Supply (resource with unit: MW)
- Food (resource with max)
- Water (resource with max)
- Atmosphere (resource — percentage)

### Traits

Example traits (not seeded):

- Self-Sustaining
- Under Siege
- Quarantined
- Mining Colony
- Research Station
- Military Outpost
- Trade Hub
- Frontier Settlement
- Orbital
- Planetary

### Derived Values

```text
Readiness = avg(Infrastructure, Life Support, Defenses)
```

The result stays on the 0–100 scale. Do not divide a stock by Population or add that ratio to a 0–100 attribute.

---

# 12. Custom and Ungenred Presets

## 12.1 Custom Preset

The Custom preset starts with an empty Profile. It declares no entity types,
so it is suggested for every entity, including overlay types.

The user defines:

- Component types
- Categories
- Attributes
- Skills
- Proficiencies
- Traits
- Resources
- Derived values
- Scales
- Units
- Formulas
- Allocation rules
- Progression rules

Example custom Profile:

```text
Entity: The Kingdom of Aras

Attributes
  Stability: 72
  Military Power: 81
  Technology: 43
  Infrastructure: 65

Resources
  Treasury: 820,000 gold
  Population: 2,400,000

Traits
  Militaristic
  Expanding
  Religious

Derived Values
  Regional Influence = Military Power + Stability
```

The Custom preset should impose no assumptions about the entity or setting.

## 12.2 Culture

Entity types: `daena.lore:culture`.

No genre. Suggested only for that type.

### Attributes

| Attribute           | Scale | Purpose                            |
| ------------------- | ----- | ---------------------------------- |
| Technological Level | 0–100 | Advancement of tools and knowledge |
| Military Tradition  | 0–100 | Martial capability and doctrine    |
| Artistic Achievement| 0–100 | Creative and cultural output       |
| Religious Devotion  | 0–100 | Spiritual practice and influence   |
| Expansionism        | 0–100 | Tendency to spread and colonize    |

### Resources

- Population (numeric)
- Territory (numeric)
- Sacred Sites (numeric)

### Traits

Example traits (not seeded):

- Nomadic
- Settled
- Seafaring
- Warlike
- Pacifist
- Matriarchal
- Caste-Based
- Oral Tradition
- Written Law
- Ancestor Worship

## 12.3 Concept

Entity types: `daena.lore:concept`.

No genre. Suggested only for that type.

### Attributes

| Attribute | Scale | Purpose                              |
| --------- | ----- | ------------------------------------ |
| Influence | 0–100 | Impact on world events and decisions |
| Spread    | 0–100 | Geographic and cultural reach        |
| Orthodoxy | 0–100 | Rigidity of doctrine or definition   |

### Resources

- Adherents (numeric)
- Institutions (numeric)
- Texts (numeric)

### Traits

Example traits (not seeded):

- Dominant
- Suppressed
- Evolving
- Ancient
- Revolutionary
- Underground
- State-Sponsored
- Heretical
- Universal
- Localized

## 12.4 Narrative Character

Suggested for `daena.lore:person`. **Strength**, **Vulnerability** and
**Learned ability** are unset text traits. Describe them in words and
update them over time. They have no point pool or automatic score rules.
A trait name alone does not pin it as a highlight.

---

# 13. Profiles for Non-Person Entities

Profiles must not contain implicit assumptions that an entity represents a
person. The genre presets in sections 9–12 demonstrate this principle:

- **D&D** provides Character, Faction, and Location presets.
- **Fantasy** provides Character, Faction, Kingdom, Place, and Artifact presets.
- **Sci-Fi** provides Character, Faction, Starship, and Colony/Station presets.
- Ungenred presets provide Custom, Narrative Character, Culture and Concept. Custom is the only universal preset.

Every preset declares which entity types it is designed for. When an author
creates a Profile on a non-person entity, the preset picker suggests
appropriate presets rather than character-oriented ones.

The underlying Profile system is entity-neutral. Any component type
(attributes, skills, proficiencies, traits, resources, derived values,
conditions, tags) can appear on any entity type. The presets select and
arrange components to be useful for a particular kind of entity.

---

# 14. User-Defined Presets

Authors may save any Profile as a reusable preset through "Save as Preset"
in the Profile editor. User-defined presets serve the same purpose as the
former Entity Profile Templates concept.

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

A user preset defines:

- Name
- Description
- Entity types (qualified runtime ids; omit for a universal preset)
- Genre (optional grouping label)
- Components, scales, formulas, and allocation rules

Examples:

```text
Person  → My World Character
Faction → Trade Guild
Faction → Noble House
Place   → Frontier Settlement
Artifact → Enchanted Weapon
```

User presets and bundled presets use the same data model and storage.
Authors may duplicate, rename, edit, and delete their own presets.

The distinction between "preset" and "template" is collapsed: a preset
with declared entity types is effectively a template for that entity type.

---

# 15. Derived Values and Formula System

The formula system should initially remain deliberately simple.

Supported operations should include:

- Addition
- Subtraction
- Multiplication
- Division
- Minimum
- Maximum
- Average
- Rounding
- Conditional values

Examples:

```text
Combat Rating =
    Strength +
    Swordsmanship

Political Influence =
    Diplomacy +
    Reputation +
    Wealth

Maximum HP =
    Constitution × 5
```

References should be made to Profile components rather than arbitrary database fields.

Derived values update automatically when dependencies change.

Circular dependencies should be detected and rejected.

---

# 16. Progression Rules

Progression rules are optional.

A component may define:

- Whether it can progress
- Whether it can regress
- Minimum
- Maximum
- Default increment
- Allowed event effects

Example:

```text
Swordsmanship

Starting Value: 0
Maximum: 10
Progression: +1 to +3
```

However, the Profile system should not automatically decide _why_ an entity improves.

The user or Timeline system determines the cause.

---

# 17. Timeline Event Effects

Timeline events may expose a **Profile Changes** section.

Example:

### Event: Siege of Vel Aran

```text
Participant: Aric

Changes
  Swordsmanship       +1
  Tactics             +2
  Reputation          +4
  Endurance           -1

Conditions
  Injured             Start
```

For organizations:

```text
Participant: House Valen

Changes
  Military Power      -8
  Political Influence -3
  Reputation          +2

Resources
  Treasury            -50,000
```

Events may affect multiple entities.

---

# 18. Profile Comparison

Users should be able to compare Profiles.

Example:

```text
           Aric     Darius
Strength     14       11
Agility      12       15
Sword        8         6
Diplomacy    4         9
```

Comparison should respect the active historical date.

Therefore users can compare:

> Aric in 240 AE vs Darius in 250 AE

rather than only comparing current values.

---

# 19. Profile History Visualization

Select a field in the [Profile overview](#overview-and-progression) to see its history.

Example:

```text
Swordsmanship

10 |                         ●
 9 |                    ●────
 8 |               ●────
 7 |          ●────
 6 |
 5 |     ●────
 4 |
 3 | ●───
   +----------------------------
     220 230 240 250 260 270
```

The ordered list below the graph identifies relevant Timeline events.

This is particularly useful for:

- Skill development
- Political power
- Wealth
- Reputation
- Population
- Military strength
- Technology

---

# 20. UI

## Profile Summary

The entity page should expose a **Profile** section when a Profile exists.

Example:

```text
┌───────────────────────────────┐
│ PROFILE                       │
├───────────────────────────────┤
│ Strength          14          │
│ Intelligence      12          │
│ Charisma           9          │
│                               │
│ SKILLS                        │
│ Swordsmanship      Expert     │
│ Diplomacy          Adept      │
│ Riding             Novice     │
│                               │
│ TRAITS                        │
│ Brave                         │
│ Ambitious                     │
└───────────────────────────────┘
```

The UI should support compact cards as well as a detailed editor.

## Editing

Users should be able to:

- Add component
- Remove component
- Edit value
- Allocate points
- View history
- Create a historical change
- Jump to the originating Timeline event
- Configure component
- Add custom component

---

# 21. Profile Configuration

Configuration should be accessible from the entity's Profile editor.

Users should be able to configure:

- Name
- Type
- Description
- Scale
- Minimum
- Maximum
- Units
- Default value
- Attribute relationship
- Formula
- Allocation cost
- Visibility
- Display order
- Icon
- Tags

Configuration should not require editing project files or code.

---

# 22. Search and Filtering

Profile values should eventually become available to Lore search.

Users should be able to search/filter entities by:

```text
Strength > 15

Swordsmanship >= Expert

Military Power > 70

Trait contains "Immortal"

Technology between 50–75
```

Historical filtering should also be possible:

```text
Show factions with Military Power > 80 in 500 AE
```

This functionality may be implemented after the initial Profile release, but the data model should not prevent it.

---

# 23. Preset Customization

Presets should be editable after creation.

Example:

A user creates a Profile using **Fantasy Character**.

They can then:

```text
Remove:
  Swimming

Rename:
  Magic → Arcane Potential

Add:
  Dreamwalking

Add:
  Corruption

Create formula:
  Sanity = Willpower - Corruption
```

The resulting Profile is independent of future preset modifications.

---

# 24. Data Integrity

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

---

# 25. Import / Export

Profiles should be serializable as ordinary project data.

Import/export should preserve:

- Preset origin
- Customizations
- Values
- Historical changes
- Timeline references
- Formulas
- Scales
- Traits
- Resources

Profiles must remain understandable without the preset package that originally created them.

---

# 26. Design Principles

### Generic first

The Profile system must not contain assumptions such as:

```text
Every entity has Strength.
Every character has HP.
Every entity gains XP.
```

Those are preset-level decisions.

### Presets are starting points

Presets should provide useful defaults, not restrictions.

### Timeline owns historical change

Profiles describe state.

Timeline describes when and why that state changed.

### Numbers are optional

Not everything meaningful should become a number.

Traits, conditions, proficiencies, and descriptive fields are first-class components.

### Derived values are not stored truth

Derived values should be calculated from underlying Profile values whenever possible.

### Any entity can participate

A Profile can belong to any Lore entity.

### Don't become an RPG engine

The system should provide structured worldbuilding data without attempting to implement combat simulation, turn systems, dice engines, encounters, or complete tabletop rules.

---

# 27. Current product

The shipped Profile capability includes:

### Profile

- Create/delete Profile
- Preset selection
- Custom Profile
- Component management
- Numeric values
- Ranked values
- Boolean values
- Traits
- Resources
- Basic derived values
- Point allocation

### Presets

Shipped presets are project-scoped `profile-preset` records, seeded from
bundled definitions. Portable rows omit `ownerEntityId`.

- D&D Character, D&D Faction, and D&D Location
- Fantasy Character, Fantasy Faction, Fantasy Kingdom, Fantasy Place, and Fantasy Artifact
- Sci-Fi Character, Sci-Fi Faction, Starship, and Colony / Station
- Custom, Narrative Character, Culture and Concept

Custom is the only universal preset. The others declare qualified entity
types. The four ungenred presets omit `genre`.
Search matches names, descriptions, genres and entity types. Suggested
presets include the entity's type and universal presets. The rest are grouped
by genre. Each choice shows the intended types, field count and any point pool.

[Project defaults](#project-defaults) can preselect one suggestion per
enabled type. An explicit starting choice always wins.

Open **Presets** during creation or **Manage presets** on a saved Profile.
**New preset** and **Duplicate** open unsaved drafts. **Save as copy**
switches an edit to a separate draft. **Use this preset** returns to setup.
Switching presets asks before replacing an edited starting draft. A preset
edit affects future copies only. **Reset** shows the differences and asks
before restoring the shipped definition and visibility. Only user presets
can be deleted.

### Customizing fields

**Customize this Profile** changes one entity. The project preset editor
uses the same field controls and adds editable starting defaults and type
suggestions. Search by name, select a field, move it within its group,
duplicate it or undo a draft edit. Define ranks in order from lowest to
highest. Insert a formula reference by field name. Its stable ID survives
renames. The preview reports the calculated result or missing inputs.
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
[Data integrity](#24-data-integrity) for ordering and event-date rules.

### Preset compatibility

Presets are copy-on-create. The picker reads stored records, not seed
constants. Preset updates do not rewrite instances. The picker edits a local copy.
The manager lists every preset, including hidden ones, grouped by genre.
D&D, Fantasy, and Sci-Fi come first, then other genre labels, then presets
with no genre. That last group has no invented genre name. Each row shows an
entity-type badge, or Universal when the preset declares no types. The manager
edits name, description, icon (`custom`, `dnd`, `fantasy`, or `scifi`), genre,
entity types, and components. An unknown stored icon displays as `custom`
until a known icon is saved. A blank start leaves `presetOrigin` unset.
`presetOrigin` stores the preset record ID. Legacy `"custom"`, `"dnd"`,
`"fantasy"`, and `"scifi"` values are accepted on read and rewritten to the
Character and Custom record IDs.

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
[Data integrity](#24-data-integrity) for ordering and correction rules.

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

### Entity Support

- All Lore entity types
- No person-specific assumptions in the core model

---

# 29. Desired End State

A Profile should feel like a **living statistical representation of an entity**.

For a person:

> "Who are they, what can they do, and how have they developed?"

For a faction:

> "How powerful are they, what resources do they possess, and how have they changed?"

For an artifact:

> "What properties does it possess and how have those properties evolved?"

Timeline provides the answer to:

> "When did this change happen, and why?"

The combination should let Daena represent not only what exists in a world, but **how its capabilities, characteristics, and power evolve throughout that world's history**.
