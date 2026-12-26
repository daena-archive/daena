import assert from "node:assert/strict";
import { Window } from "happy-dom";
import { BUILTIN_THEME_TOKENS } from "../packages/plugin-sdk/dist/generated.js";
import { loadControlStyles } from "./control-styles.mjs";

// Deliberately mount without any panel CSS. A scoped rule in the parent cannot
// rescue an otherwise unstyled button in a child component.
for (const theme of ["light", "dark"]) {
  const tokens = {
    ...BUILTIN_THEME_TOKENS[theme],
    "action-bg": theme === "dark" ? "#abd4ae" : "#365342",
    "action-ink": theme === "dark" ? "#25251f" : "#fffefa",
  };
  const window = new Window();
  const { document } = window;
  await loadControlStyles(document, null, theme);
  const controls = [
    ['button class="quiet-button"', "surface", "ink"],
    ['button class="primary-button"', "action-bg", "action-ink"],
    ['button class="danger-button"', "danger-bg", "danger"],
    ['button class="primary-button danger-button"', "danger-bg", "danger"],
    ['input class="control-field" type="text"', "canvas", "ink"],
    ['input class="control-field" type="number"', "canvas", "ink"],
    ['select class="control-field"', "canvas", "ink"],
    ['textarea class="control-field"', "canvas", "ink"],
    ['input class="choice-input" type="checkbox"'],
    ['input class="choice-input" type="radio"'],
  ];
  for (const [attributes, background, foreground] of controls) {
    const label = `${theme} ${attributes}`;
    document.body.innerHTML = `<${attributes}>`;
    const element = document.body.firstElementChild;
    element.focus();
    const style = window.getComputedStyle(element);
    assert.equal(style.outlineStyle, "solid", label);
    assert.equal(style.outlineColor, tokens["action-bg"], label);
    if (background) {
      assert.equal(style.backgroundColor, tokens[background], label);
      assert.equal(style.color, tokens[foreground], label);
      assert.equal(style.borderRadius, "6px", label);
      assert.equal(style.minHeight, "36px", label);
      if (element.localName === "button") {
        assert.equal(style.display, "inline-flex", label);
        assert.equal(style.cursor, "pointer", label);
        assert.equal(style.padding, "8px 12px", label);
      } else {
        assert.equal(style.width, "100%", label);
        assert.equal(style.padding, "9px 10px", label);
        if (element.localName === "select") assert.equal(style.height, "36px", label);
      }
    } else {
      assert.equal(style.accentColor, tokens["action-bg"], label);
      assert.equal(style.width, "16px", label);
      assert.equal(style.height, style.width, label);
      assert.equal(style.flexShrink, "0", label);
    }
    const disabled = element.cloneNode();
    disabled.disabled = true;
    document.body.append(disabled);
    const dimmed = window.getComputedStyle(disabled);
    assert.equal(dimmed.cursor, "not-allowed", label);
    assert.equal(dimmed.opacity, "0.55", label);
  }

  // The scoped rules come first to exercise specificity independent of load order.
  const scoped = document.createElement("style");
  scoped.textContent = `
    .toolbar .quiet-button { padding: 2px; min-height: 22px; }
    .toolbar { --control-min-height: 28px; }
    .toolbar .custom { height: 32px; }
  `;
  document.head.prepend(scoped);
  document.body.innerHTML = `<div class="toolbar"><button class="quiet-button"></button>
    <select></select><select class="custom"></select><select multiple></select><select size="3"></select></div>
    <button aria-label="Pan"></button><input type="range"><input type="color"><input type="file">`;
  const [menu, custom, multiple, rows] = document.querySelectorAll("select");
  assert.equal(window.getComputedStyle(menu).height, "28px");
  assert.equal(window.getComputedStyle(custom).height, "32px");
  for (const list of [multiple, rows]) assert.notEqual(window.getComputedStyle(list).height, "28px");
  const compact = window.getComputedStyle(document.querySelector(".quiet-button"));
  assert.equal(compact.padding, "2px");
  assert.equal(compact.minHeight, "22px");
  for (const element of document.querySelectorAll("button[aria-label], input")) {
    const style = window.getComputedStyle(element);
    assert.notEqual(style.borderRadius, "6px", element.outerHTML);
    assert.notEqual(style.width, "100%", element.outerHTML);
  }
  await window.happyDOM.close();
}
console.log("Shared buttons, fields, choices and scoped overrides passed in both themes");
