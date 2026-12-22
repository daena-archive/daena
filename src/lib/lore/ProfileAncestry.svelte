<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { ProfileDocument } from "./profile.ts";
import { applyDndAncestry, dndAncestriesByLineage, matchingDndAncestry } from "./profilePresets.ts";

let { profile, onchange }: { profile: ProfileDocument; onchange: (next: ProfileDocument) => void } = $props();
const groups = dndAncestriesByLineage();
</script>

<label
  >{$ui("Ancestry")}
  <select
    aria-label={$ui("Ancestry")}
    value={matchingDndAncestry(profile)?.id ?? ""}
    onchange={(event) => onchange(applyDndAncestry(profile, event.currentTarget.value))}>
    <option value="">{$ui("Custom")}</option>
    {#each groups as group}
      <optgroup label={group.lineage}>
        {#each group.ancestries as ancestry}
          <option value={ancestry.id}>{ancestry.name}</option>
        {/each}
      </optgroup>
    {/each}
  </select>
</label>

<style>
label {
  display: grid;
  gap: 4px;
  min-width: 0;
  font-size: 12px;
  color: var(--ink-soft);
}
select {
  --control-min-height: 32px;
  background: var(--surface);
  color: var(--ink);
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  min-height: var(--control-min-height);
  min-width: 0;
  max-width: 100%;
  padding: 0 8px;
  font-size: 13px;
}
</style>
