import { execFileSync } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";

// happy-dom has no layout engine. Use the same WebKit engine as the macOS host.
const root = resolve(import.meta.dirname, "../..");
const outDir = resolve(root, "node_modules/.cache/split-layout");
await build({
  define: { "process.env.NODE_ENV": '"production"' },
  root,
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    {
      // Test the Tree panels independently of the worker. Projection tests run the real layout engine.
      name: "single-node-layout",
      load(id) {
        if (id.endsWith("/houses/elk.ts"))
          return "export const requestElkLayout = async graph => graph; export const terminateElkLayout = () => {};";
      },
    },
    svelte({ configFile: false, preprocess: vitePreprocess() }),
  ],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    emptyOutDir: true,
    lib: {
      entry: resolve(import.meta.dirname, "checks.js"),
      formats: ["iife"],
      name: "checks",
      fileName: () => "checks.js",
      cssFileName: "checks",
    },
  },
});
const page = resolve(outDir, "index.html");
await writeFile(
  page,
  `<!doctype html><meta charset="utf-8"><style>${await readFile(resolve(outDir, "checks.css"), "utf8")}</style>
<style>*{box-sizing:border-box}body{margin:0;font:14px system-ui}.location-view{container:workbench / inline-size;height:740px}</style>
<body><script>
window.errors = []; window.onerror = (message, file, line, col, error) => errors.push(message + ' at ' + line + ' ' + error?.stack?.slice(0,200));
window.onunhandledrejection = e => webkit.messageHandlers.result.postMessage(String(e.reason));
</script><script>${(await readFile(resolve(outDir, "checks.js"), "utf8")).replaceAll("</script", "<\\/script")}</script>`,
);
execFileSync("swift", [resolve(import.meta.dirname, "webkit.swift"), page], { stdio: "inherit" });
