/** Only the bundled Place count has a lower bound. Custom numeric fields can be signed. */
export function populationError(entityType: string | null | undefined, value: unknown): string {
  return entityType === "daena.lore:place" && Number(value) < 0 ? "Population must be zero or greater." : "";
}
