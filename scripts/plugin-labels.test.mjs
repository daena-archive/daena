#!/usr/bin/env node

import assert from "node:assert/strict";
import { capabilityDescription, capabilityLabel, groupPermissions } from "../src/lib/plugins/labels.ts";

assert.equal(capabilityLabel("entity.read"), "Read entries throughout this project");
assert.equal(capabilityLabel("schema.overlay"), "Customize types and fields");
assert.equal(capabilityLabel("ai.text.generate-structured"), "Request structured text assistance");
assert.equal(capabilityLabel("record.write:self"), "Create, edit or delete its own records");
assert.equal(
  capabilityLabel("service.call:daena.timeline.resolve-date"),
  "Call the daena.timeline.resolve-date service",
);
assert.equal(capabilityLabel("host.surface:daena.maps/editor@1"), "Use the daena.maps/editor@1 host surface");
assert.equal(
  capabilityLabel("event.publish:com.example.weather/forecast-updated@1"),
  "Publish com.example.weather/forecast-updated@1 events",
);
assert.equal(capabilityLabel("network:https://example.com"), "Make HTTPS requests to https://example.com");
assert.equal(capabilityLabel("clipboard.write"), "Write to the clipboard");
assert.match(capabilityDescription("entity.read"), /unpublished/);
assert.match(capabilityDescription("document.write"), /shared project/);
assert.match(capabilityDescription("record.write:self"), /delete .*own records/);
assert.equal(capabilityDescription("entity.delete").includes("confirm"), true);
assert.equal(capabilityDescription("ai.text.generate").includes("network"), true);
assert.notEqual(capabilityLabel("unknown.capability"), "");
assert.equal(capabilityLabel("unknown.capability"), "unknown.capability");

assert.deepEqual(groupPermissions([]), []);
assert.deepEqual(groupPermissions(["record.read:self", "entity.read", "record.write:self"]), [
  { scope: "read", items: ["entity.read"] },
  { scope: "own", items: ["record.read:self", "record.write:self"] },
]);
assert.deepEqual(
  groupPermissions([
    "event.publish:example/updated@1",
    "field.read:shared",
    "document.write",
    "clipboard.read",
    "unrecognized",
    "network:https://example.com",
    "relationship.write",
    "field.write:self",
    "ai.text.generate",
    "service.call:example/calendar@1",
  ]),
  [
    { scope: "change", items: ["document.write", "relationship.write"] },
    { scope: "read", items: ["field.read:shared"] },
    { scope: "own", items: ["field.write:self"] },
    { scope: "ai", items: ["ai.text.generate"] },
    { scope: "clipboard", items: ["clipboard.read"] },
    { scope: "network", items: ["network:https://example.com"] },
    { scope: "connect", items: ["event.publish:example/updated@1", "service.call:example/calendar@1"] },
    { scope: "other", items: ["unrecognized"] },
  ],
);
console.log("plugin capability labels and permission grouping checks passed");

const {
  installedReleaseState,
  matchesExtension,
  matchesRelease,
  missingVersionNotice,
  releaseLinks,
  sortedCatalog,
  updateCandidate,
} = await import("../src/lib/plugins/extensions.ts");
const packageUrl = "https://github.com/example/notes/releases/download/v1.0/notes.daenaplugin";
assert.deepEqual(releaseLinks(packageUrl), {
  source: "https://github.com/example/notes",
  release: "https://github.com/example/notes/releases/tag/v1.0",
});
assert.equal(releaseLinks(packageUrl.replace("github.com", "github.com.example.org")), null);
assert.equal(releaseLinks("file:///local"), null);
const entries = [
  { id: "a", name: "Apple", downloads: null },
  { id: "d", name: "Notes", downloads: 25 },
  { id: "b", name: "Berry", downloads: 0 },
  { id: "c", name: "Notes", downloads: 25 },
];
assert.deepEqual(
  sortedCatalog(entries, "downloads").map((e) => e.id),
  ["c", "d", "b", "a"],
);
assert.deepEqual(
  sortedCatalog(entries, "name").map((e) => e.id),
  ["a", "b", "c", "d"],
);
assert.equal(entries[0].id, "a");
const plugin = {
  name: "Continuity Tracker",
  id: "com.example.continuity",
  publisher: "Example Studio",
  distribution: { origin: "installed" },
  lifecycle: { state: "active" },
  dependencyState: { resolved: true },
  version: "1.0.0",
  enabled: true,
  selectedVersion: "1.0.0",
  installedVersions: [
    { version: "1.0.0", isSelected: true },
    { version: "1.1.0", isSelected: false, isActiveCandidate: true },
  ],
};
assert.ok(matchesExtension(plugin, "  TRACK ", "enabled", "installed"));
assert.ok(matchesExtension(plugin, "studio", "", ""));
assert.ok(!matchesExtension(plugin, "", "disabled", ""));
assert.ok(!matchesExtension(plugin, "", "", "bundled"));
assert.equal(updateCandidate(plugin)?.version, "1.1.0");
assert.equal(updateCandidate({ ...plugin, enabled: false }), undefined);
assert.equal(updateCandidate({ ...plugin, selectedVersion: null }), undefined);
console.log("extension filtering, discovery and update checks passed");

const [required, newer] = plugin.installedVersions;
const release = { id: plugin.id, publisher: plugin.publisher, version: newer.version, digest: "a".repeat(64) };
assert.ok(matchesRelease(release, plugin.id, { ...release, digest: release.digest.toUpperCase() }));
assert.ok(!matchesRelease(release, "another.plugin", release));
assert.ok(!matchesRelease(release, plugin.id, undefined));
assert.ok(!matchesRelease(release, plugin.id, { ...release, version: required.version }));
assert.ok(!matchesRelease(release, plugin.id, { ...release, publisher: "Another studio" }));
for (const digest of ["b".repeat(64), "", null, undefined]) {
  assert.ok(!matchesRelease({ ...release, digest }, plugin.id, release));
  assert.ok(!matchesRelease(release, plugin.id, { ...release, digest }));
}
const disabled = { ...plugin, enabled: false };
const missing = { ...disabled, version: newer.version, installedVersions: [newer] };
const warning = missingVersionNotice(missing);
assert.match(warning, /requires v1\.0\.0/);
assert.match(warning, /Install that version/);
assert.doesNotMatch(warning, /enable|Updates/i);
assert.equal(installedReleaseState(missing, newer.version), "missing");
assert.equal(installedReleaseState({ ...missing, enabled: true }, newer.version), "missing");
assert.equal(updateCandidate({ ...missing, enabled: true }), undefined);
for (const installedVersions of [[required], [required, newer], [newer, required]]) {
  const available = { ...disabled, installedVersions };
  assert.equal(missingVersionNotice(available), null);
  assert.equal(installedReleaseState(available, required.version), "enable");
}
assert.equal(installedReleaseState(disabled, newer.version), "other-version");
assert.equal(installedReleaseState(plugin, required.version), "enabled");
assert.equal(installedReleaseState(plugin, newer.version), "update");
assert.equal(installedReleaseState({ ...plugin, installedVersions: [required] }, newer.version), "unavailable");
const fresh = { ...missing, selectedVersion: null };
assert.equal(installedReleaseState(fresh, newer.version), "enable");
assert.equal(installedReleaseState({ ...fresh, dependencyState: { resolved: false } }, newer.version), "dependencies");
assert.equal(installedReleaseState({ ...fresh, lifecycle: { state: "quarantined" } }, newer.version), "quarantined");
assert.equal(installedReleaseState({ ...fresh, distribution: { origin: "bundled" } }, newer.version), "unavailable");
const theme = { ...fresh, themes: ["Night"], entrypoints: {}, schemas: [], templates: [], views: [], commands: [] };
assert.equal(installedReleaseState(theme, newer.version), "theme");
assert.equal(installedReleaseState({ ...theme, entrypoints: { ui: "ui.js" } }, newer.version), "enable");
for (const field of ["schemas", "templates", "records", "views", "commands", "importers"]) {
  assert.equal(installedReleaseState({ ...theme, [field]: [{}] }, newer.version), "enable");
}
assert.equal(missingVersionNotice({ ...missing, distribution: { origin: "bundled" } }), null);
console.log("extension installation feedback checks passed");
