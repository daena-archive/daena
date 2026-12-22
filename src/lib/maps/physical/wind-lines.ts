// Equirectangular counterpart of daena-atlas/src/flow.rs. Both renderers
// sample the selected vector field at the midpoint of each projected step.
type Point = [number, number];
type Tangent = { x: number; y: number; speed: number };

function widthTenths(speed: number, distance: number): number {
  const phase = (((distance + 6) % 40) + 40) % 40;
  if (phase < 10) return [48, 36, 24, 12, 6][Math.floor(phase / 2)];
  return 8 + 2 * Math.round((8 * speed) / (speed + 6000));
}

export function traceWind(
  width: number,
  height: number,
  windMilli: (x: number, y: number) => Point,
  draw: (line: Point[], widthTenths: number) => void,
) {
  if (width <= 0 || height <= 0) return;
  const step = Math.min(2, Math.max(0.5, width / 512));
  const reach = Math.min(52, width / 2);
  const count = Math.floor(reach / step);
  const sample = ([x, y]: Point): Tangent | null => {
    if (y <= 0 || y >= height) return null;
    const [east, north] = windMilli(((x % width) + width) % width, y);
    const speed = Math.hypot(east, north);
    if (!Number.isFinite(speed) || speed < 100) return null;
    const dy = -north * Math.sin((y * Math.PI) / height) * ((2 * height) / width);
    const norm = Math.hypot(east, dy);
    return norm > 0 ? { x: east / norm, y: dy / norm, speed } : null;
  };
  const aligned = (a: Tangent, b: Tangent) => a.x * b.x + a.y * b.y > 0.94;
  const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  const stride = Math.ceil(width / 4) + 4;
  const occupied = new Uint8Array(stride * (Math.ceil(height / 4) + 4));
  const slot = ([x, y]: Point) =>
    x < -4 || x >= width + 4 ? -1 : (Math.floor(y / 4) + 2) * stride + Math.floor(x / 4) + 2;
  for (let row = 0; row < height / 32; row++) {
    for (let col = -1; col < Math.ceil(width / 64) + 1; col++) {
      const seed: Point = [col * 64 + 12 + 16 * (row % 4), row * 32 + 12 + 16 * (col & 1)];
      const start = sample(seed);
      if (!start) continue;
      const points = [seed];
      const widths: number[] = [];
      for (const sign of [-1, 1]) {
        const delta = sign * step;
        let p = seed;
        let tangent = start;
        for (let i = 0; i < count; i++) {
          const mid = sample([p[0] + (tangent.x * delta) / 2, p[1] + (tangent.y * delta) / 2]);
          if (!mid || !aligned(tangent, mid)) break;
          const q: Point = [p[0] + mid.x * delta, p[1] + mid.y * delta];
          const end = sample(q);
          if (!end || !aligned(mid, end)) break;
          if (i > 3 && distance(q, seed) <= step) break;
          if (sign > 0 && points.length > i + 2 && distance(q, points[0]) < step) break;
          points.push(q);
          widths.push(widthTenths(mid.speed, (i + 0.5) * delta));
          p = q;
          tangent = end;
        }
        if (sign < 0) {
          points.reverse();
          widths.reverse();
        }
      }
      if (widths.length * step < 6) continue;
      // Suppress short overlaps in a stable order before painting the path.
      const slots = points.map(slot);
      for (let i = 0; i < widths.length; i++) {
        if (occupied[slots[i]] || occupied[slots[i + 1]]) widths[i] = 0;
      }
      for (const k of slots) {
        if (k < 0) continue;
        for (let j = k - stride; j <= k + stride; j += stride) occupied.fill(1, j - 1, j + 2);
      }
      let run = 0;
      for (let i = 0; i <= widths.length; i++) {
        if (widths[i]) continue;
        if ((i - run) * step < 12) widths.fill(0, run, i);
        run = i + 1;
      }
      let begin = 0;
      for (let end = 1; end <= widths.length; end++) {
        if (widths[end] === widths[begin]) continue;
        if (widths[begin]) draw(points.slice(begin, end + 1), widths[begin]);
        begin = end;
      }
    }
  }
}
