// Dialogs owned by child components (including editors) may open without
// changing any shell state. Ignore ordinary text edits and nonmodal popovers.
export function observeModalDialogs(root: HTMLElement, onChange: (open: boolean) => void) {
  const selector = '[aria-modal="true"], dialog[open]';
  let current = root.querySelector(selector);
  onChange(!!current);
  const observer = new MutationObserver((records) => {
    if (current && root.contains(current) && current.matches(selector)) return;
    if (
      !current &&
      !records.some(
        (record) =>
          record.type === "attributes" ||
          Array.from(record.addedNodes).some(
            (node) => node instanceof Element && (node.matches(selector) || node.querySelector(selector)),
          ),
      )
    )
      return;
    current = root.querySelector(selector);
    onChange(!!current);
  });
  observer.observe(root, { childList: true, subtree: true, attributeFilter: ["aria-modal", "open"] });
  return () => observer.disconnect();
}
