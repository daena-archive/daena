import type { EntityTemplate, FieldDefinition } from "$lib/project/client";

export function defaultCreateFieldValue(field: FieldDefinition, template: EntityTemplate) {
  if (Object.prototype.hasOwnProperty.call(template.fields, field.key)) return template.fields[field.key];
  return field.type === "boolean"
    ? false
    : field.type === "relationship" || (field.type === "enum" && field.multiple)
      ? []
      : "";
}

export function isCreateValuePopulated(value: unknown) {
  if (Array.isArray(value)) return value.length > 0;
  if (typeof value === "string") return value.trim().length > 0;
  return value !== null && value !== undefined;
}

export function createFieldChanged(field: FieldDefinition, template: EntityTemplate, value: unknown) {
  const initial = defaultCreateFieldValue(field, template);
  if (!isCreateValuePopulated(value) && !isCreateValuePopulated(initial)) return false;
  return JSON.stringify(initial) !== JSON.stringify(value);
}
