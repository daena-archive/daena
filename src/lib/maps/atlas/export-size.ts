import type { AtlasRenderRequest } from "../../project/types.ts";

// Measure both axes in projected radians. Latitude degrees shrink toward the
// poles and would squash a high-latitude Studio view in the exported image.
function mercatorAspect(extent: AtlasRenderRequest["extent"]) {
  const y = (micro: number) => Math.asinh(Math.tan((micro * Math.PI) / 180_000_000));
  const delta = extent.eastLonMicro - extent.westLonMicro;
  const span = ((delta % 360_000_000) + 360_000_000) % 360_000_000 || 360_000_000;
  return (y(extent.northLatMicro) - y(extent.southLatMicro)) / ((span * Math.PI) / 180_000_000);
}

export function mercatorHeight(extent: AtlasRenderRequest["extent"], width: number) {
  return Math.max(1, Math.round(width * mercatorAspect(extent)));
}

export function fitMercatorSize(extent: AtlasRenderRequest["extent"], width: number, maxHeight: number) {
  const fitted = Math.min(width, Math.max(1, Math.floor(maxHeight / mercatorAspect(extent))));
  return { width: fitted, height: mercatorHeight(extent, fitted) };
}
