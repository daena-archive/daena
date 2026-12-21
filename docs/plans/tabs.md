# Workspace tabs — decisions and deferred work

See the [workspace tabs guide](../ui/TABS.md) for current commands and the
[desktop reference](../ui/TABS_DESKTOP.md) for platform coverage and memory
measurements.

## Deferred work

**Stacked tab groups.** Place the same two groups above and below one
another, with the lower strip above its content. A horizontal divider needs
a minimum pane height and a folding rule for short windows. Drag targets
and focus commands would follow the vertical order. Switching layouts
should preserve both editors and remember a separate divider position for
each layout.

**Tabs in the macOS title bar.** The current strip sits in the application
topbar. The deferred option places tabs beside the native window controls
on macOS.

## Options for retaining more views

- **World graph and Chronology** currently reload on return. Reuse depends
  on refreshing their data after edits in another tab. Preserving camera or
  scroll position is useful only if the view also shows current entries and
  relationships.
- **Maps** has its own editor and save or discard prompts. Keeping it open
  in the background is a separate decision from retaining Writing and
  Language editors.

## Open decision about unsent Writing text

If a different entry or revision loads while the Writing editor still holds
unsent text, the editor keeps that text visible and asks the author to copy
it before closing the tab. **Should this warning also offer to save the text
as a separate Markdown recovery copy?**

Two related cases already support recovery copies. A revision conflict offers
**Save recovery copy**. When external project changes block checkpoint import,
**Save draft as recovery copy** can preserve a draft that Daena has received.
The copy covers that version of the text. Later edits and independently
changed fields still need to be saved or resolved.

## Decisions to preserve

- **Two groups.** The current scope excludes grids and additional groups.
  Folding keeps both groups and their editors available. A new layout
  should preserve the same behavior.
- **Explicit tabs.** A single click navigates the current tab. Temporary
  preview tabs that the next click replaces were excluded by design.
- **One active editor per entry.** Duplicate tabs share saved content and
  have separate histories. Even two different views of the same entry
  must avoid simultaneous editing across groups.
- **Independent editors.** Two different manuscripts or languages can be
  live at once. Sharing a single editor per plugin would prevent that.
  Both active editors stay available before space is allocated to the
  three most recently used inactive Writing or Language editors.
- **Local layout.** The first visit to a workspace uses shared defaults.
  On return, each pane remembers its filters, expanded groups, scroll
  position and sizing. Back and Forward restore the saved location when
  available. An older single-group layout opens as one group with an
  even split available. Layout preferences stay outside portable project
  files.

The [desktop checks](../ui/TABS_DESKTOP.md#desktop-checks) record the
remaining platform questions and how to verify them.
