import type { PositionedNode } from "./model.ts";

type Point = [number, number];

/** Route in final canvas coordinates. On an obstructed run, take the
 * nearest clear channel between cards. Never move a person to clear a line. */
export function familyPath(
  start: Point,
  end: Point,
  sideways: boolean,
  cards: readonly PositionedNode[],
  source: string,
  target: string,
  laneOffset = 0,
) {
  const [x, y] = start;
  const [u, v] = end;
  const mid = sideways ? (x + u) / 2 : (y + v) / 2 + laneOffset;
  const direct: Point[] = sideways ? [start, [mid, y], [mid, v], end] : [start, [x, mid], [u, mid], end];
  const clear = (points: Point[]) =>
    points.every(([a, b], i) => {
      if (!i) return true;
      const [p, q] = points[i - 1];
      return !cards.some(
        (card) =>
          card.id !== source &&
          card.id !== target &&
          Math.min(a, p) < card.x + card.width + 4 &&
          Math.max(a, p) > card.x - 4 &&
          Math.min(b, q) < card.y + card.height + 4 &&
          Math.max(b, q) > card.y - 4,
      );
    });
  if (clear(direct)) return direct;
  const exit = sideways ? x + Math.sign(u - x) * 12 : y + 12;
  const enter = sideways ? u - Math.sign(u - x) * 12 : v - 12;
  const center = sideways ? (y + v) / 2 : (x + u) / 2;
  const channels = new Set<number>();
  for (const card of cards) {
    if (sideways && (card.x > Math.max(x, u) || card.x + card.width < Math.min(x, u))) continue;
    if (!sideways && (card.y > Math.max(y, v) || card.y + card.height < Math.min(y, v))) continue;
    channels.add(sideways ? card.y - 14 : card.x - 14);
    channels.add(sideways ? card.y + card.height + 14 : card.x + card.width + 14);
  }
  for (const channel of [...channels].sort((a, b) => Math.abs(a - center) - Math.abs(b - center))) {
    const route: Point[] = sideways
      ? [start, [exit, y], [exit, channel], [enter, channel], [enter, v], end]
      : [start, [x, exit], [channel, exit], [channel, enter], [u, enter], end];
    if (clear(route)) return route;
  }
  return direct;
}
