/** Drop index after removing `fromIndex`: before the first other tab whose centre is right of `x`. */
export function tabDropIndex(rects: Array<{ left: number; width: number }>, x: number, fromIndex: number): number {
  if (rects.length === 0) return 0;
  let insertAt = 0;
  for (let index = 0; index < rects.length; index += 1) {
    if (index === fromIndex) continue;
    const centre = rects[index].left + rects[index].width / 2;
    if (centre > x) break;
    insertAt += 1;
  }
  if (insertAt < 0) return 0;
  const last = rects.length - 1;
  return insertAt > last ? last : insertAt;
}

type Rect = { left: number; right: number; top: number; bottom: number };
export type TabDropTarget = "strip" | "new-right" | "other" | null;

/** Hit-test in viewport coordinates even when the source tab has pointer capture. */
export function tabDropTarget(
  x: number,
  y: number,
  strip: Rect,
  other: Rect | null,
  content: Rect | null,
): TabDropTarget {
  const contains = (rect: Rect) => x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom;
  if (other && contains(other)) return "other";
  if (content && contains(content) && x >= (content.left + content.right) / 2) return "new-right";
  if (y >= strip.top && y < strip.bottom) return "strip";
  return null;
}
