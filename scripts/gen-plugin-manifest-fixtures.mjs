import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
// Overridable so a drift check can regenerate into a temp directory.
const outDir = process.env.DAENA_FIXTURES_OUT_DIR ?? join(root, "schemas", "fixtures", "manifest");
const lore = JSON.parse(readFileSync(join(root, "packages/modules/lore/manifest.json"), "utf8"));
const issues = {
  id: "issues",
  ownerScope: "project",
  schema: {
    type: "object",
    properties: { name: { type: "string" }, links: { type: "array" } },
    required: ["name", "links"],
  },
};

const fixtures = [
  {
    rule: "valid",
    expected: "accepted",
    mutate: (m) => m,
  },
  {
    rule: "project-collection",
    expected: "accepted",
    mutate: (m) => ({ ...m, records: [issues] }),
  },
  {
    rule: "project-collection-with-owner",
    expected: "rejected",
    mutate: (m) => ({ ...m, records: [{ ...issues, ownerEntityTypes: ["person"] }] }),
  },
  {
    rule: "project-collection-unique-per-owner",
    expected: "rejected",
    mutate: (m) => ({ ...m, records: [{ ...issues, uniquePerOwner: true }] }),
  },
  {
    rule: "new-project-default-null",
    expected: "rejected",
    mutate: (m) => {
      m.enabledForNewProjects = null;
      return m;
    },
  },
  {
    rule: "unknown-key",
    expected: "rejected",
    mutate: (m) => {
      m.unexpected = true;
      return m;
    },
  },
  {
    rule: "bad-version",
    expected: "rejected",
    mutate: (m) => {
      m.version = "1.0";
      return m;
    },
  },
  {
    rule: "bad-host-api",
    expected: "rejected",
    mutate: (m) => {
      m.hostApi = "banana";
      return m;
    },
  },
  {
    rule: "bad-package-path",
    expected: "rejected",
    mutate: (m) => {
      m.entrypoints.ui = "dist/./index.html";
      return m;
    },
  },
  {
    rule: "unknown-capability",
    expected: "rejected",
    mutate: (m) => {
      m.capabilities.push("fly.to");
      return m;
    },
  },
  {
    rule: "unowned-namespace",
    expected: "rejected",
    mutate: (m) => {
      m.namespaces = ["lore2"];
      return m;
    },
  },
  {
    rule: "field-unknown-entity-type",
    expected: "rejected",
    mutate: (m) => {
      m.schemas[0].fields[2].entityTypes = ["ghost"];
      return m;
    },
  },
  {
    rule: "duplicate-field-key",
    expected: "rejected",
    mutate: (m) => {
      m.schemas[0].fields.push(m.schemas[0].fields[0]);
      return m;
    },
  },
  {
    rule: "relationship-incomplete",
    expected: "rejected",
    mutate: (m) => {
      delete m.schemas[0].fields[3].targetEntityTypes;
      return m;
    },
  },
  {
    rule: "relationship-duplicate-target",
    expected: "rejected",
    mutate: (m) => {
      m.schemas[0].fields[3].targetEntityTypes = ["place", "place"];
      return m;
    },
  },
  {
    rule: "template-undeclared-field",
    expected: "rejected",
    mutate: (m) => {
      m.templates[0].fields.mystery = "";
      return m;
    },
  },
  {
    rule: "template-inapplicable-field",
    expected: "rejected",
    mutate: (m) => {
      m.templates[0].fields.region = "";
      return m;
    },
  },
  {
    rule: "template-bad-preset",
    expected: "rejected",
    mutate: (m) => {
      m.templates[0].fields.summary = 42;
      return m;
    },
  },
  {
    rule: "template-bad-required",
    expected: "rejected",
    mutate: (m) => {
      m.templates[0].requiredFields.push("mystery");
      return m;
    },
  },
  {
    rule: "duplicate-template-id",
    expected: "rejected",
    mutate: (m) => {
      m.templates.push(m.templates[0]);
      return m;
    },
  },
  {
    rule: "view-empty-title",
    expected: "rejected",
    mutate: (m) => {
      m.views.push({ id: "empty", title: "", components: [] });
      return m;
    },
  },
  {
    rule: "command-empty-title",
    expected: "rejected",
    mutate: (m) => {
      m.commands[0].title = "";
      return m;
    },
  },
  {
    rule: "theme-valid",
    expected: "accepted",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "Parchment",
          tokens: { light: { accent: "#b4773f" }, dark: { accent: "#c58a4a" } },
        },
      ];
      return m;
    },
  },
  {
    rule: "theme-unknown-token",
    expected: "rejected",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "Parchment",
          tokens: { light: { nope: "#ffffff" }, dark: { accent: "#c58a4a" } },
        },
      ];
      return m;
    },
  },
  {
    rule: "theme-bad-color",
    expected: "rejected",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "Parchment",
          tokens: { light: { accent: "red" }, dark: { accent: "#c58a4a" } },
        },
      ];
      return m;
    },
  },
  {
    rule: "theme-duplicate-id",
    expected: "rejected",
    mutate: (m) => {
      const pack = {
        id: "parchment",
        name: "Parchment",
        tokens: { light: { accent: "#b4773f" }, dark: { accent: "#c58a4a" } },
      };
      m.themes = [pack, { ...pack }];
      return m;
    },
  },
  {
    rule: "theme-missing-mode",
    expected: "rejected",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "Parchment",
          tokens: { light: { accent: "#b4773f" } },
        },
      ];
      return m;
    },
  },
  {
    rule: "theme-name-too-long",
    expected: "rejected",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "P".repeat(129),
          tokens: { light: { accent: "#b4773f" }, dark: { accent: "#c58a4a" } },
        },
      ];
      return m;
    },
  },
  {
    rule: "theme-contrast",
    expected: "rejected",
    mutate: (m) => {
      m.themes = [
        {
          id: "parchment",
          name: "Parchment",
          tokens: {
            light: { ink: "#fffefa", surface: "#fffefa" },
            dark: { accent: "#c58a4a" },
          },
        },
      ];
      return m;
    },
  },
];

mkdirSync(outDir, { recursive: true });
const index = [];
for (const fixture of fixtures) {
  const manifest = fixture.mutate(structuredClone(lore));
  const fileName = `${fixture.rule}.json`;
  writeFileSync(join(outDir, fileName), `${JSON.stringify(manifest, null, 2)}\n`);
  index.push({ rule: fixture.rule, file: fileName, expected: fixture.expected });
}
writeFileSync(join(outDir, "index.json"), `${JSON.stringify({ manifestVersion: 1, fixtures: index }, null, 2)}\n`);
console.log(`wrote ${fixtures.length} fixtures to ${outDir}`);
