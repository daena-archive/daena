/**
 * Tab shortcut names shared by the shell keydown listener, the macOS menu, and the
 * plugin webviews. Writing, Language, Lore and Timeline keep their own copies of this
 * list and of `tabShortcutForKey` (they cannot import `src/`).
 */

export const TAB_SHORTCUTS = [
  "tab-new",
  "tab-close",
  "tab-reopen",
  "tab-next",
  "tab-previous",
  "tab-move-to-side",
  "tab-focus-left",
  "tab-focus-right",
  "tab-1",
  "tab-2",
  "tab-3",
  "tab-4",
  "tab-5",
  "tab-6",
  "tab-7",
  "tab-8",
  "tab-last",
] as const;

export type TabShortcut = (typeof TAB_SHORTCUTS)[number];

export function isTabShortcut(value: unknown): value is TabShortcut {
  return typeof value === "string" && (TAB_SHORTCUTS as readonly string[]).includes(value);
}

/** A keydown as the mapping reads it. A KeyboardEvent has every field. */
export interface TabKeyPress {
  key: string;
  code?: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  repeat: boolean;
}

const DIGITS: Readonly<Record<string, TabShortcut>> = {
  "1": "tab-1",
  "2": "tab-2",
  "3": "tab-3",
  "4": "tab-4",
  "5": "tab-5",
  "6": "tab-6",
  "7": "tab-7",
  "8": "tab-8",
  "9": "tab-last",
};

/** Group chords run before editors, dividers and view switchers consume the same keys. */
function tabGroupChord(press: TabKeyPress, isMac: boolean): TabShortcut | null {
  if (!isMac && press.ctrlKey && !press.metaKey && !press.shiftKey) {
    if (!press.altKey && press.key === "\\") return "tab-move-to-side";
    if (press.altKey && press.key === "ArrowLeft") return "tab-focus-left";
    if (press.altKey && press.key === "ArrowRight") return "tab-focus-right";
  }
  return null;
}

/** Consume held chords too, so repeats never reach a divider or an editor. */
export function captureTabGroupShortcut(event: KeyboardEvent, isMac: boolean): TabShortcut | null {
  const group = tabGroupChord(event, isMac);
  if (!group) return null;
  event.preventDefault();
  event.stopPropagation();
  return event.repeat ? null : group;
}

/**
 * The tab shortcut a keydown stands for on this platform, or null.
 * The macOS menu owns new, close, reopen, move and directional focus.
 * Only next and previous allow key repeat.
 */
export function tabShortcutForKey(press: TabKeyPress, isMac: boolean): TabShortcut | null {
  const group = tabGroupChord(press, isMac);
  if (group) return press.repeat ? null : group;
  if (press.altKey) return null;

  // Ctrl+Tab and Ctrl+Shift+Tab on both platforms. The other modifier must not be held.
  if (press.ctrlKey && !press.metaKey && press.key === "Tab") {
    return press.shiftKey ? "tab-previous" : "tab-next";
  }

  // Windows and Linux also cycle with Ctrl+PageDown and Ctrl+PageUp.
  if (!isMac && press.ctrlKey && !press.metaKey && !press.shiftKey) {
    if (press.key === "PageDown") return "tab-next";
    if (press.key === "PageUp") return "tab-previous";
  }

  const platform = isMac ? press.metaKey && !press.ctrlKey : press.ctrlKey && !press.metaKey;
  if (!platform) return null;

  // A shifted digit is not a tab shortcut. ⇧⌘T is the menu's reopen on macOS.
  if (press.shiftKey) {
    if (!isMac && !press.repeat && press.key.toLowerCase() === "t") return "tab-reopen";
    return null;
  }

  if (press.repeat) return null;

  const digit = DIGITS[press.key];
  if (digit) return digit;

  // ⌘T and ⌘W are menu items on macOS, so the keydown path leaves them alone.
  if (isMac) return null;
  const key = press.key.toLowerCase();
  if (key === "t") return "tab-new";
  if (key === "w") return "tab-close";
  return null;
}
