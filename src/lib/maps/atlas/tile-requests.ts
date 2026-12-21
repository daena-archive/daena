import type Tile from "ol/Tile.js";
import type ImageTile from "ol/ImageTile.js";
import TileState from "ol/TileState.js";
import type VectorTile from "ol/VectorTile.js";
import type Feature from "ol/Feature.js";
import GeoJSON from "ol/format/GeoJSON.js";

// Visit at most one copy of each column, even if the viewport spans the
// whole planet. A wrapped neighbour can itself be visible at low zoom.
export function prefetchTiles(n: number, west: number, east: number, north: number, south: number) {
  const tiles: [number, number][] = [];
  for (let dx = -1; dx <= Math.min(n - 2, east - west + 1); dx++) {
    const x = (((west + dx) % n) + n) % n;
    const visibleColumn = (dx + n) % n <= east - west;
    for (let y = Math.max(0, north - 1); y <= Math.min(n - 1, south + 1); y++) {
      if (visibleColumn && y >= north && y <= south) continue;
      tiles.push([x, y]);
      if (tiles.length === 8) return tiles;
    }
  }
  return tiles;
}

// Only visible requests retry saturation. A closed session (404), rejected
// request (403) or cancelled render (409) must never restart.
export async function visibleTile(url: string, signal: AbortSignal) {
  for (const pause of [0, 60, 180, 420]) {
    signal.throwIfAborted();
    if (pause)
      await new Promise<void>((resolve, reject) => {
        const abort = () => {
          clearTimeout(timer);
          reject(signal.reason);
        };
        const timer = setTimeout(() => {
          signal.removeEventListener("abort", abort);
          resolve();
        }, pause);
        signal.addEventListener("abort", abort, { once: true });
      });
    const response = await fetch(url, { signal });
    signal.throwIfAborted();
    if (response.ok) return response;
    await response.body?.cancel();
    if (response.status !== 503 && response.status !== 429) break;
  }
  throw new Error("Atlas tile unavailable");
}

const geojson = new GeoJSON({ dataProjection: "EPSG:4326", featureProjection: "EPSG:3857" });

export function studioTileLoader(signal: AbortSignal, vector: boolean) {
  return (tile: Tile, url: string) => {
    const pending = new AbortController();
    const abort = () => pending.abort();
    const changed = () => {
      if (tile.getState() === TileState.EMPTY) abort();
    };
    if (signal.aborted) {
      tile.setState(TileState.EMPTY);
      return;
    }
    signal.addEventListener("abort", abort, { once: true });
    tile.addEventListener("change", changed);
    void visibleTile(url, pending.signal)
      .then(async (response) => {
        if (vector) {
          const data = await response.json();
          pending.signal.throwIfAborted();
          (tile as VectorTile<Feature>).setFeatures(geojson.readFeatures(data) as Feature[]);
        } else {
          const blob = await response.blob();
          pending.signal.throwIfAborted();
          const src = URL.createObjectURL(blob);
          try {
            const image = new Image();
            image.src = src;
            await image.decode();
            pending.signal.throwIfAborted();
            (tile as ImageTile).setImage(image);
          } finally {
            URL.revokeObjectURL(src);
          }
        }
      })
      .catch(() => {
        if (tile.getState() === TileState.LOADING)
          tile.setState(pending.signal.aborted ? TileState.EMPTY : TileState.ERROR);
      })
      .finally(() => {
        signal.removeEventListener("abort", abort);
        tile.removeEventListener("change", changed);
      });
  };
}
