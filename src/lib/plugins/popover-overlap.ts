/** A rectangle in viewport coordinates, as returned by getBoundingClientRect. */
export interface ViewportRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

function hasArea(rect: ViewportRect): boolean {
  return rect.right > rect.left && rect.bottom > rect.top;
}

/**
 * True when the two rectangles share some area. Rectangles that only touch along an edge do not overlap,
 * and a rectangle with no area (an element that is not laid out) overlaps nothing.
 */
export function rectsOverlap(a: ViewportRect, b: ViewportRect): boolean {
  if (!hasArea(a) || !hasArea(b)) return false;
  return a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
}

/** True when any popover rectangle overlaps any placeholder rectangle. */
export function anyRectOverlaps(popovers: readonly ViewportRect[], placeholders: readonly ViewportRect[]): boolean {
  return popovers.some((popover) => placeholders.some((placeholder) => rectsOverlap(popover, placeholder)));
}

/** Native children draw above shell menus. Reserve only the rows covered
 * by menus anchored at the top, measured against the unmodified slot. */
export function menuInset(menus: readonly ViewportRect[], slot: ViewportRect): number | null {
  let inset = 0;
  for (const menu of menus) {
    if (rectsOverlap(menu, slot)) inset = Math.max(inset, Math.ceil(menu.bottom - slot.top));
  }
  return inset > 0 && inset >= slot.bottom - slot.top ? null : inset;
}

// Measure the outer slot so repeated measurements never accumulate the margin.
export function reserveMenuSpace(child: HTMLElement, menus: readonly ViewportRect[]) {
  const slot = child.parentElement;
  if (!slot) return false;
  const inset = menuInset(menus, slot.getBoundingClientRect());
  child.style.marginTop = inset ? `${inset}px` : "";
  return inset !== null;
}
