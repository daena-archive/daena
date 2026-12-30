import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeReleaseVersion } from "./apply-release-version.mjs";

// The website uses the manual suffixes. Tauri uses darwin for macOS.
const targets = [
  ["windows-x86_64", "zip", "exe"],
  ["windows-aarch64", "zip", "exe"],
  ["macos-aarch64", "zip", "app.tar.gz"],
  ["linux-x86_64", "tar.gz", "AppImage"],
  ["linux-aarch64", "tar.gz", "AppImage"],
];

function decode(text) {
  const bytes = Buffer.from(text, "base64");
  if (!text || bytes.toString("base64") !== text) throw new Error("Invalid Tauri base64 data.");
  return bytes;
}

export function updaterKey(config) {
  const updater = config.plugins?.updater;
  if (updater === undefined) return null;
  if (!updater?.pubkey || updater.requireSignedVersion !== true) {
    throw new Error("Updater releases require a public key and requireSignedVersion.");
  }
  return decode(updater.pubkey);
}

function requireFiles(directory, names) {
  const actual = fs.readdirSync(directory);
  for (const name of names) {
    const stat = fs.lstatSync(path.join(directory, name), { throwIfNoEntry: false });
    if (!stat?.isFile() || !stat.size) throw new Error(`Missing or empty release file: ${name}`);
  }
  if (actual.length !== names.length) throw new Error(`Unexpected files in ${directory}.`);
}

export function prepareRelease(tag, directory, signatures, key) {
  const version = normalizeReleaseVersion(tag);
  if (tag !== `v${version}`) throw new Error("Expected a canonical v-prefixed release tag.");
  const manual = targets.map(([suffix, ext]) => `daena-${tag}-${suffix}.${ext}`);
  if (!key) {
    requireFiles(directory, manual);
    return;
  }
  const updates = targets.map(([suffix, , ext]) => `updater-${tag}-${suffix}.${ext}`);
  requireFiles(directory, [...manual, ...updates]);
  requireFiles(
    signatures,
    updates.map((name) => `${name}.sig`),
  );

  const work = fs.mkdtempSync(path.join(os.tmpdir(), "daena-verify-"));
  try {
    const pub = path.join(work, "public.key");
    const sig = path.join(work, "signature");
    fs.writeFileSync(pub, key);
    const platforms = {};
    for (const [index, name] of updates.entries()) {
      const signature = fs.readFileSync(path.join(signatures, `${name}.sig`), "utf8").trim();
      fs.writeFileSync(sig, decode(signature));
      // -Q prints only the authenticated comment after both signature checks.
      const comment = execFileSync("minisign", ["-Vm", path.join(directory, name), "-p", pub, "-x", sig, "-Q"], {
        encoding: "utf8",
      }).trimEnd();
      const [timestamp, file, signedVersion, ...extra] = comment.split("\t");
      if (
        !/^timestamp:\d+$/.test(timestamp) ||
        file !== `file:${name}` ||
        signedVersion !== `version:${version}` ||
        extra.length
      ) {
        throw new Error(`Signature does not identify ${name} at version ${version}.`);
      }
      const target = targets[index][0].replace(/^macos-/, "darwin-");
      platforms[target] = {
        url: `https://github.com/daena-archive/daena/releases/download/${tag}/${name}`,
        signature,
      };
    }
    fs.writeFileSync(path.join(directory, "updater.json"), JSON.stringify({ version, platforms }, null, 2) + "\n", {
      flag: "wx",
    });
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const key = updaterKey(JSON.parse(fs.readFileSync("src-tauri/tauri.conf.json", "utf8")));
  if (process.argv[2] === "enabled") console.log(Boolean(key));
  else prepareRelease(process.argv[2], "release-files", "signatures", key);
}
