import type { Entity, project } from "$lib/project/client";

export async function archivedLabels(
  client: Pick<typeof project, "queryEntities">,
  missing: Set<string>,
  cancelled = () => false,
) {
  const found: Entity[] = [];
  let offset = 0;
  while (!cancelled() && missing.size) {
    const page = await client.queryEntities({ archived: true, offset, limit: 100 });
    for (const row of page.items) if (missing.delete(row.id)) found.push(row);
    if (!page.has_more || !page.items.length) break;
    offset += page.items.length;
  }
  return found;
}

export function referenceLabel(entries: readonly Entity[], id: string) {
  const entry = entries.find((row) => row.id === id);
  if (!entry) return "Missing entry";
  if (entry.deleted) return entry.name + " (archived)";
  return entries.some((row) => row.id !== id && row.name === entry.name && !row.deleted)
    ? entry.name + " · #" + id.slice(0, 8)
    : entry.name;
}
