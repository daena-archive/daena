import { localizeUi } from "../i18n/ui.ts";

// Keep project-wide writes separate from changes to an extension's own data.
const scopes = {
  change: ["entity.write", "entity.delete", "document.write", "relationship.write"],
  read: ["entity.read", "document.read", "relationship.read", "field.read:shared", "asset.read:shared", "search.query"],
  own: [
    "record.read:self",
    "record.write:self",
    "field.read:self",
    "field.write:self",
    "asset.read:self",
    "asset.write:self",
    "asset.register",
    "schema.overlay",
  ],
  ai: ["ai.text.generate", "ai.text.generate-structured"],
  clipboard: ["clipboard.read", "clipboard.write"],
  network: ["network:"],
  connect: [
    "event.publish:",
    "event.subscribe:",
    "host.surface:",
    "service.provide:",
    "service.call:",
    "text.transfer",
  ],
  other: [],
} satisfies Record<string, string[]>;

export type PermissionScope = keyof typeof scopes;

export function groupPermissions(capabilities: string[]) {
  const order = Object.keys(scopes) as PermissionScope[];
  const grouped = new Map<PermissionScope, string[]>();
  for (const capability of capabilities) {
    const scope =
      order.find((key) =>
        scopes[key].some((pattern) =>
          pattern.endsWith(":") ? capability.startsWith(pattern) : capability === pattern,
        ),
      ) ?? "other";
    const group = grouped.get(scope) ?? [];
    group.push(capability);
    grouped.set(scope, group);
  }
  return order.flatMap((scope) => {
    const items = grouped.get(scope);
    return items ? [{ scope, items }] : [];
  });
}
const CAPABILITY_LABELS: Record<string, string> = {
  "entity.read": "Read entries throughout this project",
  "entity.write": "Create or edit project entries",
  "entity.delete": "Archive project entries after confirmation",
  "document.read": "Read documents",
  "document.write": "Create or change project documents",
  "field.read:self": "Read its own fields",
  "field.read:shared": "Read fields other plugins share",
  "field.write:self": "Change its own fields",
  "record.read:self": "Read its own records",
  "record.write:self": "Create, edit or delete its own records",
  "relationship.read": "Read relationships",
  "relationship.write": "Create and delete relationships",
  "asset.read:self": "Read assets in own namespace",
  "asset.read:shared": "Read shared project assets",
  "asset.write:self": "Update assets in own namespace",
  "asset.register": "Register assets",
  "text.transfer": "Hand large text to the app",
  "search.query": "Search the whole project",
  "schema.overlay": "Customize types and fields",
  "ai.text.generate": "Request text assistance",
  "ai.text.generate-structured": "Request structured text assistance",
  "clipboard.read": "Read the clipboard",
  "clipboard.write": "Write to the clipboard",
};

const CAPABILITY_DESCRIPTIONS: Record<string, string> = {
  "host.surface:daena.language/workspace@1": "Open the built-in language workspace.",
  "host.surface:daena.maps/editor@1": "Open the built-in map editor.",
  "host.surface:daena.writing/workspace@1": "Open the built-in writing workspace.",
  "service.call:daena.maps/navigation": "Ask Maps to navigate to a location.",
  "service.provide:daena.maps/navigation@1": "Handle map navigation requests from other extensions.",
  "service.provide:daena.timeline.resolve-date@1": "Look up calendar dates for other extensions.",
  "event.subscribe:daena.core/entity-changed@1": "Receive a notification when a project entry changes.",
  "entity.read": "See names, types and IDs of entries across this project, including unpublished details.",
  "entity.write": "Create or edit shared project entries without deleting them.",
  "entity.delete": "Archive entries after you confirm in Daena.",
  "document.read": "Read documents attached to entries this extension can see.",
  "document.write": "Create or edit shared project documents, including unpublished prose.",
  "field.read:self": "Read values in fields added by this extension.",
  "field.read:shared": "Read fields other extensions have shared.",
  "field.write:self": "Change values in fields added by this extension.",
  "record.read:self": "Read its records and keep local recovery copies of unfinished edits on this device.",
  "record.write:self": "Create, edit or delete this extension’s own records.",
  "relationship.read": "See links between entries.",
  "relationship.write": "Create or remove links between project entries.",
  "asset.read:self": "Read file details for this extension’s assets.",
  "asset.read:shared": "Read project files shared by other extensions.",
  "asset.write:self": "Replace this extension’s files or edit their details.",
  "asset.register": "Add files to this extension’s own assets.",
  "text.transfer": "Send text too large for one message to the app, which decides whether to save it.",
  "search.query": "Search across the whole project.",
  "schema.overlay": "Let you customize this extension’s types, fields and templates.",
  "ai.text.generate": "Ask Daena to generate prose without direct network access.",
  "ai.text.generate-structured": "Ask Daena for structured AI results without direct network access.",
  "clipboard.read": "Read text you’ve copied, including text from other apps.",
  "clipboard.write": "Replace the current contents of your clipboard.",
};

function prefixedLabel(capability: string, prefix: string, format: (rest: string) => string) {
  if (!capability.startsWith(prefix)) return null;
  const rest = capability.slice(prefix.length).trim();
  return rest ? format(rest) : null;
}

export function capabilityLabel(capability: string) {
  const exact = CAPABILITY_LABELS[capability];
  if (exact) return localizeUi(exact);
  return (
    prefixedLabel(capability, "event.publish:", (type) => localizeUi("Publish {0} events", type)) ??
    prefixedLabel(capability, "event.subscribe:", (type) => localizeUi("Subscribe to {0} events", type)) ??
    prefixedLabel(capability, "host.surface:", (surface) => localizeUi("Use the {0} host surface", surface)) ??
    prefixedLabel(capability, "service.provide:", (name) => localizeUi("Provide the {0} service", name)) ??
    prefixedLabel(capability, "service.call:", (name) => localizeUi("Call the {0} service", name)) ??
    prefixedLabel(capability, "network:", (origin) => localizeUi("Make HTTPS requests to {0}", origin)) ??
    capability
  );
}

export function capabilityDescription(capability: string) {
  const exact = CAPABILITY_DESCRIPTIONS[capability];
  if (exact) return localizeUi(exact);
  return (
    prefixedLabel(capability, "event.publish:", () =>
      localizeUi("Send notifications to other extensions in this session."),
    ) ??
    prefixedLabel(capability, "event.subscribe:", () =>
      localizeUi("Receive notifications from Daena or other extensions."),
    ) ??
    prefixedLabel(capability, "host.surface:", () => localizeUi("Open a built-in Daena workspace.")) ??
    prefixedLabel(capability, "service.provide:", () =>
      localizeUi("Offer a service to other extensions in this project."),
    ) ??
    prefixedLabel(capability, "service.call:", () =>
      localizeUi("Use a service provided by another extension through Daena."),
    ) ??
    prefixedLabel(capability, "network:", (origin) => localizeUi("Ask Daena to send HTTPS requests to {0}.", origin)) ??
    capabilityLabel(capability)
  );
}

export function shortDigest(digest: string) {
  return digest ? digest.slice(0, 12) : "";
}

export function installedAtLabel(timestamp: number) {
  return timestamp ? new Date(timestamp * 1000).toLocaleString() : "";
}

export function runtimeTimestampLabel(timestamp: string) {
  try {
    const ms = Number(BigInt(timestamp) / 1_000_000n);
    const date = new Date(ms);
    return Number.isFinite(ms) && ms > 0 && !Number.isNaN(date.getTime())
      ? date.toLocaleString()
      : localizeUi("Unknown");
  } catch {
    return localizeUi("Unknown");
  }
}
