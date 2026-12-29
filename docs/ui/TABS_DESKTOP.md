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

Typing and undo follow the visible, focused editor. Language panes share
device preferences such as recent IPA symbols and grammar hints.

## Keyboard behavior and limits

The macOS Edit menu routes Undo and Redo to the focused editor’s history.
Ordinary text fields use their native editing commands. If a paste remains
after Undo, use **More → Undo** in that editor and check the text.

With inline predictions enabled on macOS, the first ⌘⌥← or ⌘⌥→ after
an unfinished word may leave focus in the original pane. Check the focus
outline before typing. Use **Window → Focus Left Group**, **Focus Right
Group** or click the intended pane if necessary.

For platform coverage and pending checks see the
[desktop matrix](../plans/workspace-ux.md#desktop-checks).
