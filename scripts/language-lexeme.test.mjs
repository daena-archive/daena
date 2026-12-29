import assert from "node:assert/strict";
import {
  lexiconExport,
  lexemeContentKey,
  lexemeOption,
  resolveImportedForms,
  normalizeLexeme,
  parseLexiconImport,
  serializeLexeme,
} from "../packages/modules/language/src/lexeme.ts";

const legacy = normalizeLexeme({
  lemma: " sol ",
  meanings: ["sun", "day"],
  pronunciation: "sol",
  example: { text: "sol oritur", translation: "the sun rises" },
});
assert.equal(legacy.lemma, "sol");
assert.equal(legacy.senses.length, 2);
assert.equal(legacy.senses[0].gloss, "sun");
assert.equal(legacy.senses[0].examples[0].text, "sol oritur");
assert.equal(legacy.pronunciations[0].value, "sol");
assert.deepEqual(legacy.meanings, ["sun", "day"]);

const exported = lexiconExport("Asteri", [legacy]);
const imported = parseLexiconImport(exported);
assert.equal(imported.length, 1);
assert.equal(lexemeContentKey(imported[0]), lexemeContentKey(legacy));
const key = (lemma, gloss) => lexemeContentKey(normalizeLexeme({ lemma, meanings: [gloss] }));
assert.equal(key("zara", "tower"), key("zara", "tower"));
assert.notEqual(key("zara", "tower"), key("zara", "Tower"));
assert.notEqual(key("zara", "tower"), key("zara", "gate"));
assert.equal(imported[0].senses[1].gloss, "day");
assert.equal(serializeLexeme(imported[0]).lemma, "sol");

const wrapped = parseLexiconImport(JSON.stringify({ records: [{ value: { lemma: "luna", meanings: ["moon"] } }] }));
assert.equal(wrapped[0].senses[0].gloss, "moon");

const prefix = "a".repeat(500);
assert.equal(parseLexiconImport(JSON.stringify([{ lemma: prefix }]))[0].lemma, prefix);
assert.throws(
  () => parseLexiconImport(JSON.stringify([{ lemma: prefix + "b" }, { lemma: prefix + "c" }])),
  /row 1.*500.*row 2/i,
);
assert.throws(
  () => parseLexiconImport(JSON.stringify([{ lemma: "isla" }, { lemma: "" }, { lemma: "echo" }])),
  /row 2.*lemma/i,
);
const pinned = normalizeLexeme({
  lemma: "tori",
  paradigmId: "verbs",
  forms: [{ form: "tava", pronunciation: "tav", provenance: "override", paradigmId: "verbs", slotId: "past" }],
});
const detached = resolveImportedForms(pinned, new Map());
assert.equal(detached.detached, true);
const roundtrip = parseLexiconImport(lexiconExport("Tide", [detached.word]))[0];
assert.equal(roundtrip.paradigmId, undefined);
assert.equal(roundtrip.forms[0].slotId, undefined);
assert.equal(roundtrip.forms[0].paradigmId, undefined);
assert.equal(roundtrip.forms[0].form, "tava");
assert.equal(roundtrip.forms[0].pronunciation, "tav");
assert.equal(roundtrip.forms[0].provenance, "authored");
assert.equal(resolveImportedForms(pinned, new Map([["verbs", new Set(["past"])]])).detached, false);
for (const gloss of ["wave", "moon"]) {
  const label = lexemeOption({ id: gloss, value: normalizeLexeme({ lemma: "nara", meanings: [gloss] }) });
  assert.ok(label.includes(gloss) && label.includes("nara"));
}
console.log("language lexeme helpers ok");
