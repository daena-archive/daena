import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createPluginRpcClient, PluginRpcException } from "../packages/plugin-sdk/dist/index.js";
import { FakePluginHost, FakePluginLifecycleHost } from "../packages/plugin-test-host/dist/index.js";

const fixture = JSON.parse(readFileSync("examples/plugins/ui/manifest.json", "utf8"));
const manifest = {
  ...fixture,
  capabilities: ["record.read:self", "record.write:self", "relationship.read"],
  records: [
    {
      id: "issues",
      ownerScope: "project",
      schema: {
        type: "object",
        properties: { name: { type: "string" }, links: { type: "array" }, status: { type: "string" } },
        required: ["name", "links", "status"],
        additionalProperties: false,
      },
    },
  ],
};
const host = new FakePluginHost({ manifest });
const first = host.client();
const second = host.client();
const collection = "issues";
const input = {
  collection,
  id: crypto.randomUUID(),
  value: { name: "Mara crossed the bridge", links: ["mara", "bridge"], status: "open" },
};
const check = (code) => (e) => e instanceof PluginRpcException && e.code === code;
const reader = new FakePluginHost({ manifest, grants: ["record.read:self"] });
const edit = { id: "a", expectedRevision: "", value: input };
const copyDraft = await reader.client().changeDraft(edit);
assert.deepEqual(await reader.client().listDrafts(), [copyDraft]);
await assert.rejects(reader.client().changeDraft(edit), check("revision-conflict"));
assert.deepEqual(await reader.client().listRecords({ collection }), []);
await reader.client().changeDraft({ ...edit, expectedRevision: copyDraft.revision, value: null });
assert.deepEqual(await reader.client().listDrafts(), []);
await assert.rejects(new FakePluginHost({ manifest, grants: [] }).client().listDrafts(), check("capability-denied"));
const request = { requestId: crypto.randomUUID() };
const issue = await first.createRecord(input, request);
assert.equal(issue.moduleId, manifest.id);
assert.equal(issue.id, input.id);
assert.equal("ownerEntityId" in issue, false);
assert.ok(issue.createdAt && issue.updatedAt && issue.revision);
assert.deepEqual(await first.createRecord(input, request), issue);
await assert.rejects(first.createRecord({ ...input, id: crypto.randomUUID() }, request), check("request-id-reuse"));
const [copy] = await second.listRecords({ collection });
assert.deepEqual(copy, issue);
copy.value.status = "resolved";
assert.deepEqual(await first.listRecords({ collection, status: "open" }), [issue]);
const update = { ...input, expectedRevision: copy.revision, value: copy.value };
const saved = await second.updateRecord(update);
assert.notEqual(saved.revision, issue.revision);
await assert.rejects(first.updateRecord(update), check("revision-conflict"));
await assert.rejects(
  first.deleteRecord({ collection, id: issue.id, expectedRevision: issue.revision }),
  check("revision-conflict"),
);
await first.createRecord({ collection, value: { ...input.value, name: "Another crossing" } });
assert.deepEqual(await first.listRecords({ collection, offset: 1, limit: 1 }), [saved]);
await first.deleteRecord({ collection, id: issue.id, expectedRevision: saved.revision });
assert.deepEqual(await second.listRecords({ collection, status: "resolved" }), []);
const other = new FakePluginHost({ manifest, projectId: "B", grants: ["record.read:self"] }).client();
assert.deepEqual(await other.listRecords({ collection }), []);
await assert.rejects(other.createRecord(input), check("capability.denied"));
await assert.rejects(first.listRecords({ collection: "unknown" }), check("record.undeclared"));
await assert.rejects(first.listRecords({ collection, ownerEntityId: "mara" }), check("payload.invalid"));
for (const value of [
  {},
  { ...input.value, links: "bad" },
  { ...input.value, extra: true },
  { ...input.value, name: "x".repeat(65536) },
]) {
  await assert.rejects(first.createRecord({ collection, value }), check("record.invalid"));
}

const relationship = {
  id: "link",
  source_id: "mara",
  target_id: "bridge",
  relationship_type: "visits",
  metadata: "{}",
  revision: "r1",
};
const client = createPluginRpcClient({
  async call(method, payload) {
    assert.equal(method, "relationship.list");
    assert.deepEqual(payload, { entityId: "mara" });
    return [relationship];
  },
});
assert.deepEqual(await client.listRelationships("mara"), [
  { id: "link", sourceId: "mara", targetId: "bridge", relationshipType: "visits", metadata: "{}", revision: "r1" },
]);

const lifecycle = new FakePluginLifecycleHost();
const old = { ...manifest, migrations: [] };
const migrated = { ...manifest, version: "2.0.0" };
lifecycle.install(old);
lifecycle.install(migrated);
assert.equal(lifecycle.snapshot(old.id).enabled, false);
assert.equal(lifecycle.snapshot(old.id).dataPresent, false);
lifecycle.enable(old.id);
assert.throws(() => lifecycle.rollback(old.id, migrated.version), /matching pre-upgrade/);
lifecycle.upgrade(old.id, migrated.version);
assert.throws(() => lifecycle.rollback(old.id, old.version), /restore/);
assert.equal(lifecycle.snapshot(old.id).selectedVersion, migrated.version);
lifecycle.disable(old.id);
lifecycle.uninstallCode(old.id, migrated.version);
assert.equal(lifecycle.snapshot(old.id).selectedVersion, null);
assert.equal(lifecycle.snapshot(old.id).dataPresent, true);
console.log("project record, relationship and lifecycle checks passed");
