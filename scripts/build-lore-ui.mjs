import { resolve } from "node:path";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { finalizePluginBundle } from "./minify-plugin-bundle.mjs";
import { allModuleManifestDirs, pluginUiCatalogPlugin } from "./plugin-ui-catalog-plugin.mjs";

const root = resolve(import.meta.dirname, "..");
const outDir = process.env.LORE_UI_OUT ?? resolve(root, "src-tauri/plugin-assets/lore");

await build({
  configFile: false,
  root,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    pluginUiCatalogPlugin({
      roots: [
        "packages/modules/lore/src",
        "src/lib/entity-colors/presets.ts",
        "src/lib/entity-icons/catalog.ts",
        "src/lib/i18n/ui.ts",
        "packages/modules/map-action.ts",
        "packages/modules/plugin-i18n.ts",
        "packages/modules/projection-labels.ts",
        "packages/modules/relationship-copy.ts",
        "packages/modules/manifest-copy.ts",
        "packages/modules/ui-catalogs.ts",
      ],
      manifestDirs: allModuleManifestDirs(),
      extraKeys: ["Uncategorized"],
    }),
    svelte({ configFile: false, preprocess: vitePreprocess() }),
  ],
  resolve: {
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
      entry: resolve(root, "packages/modules/lore/src/plugin-main.ts"),
      formats: ["es"],
      fileName: () => "lore.js",
      cssFileName: "lore",
    },
    rollupOptions: {
      external: [],
      output: {
        inlineDynamicImports: true,
      },
    },
  },
});

await finalizePluginBundle(outDir, "lore");
