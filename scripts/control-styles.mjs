import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { applyThemePreference } from "../src/lib/theme.ts";

// Component test bundles don't mount +page.svelte, which loads the shell controls.
export async function loadControlStyles(document, componentCss, theme = "light") {
  const root = document.documentElement;
  applyThemePreference(theme, root, false);
  const styles = document.createElement("style");
  const controls = (
    await Promise.all(
      ["appearance", "controls"].map((file) =>
        readFile(new URL(`../src/lib/shell/${file}.css`, import.meta.url), "utf8"),
      ),
    )
  ).join("\n");
  styles.textContent = componentCss ? controls + "\n" + (await readFile(componentCss, "utf8")) : controls;
  document.head.append(styles);
  return styles;
}

export function checkReviewActions(container, ...labels) {
  const buttons = [...container.querySelectorAll("button")];
  for (const label of labels) {
    const button = buttons.find((item) => item.textContent.trim() === label);
    assert.ok(button, label);
    const style = button.ownerDocument.defaultView.getComputedStyle(button);
    assert.equal(style.display, "inline-flex", label);
    assert.equal(style.borderRadius, "6px", label);
    assert.equal(style.padding, "8px 12px", label);
    assert.ok(style.backgroundColor && style.backgroundColor !== "transparent", label);
    assert.notEqual(style.color, style.backgroundColor, label);
    assert.equal(style.cursor, button.disabled ? "not-allowed" : "pointer", label);
    if (button.disabled) assert.equal(style.opacity, "0.55", label);
  }
}
