<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { PhysicalClimateProducts, PhysicalHydrologyProducts, PhysicalHazardProducts } from "$lib/project/client";
let {
  climate,
  hydrology,
  hazards,
}: { climate: PhysicalClimateProducts; hydrology: PhysicalHydrologyProducts; hazards: PhysicalHazardProducts } =
  $props();
function formatCentiC(value: number) {
  return `${(value / 100).toFixed(1)} °C`;
}

const pct = (ppm: number) => (ppm / 10_000).toFixed(1) + "%";

function climateSummary() {
  const metrics = climate.metrics;
  return $ui(
    "Temperature ranges from {0} to {1} across the solstices. Temperatures fall below 0 °C at both solstices on {2} of land and at one solstice on {3}. Rainfall in the two solstice months differs on average by {4} mm. The tropical convergence zone lies near {5}° latitude. Easterlies cover {6} of the globe. Storm formation is favoured over {7} of ocean.",
    formatCentiC(metrics.minimumSeasonalTemperatureCentiC),
    formatCentiC(metrics.maximumSeasonalTemperatureCentiC),
    pct(metrics.permanentlyFrozenLandPpm),
    pct(metrics.seasonallyFrozenLandPpm),
    metrics.meanSeasonalPrecipitationRangeMm.toLocaleString("en-US"),
    (metrics.itczLatitudeMilliDeg / 1000).toFixed(1),
    pct(metrics.easterlyCellPpm),
    pct(metrics.stormProneOceanPpm),
  );
}

function formatAridityLabel(ppm: number) {
  if (ppm < 200_000) return $ui("humid");
  if (ppm < 500_000) return $ui("sub-humid");
  if (ppm < 800_000) return $ui("semi-arid");
  return $ui("arid");
}

function climateStats(): Array<{ label: string; value: string }> {
  const metrics = climate.metrics;
  const strength =
    metrics.meanWindSpeedMilli < 400
      ? $ui("light")
      : metrics.meanWindSpeedMilli < 1_200
        ? $ui("moderate")
        : $ui("strong");
  const stormsPerYear = (metrics.expectedStormsPerYearMilli ?? 0) / 1_000;
  return [
    { label: $ui("Warmest solstice"), value: formatCentiC(metrics.maximumSeasonalTemperatureCentiC) },
    { label: $ui("Coldest solstice"), value: formatCentiC(metrics.minimumSeasonalTemperatureCentiC) },
    { label: $ui("Mean seasonal range"), value: formatCentiC(metrics.meanSeasonalRangeCentiC) },
    { label: $ui("Mean rainfall"), value: `${metrics.meanPrecipitationMmPerYear.toLocaleString("en-US")} mm/yr` },
    { label: $ui("Land aridity"), value: formatAridityLabel(metrics.meanLandAridityPpm) },
    { label: $ui("Winds"), value: `${strength} · ${(metrics.meanWindSpeedMilli / 1000).toFixed(1)} m/s` },
    {
      label: $ui("Dominant land biome"),
      value: climate.biomeLegend.find((entry) => entry.id === metrics.dominantLandBiome)?.name || $ui("Unclassified"),
    },
    { label: $ui("Storms"), value: `${stormsPerYear.toFixed(1)}/yr` },
    { label: $ui("Growing season"), value: $ui("{0} of year", pct(metrics.meanLandGrowingSeasonPpm)) },
    {
      label: $ui("Dry / wet"),
      value: $ui("{0} / {1} of year", pct(metrics.meanLandDrySeasonPpm), pct(metrics.meanLandWetSeasonPpm)),
    },
  ];
}

function hydrologyStats(): Array<{ label: string; value: string }> {
  const metrics = hydrology.metrics;
  return [
    { label: $ui("Lakes"), value: metrics.lakeCount.toLocaleString("en-US") },
    { label: $ui("Rivers"), value: metrics.riverCount.toLocaleString("en-US") },
    { label: $ui("Watersheds"), value: metrics.watershedCount.toLocaleString("en-US") },
    { label: $ui("Coast segments"), value: `${metrics.coastlineSegmentCount.toLocaleString("en-US")}` },
    { label: $ui("Islands"), value: metrics.islandCount.toLocaleString("en-US") },
  ];
}

function hazardStats(): Array<{ label: string; value: string }> {
  const metrics = hazards.metrics;
  return [
    { label: $ui("Volcanoes"), value: metrics.volcanicSourceCount.toLocaleString("en-US") },
    { label: $ui("Non-dormant"), value: metrics.nonDormantSourceCount.toLocaleString("en-US") },
    { label: $ui("Quake peak"), value: `${Math.round(metrics.earthquakeMaxPpm / 10_000)}%` },
    { label: $ui("Eruption peak"), value: `${Math.round(metrics.volcanicMaxPpm / 10_000)}%` },
  ];
}
</script>

{#each [{ name: $ui("Climate"), rows: climateStats() }, { name: $ui("Water and land"), rows: hydrologyStats() }, { name: $ui("Hazards"), rows: hazardStats() }] as group}
  <h4>{group.name}</h4>
  <dl>
    {#each group.rows as row}
      <div>
        <dt>{row.label}</dt>
        <dd>{row.value}</dd>
      </div>
    {/each}
  </dl>
{/each}
<details>
  <summary>{$ui("Full climate summary")}</summary>
  <p>{climateSummary()}</p>
</details>

<style>
h4 {
  margin: 0.6rem 0 0.25rem;
  color: #edc58d;
}
dl {
  margin: 0;
}
dl div {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.22rem 0;
  border-bottom: 1px solid #ffffff14;
}
dt {
  color: #c1ccd7;
}
dd {
  margin: 0;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
summary {
  cursor: pointer;
  padding-top: 0.75rem;
}
</style>
