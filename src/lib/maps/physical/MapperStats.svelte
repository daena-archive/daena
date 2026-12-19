<script lang="ts">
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
  return `Temperature ranges from ${formatCentiC(metrics.minimumSeasonalTemperatureCentiC)} to ${formatCentiC(metrics.maximumSeasonalTemperatureCentiC)} across the solstices. Temperatures fall below 0 °C at both solstices on ${pct(metrics.permanentlyFrozenLandPpm)} of land and at one solstice on ${pct(metrics.seasonallyFrozenLandPpm)}. Rainfall in the two solstice months differs on average by ${metrics.meanSeasonalPrecipitationRangeMm.toLocaleString("en-US")} mm. The tropical convergence zone lies near ${(metrics.itczLatitudeMilliDeg / 1000).toFixed(1)}° latitude. Easterlies cover ${pct(metrics.easterlyCellPpm)} of the globe. Storm formation is favoured over ${pct(metrics.stormProneOceanPpm)} of ocean.`;
}

function formatAridityLabel(ppm: number) {
  if (ppm < 200_000) return "humid";
  if (ppm < 500_000) return "sub-humid";
  if (ppm < 800_000) return "semi-arid";
  return "arid";
}

function climateStats(): Array<{ label: string; value: string }> {
  const metrics = climate.metrics;
  const strength =
    metrics.meanWindSpeedMilli < 400 ? "light" : metrics.meanWindSpeedMilli < 1_200 ? "moderate" : "strong";
  const stormsPerYear = (metrics.expectedStormsPerYearMilli ?? 0) / 1_000;
  return [
    { label: "Warmest solstice", value: formatCentiC(metrics.maximumSeasonalTemperatureCentiC) },
    { label: "Coldest solstice", value: formatCentiC(metrics.minimumSeasonalTemperatureCentiC) },
    { label: "Mean seasonal range", value: formatCentiC(metrics.meanSeasonalRangeCentiC) },
    { label: "Mean rainfall", value: `${metrics.meanPrecipitationMmPerYear.toLocaleString("en-US")} mm/yr` },
    { label: "Land aridity", value: formatAridityLabel(metrics.meanLandAridityPpm) },
    { label: "Winds", value: `${strength} · ${(metrics.meanWindSpeedMilli / 1000).toFixed(1)} m/s` },
    {
      label: "Dominant land biome",
      value: climate.biomeLegend.find((entry) => entry.id === metrics.dominantLandBiome)?.name || "Unclassified",
    },
    { label: "Storms", value: `${stormsPerYear.toFixed(1)}/yr` },
    { label: "Growing season", value: pct(metrics.meanLandGrowingSeasonPpm) + " of year" },
    {
      label: "Dry / wet",
      value: pct(metrics.meanLandDrySeasonPpm) + " / " + pct(metrics.meanLandWetSeasonPpm) + " of year",
    },
  ];
}

function hydrologyStats(): Array<{ label: string; value: string }> {
  const metrics = hydrology.metrics;
  return [
    { label: "Lakes", value: metrics.lakeCount.toLocaleString("en-US") },
    { label: "Rivers", value: metrics.riverCount.toLocaleString("en-US") },
    { label: "Watersheds", value: metrics.watershedCount.toLocaleString("en-US") },
    { label: "Coast segments", value: `${metrics.coastlineSegmentCount.toLocaleString("en-US")}` },
    { label: "Islands", value: metrics.islandCount.toLocaleString("en-US") },
  ];
}

function hazardStats(): Array<{ label: string; value: string }> {
  const metrics = hazards.metrics;
  return [
    { label: "Volcanoes", value: metrics.volcanicSourceCount.toLocaleString("en-US") },
    { label: "Non-dormant", value: metrics.nonDormantSourceCount.toLocaleString("en-US") },
    { label: "Quake peak", value: `${Math.round(metrics.earthquakeMaxPpm / 10_000)}%` },
    { label: "Eruption peak", value: `${Math.round(metrics.volcanicMaxPpm / 10_000)}%` },
  ];
}
</script>

{#each [{ name: "Climate", rows: climateStats() }, { name: "Water and land", rows: hydrologyStats() }, { name: "Hazards", rows: hazardStats() }] as group}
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
  <summary>Full climate summary</summary>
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
