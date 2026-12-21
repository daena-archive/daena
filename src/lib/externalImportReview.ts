import type {
  ImportCandidatePlan,
  ImportObjectDecision,
  ImportReviewIndex,
  ImportValidationIssue,
} from "./project/client";

export type ReviewKind = "object" | "asset" | "unsupported" | "diagnostic";
export interface ReviewRow {
  offset: number;
  kind: ReviewKind;
  title: string;
  path: string;
  objectId?: string;
  tags?: string[];
  unresolved?: boolean;
  hasDiagnostics?: boolean;
  missingTarget?: boolean;
  duplicates?: string[];
  needsType?: boolean;
  action?: ImportObjectDecision["kind"];
  explicit?: boolean;
  entityType?: string | null;
}
export type BulkChange = { action: "skip" | "create" | "default" } | { action: "type"; entityType: string };

// Native page offsets are stable for the entire session, even when the list
// is filtered. Keep this order in sync with prepare_result in external_import_jobs.
export function reviewRows(
  plan: ImportCandidatePlan,
  index: ImportReviewIndex,
  decisions: Record<string, ImportObjectDecision>,
): ReviewRow[] {
  const unresolved = new Set(index.unresolved);
  const rows: ReviewRow[] = plan.objects.map((item, offset) => {
    const id = item.stagedObjectId;
    const decision = decisions[id];
    const action = decision?.kind ?? "create";
    return {
      offset,
      kind: "object",
      title: item.title,
      path: item.sourcePath,
      objectId: id,
      tags: index.tags[id],
      duplicates: index.duplicates[id],
      unresolved: unresolved.has(id),
      action,
      explicit: !!decision,
      missingTarget: decision?.kind === "map_to_existing" && !decision.entity_id,
      entityType: item.mapping.entityType,
      needsType: action === "create" && !item.mapping.entityType,
    };
  });
  for (const kind of ["asset", "unsupported"] as const) {
    for (const path of kind === "asset" ? index.assets : index.unsupported) {
      rows.push({ offset: rows.length, kind, title: path.split("/").pop() || path, path });
    }
  }
  for (const issue of plan.diagnostics) {
    rows.push({ offset: rows.length, kind: "diagnostic", path: issue.source_path ?? issue.code, title: issue.message });
  }
  for (const offset of index.diagnosticOffsets) rows[offset].hasDiagnostics = true;
  return rows;
}

export const filters = {
  all: "All items",
  object: "Documents",
  needsType: "Needs a type",
  duplicate: "Duplicates to resolve",
  unresolved: "Unresolved links",
  skip: "Skipped",
  map_to_existing: "Mapped to existing",
  missingTarget: "Missing target selection",
  asset: "Attachments",
  unsupported: "Unsupported",
  diagnostic: "Diagnostics",
};
export type ReviewFilter = keyof typeof filters;
export function filterRows(rows: ReviewRow[], filter: ReviewFilter, query: string) {
  const term = query.trim().toLowerCase();
  return rows.filter((row) => {
    const matches =
      filter === "all" ||
      row.kind === filter ||
      row.action === filter ||
      (filter === "diagnostic" && row.hasDiagnostics) ||
      (filter === "missingTarget" && row.missingTarget) ||
      (filter === "duplicate" && !!row.duplicates?.length && !row.explicit) ||
      (filter === "needsType" && row.needsType) ||
      (filter === "unresolved" && row.unresolved);
    return (
      matches &&
      (!term || [row.title, row.path, ...(row.tags ?? [])].some((value) => value.toLowerCase().includes(term)))
    );
  });
}

export function reviewLookup(rows: ReviewRow[]) {
  const objects = new Map<string, ReviewRow>();
  const paths = new Map<string, ReviewRow>();
  for (const row of rows) {
    if (row.objectId) objects.set(row.objectId, row);
    if (!paths.has(row.path)) paths.set(row.path, row);
  }
  function locate(issue: ImportValidationIssue) {
    return (issue.objectId && objects.get(issue.objectId)) || (issue.sourcePath && paths.get(issue.sourcePath)) || null;
  }
  return { objects, locate };
}
