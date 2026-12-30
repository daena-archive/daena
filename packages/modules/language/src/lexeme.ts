export type LexemeExample = {
  id: string;
  text: string;
  translation?: string;
};

export type LexemeSense = {
  id: string;
  gloss?: string;
  definition?: string;
  usageNotes?: string;
  examples: LexemeExample[];
};

export type LexemeForm = {
  id: string;
  form: string;
  kind?: string;
  pronunciation?: string;
  provenance?: "authored" | "override";
  paradigmId?: string;
  slotId?: string;
};

export type LexemePronunciation = {
  id: string;
  value: string;
  note?: string;
};

export type LexemeValue = {
  lemma: string;
  partOfSpeech?: string;
  status?: string;
  tags: string[];
  etymology?: string;
  sourceNotes?: string;
  notes?: string;
  meanings: string[];
  pronunciations: LexemePronunciation[];
  forms: LexemeForm[];
  senses: LexemeSense[];
  paradigmId?: string;
};

export const LEXICON_FORMAT = "daena.language.lexicon";
export const PART_OF_SPEECH_SUGGESTIONS = [
  "noun",
  "verb",
  "adjective",
  "adverb",
  "pronoun",
  "preposition",
  "conjunction",
  "particle",
  "interjection",
  "determiner",
];
export const STATUS_SUGGESTIONS = ["draft", "active", "archaic", "obsolete", "reconstructed"];

export const LEMMA_LIMIT = 500;
const TEXT = LEMMA_LIMIT;
const LONG = 2000;
const MAX_TAGS = 16;
const MAX_SENSES = 32;
const MAX_EXAMPLES = 8;
const MAX_FORMS = 64;
const MAX_PRONUNCIATIONS = 8;

function id() {
  return crypto.randomUUID();
}

function text(value: unknown, limit = TEXT) {
  return typeof value === "string" ? value.trim().slice(0, limit) : "";
}

function optional(value: unknown, limit = TEXT) {
  return text(value, limit) || undefined;
}

function strings(value: unknown, limit = MAX_TAGS) {
  const items = Array.isArray(value) ? value : typeof value === "string" ? value.split(/[\n,]/) : [];
  return [...new Set(items.map((item) => text(item)).filter(Boolean))].slice(0, limit);
}

function examples(value: unknown): LexemeExample[] {
  const items = Array.isArray(value) ? value : [];
  return items
    .map((item): LexemeExample | null => {
      const record = item && typeof item === "object" ? (item as Record<string, unknown>) : {};
      const exampleText = text(record.text, LONG);
      return exampleText
        ? {
            id: text(record.id) || id(),
            text: exampleText,
            translation: optional(record.translation, LONG),
          }
        : null;
    })
    .filter((item): item is LexemeExample => item !== null)
    .slice(0, MAX_EXAMPLES);
}

export function emptyLexeme(): LexemeValue {
  return {
    lemma: "",
    tags: [],
    meanings: [],
    pronunciations: [],
    forms: [],
    senses: [{ id: id(), examples: [] }],
  };
}

export function normalizeLexeme(value: unknown): LexemeValue {
  const record = value && typeof value === "object" ? (value as Record<string, unknown>) : {};
  const legacyExample = record.example && typeof record.example === "object" ? examples([record.example]) : [];
  const pronunciations = Array.isArray(record.pronunciations)
    ? record.pronunciations
        .map((item): LexemePronunciation | null => {
          const entry = item && typeof item === "object" ? (item as Record<string, unknown>) : {};
          const spoken = text(entry.value);
          return spoken ? { id: text(entry.id) || id(), value: spoken, note: optional(entry.note) } : null;
        })
        .filter((item): item is LexemePronunciation => item !== null)
        .slice(0, MAX_PRONUNCIATIONS)
    : optional(record.pronunciation)
      ? [{ id: id(), value: String(record.pronunciation).trim() }]
      : [];
  const forms = Array.isArray(record.forms)
    ? record.forms
        .map((item): LexemeForm | null => {
          const entry = item && typeof item === "object" ? (item as Record<string, unknown>) : {};
          const form = text(entry.form);
          const provenance =
            entry.provenance === "override" ? "override" : entry.provenance === "authored" ? "authored" : undefined;
          return form
            ? {
                id: text(entry.id) || id(),
                form,
                kind: optional(entry.kind),
                pronunciation: optional(entry.pronunciation),
                provenance,
                paradigmId: optional(entry.paradigmId),
                slotId: optional(entry.slotId),
              }
            : null;
        })
        .filter((item): item is LexemeForm => item !== null)
        .slice(0, MAX_FORMS)
    : [];
  const senses: LexemeSense[] = Array.isArray(record.senses)
    ? record.senses
        .map((item): LexemeSense => {
          const entry = item && typeof item === "object" ? (item as Record<string, unknown>) : {};
          return {
            id: text(entry.id) || id(),
            gloss: optional(entry.gloss),
            definition: optional(entry.definition, LONG),
            usageNotes: optional(entry.usageNotes, LONG),
            examples: examples(entry.examples),
          };
        })
        .slice(0, MAX_SENSES)
    : strings(record.meanings, MAX_SENSES).map((gloss, index) => ({
        id: id(),
        gloss,
        examples: index === 0 ? legacyExample : [],
      }));
  const normalizedSenses: LexemeSense[] = senses.length ? senses : [{ id: id(), examples: legacyExample }];
  const meanings = normalizedSenses.map((sense) => sense.gloss).filter((item): item is string => Boolean(item));
  return {
    lemma: text(record.lemma),
    partOfSpeech: optional(record.partOfSpeech),
    status: optional(record.status),
    tags: strings(record.tags),
    etymology: optional(record.etymology, LONG),
    sourceNotes: optional(record.sourceNotes, LONG),
    notes: optional(record.notes, LONG),
    meanings,
    pronunciations,
    forms,
    senses: normalizedSenses,
    paradigmId: optional(record.paradigmId),
  };
}

export function serializeLexeme(value: LexemeValue): Record<string, unknown> {
  const normalized = normalizeLexeme(value);
  return {
    lemma: normalized.lemma,
    partOfSpeech: normalized.partOfSpeech,
    status: normalized.status,
    tags: normalized.tags,
    etymology: normalized.etymology,
    sourceNotes: normalized.sourceNotes,
    notes: normalized.notes,
    meanings: normalized.meanings,
    pronunciations: normalized.pronunciations,
    forms: normalized.forms,
    senses: normalized.senses,
    paradigmId: normalized.paradigmId,
  };
}

// Normalization fixes property order. Ignore generated row IDs, but keep paradigm
// and slot references, authored case, senses and their order.
export function lexemeContentKey(value: LexemeValue): string {
  return JSON.stringify(normalizeLexeme(value), (key, item) => (key === "id" ? undefined : item));
}

export function firstGloss(value: LexemeValue) {
  return value.senses.find((sense) => sense.gloss)?.gloss || value.meanings[0] || "";
}

export function parseLexiconImport(raw: string): LexemeValue[] {
  const parsed = JSON.parse(raw) as unknown;
  const items = Array.isArray(parsed)
    ? parsed
    : parsed && typeof parsed === "object" && Array.isArray((parsed as { lexemes?: unknown }).lexemes)
      ? (parsed as { lexemes: unknown[] }).lexemes
      : parsed && typeof parsed === "object" && Array.isArray((parsed as { records?: unknown }).records)
        ? (parsed as { records: unknown[] }).records.map((item) =>
            item && typeof item === "object" && "value" in item ? (item as { value: unknown }).value : item,
          )
        : null;
  if (!items) throw new Error("Lexicon import must be a lexeme array or { lexemes: [...] }.");
  const errors: string[] = [];
  for (const [index, item] of items.entries()) {
    const lemma = typeof item?.lemma === "string" ? item.lemma.trim() : "";
    if (!lemma) errors.push(`Row ${index + 1} needs a lemma.`);
    else if (lemma.length > LEMMA_LIMIT)
      errors.push(`Row ${index + 1} exceeds the ${LEMMA_LIMIT}-character lemma limit.`);
  }
  if (errors.length)
    throw new Error(
      `Nothing imported. ${errors.length} of ${items.length} rows need correction. ${errors.slice(0, 10).join(" ")}${errors.length > 10 ? " More rows need correction." : ""}`,
    );
  return items.map(normalizeLexeme);
}

export function lexemeOption(record: { id: string; value: LexemeValue }) {
  return [record.value.lemma, firstGloss(record.value), "#" + record.id.slice(0, 8)].filter(Boolean).join(" · ");
}

// Paradigm and slot IDs belong to the source language. Keep the spelling,
// pronunciation and notes even when the destination has no matching rule.
export function resolveImportedForms(word: LexemeValue, available: ReadonlyMap<string, ReadonlySet<string>>) {
  const paradigmId = word.paradigmId && available.has(word.paradigmId) ? word.paradigmId : undefined;
  let detached = !!word.paradigmId && !paradigmId;
  const forms = word.forms.map((form): LexemeForm => {
    if (!form.paradigmId && !form.slotId && form.provenance !== "override") return form;
    if (paradigmId && form.paradigmId === paradigmId && form.slotId && available.get(paradigmId)?.has(form.slotId))
      return form;
    detached = true;
    return { ...form, provenance: "authored", paradigmId: undefined, slotId: undefined };
  });
  return { word: { ...word, paradigmId, forms }, detached };
}

export function lexiconExport(languageName: string, values: LexemeValue[]) {
  return `${JSON.stringify(
    {
      format: LEXICON_FORMAT,
      version: 1,
      language: languageName,
      lexemes: values.map((value) => serializeLexeme(value)),
    },
    null,
    2,
  )}\n`;
}
