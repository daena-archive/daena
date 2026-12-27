import { translatePluginText as t } from "./plugin-i18n.ts";

export type MapLocationRef = { id: string; mapEntityId: string };
export type MapFocusResult =
  | { status?: undefined; mapEntityId: string; linkId: string }
  | { status: "multiple-links"; locations: readonly MapLocationRef[] };

interface MapNavigation {
  mapsNavigationEnabled(): boolean;
  listLocations(entityId: string): Promise<readonly MapLocationRef[]>;
  focusEntity(entityId: string): Promise<MapFocusResult>;
  openMap(input: { mapEntityId: string; linkId?: string }): Promise<void>;
}

function usable(location: MapLocationRef | undefined) {
  return !!location?.id && !!location.mapEntityId;
}

/** Every inspector render owns its own insertion point, even when reselecting the same entry. */
export async function appendMapAction(
  container: HTMLElement,
  source: MapNavigation,
  entityId: string,
  className: string,
) {
  if (!source.mapsNavigationEnabled()) return;
  const document = container.ownerDocument;
  const slot = document.createComment("map action");
  container.append(slot);
  try {
    const locations = await source.listLocations(entityId);
    if (!slot.isConnected || !locations.some(usable)) return;
  } catch {
    // The optional service may be absent or unavailable to this module.
    return;
  }
  const button = document.createElement("button");
  button.type = "button";
  button.className = className;
  button.textContent = t("Show on map");
  button.onclick = async () => {
    if (button.disabled || !button.isConnected) return;
    button.disabled = true;
    try {
      // A single result navigates in the host. For multiple links keep
      // the existing first-location policy, using the fresh service result.
      const result = await source.focusEntity(entityId);
      if (!button.isConnected) return;
      if (result.status === "multiple-links") {
        const location = result.locations[0];
        if (!usable(location)) throw new Error("link-unresolved");
        await source.openMap({ mapEntityId: location.mapEntityId, linkId: location.id });
      } else if (!result.mapEntityId || !result.linkId) {
        throw new Error("link-unresolved");
      }
    } catch {
      if (!button.isConnected) return;
      const message = document.createElement("small");
      message.setAttribute("role", "status");
      message.textContent = t("The selected map is no longer available.");
      button.replaceWith(message);
    } finally {
      button.disabled = false;
    }
  };
  slot.replaceWith(button);
}
