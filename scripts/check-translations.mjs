import { execFileSync } from "node:child_process";

// Run the same rendered workflows with the translator's copy assertions enabled.
const checks = [
  "ui-copy.test",
  "ui-language.test",
  "wiki-localization.test",
  "external-import-dialog.test",
  "shell-tabs.test",
  "ai-writing-dialog.test",
  "git-settings-ux.test",
  "check-language-ui-drift",
  "check-lore-ui-drift",
  "check-timeline-ui-drift",
  "check-writing-ui-drift",
];

for (const check of checks) {
  execFileSync(process.execPath, ["--experimental-strip-types", `scripts/${check}.mjs`], {
    env: { ...process.env, DAENA_CHECK_TRANSLATIONS: "1" },
    stdio: "inherit",
  });
}
