# Workspace and tab checks

Start with the [Mac keyboard retest](#macos-paste-and-undo). Repeat the
authoring checks on Windows and Linux, then with larger projects and
assistive technology. Follow the [UI contract](../ui/UI_UX.md), [tabs
guide](../ui/TABS.md) and [desktop matrix](#desktop-checks).

## macOS paste and undo

Run [OBS-004](desktop-qa.md#obs-004--undo-leaves-pasted-paragraphs-in-place)
with a physical Mac keyboard in the packaged app. Include a standard input
alongside the two editors.

## Authoring checks

### Phase 1 · Opening, searching and returning

- **W1** Try Open, Quick Open and New with each pane combination, including
  a saved all-hidden layout. Reopen the project. Selecting the same row
  and creating an entry must both reveal the editor.
- **W3** Search a collapsed group. Verify visible typed results, Return
  after results settle and restoration of grouping, expansion and scroll
  after clearing. Typing must leave the editor alone. Check the selected
  row after creation and **Clear filters** when it is excluded.
- **W4** Go from Tree to Lore and back in each group. Verify the same
  root and person dock, then Forward to the character. Cancel navigation,
  refuse a save and try a character already edited in the other group.

### Phase 2 · Working side by side

- **W2** Open a person beside a long manuscript. Check both texts are
  visible immediately. Try custom column widths, folding, panels, Escape,
  moving the caret across sides, refused saves and closing the split.
  Verify focus, undo, independent histories and restoration of the wider
  layout. Reopen with each side active and with the window hidden.
- **W5** Check the Open to the side hint, pointer action and platform
  shortcut in Quick Open. Both routes must preserve the source tab.
- **W6** Check compact formatting, links, Find and keyboard access to
  More with long titles. Cancel Edit identity and Archive in Lore and
  Writing. Verify focus, editing mode and save status.

### Phase 3 · Creation, discovery and recovery

Repeat separately by keyboard and pointer without a guide.

- **W7** Find Parents from the collapsed group preview, add a link and
  verify its label, field order and focus return. Reopen and check the link.
- **W8** Compare empty Lore, Timeline, Houses and Writing with zero search
  matches. Check one primary creation action, other templates, global New,
  deferred inspector and Clear search.
- **W9** Check recent work, first entry, project tools, singular counts
  and pagination with zero, one, a full page and one extra item, including
  manuscript outline roots.
- **W10** Cancel confirmation, then archive the only match and another
  row. Check focus on search or the next name. Hover and focus the
  notice, then use Quick Open and Restore after it expires. Verify the
  manuscript remains visible and permanent deletion stays in Project Center.

### Release gates

- Repeat at 1100 × 720, 1280 × 800 and 1440 × 900 with the rail open and
  collapsed. Test both sides of the 760 and 1180 px **group** breakpoints,
  plus the separate compact tab strip and split-folding thresholds. At the
  reviewed 1440 px split target at least 350 px of visible manuscript body,
  no clipped commands and zero manual toggles to compare two entries.
- Use existing Svelte components, CSS container queries, icons and paged
  results. Add no runtime dependencies, editor instances, whole-project
  queries or per-keystroke layout measurements. Compare compressed initial
  JS and CSS with the baseline build. Investigate any growth before release.
  Verify the [editor retention limit](../ui/TABS_DESKTOP.md#editor-behavior)
  and compare typing and resizing on the same long manuscript.
- Run focused navigation, location, Quick Open and lifecycle checks as
  applicable, then `rtk deno task check:writing-tabs`, `rtk deno task check`
  and `rtk deno task build` for the integrated change. Repeat save, close and
  reopen in Tauri, including a refused save. Keep the
  [save recovery checks](save-reliability.md) in place.

### Broader validation

Validate large collections, long manuscripts, zoom and screen readers.

Ask authors to find a person, keep them beside a draft, add a parent and
return from Tree without prompting. Record wrong turns, required pane toggles
and whether they can tell what was saved. Use that evidence to settle default
Details visibility. Verify Language editing, imports, AI, snapshot recovery
and [Maps](maps-ux.md) in separate tasks.

## Desktop checks

Use a disposable project. Record the OS, keyboard layout, webview runtime,
window size and whether the window is in fullscreen.

| Check | Procedure and expected result |
| --- | --- |
| Split restoration | Save different text in a manuscript and a Lore entry side by side. Reopen with each group active in turn. Repeat after restarting the app and hide it as the project opens. Bring it forward and verify both texts without touching the divider or tabs. Repeat with Wiki or Tree beside Writing, then edit the manuscript and reopen to check the saved change. |
| Physical macOS keyboard | With inline predictions enabled, type part of a word in Writing. Press ⌘⌥→ once and immediately type a marker. Repeat with ⌘⌥← and after a word followed by a space. Compare the focus outline and both saved documents in windowed and fullscreen modes. Note any suggestion and whether a second shortcut was needed. |
| Windows and Linux shortcuts | Try Ctrl+Alt+← and Ctrl+Alt+→ from the main window, Writing, Language, World graph and Chronology. Move a tab with `Ctrl+\`, then open, close and reopen one. Each command should run once in the intended group. Check for desktop shortcut conflicts and try Alt+Left and Alt+Right outside text fields. |
| Windows and Linux layout | With two manuscripts open, resize across 960 px of usable width and enter and leave fullscreen. Check menu overlap and Quick Open visibility. Type and undo in each pane, then restart and compare saved text, focus and divider position. |
| Windows memory | Repeat the [Writing memory comparison](#writing-memory-reference) with WebView2. Record the metric, runtime version and renderer count. Count shared processes once and confirm which editor reloads after opening the sixth manuscript. |

### Additional checks

- **Leaving a project.** Edit both panes, fold away Language and cancel
  its leave prompt during quit. Both drafts should remain available.
  Retry, reopen the project and compare the saved contents.
- **Focus and links.** Test typing and undo with an input method and
  autocorrection active. Follow a Lore or Timeline map link while changing
  focus and check which pane opens the destination.
- **Backups and export.** Include an unsaved edit in a folded pane.
  Check that both panes' edits reach the backup or Markdown export.
  Use the native backup folder pickers as well as Markdown export.

### Narrow group regression checks

When changing split layouts, run the [rendered checks](../../scripts/split-layout/checks.js)
with `rtk deno task test:split-layout:macos` and repeat the affected cases
in the packaged app. Test 480, 522 and 610 px group widths.

- **OBS-092 and OBS-093** Open Layout over Writing and Language Samples.
  Open the compact tab menu. Check that text stays visible below the menu
  and Escape restores the pane. In Writing and Lore, resize with a Find
  query and check More, Replace, All and Close.
- **OBS-094 through OBS-096** Scroll a Wiki article from the heading and
  date through the last line before the cards. Check the view switcher
  from Wiki and Tree. Fit the tree and toggle details twice. The name
  and Root badge must stay visible.
- **OBS-097 and OBS-098** Use the pointer and Tab through Fields & Types
  and Back. Resize Settings with System and Alpha selected. Both choices
  must remain readable and unchanged.
- **OBS-099 and OBS-101** Start in Graph and open Timeline in a fresh
  project. Both the initial guide and replay must open creation in the
  focused group. Change the hidden tab count and check the accessible
  label for one tab and three tabs.

### Writing memory reference

On Windows, measure the WebView2 renderer processes after ten seconds
at rest. Use two active editors and compare one versus three inactive
editors. Repeat on macOS under the same visibility conditions. Separate
resident size from physical footprint and count shared processes once.

Use a fresh project with six distinct manuscripts for each size. Compare
33 words in one paragraph with 33,000 words in 1,000 numbered paragraphs
(186,891 bytes). Keep the first manuscript on the left and open the
others on the right. Measure after the third and fifth loads. Opening
the sixth should release the second editor. Check that the first stays
open, revisiting the second starts a fresh editor and all saved lengths
survive.

## Deferred tab work

Keep [two groups and their local layouts](../ui/TABS.md#work-side-by-side),
explicit tabs, one active editor per entry and the
[editor retention limit](../ui/TABS_DESKTOP.md#editor-behavior). Test older
single-group preferences, folding, Back and Forward after layout changes.

**Stacked tab groups.** Place the same two groups above and below one
another, with the lower strip above its content. A horizontal divider needs
a minimum pane height and a folding rule for short windows. Drag targets
and focus commands would follow the vertical order. Switching layouts
should preserve both editors and remember a separate divider position for
each layout.

**Tabs in the macOS title bar.** The current strip sits in the application
topbar. The deferred option places tabs beside the native window controls
on macOS.

### Options for retaining more views

- **World graph and Chronology** currently reload on return. Reuse depends
  on refreshing their data after edits in another tab. Preserving camera or
  scroll position is useful only if the view also shows current entries and
  relationships.
- **Maps** has its own editor and save or discard prompts. Keeping it open
  in the background is a separate decision from retaining Writing and
  Language editors.

### Open decision about unsent Writing text

If a different entry or revision loads while the Writing editor still holds
unsent text, the editor keeps that text visible and asks the author to copy
it before closing the tab. **Should this warning also offer to save the text
as a separate Markdown recovery copy?**

Compare the [existing recovery options](../ui/TABS.md#saving-and-recovery).
Verify any proposed copy against the unsent text, including newer edits
and independent field changes.
