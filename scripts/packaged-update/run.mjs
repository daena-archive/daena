import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { applyReleaseVersion } from "../apply-release-version.mjs";
import { listen, localRelease, serve, stage, versions } from "./fixture.mjs";

const root = path.resolve(import.meta.dirname, "../..");
const { from, to } = versions(root);
const { platform, arch } = process;
const mac = platform === "darwin";
const windows = platform === "win32";
const architecture = { arm64: "aarch64", x64: "x86_64" }[arch];
const target = `${windows ? "windows" : platform}-${architecture}`;
const bundle = mac ? "app" : windows ? "nsis" : "appimage";
const extension = mac ? "app.tar.gz" : windows ? "exe" : "AppImage";
assert.match(target, /^(darwin-aarch64|(linux|windows)-(aarch64|x86_64))$/);
if (process.argv[2]) assert.equal(target, process.argv[2], "Runner architecture mismatch");
if (windows)
  assert.equal(process.env.RUNNER_ENVIRONMENT, "github-hosted", "NSIS tests require a disposable hosted runner");

const id = randomBytes(8).toString("hex");
const identifier = "com.daena.fixture.x" + id;
const product = "DaenaFixture" + id;
// Tauri rejects symlinked executable paths on macOS, including /var -> /private/var.
const work = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), "daena-upgrade-"));
const env = { ...process.env };
for (const key of Object.keys(env)) {
  if (/^(TAURI_|APPLE_|WINDOWS_CERTIFICATE|CSC_|GH_TOKEN|GITHUB_TOKEN)/i.test(key)) delete env[key];
}
if (mac) env.APPLE_SIGNING_IDENTITY = "-";
// Release eligibility depends on debug_assertions being off. Skip expensive
// optimizer passes and keep this cache apart from the real release bundles.
env.CARGO_TARGET_DIR = path.join(root, "target/packaged-update");
env.CARGO_PROFILE_RELEASE_LTO = "false";
env.CARGO_PROFILE_RELEASE_OPT_LEVEL = "0";
env.CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16";
const run = (cmd, args, options) => execFileSync(cmd, args, { cwd: work, env, stdio: "pipe", ...options });
const signer = (...args) =>
  run("deno", ["run", "--no-config", "--no-lock", "-A", "npm:@tauri-apps/cli@2.13.1", "signer", ...args]);

function build(version) {
  console.log(`Building ${target} ${version}`);
  applyReleaseVersion(work, version);
  const cli = path.join(root, "node_modules/@tauri-apps/cli/tauri.js");
  run(process.execPath, [cli, "build", "--ci", "--bundles", bundle, "--", "--locked"], {
    stdio: "inherit",
    env: { ...env, DAENA_VERSION: version },
  });
  const dir = path.join(env.CARGO_TARGET_DIR, "release/bundle", mac ? "macos" : bundle);
  const files = fs
    .readdirSync(dir)
    .filter((file) => file.startsWith(product) && file.endsWith(mac ? ".app" : "." + extension));
  assert.equal(files.length, 1, `Expected one ${product} bundle in ${dir}`);
  const built = path.join(dir, files[0]);
  const out = path.join(work, version);
  fs.mkdirSync(out);
  const result = path.join(out, files[0]);
  fs.cpSync(built, result, { recursive: true });
  fs.rmSync(built, { recursive: true });
  if (mac) run("codesign", ["--verify", "--deep", "--strict", result]);
  return result;
}

async function launch(installer, log, verifyRequests, scenario) {
  const executable = mac ? path.join(installer, "Contents/MacOS/daena") : installer;
  const desktop = { ...env, DAENA_FIXTURE_CASE: scenario };
  if (platform === "linux") {
    for (const kind of ["DATA", "CACHE", "CONFIG", "STATE"]) desktop[`XDG_${kind}_HOME`] = path.join(work, kind);
  }
  fs.writeFileSync(log, "");
  const child = spawn(executable, [], { cwd: work, env: desktop, stdio: "inherit" });
  const exited = new Promise((resolve) => child.once("exit", resolve));
  let failed;
  child.on("error", (error) => (failed = error));
  const expected = scenario === "manual" ? ["manual"] : ["rejected", "verified", "deferred", "confirmed", "reopened"];
  if (windows) expected.splice(expected.indexOf("confirmed"), 0, "blocked");
  let seen = 0;
  let original;
  try {
    const deadline = Date.now() + 120000;
    while (Date.now() < deadline) {
      if (failed) throw failed;
      if (fs.existsSync(log)) {
        const lines = fs.readFileSync(log, "utf8").split("\n").slice(0, -1);
        for (const line of lines.slice(seen)) {
          const [version, pid, step] = JSON.parse(line);
          console.log(version, step);
          original ??= pid;
          assert.equal(step, expected[seen]);
          if (step === "manual") {
            verifyRequests(0);
            assert.equal(await exited, 0);
            return;
          }
          if (step === "rejected") verifyRequests(1);
          if (step === "verified" || step === "reopened") verifyRequests(2);
          assert.equal(version, step === "reopened" ? to : from);
          if (step === "reopened") {
            assert.notEqual(pid, original, "Expected a new process");
            return;
          }
          seen++;
        }
      }
      if ((child.exitCode !== null || child.signalCode) && seen < expected.length - 1) {
        throw Error("Application exited before " + expected[seen]);
      }
      await wait(100);
    }
    throw Error("Timed out waiting for " + expected[seen]);
  } finally {
    if (child.exitCode === null && !failed) {
      child.kill();
      await exited;
    }
  }
}

async function exercise(installer, log, verifyRequests) {
  const manual = (file) => launch(file, log, verifyRequests, "manual");
  if (mac) {
    const alias = path.join(work, "alias");
    fs.symlinkSync(path.dirname(installer), alias);
    console.log("Checking a symlinked macOS launch path");
    await manual(path.join(alias, path.basename(installer)));

    console.log("Checking a read-only disk image");
    const image = path.join(work, "fixture.dmg");
    const mount = path.join(work, "mounted");
    fs.mkdirSync(mount);
    run("hdiutil", ["create", "-srcfolder", path.dirname(installer), "-format", "UDZO", "-volname", product, image]);
    run("hdiutil", ["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, image]);
    try {
      await manual(path.join(mount, path.basename(installer)));
    } finally {
      run("hdiutil", ["detach", mount]);
    }
  } else if (platform === "linux") {
    fs.chmodSync(installer, 0o755);
  } else {
    run(installer, ["/S"], { timeout: 120000 });
    installer = path.join(env.LOCALAPPDATA, product, "daena.exe");
  }
  await launch(installer, log, verifyRequests, "upgrade");
}

let server;
try {
  signer("generate", "--ci", "-p", "disposable", "-w", "test.key");
  server = localRelease(work, run);
  const origin = await listen(server);
  const log = stage(root, work, origin, identifier, product);
  const installer = build(from);
  const update = build(to);
  const payload = path.join(work, `updater-v${to}-${target.replace("darwin", "macos")}.${extension}`);
  if (mac) {
    run("tar", ["-czf", payload, "-C", path.dirname(update), path.basename(update)], {
      env: { ...env, COPYFILE_DISABLE: "1" },
    });
  } else fs.copyFileSync(update, payload);
  signer("sign", "--app-version", to, "-f", "test.key", "-p", "disposable", payload);
  const verifyRequests = serve(server, origin, target, to, payload);
  await exercise(installer, log, verifyRequests);
  console.log(`Verified packaged upgrade on ${target} from ${from} to ${to}`);
} finally {
  server?.close();
  fs.rmSync(work, { recursive: true, force: true, maxRetries: 5 });
  if (mac) {
    for (const area of ["Application Support", "Caches", "WebKit", "HTTPStorages", "Preferences"]) {
      const file = identifier + (area === "Preferences" ? ".plist" : "");
      fs.rmSync(path.join(os.homedir(), "Library", area, file), { recursive: true, force: true });
    }
  }
}
