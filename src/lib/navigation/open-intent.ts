export type OpenIntent = "current" | "new-tab" | "side";

/** Middle-click, or the platform modifier. Ctrl alone on macOS is a secondary click. */
export function openIntent(
  event: (Pick<MouseEvent, "metaKey" | "ctrlKey"> & Partial<Pick<MouseEvent, "button" | "altKey">>) | null | undefined,
  isMac: boolean,
): OpenIntent {
  if (event && "button" in event && event.button === 1) return "new-tab";
  if (event?.altKey && (event.button === undefined || event.button === 0)) return "side";
  if (event && (isMac ? event.metaKey : event.ctrlKey)) return "new-tab";
  return "current";
}
