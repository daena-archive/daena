import type { PluginAppearance } from "../plugin-sdk/src/generated";
import { applyPluginAppearance } from "../plugin-sdk/src/theme";
import { applyThemeRoles, resolveAppliedTokens } from "../../src/lib/theme.ts";
import "../../src/lib/shell/appearance.css";

/** Each bundled webview has its own document. The SDK applies the public
 * tokens on host pushes. Derive the same local roles as the main window. */
export function initializePluginTheme(initial: PluginAppearance) {
  const root = document.documentElement;
  function update({ resolved, tokens }: PluginAppearance) {
    applyThemeRoles(resolved, resolveAppliedTokens(resolved, tokens), root);
  }
  applyPluginAppearance(initial, root);
  update(initial);
  window.addEventListener("daena:appearance", (event) => {
    const appearance = (event as CustomEvent<PluginAppearance>).detail;
    if (appearance?.resolved === "light" || appearance?.resolved === "dark") update(appearance);
  });
}
