import { tick, untrack } from "svelte";

/** The tablist stays mounted but hidden when the compact button takes its place. */
export function focusTabControl(id: string) {
  const tab = document.getElementById(`shell-tab-${id}`);
  if (tab?.getAttribute("aria-selected") !== "true") return;
  const compact = tab.closest(".tab-strip.narrow")?.querySelector<HTMLButtonElement>(".tab-narrow");
  (compact ?? tab).focus({ preventScroll: true });
}

/** Folding can remove the menu owner without crossing the compact breakpoint. */
export function watchTabStripLayout(folded: () => boolean, activeId: () => string, dismiss: () => void) {
  let previous = untrack(folded);
  $effect.pre(() => {
    const next = folded();
    if (next === previous) return;
    previous = next;
    untrack(() => {
      const focused = document.activeElement;
      dismiss();
      if (!focused?.closest(".tab-popover, .tab-strip")) return;
      const id = activeId();
      void tick().then(() => {
        if (id === activeId() && (document.activeElement === focused || document.activeElement === document.body))
          focusTabControl(id);
      });
    });
  });
}
