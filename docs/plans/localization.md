# Localization before a third language

English UI development takes priority. A developer can ship plain English
markup, change a label or retire a shared field without touching a translation
file or running a translation task. Translation maintainers own missing
lookups, stale copy and catalog updates. See the current
[display language contract](../ui/UI_UX.md#display-language) and
[development checks](../../README.DEV.md#ui-translation-checks).

Keep that workflow as an acceptance criterion for each proposal below.
Verify that an English-only change passes the ordinary checks with an
outdated translation and that the separate translator report identifies
the work. Today a reworded field under the same key can keep an outdated
translation, so maintainers must review the English diff.

## Before adding another language

1. **Register built-in locales in one place.** The shell, menus, profiles,
   native errors and bundled plugin builds currently select catalogs separately.
   Make an incomplete locale usable with one registration and its translation
   files. Generalize plugin catalog trimming so each view ships only the
   messages it needs. Avoid rebuilding unrelated plugin bundles when only
   shell copy changes. Keep
   [third-party catalogs](../plugins/PLUGIN_SDK.md#localizing-a-plugin)
   scoped to their package. Verify with a partial test locale, including a
   regional tag, an absent catalog and a missing key. Check the shell, native
   menus, pooled and detached views, fallback, bundle size and drift.

2. **Choose a consistent way to write messages.** Keep ordinary English
   labels easy to add. Decide when context or a stable identifier is needed
   for ambiguous terms and frequently edited warnings. Define a migration path
   for typed fields, literal lookups and the two placeholder conventions.
   Verify that two meanings of “feature” can be translated independently in
   Maps and Language. A copy edit must leave author content, saved identifiers
   and unrelated translations unchanged.

3. **Generate a translation inventory.** Once the message forms are defined,
   collect source locations, context and placeholders from Svelte, TypeScript,
   manifests, menus, presets and bundled views. Account for aliases and
   explicitly declared dynamic messages. Report missing, changed and obsolete
   entries separately, including inline labels, changes under stable keys
   and formatter signature changes, without deleting translator work. Verify
   with an English-only feature, a rename and a removal. Repeated runs must produce
   the same inventory. Keep translation findings in the translator task.
   Report gaps there and reject malformed values and placeholder mismatches.
   Keep invalid third-party package catalogs subject to package validation.

4. **Format complete messages for each locale.** English currently selects
   whole singular and plural forms. Preserve both forms for fallback. Give
   translators a way to supply other plural categories without requiring
   extra branches in the English UI.
   Decide how regional fallback, number and date formatting interact with
   author-defined calendars. Test zero, one, two, five and fractional values
   in English, Japanese and a language with several plural categories.
   Exercise long labels, keyboard shortcuts and accessible names at narrow
   pane widths. For a right-to-left locale, also verify layout direction and
   mixed-direction paths, names and shortcuts.

## Follow-up work

- **Structured diagnostics.** Moving from English message matching to stable
  codes and typed arguments requires coordinated changes to Rust, Tauri and
  the UI. Start with recovery and destructive actions. Preserve fallback for
  older messages and leave paths, provider responses and system errors intact.
  Verify that rewording the English diagnostic cannot break its translation
  and that an unknown code still gives the author a useful explanation.
- **Japanese release review.** Keep Japanese in Alpha pending a fluent
  review of the rendered workflows. Prioritize deletion, history changes,
  recovery and permissions. Check that the warning, action and completion
  message agree about what is retained or lost. Check terminology across
  native errors, the shell and plugin views, and exercise language changes
  with an unsaved draft. Include Atlas overlay hints for freehand drawing,
  polygons and landmass selection. These English instructions pass through
  tool state and escape the current inventory. Verify them after selecting
  each tool and again after switching languages without resetting the tool.
  Catalog coverage alone cannot establish accuracy.
