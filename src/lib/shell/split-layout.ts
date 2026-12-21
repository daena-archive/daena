export const MIN_PANE_WIDTH = 480;

/** Clamp for display only. A temporary narrow window must not overwrite the saved ratio. */
export function splitPosition(width: number, ratio: number): number | null {
  if (width < 2 * MIN_PANE_WIDTH) return null;
  return Math.max(MIN_PANE_WIDTH, Math.min(width - MIN_PANE_WIDTH, width * ratio));
}
