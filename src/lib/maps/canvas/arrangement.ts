import { dimension, position, type Frame, type Rect } from "./model";

export type Axis = "x" | "y";
export type Arrangement = "start" | "center" | "end" | "distribute";
export type Guides = Partial<Record<Axis, number>>;

function length(axis: Axis) {
  return axis === "x" ? "width" : "height";
}

export function groupBounds(frames: Rect[]): Rect {
  const x = Math.min(...frames.map((f) => f.x));
  const y = Math.min(...frames.map((f) => f.y));
  return {
    x,
    y,
    width: Math.max(...frames.map((f) => f.x + f.width)) - x,
    height: Math.max(...frames.map((f) => f.y + f.height)) - y,
  };
}

// Each action returns a complete layout in stacking order. Only positions change.
export function arrange(frames: Frame[], ids: string[], axis: Axis, action: Arrangement) {
  const group = frames.filter((f) => ids.includes(f.id));
  if (group.length < (action === "distribute" ? 3 : 2)) return frames;
  const size = length(axis);
  const bounds = groupBounds(group);
  const coordinates = new Map<string, number>();
  if (action === "distribute") {
    group.sort((a, b) => a[axis] - b[axis]);
    const last = group[group.length - 1];
    // Leave both end frames in place. Round each absolute position once
    // so fractional gaps never accumulate across a long row.
    const available = last[axis] - group[0][axis] - group.slice(0, -1).reduce((sum, f) => sum + f[size], 0);
    if (available < 0) return null;
    let cursor = group[0][axis];
    for (const frame of group) {
      coordinates.set(frame.id, position(cursor));
      cursor += frame[size] + available / (group.length - 1);
    }
  } else {
    const fraction = action === "start" ? 0 : action === "center" ? 0.5 : 1;
    for (const frame of group) {
      const at = Math.round(bounds[axis] + fraction * (bounds[size] - frame[size]));
      if (at !== position(at)) return null;
      coordinates.set(frame.id, at);
    }
  }
  return frames.map((frame) => (coordinates.has(frame.id) ? { ...frame, [axis]: coordinates.get(frame.id)! } : frame));
}

export function translateGroup(group: Frame[], dx: number, dy: number) {
  // Clamp the delta once to keep spacing intact at the layout boundary.
  function delta(axis: Axis, amount: number) {
    const coordinates = group.map((f) => f[axis]);
    const edge = amount < 0 ? Math.min(...coordinates) : Math.max(...coordinates);
    return position(edge + amount) - edge;
  }
  return { x: delta("x", dx), y: delta("y", dy) };
}

// Compare edges with edges and centers with centers. The hit tolerance is in
// screen pixels, while saved coordinates must be integral board units.
export function snapFrame(
  box: Rect,
  others: Rect[],
  scale: number,
  mode: "move" | "resize" | "draw",
  reverse: Partial<Record<Axis, boolean>> = {},
) {
  const rect = { ...box };
  const guides: Guides = {};
  for (const axis of ["x", "y"] as const) {
    const size = length(axis);
    const backwards = mode === "draw" && reverse[axis];
    const anchors = mode === "move" ? [0, 1, 0.5] : [backwards ? 0 : 1];
    let best = 6 / scale;
    for (const frame of others) {
      for (const anchor of anchors) {
        for (const fraction of anchor === 0.5 ? [0.5] : [0, 1]) {
          const target = frame[axis] + fraction * frame[size];
          const distance = target - (box[axis] + box[size] * anchor);
          if (Math.abs(distance) > best) continue;
          const shift = Math.round(distance);
          if (Math.abs(distance - shift) * scale > 1) continue;
          const at = box[axis] + (mode === "move" || backwards ? shift : 0);
          const span = box[size] + (mode === "move" ? 0 : backwards ? -shift : shift);
          if (position(at) !== at || (mode !== "move" && dimension(span) !== span)) continue;
          rect[axis] = at;
          rect[size] = span;
          guides[axis] = target;
          best = Math.abs(distance);
        }
      }
    }
  }
  return { rect, guides };
}
