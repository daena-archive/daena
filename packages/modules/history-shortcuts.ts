/** Navigation shared by the built-in webviews and the shell's event decoders. */
export type HistoryShortcut = "history-back" | "history-forward";

export function isHistoryShortcut(value: unknown): value is HistoryShortcut {
  return value === "history-back" || value === "history-forward";
}

export function historyShortcutForKey(event: KeyboardEvent): HistoryShortcut | null {
  if (event.defaultPrevented || event.isComposing || !event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
    return null;
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return null;
  // A dialog can leave focus on its opener. Ignore dialogs in hidden panes.
  const dialogs = 'dialog[open], [aria-modal="true"]';
  if (typeof document !== "undefined") {
    for (const dialog of document.querySelectorAll(dialogs)) {
      if (dialog.getClientRects().length) return null;
    }
  }
  // Option/Alt+Arrow moves the caret by word in text fields and editors.
  if (
    typeof Element !== "undefined" &&
    event.target instanceof Element &&
    event.target.closest(`input, textarea, select, [contenteditable]:not([contenteditable="false"]), ${dialogs}`)
  )
    return null;
  return event.key === "ArrowLeft" ? "history-back" : "history-forward";
}
