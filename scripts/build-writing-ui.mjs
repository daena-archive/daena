import { resolve } from "node:path";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { finalizePluginBundle } from "./minify-plugin-bundle.mjs";
import { pluginUiCatalogPlugin } from "./plugin-ui-catalog-plugin.mjs";

const root = resolve(import.meta.dirname, "..");
const outDir = process.env.WRITING_UI_OUT ?? resolve(root, "src-tauri/plugin-assets/writing");

await build({
  configFile: false,
  root,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    pluginUiCatalogPlugin({
      roots: [
        "packages/modules/writing/src",
        "packages/modules/plugin-i18n.ts",
        "packages/modules/ui-catalogs.ts",
        "src/lib/editor",
        "src/lib/entity-lifecycle",
        "src/lib/markdown",
        "src/lib/ai",
        "src/lib/i18n/ui.ts",
      ],
      manifestDirs: ["packages/modules/writing"],
    }),
    svelte({ configFile: false, preprocess: vitePreprocess() }),
  ],
  resolve: {
    alias: {
      $lib: resolve(root, "src/lib"),
    },
    extensionAlias: {
      ".js": [".ts", ".js"],
    },
  },
  build: {
    outDir,
    emptyOutDir: false,
    sourcemap: false,
    cssCodeSplit: false,
    minify: true,
    chunkSizeWarningLimit: 5000,
    lib: {
      entry: resolve(root, "packages/modules/writing/src/plugin-main.ts"),
      formats: ["es"],
      fileName: () => "writing.js",
      cssFileName: "writing",
    },
    rollupOptions: {
      external: [],
      output: {
        inlineDynamicImports: true,
      },
    },
  },
});

await finalizePluginBundle(outDir, "writing");
