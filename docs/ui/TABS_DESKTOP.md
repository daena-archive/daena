# Workspace tabs on desktop

See [Workspace tabs](TABS.md) for commands, shortcuts and recovery, and
[deferred tab work](../plans/workspace-ux.md#deferred-tab-work) for future layouts.

## Editor behavior

Two different manuscripts can stay open side by side. Switching focus between
groups keeps both editors active, even when the window is too narrow to show
both. If Language needs a decision before leaving, its pane can temporarily
appear so you can answer.

When a saved split reopens, both groups restore even if the window is
hidden. Writing can load while the other group has focus. Bringing the
window forward should show the saved manuscript without switching tabs,
resizing or closing the neighboring group. A neighboring view can apply
its saved scroll position when it draws, unless you have already scrolled.

| View | What happens when you return |
| --- | --- |
| Writing | A retained editor keeps its selection and undo history for the same unchanged manuscript or reference page. If another tab saved a newer revision, the editor loads the saved text. |
| Language | The active pane reads its data again so edits made in another tab are visible. |
| World graph and Chronology | The view reloads when you return to its tab. |

Daena keeps up to **three additional inactive editors** across Writing and
Language combined. Both groups' active editors are protected, including
the one in a folded group. When the limit is reached, the least recently
used inactive editor is released. Its tab remains available, but opening
it again starts a fresh editor. Undo history can end when an editor is
released or a project closes.

A modal dialog or Quick Open hides both embedded views. Opening **Layout**
or a tab menu moves any overlapping embedded view below the menu. If the
menu covers its full height, that view stays hidden until dismissal.
Closing the menu restores the editor’s original bounds. If an entry lookup
finishes after a dialog opens, it leaves the dialog in place.

When a pane is hidden, typing should reach only the visible editor. The
macOS check confirmed that hiding one manuscript left typing and undo
available in its neighbor. Two Language panes on macOS also shared local
preferences, including recent IPA symbols and grammar hints.

## Platform coverage

| Platform | Observed behavior | Limits of the evidence |
| --- | --- | --- |
| macOS on Apple silicon | Native desktop checks covered split and folded layouts, fullscreen, menus, editing, save recovery and restoring groups. | With synthetic keystrokes, the first focus shortcut sometimes failed after an unfinished word. Physical keyboard behavior is unconfirmed. |
| Windows and Linux | Simulated key events exercised group focus, tab commands and shortcut handling in plugin views. | Native shortcut delivery, desktop key conflicts, fullscreen layout and overlay behavior remain unverified on both platforms. |

If ⌘⌥← or ⌘⌥→ leaves focus in the original macOS editor, use **Window →
Focus Left Group** or **Window → Focus Right Group**, or click the destination
pane. Check the outline before typing. The missed shortcut occurred in
windowed and fullscreen views with text suggestions enabled. Its cause is
unknown.

### macOS Writing issue after pasting

The macOS Edit menu and its Undo and Redo shortcuts now route commands to
the focused editor's history. Ordinary text fields use native editing commands.

Earlier desktop checks found that **⌘Z (Cmd+Z)** could leave a paste in
Writing or Lore, even without resizing the split. If the paste remains,
use **More → Undo** in the affected editor and check the text. The toolbar
worked in those checks. The updated menu still needs a physical keyboard
check in the packaged app. See the [paste and undo investigation](../plans/workspace-ux.md#macos-paste-and-undo)
for the comparison to run.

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

### Other useful checks

- **Leaving a project.** Edit both panes, fold away Language and cancel
  its leave prompt during quit. Both drafts should remain available.
  Retry, reopen the project and compare the saved contents.
- **Focus and links.** Test typing and undo with an input method and
  autocorrection active. Follow a Lore or Timeline map link while changing
  focus and check which pane opens the destination. The earlier checks did
  not exercise that link end to end.
- **Backups and export.** Include an unsaved edit in a folded pane.
  Check that both panes' edits reach the backup or Markdown export.
  The earlier desktop checks covered Markdown export. The native backup
  folder pickers still need hands-on verification.

## Writing memory reference

These measurements are from macOS 27.2.1 on Apple silicon. They cover the
Writing renderer processes only. Each row shows combined memory in MiB
after the editors settled for ten seconds.

| Words per manuscript | Active editors | Inactive editors | Resident size (MiB) | Physical footprint (MiB) |
| ---: | ---: | ---: | ---: | ---: |
| 33 | 2 | 1 | 256 | 135 |
| 33 | 2 | 3 | 426 | 225 |
| 33,000 | 2 | 1 | 1,221 | 250 |
| 33,000 | 2 | 3 | 2,034 | 416 |

For each size, use a fresh project with six distinct manuscripts. Each
short manuscript had one paragraph. Each long manuscript had 1,000
numbered paragraphs and occupied 186,891 bytes.
Keep the first manuscript open on the left. Open the others in separate
tabs on the right, waiting for each to load. Measure after the third and
fifth editors have settled. On macOS, opening the sixth manuscript released
the second editor and kept the first open. Revisiting the second manuscript
opened a fresh editor. All six large manuscripts retained their saved lengths.

Resident size can count shared pages more than once. The figures exclude
the main application, graphics and network processes. The window was hidden
during the five-editor sample with short manuscripts. Timing and visibility
affect memory use. Windows WebView2 measurements are unavailable.
