<script lang="ts">
import { messages } from "$lib/i18n";

type Mode = "read" | "edit";
let {
  mode,
  disabled = false,
  onChange,
}: { mode: Mode; disabled?: boolean; onChange: (mode: Mode) => void } = $props();
</script>

<div class="document-mode-toggle" role="group" aria-label={$messages.workspace.documentMode}>
  <button type="button" aria-pressed={mode === "read"} {disabled} onclick={() => onChange("read")}>
    {$messages.workspace.article}
  </button>
  <button type="button" aria-pressed={mode === "edit"} {disabled} onclick={() => onChange("edit")}>
    {$messages.workspace.edit}
  </button>
</div>

<style>
.document-mode-toggle {
  display: flex;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--canvas);
}
button {
  min-height: var(--control-min-height);
  padding: 4px 9px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
  font: var(--type-control);
  font-weight: 600;
}
button:enabled:hover {
  color: var(--ink);
  background: var(--surface);
}
button[aria-pressed="true"] {
  border-color: var(--control-border);
  background: var(--surface);
  color: var(--ink);
}
button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}
</style>
