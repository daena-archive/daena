import { translatePluginText as t } from "./plugin-i18n.ts";

/** Always pass the stored endpoints, even when looking at an incoming link. */
export function relationshipDescription(type: string, source: string, target: string, label: string) {
  const names = { source, target };
  switch (type) {
    case "family_parent_of":
      return t("{source} is {target}’s parent", names);
    case "family_partner_with":
      return t("{source} and {target} are partners", names);
    case "family_member_of":
      return t("{source} is a member of {target}", names);
    case "created_by":
      return t("{target} created {source}", names);
    case "born_in":
      return t("{source} was born in {target}", names);
    case "affiliated_with":
      return t("{source} is affiliated with {target}", names);
    case "occurred_at":
      return t("{source} took place at {target}", names);
    case "involves":
      return t("{target} participated in {source}", names);
    default:
      return t("{source} → {target} · {label}", { ...names, label });
  }
}
