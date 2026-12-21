import { get } from "svelte/store";
import { displayLanguage } from "$lib/i18n";
import { localizeUi } from "$lib/i18n/ui";
import type { StagedObject } from "$lib/project/client";

const COUNT_TEMPLATES: Record<string, [string, string]> = {
  attachment: ["{0} attachment", "{0} attachments"],
  field: ["{0} field", "{0} fields"],
  relationship: ["{0} relationship", "{0} relationships"],
  "unsupported item": ["{0} unsupported item", "{0} unsupported items"],
  "missing reference": ["{0} missing reference", "{0} missing references"],
  "acknowledged warning": ["{0} acknowledged warning", "{0} acknowledged warnings"],
};

export function importCount(count: number, label: string): string {
  const formatted = count.toLocaleString(get(displayLanguage));
  const pair = Object.hasOwn(COUNT_TEMPLATES, label) ? COUNT_TEMPLATES[label] : null;
  if (pair) return localizeUi(count === 1 ? pair[0] : pair[1], formatted);
  return formatted + " " + label + (count === 1 ? "" : "s");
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
