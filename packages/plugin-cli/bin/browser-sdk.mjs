import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Webviews load local ES modules. Keep the generated starter and checked-in
// examples on the same SDK, including its relative imports and source maps.
export function copyBrowserSdk(destination) {
  const source = dirname(fileURLToPath(import.meta.resolve("@daena-archive/plugin-sdk")));
  mkdirSync(destination, { recursive: true });
  for (const name of ["index", "generated", "maps", "i18n", "theme"]) {
    const module = name === "index" ? "plugin-sdk" : name;
    copyFileSync(join(source, name + ".js"), join(destination, module + ".js"));
    copyFileSync(join(source, name + ".js.map"), join(destination, name + ".js.map"));
  }
}
