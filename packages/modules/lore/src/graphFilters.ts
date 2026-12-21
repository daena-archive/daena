export function isHouseGraphRelation(type: string) {
  return type.startsWith("family_");
}

export function defaultHiddenGraphRelations(types: Iterable<string>) {
  return new Set([...types].filter(isHouseGraphRelation));
}

export function relationTypeLabel(type: string) {
  if (type === "family_parent_of") return "Parent";
  if (type === "family_partner_with") return "Partner";
  if (type === "family_member_of") return "House member";
  return type.split("_").join(" ");
}

export function connectionLabel(type: string, selected: string, other: string, incoming: boolean) {
  const relation = relationTypeLabel(type);
  return incoming ? `${other} · ${relation} · ${selected}` : `${relation} · ${other}`;
}

export function graphCounts(nodes: number, totalNodes: number, edges: number, totalEdges: number) {
  return `${nodes} of ${totalNodes} entities · ${edges} of ${totalEdges} links visible`;
}
