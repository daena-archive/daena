<script lang="ts">
import type { preview } from "./model";
let { image }: { image: ReturnType<typeof preview> } = $props();
</script>

{#each image.images as bg}
  <image href={bg.url} x={bg.x} y={bg.y} width={bg.width} height={bg.height} opacity={bg.opacity} />
{/each}
<g transform={image.down ? undefined : "scale(1,-1)"} fill-rule="evenodd">
  {#each image.paths as path}
    <path
      d={path.d}
      fill={path.fill}
      fill-opacity={path.style.fillOpacity}
      opacity={path.opacity}
      stroke={path.style.stroke}
      stroke-width={path.style.strokeWidth}
      vector-effect="non-scaling-stroke" />
  {/each}
</g>
