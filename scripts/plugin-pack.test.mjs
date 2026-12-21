#!/usr/bin/env node

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const workspace = resolve(import.meta.dirname, "..");
const packDir = mkdtempSync(join(tmpdir(), "daena-plugin-pack-"));
const consumer = mkdtempSync(join(tmpdir(), "daena-plugin-consumer-"));
const packedSchema = join(workspace, "packages/plugin-cli/schema");

function run(command, args, cwd) {
  return execFileSync(command, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
}

try {
  for (const name of ["@daena-archive/plugin-sdk", "@daena-archive/plugin-cli", "@daena-archive/plugin-test-host"]) {
    run("npm", ["pack", "-w", name, "--pack-destination", packDir], workspace);
  }
  const tarballs = readdirSync(packDir)
    .filter((name) => name.endsWith(".tgz"))
    .sort();
  assert.equal(tarballs.length, 3);
  const cliTarball = tarballs.find((name) => name.includes("plugin-cli"));
  assert.ok(cliTarball);
  const listing = run("tar", ["tzf", join(packDir, cliTarball)], workspace);
  assert.match(listing, /schema\/plugin-manifest-v1\.json/);
  run("tar", ["xzf", join(packDir, cliTarball), "-C", packDir, "package/schema/plugin-manifest-v1.json"], workspace);
  assert.equal(
    readFileSync(join(packDir, "package/schema/plugin-manifest-v1.json"), "utf8"),
    readFileSync(join(workspace, "schemas/plugin-manifest-v1.json"), "utf8"),
  );

  writeFileSync(
    join(consumer, "package.json"),
    `${JSON.stringify({ name: "outside-plugin", private: true, type: "module" }, null, 2)}\n`,
  );
  run(
    "npm",
    ["install", "--prefer-offline", "--no-fund", "--no-audit", ...tarballs.map((name) => join(packDir, name))],
    consumer,
  );

  // Installing local tarballs can mask an outdated dependency if npm also
  // resolves a second SDK from the registry. Check the published metadata.
  const installed = (name) =>
    JSON.parse(readFileSync(join(consumer, "node_modules/@daena-archive", name, "package.json"), "utf8"));
  const sdk = installed("plugin-sdk");
  for (const name of ["plugin-cli", "plugin-test-host"]) {
    const tool = installed(name);
    assert.equal(tool.version, sdk.version, name + " release version");
    assert.equal(tool.dependencies[sdk.name], sdk.version, name + " SDK pin");
  }

  const cli = join(consumer, "node_modules/@daena-archive/plugin-cli/bin/daena-plugin.mjs");
  assert.match(run(process.execPath, [cli, "--help"], consumer), /daena-plugin sign/);
  const pluginDir = join(consumer, "my-plugin");
  run(process.execPath, [cli, "init", pluginDir, "--id", "com.example.outside"], consumer);
  // External authors must be able to package project-scoped collections with the shipped schema.
  const manifestPath = join(pluginDir, "manifest.json");
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  manifest.capabilities.push("record.read:self", "record.write:self");
  manifest.records = [
    {
      id: "issues",
      ownerScope: "project",
      schema: {
        type: "object",
        properties: { note: { type: "string" } },
        required: ["note"],
        additionalProperties: false,
      },
    },
  ];
  writeFileSync(manifestPath, JSON.stringify(manifest));
  const archive = join(consumer, "issues.daenaplugin");
  const key = join(consumer, "test.ed25519.json");
  run(process.execPath, [cli, "migration", "validate", pluginDir], consumer);
  run(process.execPath, [cli, "package", pluginDir, "--output", archive], consumer);
  run(process.execPath, [cli, "keygen", "--output", key], consumer);
  run(process.execPath, [cli, "sign", archive, "--key", key], consumer);
  assert.equal(JSON.parse(run(process.execPath, [cli, "validate", archive], consumer)).ok, true);
  const validated = JSON.parse(run(process.execPath, [cli, "validate", pluginDir], consumer));
  assert.equal(validated.ok, true);
  assert.equal(validated.id, "com.example.outside");

  writeFileSync(
    join(consumer, "smoke.mjs"),
    `import { readFileSync } from "node:fs";
import { FakePluginHost } from "@daena-archive/plugin-test-host";
import { createPluginRpcClient } from "./my-plugin/dist/ui/plugin-sdk.js";

const manifest = JSON.parse(readFileSync("my-plugin/manifest.json", "utf8"));
const host = new FakePluginHost({ manifest, grants: manifest.capabilities });
const client = createPluginRpcClient(host);
const bootstrap = await client.bootstrap();
if (bootstrap.pluginId !== manifest.id) throw new Error("bootstrap identity mismatch");
if (!bootstrap.optionalFeatures.includes("drafts@1")) throw new Error("missing draft support");
const draft = await client.changeDraft({ id: "issue", expectedRevision: "", value: { note: "Edit" } });
const [copy] = await client.listDrafts();
if (copy.revision !== draft.revision || copy.value.note !== "Edit") throw new Error("draft mismatch");
await client.changeDraft({ id: copy.id, expectedRevision: copy.revision, value: null });
if ((await client.listDrafts()).length) throw new Error("draft not discarded");
const created = await client.createRecord({ collection: "issues", value: { note: "Crossing" } });
const [row] = await client.listRecords({ collection: "issues" });
if (row.id !== created.id || row.value.note !== "Crossing") throw new Error("record mismatch");
console.log("ok");
`,
  );
  assert.match(run(process.execPath, ["smoke.mjs"], consumer), /^ok$/m);
  writeFileSync(
    join(consumer, "records.mts"),
    `
import type { PluginRpcClient, PluginRecord } from "@daena-archive/plugin-sdk";
declare const client: PluginRpcClient;
const collection = "issues";
const issue: PluginRecord<{note: string}> = await client.createRecord({collection, value: {note: "Crossing"}});
const [row] = await client.listRecords<{note: string}>({collection});
const next = await client.updateRecord({collection, id: issue.id, value: row.value, expectedRevision: row.revision});
next.value.note.toUpperCase();
// @ts-expect-error the host requires an expected revision
await client.deleteRecord({collection, id: issue.id});
`,
  );
  run(
    process.execPath,
    [
      join(workspace, "node_modules/typescript/bin/tsc"),
      "--noEmit",
      "--strict",
      "--module",
      "NodeNext",
      "--target",
      "ES2022",
      "records.mts",
    ],
    consumer,
  );
  console.log("plugin pack-outside-monorepo checks passed");
} finally {
  rmSync(packDir, { recursive: true, force: true });
  rmSync(consumer, { recursive: true, force: true });
  rmSync(packedSchema, { recursive: true, force: true });
}
