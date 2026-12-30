import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { prepareRelease, updaterKey } from "./updater-release.mjs";

const work = fs.mkdtempSync(path.join(os.tmpdir(), "daena-release-"));
const files = path.join(work, "release-files");
const signatures = path.join(work, "signatures");
const manifest = path.join(files, "updater.json");
const tag = "v0.1.0-beta.2";
const version = tag.slice(1);
const targets = {
  "windows-x86_64": "windows-x86_64.exe",
  "windows-aarch64": "windows-aarch64.exe",
  "darwin-aarch64": "macos-aarch64.app.tar.gz",
  "linux-x86_64": "linux-x86_64.AppImage",
  "linux-aarch64": "linux-aarch64.AppImage",
};

// Run the same signer as CI with a disposable key, never a developer's credentials.
function signer(...args) {
  const env = { ...process.env };
  for (const name of Object.keys(env)) if (name.startsWith("TAURI_SIGNING_")) delete env[name];
  execFileSync("deno", ["run", "--no-config", "--no-lock", "-A", "npm:@tauri-apps/cli@2.13.1", "signer", ...args], {
    cwd: work,
    env,
  });
}

function sign(name, releaseVersion) {
  const payload = path.join(files, name);
  signer("sign", "--app-version", releaseVersion, "-f", "test.key", "-p", "disposable", payload);
  fs.renameSync(payload + ".sig", path.join(signatures, name + ".sig"));
}

try {
  fs.mkdirSync(files);
  fs.mkdirSync(signatures);
  assert.equal(updaterKey({}), null);
  assert.throws(() => updaterKey({ plugins: { updater: {} } }), /public key/);
  const manual = [
    "windows-x86_64.zip",
    "windows-aarch64.zip",
    "macos-aarch64.zip",
    "linux-x86_64.tar.gz",
    "linux-aarch64.tar.gz",
  ];
  for (const suffix of manual) fs.writeFileSync(path.join(files, `daena-${tag}-${suffix}`), suffix);
  prepareRelease(tag, files, signatures, null);
  assert.equal(fs.existsSync(manifest), false);

  signer("generate", "--ci", "-p", "disposable", "-w", "test.key");
  const pubkey = fs.readFileSync(path.join(work, "test.key.pub"), "utf8").trim();
  const key = updaterKey({ plugins: { updater: { pubkey, requireSignedVersion: true } } });
  const prepare = () => prepareRelease(tag, files, signatures, key);
  assert.throws(prepare, /Missing or empty/);
  const names = Object.values(targets).map((suffix) => `updater-${tag}-${suffix}`);
  for (const name of names) fs.writeFileSync(path.join(files, name), name);
  assert.throws(prepare, /\.sig/);
  assert.throws(() => prepareRelease(tag, files, signatures, null), /Unexpected/);
  const [first, second] = names;
  for (const name of names) sign(name, name === first ? "0.1.0-beta.1" : version);
  assert.throws(prepare, /does not identify/);
  sign(first, version);

  // Moving a valid signature together with its bytes must still fail.
  const payload = path.join(files, first);
  const sig = path.join(signatures, first + ".sig");
  const original = fs.readFileSync(sig);
  fs.copyFileSync(path.join(files, second), payload);
  assert.throws(prepare, /minisign/);
  fs.copyFileSync(path.join(signatures, second + ".sig"), sig);
  assert.throws(prepare, /does not identify/);
  assert.equal(fs.existsSync(manifest), false);
  fs.writeFileSync(payload, first);
  fs.writeFileSync(sig, original);
  prepare();

  const result = JSON.parse(fs.readFileSync(manifest, "utf8"));
  assert.equal(result.version, version);
  assert.deepEqual(Object.keys(result.platforms).sort(), Object.keys(targets).sort());
  for (const [platform, suffix] of Object.entries(targets)) {
    const name = `updater-${tag}-${suffix}`;
    assert.deepEqual(result.platforms[platform], {
      url: `https://github.com/daena-archive/daena/releases/download/${tag}/${name}`,
      signature: fs.readFileSync(path.join(signatures, name + ".sig"), "utf8").trim(),
    });
  }
  assert.equal(fs.readdirSync(files).length, 11);
  console.log("Manual and signed release checks passed.");
} finally {
  fs.rmSync(work, { recursive: true, force: true });
}
