# Daena Language module

Authors can describe a fictional language, build a searchable lexicon
and record grammar offline. For navigation and save behavior see
[Language in the workspace](../ui/UI_UX.md#language). For future
features see the [Language plan](../plans/language.md).

## Product model

### Language entity

The [Language manifest](../../packages/modules/language/manifest.json)
defines a regular Daena entity. Only the name is required. Native name,
aliases, status, family and writing system are optional namespaced fields.
Description and notes use the entity document. New languages start without
sample content. Authors can use unfamiliar scripts and their own notation.

Relationships, assets, search, revisions, archive and recovery follow the
[shared entity model](../ARCHITECTURE.md). Disabling the module hides
its navigation and commands while preserving project data.

### Language-owned records

A lexeme belongs to exactly one Language entity but is not itself an entity. This distinction is architectural:

```text
Daena entity graph
└── Language entity
    ├── common identity, document, fields, links, assets
    └── Language module workspace
        ├── lexeme records
        ├── phoneme, phonology, and orthography records
        ├── grammar topics
        ├── paradigm records
        └── sample records
```

Each word has a stable ID and revision so two edits to different words
can be saved independently. A large vocabulary stays out of global
entity lists, relationships and search.

Current collections are `lexemes`, `phonemes`, `phonology`, `orthographies`, `grammar`, `paradigms`, and `samples`. Senses, forms, and pronunciation variants are nested in the lexeme value. They are not separate collections.

## Workspace and editing

### Navigation

Choose a language from the collection or use **New language**. The
selected language owns the Overview, Lexicon, Sounds, Writing, Grammar,
Forms and Samples panes. Selecting a different pane keeps the same
language. Vocabulary remains in its own pane.

### Overview

Overview edits use the same identity and document controls as other
entities. Visible status distinguishes saving, success and failure. A
failed save preserves input. A stale revision requires conflict resolution.
An untouched optional field leaves the view clean.

### Lexicon

The lexicon has a list and a separate editor. Each record needs a
spelling (`lemma`). Multiple words may share a spelling. The stored
`meanings` array can be empty. Validation trims whitespace while
preserving meaningful Unicode. The [lexeme contract](#lexeme-contract)
covers additional forms, examples and homonyms.

The list provides:

- search by lemma and meaning;
- columns or rows for lemma, part of speech, and first meaning;
- deterministic sort, initially lemma then stable ID;
- bounded page size with next/previous or incremental loading;
- an empty state with one clear **Add word** action.

The editor provides:

- required lemma;
- optional part of speech as editable text, optionally with non-binding suggestions;
- repeatable meanings;
- optional pronunciation, notes, example, and translation;
- Save and Cancel;
- explicit confirmation before deletion.

Saving preserves the selected word. A late search response cannot
replace newer results.

### Accessibility and visual rules

- Use labels, not placeholders, as the only field description.
- Keep focus inside dialogs and return it to the invoking control on close.
- Make loading, empty, error, and conflict states visible to assistive technology.
- Use the established Daena spacing, form, button, and panel styles.
- Keep primary actions visible; do not hide Save or Add word in overflow menus.
- Avoid cramped multi-column forms and avoid horizontal scrolling at ordinary desktop widths.

## Record ownership and recovery

Language runs in an isolated workspace. The manifest declares
`daena.language` and the `language` namespace under manifest version 1.
The shell coordinates pane changes, leave guards, refreshes and opening
links or entities through `daena.language/state@1`.

The [broker](../plugins/PLUGIN_PLATFORM.md#3-authority-and-backend-boundary)
authorizes `record.list`, `record.create`, `record.update` and
`record.delete` with `record.read:self` and `record.write:self`.
Requests are scoped to the active project, enabled module, declared
collection and live owner. Writes validate the schema, request ID and
applicable revision. Retries preserve the original result. The workspace
has no direct filesystem or privileged desktop access.

The [portable checkpoint](../storage/STORAGE.md#2-portable-project-format)
stores the collections in `plugins/daena.language.json`. Every row carries
its own ID and the Language's `ownerEntityId`. Rebuild restores records
and assigns fresh runtime revisions. Invalid external edits must leave
the last valid runtime state available.

Global search covers the Language entity, document and fields. Vocabulary
search uses a rebuildable index of lemmas and meanings scoped to the
selected Language before ranking and pagination.

### Validation limits

The public record contract limits the following quantities.

- request and record payload bytes;
- lemma and individual text lengths;
- number and length of meanings;
- page size;
- search query length;
- records returned per response.

Bounds protect the host; they must not prescribe how a fictional language works. Preserve Unicode and user notation.

## Record families

### Lexeme contract

Senses, forms, examples, and pronunciation variants are structured objects with stable IDs nested in the lexeme value. They are not separate collections. The record primitive is scoped to an owner entity, not a parent record.

A lexeme with only `meanings`, a top-level `example`, and a single `pronunciation` remains valid. On edit, those fields normalize into senses and pronunciation variants. Saves keep `meanings` as the list of sense glosses so list columns and search stay compatible.

#### User outcome

An author can document multiple senses and examples for a word, record alternate forms and pronunciations, tag and filter the lexicon, inspect homonyms, and round-trip a language's vocabulary through JSON without leaving the module.

Sample and Morphology pickers show the first gloss and a short record ID
to distinguish homonyms. Desktop JSON export opens a native Save dialog
for the selected language and includes all pages regardless of list filters.

Import checks every trimmed lemma before creating records. Empty spellings
and spellings longer than 500 UTF-16 code units block the batch. The error
shows the count and the first ten affected rows, numbered from one. If a
paradigm or slot is unavailable locally, authors can cancel or import
without the missing links. A detached pinned form keeps its authored text
and can be linked to a local paradigm later.

#### Supported features

1. Structured senses with optional gloss, definition, usage notes, and multiple examples.
2. Alternate forms and pronunciation variants with optional notes.
3. Etymology and source notes on the lexeme.
4. Optional status and tags, with list filters and allowlisted sorts (`lemma`, `status`, `updatedAt`).
5. Homonym notice in the editor, **Add homonym**, and a **Homonyms only** list filter.
6. Lossless JSON export of authored lexeme values and import that recreates those values as new records.

`record.list` may accept allowlisted `sort`, `status`, `tag`, and `homonymsOnly` parameters. It still must not accept raw SQL or arbitrary JSON predicates.

#### Non-goals

This family does not add separate sense, form, or example collections, parent-record IDs, spreadsheet editing, or specialist interchange formats.

### Phonology and orthography

Saving or deleting a sound preserves pending phonology notes. The notes
have their own Save action and discard prompt, even when collapsed.

Language-owned record families beside `lexemes`:

- `phonemes` — inventory items with a required symbol and optional IPA, kind, articulatory features, and notes;
- `phonology` — optional syllable, stress, tone, and phonotactic notes for the language;
- `orthographies` — named writing systems with grapheme-to-sound mappings.

Formal validation stays optional. Charts are a derived view of authored features: consonants group by place and manner, vowels by height and backness. Missing features leave a sound unplaced instead of blocking save.

#### User outcome

An author can sketch a sound inventory and one or more writing systems without finishing an IPA chart first, then see a familiar grid fill in as features are added.

#### Supported features

1. Consonant and vowel (and optional tone/other) inventory records.
2. Optional IPA alongside user-defined notation.
3. Syllable structure, stress, tone, and phonotactic notes.
4. Multiple orthography records with grapheme-to-sound mappings.
5. Optional IPA-style consonant and vowel charts derived from authored features.

#### Non-goals

This family does not add phonotactic engines, sound-change rules, custom fonts, audio, or required IPA validity.

### Grammar records

Grammar is a guided design workspace, not a generic Markdown topic list.
Collection ID `grammar` is Language-owned module records. The product model,
UX, and record contract are in the Grammar section below.

#### User outcome

An author can configure named grammatical systems (word order, case, pronouns,
tense, questions, and the rest of the catalog), mark systems as not
used, record Agreement relationships, and fall back to Other Rules for
unsupported features.

#### Supported features

1. Discriminated grammar records (`system`, `agreement`, `custom-rule`, `section-state`).
2. Specialized editors for the catalog, plus Agreement and Other Rules.
3. Generated summaries and catalog-aware search, including unconfigured systems.

#### Non-goals

Grammar records do not generate morphology, parse the language, or keep a
legacy `{ title, section, body, links }` reader.

### Morphology and paradigms

`paradigms` is a Language-owned collection. Each paradigm has a name, inflection or derivation kind, slots, and nested rules. Rules stay nested in the paradigm value so they do not need a parent-record identity plane.

Generation is a derived preview: prefix, suffix, replace-suffix, and identity operations compute cells from the lemma or typed stem. Generated cells are not written to the lexeme unless the author pins an override. Lexeme `forms` remain the authored store; pinned cells record `paradigmId`, `slotId`, and `provenance: override`. Existing alternate forms without those fields stay authored.

A lexeme may optionally point at a paradigm through `paradigmId` so the lexicon editor can show the same preview.

#### User outcome

An author can define a conjugation or derivation table, see generated forms for a stem, pin irregular overrides on a word, and change a rule without losing those exceptions.

#### Supported features

1. Inflectional and derivational paradigm records with named slots.
2. Nested rules with optional lemma-ending matches and affix operations.
3. Generated-form previews that label each cell generated, authored, or missing.
4. Authored overrides that win over generated cells and survive rule edits.

Changing a rule must never silently destroy authored forms, exceptions, or examples.

#### Non-goals

Paradigms do not add a full morphological parser or automatic paradigm inference.

### Samples and interlinear text

`samples` is a Language-owned collection. Each sample is a sentence or paragraph with source text plus optional translation, transliteration, notes, and nested interlinear tokens. Tokens stay nested in the sample value so they do not need a parent-record identity plane. Samples are not global entities.

Interlinear tokens store a surface form, optional gloss, optional grammar annotation, and an optional lexeme ID in the same Language. Tokenize splits the source text on whitespace and reuses existing tokens when the surface form still matches, so retokenizing does not wipe authored glosses or links for words that remain.

The Samples pane has an editor and a readable rendered view: source text, stacked token columns, transliteration, and translation. Linked token surfaces open the lexicon the same way grammar links do.

#### User outcome

An author can collect example sentences and short passages, gloss them interlinearly, link tokens to lexicon entries, and read a rendered sample next to the editable form.

#### Supported features

1. Sentence and paragraph sample records.
2. Translation and transliteration fields.
3. Optional interlinear tokens with glosses, grammar annotations, and lexeme links.
4. Editable token rows and a readable rendered preview.

#### Non-goals

Samples do not add corpus statistics, audio, automatic aligners, or specialist interchange formats.

Unfinished Language work is in [`plans/language.md`](../plans/language.md).

## Grammar

Start with the distinctions the language uses. A language can rely on word
order without having noun cases. An unconfigured system leaves the question
open. **Not used** records a deliberate choice. A configured system needs
meaningful data. The editor explains missing requirements and focuses the
first invalid control. Authors can add notes, examples and links without
supplying IPA or glosses.

### Choosing a system

| Section | What belongs here | Example |
| --- | --- | --- |
| Syntax | Constituent order and placement | A verb normally comes last, except in questions. |
| Nouns | Number, cases, classes, articles and possession | Record a case marker, abbreviation and its function. |
| Pronouns | Personal pronoun and demonstrative tables | Distinguish singular and plural forms, then add case if needed. |
| Verbs | Marking strategy, tense, aspect, mood, argument indexing and negative forms | A past suffix varies with the subject. |
| Modifiers & Comparison | Adjective behavior, comparison and superlatives | Describe a comparative particle and exceptions. |
| Clause Types | Questions, imperatives, negation and relative clauses | Link negative clauses to a special verb form. |
| Agreement | Which feature of a controller changes a target | A noun’s number controls an adjective ending. |
| Other Rules | Structured descriptions outside the catalog | Give an unusual construction a title, examples and searchable tags. |

In the Grammar starter, **Save answer** saves one system and advances.
**Skip**, **Back to section** and **Exit starter** preserve earlier saves.
Keep examples with their system and reference shared categories by ID.
Grammar describes the author's choices. It imposes no test of linguistic plausibility.

A pronoun or argument-indexing table describes forms. Morphology paradigms
generate lexeme forms through slots and operations. Link the two only when
a descriptive table needs a specific generation rule.

### Missing forms

When adding a distinction to a populated table, confirm whether to carry
the existing forms into its first value, such as Nominative for Case.
Other new cells start blank. Cancel keeps the previous table. Removing
a distinction retains a populated form where possible and asks before
discarding competing values. Change dependent cells before removing
their shared source. Shared forms need a source in the table and cannot
refer back to themselves, even through another cell.

Allow cells to be explicitly marked:

- same as another form;
- no distinct form;
- omitted / zero;
- not applicable.

Do not force every paradigm cell to contain a unique string.

### Record compatibility

The `grammar` collection belongs to one Language entity. Its records use
`schemaVersion: 1` and a `recordKind` discriminator. The packaged manifest
requires a closed object. The system and record kind determine which
fields are valid. The old `{ title, section, body, links }` topic format is
incompatible and has no automatic conversion. Keep a backup before
recreating an older project or replacing its incompatible records.

System records, agreement rules and custom rules use revision checks and
the same [checkpoint and recovery rules](../storage/STORAGE.md) as the
rest of the project. Rebuilding from a clean checkpoint must preserve
their IDs, references and authored values.

### Common value objects

These bounded objects are shared by the grammar record types.

```text
GrammarStatus
  "unconfigured" | "configured" | "not-used"

GrammarExample
  id
  text
  translation?
  gloss?
  notes?

GrammarLink
  id
  kind: "lexeme" | "lexeme-example" | "sample" | "paradigm"
  targetId
  secondaryId?
  label?

ParadigmAxis
  id
  label
  values: [{ id, label, description? }]

ParadigmCell
  id
  coordinates: { [axisId]: valueId }
  state: "form" | "same-as" | "zero" | "not-applicable"
  form?
  alternateForms?
  sameAsCellId?
  notes?
  exampleId?
```

Apply explicit limits consistent with the rest of the module: bounded strings,
notes, examples, links, axes, axis values, cells, categories, and custom
options. Normalizers must trim text, normalize line endings, discard malformed
references, reject unknown discriminators, and never silently convert an
unknown fixed system into **Other Rules**.

### Fixed system records

A fixed system record has:

```text
recordKind: "system"
schemaVersion: 1
systemId: stable catalog ID
status: GrammarStatus
config: system-specific discriminated object
notes: string
examples: GrammarExample[]
links: GrammarLink[]
```

There may be at most one record for each `(language entity, systemId)`.
Absence and an explicit `unconfigured` record both render as **Not
configured**; save an explicit record only when preserving a draft is useful.
The UI must prevent duplicate creation. If malformed external data contains
duplicates, loading must choose no winner silently: show a diagnostic and
disable edits for that system until the conflict is resolved.

Use stable dotted IDs, independent of display labels:

- `syntax.basic-word-order`
- `syntax.adjective-position`
- `syntax.adpositions`
- `syntax.possessive-position`
- `syntax.relative-clause-position`
- `nouns.number`
- `nouns.case`
- `nouns.classes`
- `nouns.definiteness`
- `nouns.possession`
- `pronouns.personal`
- `pronouns.demonstratives`
- `verbs.marking-strategy`
- `verbs.tense`
- `verbs.aspect`
- `verbs.mood`
- `verbs.argument-indexing`
- `verbs.negative-forms`
- `modifiers.adjective-behavior`
- `modifiers.comparative`
- `modifiers.superlative`
- `clauses.yes-no-questions`
- `clauses.content-questions`
- `clauses.imperatives`
- `clauses.negation`
- `clauses.relative-clauses`

System IDs remain stable as the catalog grows.

### Dynamic agreement records

Agreement is not one fixed form. Each controller-to-target relationship is a
separate record:

```text
recordKind: "agreement"
schemaVersion: 1
title
controller: { kind, customLabel? }
target: { kind, customLabel? }
features: [{ sourceSystemId?, categoryId?, label }]
behavior: "full" | "partial" | "conditional"
defaultForm?
conditions?
exceptions?
notes
examples
links
```

Feature references point to canonical category IDs from systems such as
`nouns.number` or `nouns.classes`; display labels are resolved at render time.
A custom feature stores its own label. Deleting or renaming a referenced
category must produce a visible broken-reference diagnostic, not erase the
agreement feature.

To persist the decision that the entire Agreement section is not used, allow:

```text
recordKind: "section-state"
schemaVersion: 1
sectionId: "agreement"
status: "not-used"
note?
```

Creating an agreement record clears that marker after confirmation.

### Other Rules records

The only free-form record is:

```text
recordKind: "custom-rule"
schemaVersion: 1
title
tags: string[]
body
examples
links
```

Do not route unknown `systemId` values or invalid system configs into this
shape. Other Rules is an explicit user choice, not a compatibility fallback.

### System-specific config contracts

The system ID determines the configuration fields.

- Basic word order: order, strength, influences, change notes.
- Adjective, possessive, and relative-clause position: primary position,
  optional alternate positions, conditions.
- Adpositions: strategy, distribution notes.
- Number: ordered categories with stable IDs, meanings, marking strategies,
  markers, and positions.
- Case: ordered case inventory with stable IDs, abbreviations, functions, and
  marking strategies.
- Gender/noun classes: system kind and ordered classes with stable IDs,
  membership notes, and exceptions.
- Definiteness: strategies and article forms with position; no agreement copy.
- Possession: strategies and optional alienability distinction.
- Personal pronouns: selected axes and cells using the common paradigm objects.
- Demonstratives: distance axis plus optional selected axes and cells.
- Verb marking strategy: one or more strategies and notes.
- Tense, aspect, and mood: ordered categories with stable IDs, meanings,
  markers/constructions, and interaction notes.
- Argument indexing: indexed participants, representation kind, axes/cells or
  a flexible table, plus an optional agreement-record reference.
- Negative verb forms: strategies, forms, and tense/mood conditions.
- Adjective behavior: behavior kinds and optional Agreement references.
- Comparative and superlative: strategies, markers/constructions, and
  irregular examples.
- Yes/no questions: strategies, particle/form, and placement.
- Content questions: question-word behavior and optional lexeme links.
- Imperatives: strategies and enabled number, polarity, and politeness
  distinctions.
- Clause negation: primary strategies, particle placement, negative-question
  behavior, negative-imperative behavior, and optional negative-verb-form
  reference.
- Relative clauses: relativization strategies, head behavior, resumptives or
  gaps, and a read-only reference to Syntax placement.

`not-used` records must keep `config` empty and may keep only the common note.
A `configured` record must pass that system's minimum meaningful-data check.
The Save action must explain missing requirements and focus the first invalid
control.

---

### Catalog and cross-system rules

One catalog supplies system identities and guidance. Each descriptor contains

- stable system and section IDs;
- display label and short hint;
- search aliases;
- scope tier (`initial` or `later`);
- editor kind;
- allowed dependencies and references;
- empty-state action labels; and
- a pure summary function identifier.

Do not persist labels, section names, hints, option descriptions, or generated
summaries. Persist stable IDs and user-authored values only. This keeps copy
changes from becoming data migrations.

Generated section and Grammar-home summaries must be pure functions of the
catalog and normalized records. They must not be separately editable or
stored. If referenced data is absent or invalid, return a bounded diagnostic
summary rather than inventing a value.

The canonical ownership rules are:

- Syntax owns constituent placement.
- Noun, pronoun, verb, and modifier systems own their categories and forms.
- Agreement owns controller-to-target relationships.
- Clause Types owns clause constructions, including primary clause negation.
- Verbs owns only negative verb morphology and special negative forms.
- Other Rules owns only explicitly created unsupported features.

Cross-section controls store references by stable record, system, category, or
cell ID. They never copy the referenced object. Editors may offer a shortcut
to create a missing dependency, but the dependency is saved through its own
normal record workflow.

Grammar search is catalog-aware. Search the catalog labels, aliases, hints,
configured summaries, and custom-rule titles/tags in memory so unconfigured
systems are discoverable. Do not depend only on record search, because absent
systems have no persisted record.
