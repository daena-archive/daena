import type { StagedObject } from "$lib/project/client";

export function attachmentSummary(
  added: number,
  reused: number,
  formatText: (source: string, ...values: unknown[]) => string,
): string {
  const count = added.toLocaleString();
  return reused
    ? formatText(
        added === 1 ? "{0} attachment added · {1} reused" : "{0} attachments added · {1} reused",
        count,
        reused.toLocaleString(),
      )
    : formatText(added === 1 ? "{0} attachment" : "{0} attachments", count);
}

export function displayError(cause: unknown): string {
  const message = cause instanceof Error ? cause.message : String(cause);
  return message.replace(/^external_import\.[^:]+:\s*/, "");
}

export function stagedDocumentFormat(object: StagedObject): string {
  const sourceFormat = object.metadata?.document_format;
  return typeof sourceFormat === "string" ? sourceFormat : (object.body?.format ?? object.source_kind);
}

export function relationshipSources(object: StagedObject): string[] {
  return [
    ...new Set(
      (object.links ?? [])
        .filter((link) => link.resolution === "resolved" && (link.kind === "internal" || link.kind === "embed"))
        .map((link) => link.kind),
    ),
  ].sort();
}

export function previewValue(value: unknown): string {
  const rendered = typeof value === "string" ? value : JSON.stringify(value);
  if (!rendered) return "";
  return rendered.length > 90 ? `${rendered.slice(0, 87)}…` : rendered;
}
