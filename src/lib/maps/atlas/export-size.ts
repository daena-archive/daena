import type { AtlasRenderRequest } from "../../project/types.ts";

// Measure both axes in projected radians. Latitude degrees shrink toward the
// poles and would squash a high-latitude Studio view in the exported image.
function projectedAspect(extent: AtlasRenderRequest["extent"], projection: AtlasRenderRequest["projection"]) {
  const y = (micro: number) => Math.asinh(Math.tan((micro * Math.PI) / 180_000_000));
  const delta = extent.eastLonMicro - extent.westLonMicro;
  const span = ((delta % 360_000_000) + 360_000_000) % 360_000_000 || 360_000_000;
  if (projection === "equirectangular") return (extent.northLatMicro - extent.southLatMicro) / span;
  return (y(extent.northLatMicro) - y(extent.southLatMicro)) / ((span * Math.PI) / 180_000_000);
}

export function mercatorHeight(
  extent: AtlasRenderRequest["extent"],
  width: number,
  projection: AtlasRenderRequest["projection"] = "web-mercator",
) {
  return Math.max(1, Math.round(width * projectedAspect(extent, projection)));
}

export function fitMercatorSize(
  extent: AtlasRenderRequest["extent"],
  width: number,
  maxHeight: number,
  projection: AtlasRenderRequest["projection"] = "web-mercator",
) {
  const fitted = Math.min(width, Math.max(1, Math.floor(maxHeight / projectedAspect(extent, projection))));
  return { width: fitted, height: mercatorHeight(extent, fitted, projection) };
}
