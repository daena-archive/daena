<script lang="ts">
import { VECTOR_MAX_FEATURES, VECTOR_MAX_LAYERS } from "../../../packages/plugin-sdk/src/maps";
import type { GitSnapshot } from "$lib/project/client";
import { isOpenLayersDescriptor, parseCoordinateSpace, authoredToNormalized } from "$lib/maps/editor/coordinate-space";
import { parseVectorCollection, parseVectorLayers } from "$lib/maps/native-vector/source";
import type { VectorFeature } from "$lib/maps/native-vector/types";

let {
  result,
  fields,
  files,
}: {
  result: GitSnapshot;
  fields: GitSnapshot["snapshot"]["fields"];
  files: GitSnapshot["snapshot"]["assets"];
} = $props();

let zoom = $state(1);
let toggled = $state<string[]>([]);
const preview = $derived.by(() => {
  const field = (key: string) => fields.find((f) => f.namespace === "maps" && f.key === key)?.value;
  const map = field("map");
  if (!isOpenLayersDescriptor(map)) return null;
  const space = parseCoordinateSpace(map.coordinateSpace);
  if (!space) return null;
  const [left, top, right, bottom] = space.extent;
  const width = 1000;
  const height = (width * (bottom - top)) / (right - left);
  if (!(height > 0 && Number.isFinite(height))) return null;
  const position = (p: number[]) => {
    const [x, y] = authoredToNormalized(p[0], p[1], space);
    return [x * width, y * height];
  };
  function shape(feature: VectorFeature) {
    const geometry = feature.geometry;
    const stroke = (line: number[][]) => "M" + line.map((p) => position(p).join(",")).join("L");
    const polygon = (rings: number[][][]) => rings.map((line) => stroke(line) + "Z").join("");
    switch (geometry.type) {
      case "Point":
        return { points: [position(geometry.coordinates)] };
      case "MultiPoint":
        return { points: geometry.coordinates.map(position) };
      case "LineString":
        return { path: stroke(geometry.coordinates), filled: false };
      case "MultiLineString":
        return { path: geometry.coordinates.map(stroke).join(""), filled: false };
      case "Polygon":
        return { path: polygon(geometry.coordinates), filled: true };
      case "MultiPolygon":
        return { path: geometry.coordinates.map(polygon).join(""), filled: true };
    }
  }
  const images = new Map(files.map((file) => [file.id, result.images[file.path]]));
  try {
    const backgrounds = (map.backgrounds ?? [])
      .filter((b) => b.visible)
      .map((b) => {
        const [x1, y1] = position(b.extent.slice(0, 2));
        const [x2, y2] = position(b.extent.slice(2));
        return {
          url: images.get(b.assetId),
          x: Math.min(x1, x2),
          y: Math.min(y1, y2),
          width: Math.abs(x2 - x1),
          height: Math.abs(y2 - y1),
          opacity: b.opacity,
        };
      });
    const source = result.maps?.[map.sourceAssetId];
    const features = source ? parseVectorCollection(new TextEncoder().encode(source)).features : [];
    const definitions = parseVectorLayers(field("layers"));
    if (features.length > VECTOR_MAX_FEATURES || definitions.length > VECTOR_MAX_LAYERS) return null;
    const layers = definitions
      .sort((a, b) => a.order - b.order)
      .map((layer) => ({
        ...layer,
        image: layer.kind === "raster" ? images.get(layer.rasterAssetId) : undefined,
        shapes: features
          .filter((f) => f.properties.daena.layerId === layer.id)
          .map((f) => ({ ...shape(f), name: f.properties.daena.name })),
      }));
    return {
      width,
      height,
      backgrounds,
      layers,
      incomplete:
        !source ||
        backgrounds.some((b) => !b.url) ||
        layers.some((l) => l.kind === "raster" && !l.image) ||
        layers.reduce((n, l) => n + l.shapes.length, 0) !== features.length,
    };
  } catch {
    // Older or unsupported map formats remain available as records.
    return null;
  }
});
</script>

{#if preview}
  <div class="toolbar">
    <button class="quiet-button" disabled={zoom <= 1} onclick={() => (zoom /= 2)} aria-label="Zoom out">−</button>
    <button class="quiet-button" onclick={() => (zoom = 1)}>Fit map</button>
    <button class="quiet-button" disabled={zoom >= 8} onclick={() => (zoom *= 2)} aria-label="Zoom in">+</button>
    {#each preview.layers as layer}
      <label
        ><input
          type="checkbox"
          checked={layer.defaultVisible !== toggled.includes(layer.id)}
          onchange={() =>
            (toggled = toggled.includes(layer.id)
              ? toggled.filter((id) => id !== layer.id)
              : [...toggled, layer.id])} />{layer.name}</label>
    {/each}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need arrow-key scrolling at higher zoom.) -->
  <div class="viewport" role="region" aria-label="Scrollable historical map" tabindex="0">
    <svg
      role="img"
      aria-label="Historical map preview"
      viewBox={"0 0 " + preview.width + " " + preview.height}
      style:width={zoom * 100 + "%"}>
      {#each preview.backgrounds as b}
        {#if b.url}<image
            href={b.url}
            x={b.x}
            y={b.y}
            width={b.width}
            height={b.height}
            opacity={b.opacity}
            preserveAspectRatio="none" />{/if}
      {/each}
      {#each preview.layers as layer}
        {#if layer.defaultVisible !== toggled.includes(layer.id)}
          <g opacity={layer.opacity}>
            {#if layer.image}<image
                href={layer.image}
                width={preview.width}
                height={preview.height}
                preserveAspectRatio="none" />{/if}
            {#each layer.shapes as feature}
              <g
                ><title>{feature.name || layer.name}</title>
                {#if feature.points}
                  {#each feature.points as point}
                    <circle cx={point[0]} cy={point[1]} r={6 / zoom} fill="var(--accent-dark)" stroke="white" />
                  {/each}
                {:else}
                  <path
                    d={feature.path}
                    stroke="var(--accent-dark)"
                    vector-effect="non-scaling-stroke"
                    fill-rule="evenodd"
                    fill={feature.filled ? "var(--accent-dark)" : "none"}
                    fill-opacity=".28" />
                {/if}</g>
            {/each}
          </g>
        {/if}
      {/each}
    </svg>
  </div>
{/if}
{#if !preview || preview.incomplete}
  <p>Some map data cannot be previewed. See the saved fields and attachments below.</p>
{/if}

<style>
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 8px;
}
.viewport {
  overflow: auto;
  max-height: 46vh;
  border: 1px solid var(--line);
  background: var(--canvas);
  border-radius: 8px;
}
svg {
  display: block;
  max-width: none;
}
</style>
