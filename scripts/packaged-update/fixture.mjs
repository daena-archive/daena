import assert from "node:assert/strict";
import fs from "node:fs";
import https from "node:https";
import path from "node:path";
import { once } from "node:events";
import { versionCore } from "../apply-release-version.mjs";

export function versions(root) {
  const core = versionCore(JSON.parse(fs.readFileSync(path.join(root, "package.json"))).version);
  return { from: core + "-beta.1", to: core + "-beta.3" };
}

// Fail on drift instead of silently building a fixture that talks to GitHub.
function patch(file, anchor, replacement) {
  const parts = fs.readFileSync(file, "utf8").split(anchor);
  assert.equal(parts.length, 2, `Expected one ${anchor} in ${file}`);
  fs.writeFileSync(file, parts.join(replacement));
}

export function stage(root, work, origin, identifier, productName) {
  const native = path.join(work, "src-tauri");
  for (const file of [
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "crates",
    "docs/maps/atlas/styles",
    "packages",
    "schemas",
    "build",
    "src-tauri",
  ]) {
    fs.cpSync(path.join(root, file), path.join(work, file), {
      recursive: true,
      filter: (source) => !["node_modules", "target", "gen", ".git"].includes(path.basename(source)),
    });
  }

  // Only the copied network clients trust this run's loopback certificate.
  // Keep HTTPS, package eligibility, signature checks and install code intact.
  const feed = path.join(native, "src/app_update.rs");
  patch(feed, "https://api.github.com/repos/daena-archive/daena/releases?per_page=100", origin + "/feed");
  patch(feed, '"https://github.com/daena-archive/daena/releases"', '"' + origin + '/releases"');
  const trust =
    '.no_proxy().tls_certs_only([reqwest::Certificate::from_pem(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../root.pem"))).unwrap()])';
  const download = path.join(native, "src/app_update/download.rs");
  patch(feed, "reqwest::blocking::Client::builder()", "reqwest::blocking::Client::builder()" + trust);
  patch(download, ".https_only(true)", ".https_only(true)" + trust);
  patch(
    download,
    "use tauri_plugin_updater::Error::*;",
    'use tauri_plugin_updater::Error::*; eprintln!("Fixture updater result: {error:?}");',
  );

  // An NSIS update starts a new process. Record both native versions and
  // process IDs in the same private directory even after the runner's child exits.
  const result = path.join(work, "progress.jsonl");
  const setup = "app_update::download::setup(app)?;";
  const shell = path.join(native, "src/lib.rs");
  const handler = ".invoke_handler(tauri::generate_handler![";
  const windows = process.platform === "win32";
  patch(shell, handler, handler + (windows ? "fixture_case,fixture_peer," : "fixture_case,"));
  if (windows) {
    // Run a second copy of this exact installed executable. Stop before
    // WebView2 initialization so the peer never opens the test project.
    const flag = JSON.stringify(path.join(work, "peer.running"));
    patch(
      path.join(native, "src/main.rs"),
      "fn main() {",
      `fn main() {
      if std::env::var_os("DAENA_FIXTURE_PEER").is_some() {
        for _ in 0..600 {
          if !std::path::Path::new(${flag}).exists() { return; }
          std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::process::exit(1);
      }`,
    );
    fs.appendFileSync(
      shell,
      `
      #[tauri::command]
      fn fixture_peer(start: bool) {
        static PEER: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);
        let mut peer = PEER.lock().unwrap();
        if start {
          std::fs::write(${flag}, b"").unwrap();
          *peer = Some(std::process::Command::new(std::env::current_exe().unwrap())
            .env("DAENA_FIXTURE_PEER", "1").spawn().unwrap());
        } else {
          let mut child = peer.take().unwrap();
          assert!(child.try_wait().unwrap().is_none());
          std::fs::remove_file(${flag}).unwrap();
          assert!(child.wait().unwrap().success());
        }
      }
    `,
    );
  }
  fs.appendFileSync(
    shell,
    `
    #[tauri::command]
    fn fixture_case() -> String {
      std::env::var("DAENA_FIXTURE_CASE").unwrap_or_default()
    }
  `,
  );
  patch(
    shell,
    setup,
    setup +
      `
    tauri::Listener::listen(app, "fixture-progress", |event| {
      use std::io::Write;
      let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap();
      let line = serde_json::json!([crate::version::current(), std::process::id(), payload["step"]]);
      let mut log = std::fs::OpenOptions::new().append(true).create(true).open(${JSON.stringify(result)}).unwrap();
      writeln!(log, "{}", line).unwrap();
      if payload["done"] == true { std::process::exit(0); }
    });`,
  );

  const configFile = path.join(native, "tauri.conf.json");
  const config = JSON.parse(fs.readFileSync(configFile));
  config.identifier = identifier;
  config.productName = productName;
  delete config.build.beforeBuildCommand;
  config.plugins ??= {};
  config.plugins.updater = {
    pubkey: fs.readFileSync(path.join(work, "test.key.pub"), "utf8").trim(),
    requireSignedVersion: true,
  };
  fs.writeFileSync(configFile, JSON.stringify(config));

  const args = {
    ...versions(work),
    windows,
    project: path.join(work, "FixtureStory"),
    attachment: path.join(work, "notes.txt"),
  };
  fs.writeFileSync(args.attachment, "test attachment");
  const driver = fs.readFileSync(new URL("driver.js", import.meta.url), "utf8");
  fs.writeFileSync(path.join(work, "build/fixture.js"), driver + "\nexercise(" + JSON.stringify(args) + ");");
  patch(path.join(work, "build/index.html"), "</body>", '<script src="/fixture.js"></script></body>');
  return result;
}

export function localRelease(work, run) {
  // Generate a short-lived CA and leaf without changing the system trust store.
  const cert = ["-newkey", "rsa:2048", "-nodes", "-subj", "/CN=DaenaFixture"];
  fs.writeFileSync(
    path.join(work, "ca.cnf"),
    "[req]\ndistinguished_name=dn\nx509_extensions=ca\n[dn]\n[ca]\nbasicConstraints=critical,CA:TRUE\n",
  );
  run("openssl", [
    "req",
    "-x509",
    ...cert,
    "-days",
    "1",
    "-config",
    "ca.cnf",
    "-keyout",
    "root.key",
    "-out",
    "root.pem",
  ]);
  run("openssl", ["req", "-new", ...cert, "-keyout", "tls.key", "-out", "tls.csr"]);
  fs.writeFileSync(
    path.join(work, "ext"),
    "subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n",
  );
  run("openssl", [
    "x509",
    "-req",
    "-in",
    "tls.csr",
    "-CA",
    "root.pem",
    "-CAkey",
    "root.key",
    "-CAcreateserial",
    "-days",
    "1",
    "-extfile",
    "ext",
    "-out",
    "tls.pem",
  ]);
  const read = (file) => fs.readFileSync(path.join(work, file));
  return https.createServer({ key: read("tls.key"), cert: read("tls.pem") });
}

export async function listen(server) {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return "https://127.0.0.1:" + server.address().port;
}

export function serve(server, origin, target, version, payload) {
  const name = path.basename(payload);
  const tag = "v" + version;
  const base = "/releases/download/" + tag + "/";
  const signature = fs.readFileSync(payload + ".sig", "utf8").trim();
  const platforms = { [target]: { url: origin + base + name, signature } };
  const manifest = JSON.stringify({ version, platforms });
  const size = fs.statSync(payload).size;
  const assets = [
    { name, size, state: "uploaded" },
    { name: "updater.json", size: Buffer.byteLength(manifest), state: "uploaded" },
  ];
  const feed = JSON.stringify([
    { tag_name: tag, draft: false, prerelease: true, html_url: origin + "/releases/tag/" + tag, assets },
  ]);
  const requests = [];
  server.on("request", (req, res) => {
    console.log("Local release", req.url);
    requests.push(req.url);
    if (req.url === "/feed" || req.url === base + "updater.json") {
      res.setHeader("Content-Type", "application/json");
      res.end(req.url === "/feed" ? feed : manifest);
    } else if (req.url === base + name) {
      const corrupt = requests.filter((url) => url === req.url).length === 1;
      res.writeHead(200, { "Content-Length": size, "Content-Type": "application/octet-stream" });
      // Change one byte without changing length, then serve the original on retry.
      const stream = fs.createReadStream(payload);
      if (corrupt) stream.once("data", (chunk) => (chunk[0] ^= 1));
      stream.pipe(res);
    } else {
      res.writeHead(404).end();
    }
  });
  const sequence = ["/feed", base + "updater.json", base + name];
  return (count) => {
    if (count === 0) {
      assert.deepEqual(requests.splice(0), ["/feed"], "Manual fallback must not fetch a manifest or installer");
    } else if (count === 1) assert.deepEqual(requests.slice(0, sequence.length), sequence);
    else assert.deepEqual(requests, [...sequence, ...sequence]);
  };
}
