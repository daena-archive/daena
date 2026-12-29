# Workspace tabs

Use tabs to keep several places open in a project. Each tab has its own Back
and Forward history. You can work in two groups side by side, with one active
tab in each group.

**Keep a character beside your manuscript**

1. Open the manuscript in Writing.
2. Press `⌘K` on macOS or `Ctrl+K` on Windows or Linux and find the character
   in Quick Open.
3. Press `Option+Enter` on macOS or `Alt+Enter` on Windows or Linux to open
   the character on the other side.

Click either pane to work there. The outline around its active tab shows
which group receives commands.

[Open a location](#open-a-location) · [Manage tabs](#manage-tabs) ·
[Work side by side](#work-side-by-side) · [Keyboard shortcuts](#keyboard-shortcuts) ·
[Saving and recovery](#saving-and-recovery)

## Open a location

A plain click on an entry opens it in the current tab. To keep your place,
choose **Open in new tab** or **Open to the side** from the entry's row menu
or a rail item's context menu. The following gestures also work on rail
items, collection rows, Quick Open results, Wiki links and hover cards.

| Destination | macOS | Windows and Linux |
| --- | --- | --- |
| New tab in this group | ⌘-click or middle-click | Ctrl-click or middle-click |
| Other group | Option-click | Alt-click |
| Quick Open result in the current tab | Enter | Enter |
| Quick Open result in a new tab | ⌘+Enter | Ctrl+Enter |
| Quick Open result in the other group | Option+Enter | Alt+Enter |

Some locations have their own controls.

- **Rail.** Click a workspace to return to its most recently used tab. If no
  tab is open there, the current tab navigates to the workspace. Returning
  to Timeline’s Events list this way reopens the last event viewed in the
  pane if it is still available. Back and Forward follow history. Opening a
  workspace explicitly in a new tab lets you keep several views of it.
- **Rich-text references.** Follow a reference with ⌘-click or Ctrl-click.
  Add Shift to open it in a new tab. A missing or archived target leaves
  the current tab in place.
- **World graph.** Click a node to inspect its connections. Use ⌘-click,
  Ctrl-click on Windows or Linux, or middle-click to open its Library entry.
- **Settings and Project Center.** Right-click **Settings** or **Project** on
  the rail, or focus the button and press Shift+F10. **Open** and **Open in
  new tab** both reuse the destination's single tab. **Open to the side**
  opens it in the other group, moving an existing tab there if another tab
  can stay behind. Before a project is open, Settings offers only **Open**.
  Back and Forward also reuse an existing tab, preserving the source tab's
  history.

An explicit new-tab request for an entry normally reuses an existing tab
with the same entry and view. Requesting the current tab's own entry opens
another tab. Only one pane can actively edit an entry at a time. If the
other pane already has it open, Daena focuses that editor.

## Manage tabs

Select **+** to open Home at the end of the focused group. Tabs opened
from a link appear beside the source tab, after any pinned tabs. Hover over
a tab or a row in **All tabs** to see the full location, including the root
of a House tree.

Right-click a tab or press Shift+F10 on it to open its menu.

| Action | Result |
| --- | --- |
| **Pin tab** | Moves the tab to the left and shows its icon. Its full name remains available to screen readers. |
| **Duplicate tab** | Opens an unpinned copy beside the source or after the pinned tabs. The two tabs share the entry and its saved edits. Each has an independent copy of the navigation history. |
| **Move left** or **Move right** | Reorders the tab within its group. You can also drag the tab. |
| **Close tab** | Closes the chosen tab, including a pinned tab. You can also select × or middle-click the tab. |
| **Close other tabs**, **Close tabs to the right**, **Close all tabs** | Closes the matching unpinned tabs in this group. |
| **Reopen closed tab** | Restores the most recently closed tab to the focused group or focuses an existing match. Both groups share the last 10 closed tabs. |

Each group holds up to **100 tabs**. At the limit, you can still switch to an
existing match. Close or move a tab to make room for a new one. **Duplicate
tab** is unavailable for Settings and Project Center.

Closing the active tab normally selects its right neighbor, then its left
neighbor if needed. If every remaining tab would open the other pane's entry,
Home keeps the group available. Closing the last tab in the window leaves Home.

## Work side by side

**Open to the side** keeps the source tab in place. **Move to other side**
transfers an existing tab and its history. To split a group that has at
least two tabs, choose **Move to other side** or drag a tab onto the
highlighted right half of the workspace. In an existing split, drop a tab
on the other strip. Focus follows a successful move.

Drag the divider or focus it and use the left and right arrow keys.
Double-click it to restore equal widths. Each group has its own collection,
content and inspector layout.

**Close other side** closes unpinned tabs in the opposite group. Closing or
moving the last tab out of a group gives the remaining group the full width.

### Narrow windows

Two different widths affect the layout.

- At **1180 px or less in window width**, each visible strip becomes a button
  with the active tab's title. Open it to switch tabs or manage the active
  tab. Right-click a row or press Shift+F10 on it to manage an inactive tab
  without switching. In a wider window, **All tabs** appears when the strip
  overflows.
- With **less than 960 px available after the rail**, only the focused group
  is visible. Each pane needs 480 px. **Switch to other side** shows the
  hidden group's tab count. The focus shortcuts still work. Widening the
  window restores both groups and the divider position.

## Keyboard shortcuts

Commands act on the focused group. On macOS, the File menu includes New Tab,
Close Tab and Reopen Closed Tab. The Window menu includes cycling, moving and
focusing groups. Use ⇧⌘W to close the macOS window.

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Quick Open | ⌘K | Ctrl+K |
| New tab | ⌘T | Ctrl+T |
| Close active tab | ⌘W | Ctrl+W |
| Reopen closed tab | ⇧⌘T | Ctrl+Shift+T |
| Next tab | ⌃Tab or ⇧⌘] | Ctrl+Tab or Ctrl+PageDown |
| Previous tab | ⌃⇧Tab or ⇧⌘[ | Ctrl+Shift+Tab or Ctrl+PageUp |
| Tabs 1 through 8 | ⌘1 through ⌘8 | Ctrl+1 through Ctrl+8 |
| Last tab | ⌘9 | Ctrl+9 |
| Back / Forward | ⌥← / ⌥→ | Alt+← / Alt+→ |
| Move tab to other side | `⌘\` | `Ctrl+\` |
| Focus left / right group | ⌘⌥← / ⌘⌥→ | Ctrl+Alt+← / Ctrl+Alt+→ |

With focus on the tab strip, use **Left**, **Right**, **Home** or **End** to
move focus. Press **Enter** or **Space** to activate the focused tab.
**Delete** or **Backspace** closes the focused tab. When you create, switch
or close a tab from the strip, keyboard focus follows the active tab.

Back and Forward also work in Writing, Language, World graph and Chronology.
Text fields keep their usual word-navigation keys. Modal dialogs block tab
commands, history, Quick Open and the global New shortcut. Press the Quick
Open shortcut again to close Quick Open.

## Saving and recovery

Changing focus keeps both editors open. Switching or closing a tab saves its
pending changes or asks how to proceed. Canceling a leave prompt keeps the tab
open. Closing a project or window checks both groups, including a hidden one.

- **Needs attention** covers both panes. Open project status to find the
  affected entry. **Retry** returns to that pane and retries the save,
  including any pending Writing draft. For a conflict, choose **Return to
  draft** to review the changes.
- If Writing warns that your text is still visible but was never saved,
  copy it somewhere safe before closing the tab. When external changes
  block checkpoint import, use **Save draft as recovery copy** if offered.
  Check the Markdown copy before continuing. Field edits need separate
  attention.
- Archiving an entry closes its tabs. Reopening a tab whose entry is gone
  takes you to its workspace. Use **Project Center → Archive** to restore
  the entry.
- Disabling a plugin closes its tabs and removes them from the recently
  closed list. If a late edit prevents cleanup, Daena attempts to re-enable
  the plugin with its previous permissions. Keep the draft open until it saves.

Daena remembers the groups, tab order, pins, histories, active tabs, focused
group and divider position locally for each project. These preferences stay
on this device. Reopening the project restores the active views first.

See [Desktop behavior and limits](TABS_DESKTOP.md) for editor undo history,
editor retention and platform-specific keyboard behavior. See
[deferred tab work](../plans/workspace-ux.md#deferred-tab-work) for possible
layouts and open questions.
