import type { AiSource, Document, FieldValue, Relationship } from "../project/types.ts";

export type EvidenceReader = {
  getEntity(id: string): Promise<{ name: string; deleted?: boolean } | null>;
  listDocuments(id: string): Promise<Document[]>;
  listFields(id: string): Promise<FieldValue[]>;
  listRelationships(id: string): Promise<Relationship[]>;
};

export type SourceStatus = { name: string; text?: string; status: "Current" | "Changed" | "Missing" | "Unavailable" };

/** Read each entity and collection at most once per refresh. Never replace a cited excerpt with newer text. */
export async function inspectSources(sources: AiSource[], reader: EvidenceReader): Promise<SourceStatus[]> {
  function cached<T>(read: (id: string) => Promise<T>) {
    const requests = new Map<string, Promise<T>>();
    return (id: string) => {
      let result = requests.get(id);
      if (!result) {
        result = read(id);
        requests.set(id, result);
      }
      return result;
    };
  }
  const entity = cached((id) => reader.getEntity(id));
  const documents = cached((id) => reader.listDocuments(id));
  const fields = cached((id) => reader.listFields(id));
  const relationships = cached((id) => reader.listRelationships(id));
  return Promise.all(
    sources.map(async (s): Promise<SourceStatus> => {
      const id = s.entityId;
      if (!id) return { name: "", status: "Unavailable" };
      try {
        const entry = await entity(id);
        if (!entry || entry.deleted) return { name: "", status: "Missing" };
        const item =
          s.sourceKind === "document"
            ? (await documents(id)).find((d) => d.id === s.documentId)
            : s.sourceKind === "relationship"
              ? (await relationships(id)).find((r) => s.canonicalPath === "relationships/" + r.id + ".json")
              : (await fields(id)).find(
                  (f) => s.canonicalPath === "entities/" + id + "/fields/" + f.namespace + "-" + f.key + ".json",
                );
        const text = !item
          ? undefined
          : "body" in item
            ? item.body
            : "value" in item
              ? JSON.stringify(item.value, null, 2)
              : JSON.stringify(item, null, 2);
        return {
          name: entry.name,
          text,
          status: !item
            ? "Missing"
            : !item.revision
              ? "Unavailable"
              : item.revision === s.revision
                ? "Current"
                : "Changed",
        };
      } catch {
        return { name: "", status: "Unavailable" };
      }
    }),
  );
}

/** Source ranges are UTF-8 bytes. Highlight only an exact match in the cited revision. */
export function sourceLocation(source: AiSource, status: SourceStatus, excerpt: string) {
  const text = status.text ?? "";
  if (
    status.status !== "Current" ||
    source.sourceKind !== "document" ||
    source.byteStart === null ||
    source.byteEnd === null
  ) {
    return { before: text, highlight: "", after: "", line: 0 };
  }
  const bytes = new TextEncoder().encode(text);
  const decoder = new TextDecoder();
  const highlight = decoder.decode(bytes.subarray(source.byteStart, source.byteEnd));
  if (!highlight || highlight !== excerpt) return { before: text, highlight: "", after: "", line: 0 };
  const before = decoder.decode(bytes.subarray(0, source.byteStart));
  return { before, highlight, after: text.slice(before.length + highlight.length), line: before.split("\n").length };
}
