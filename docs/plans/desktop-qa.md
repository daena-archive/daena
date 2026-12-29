# Desktop QA

Use disposable projects in the current desktop build. Record the OS, build,
steps and failing result with the original issue ID. Keep all IDs through
OBS-116 reserved. The next new report is **OBS-117**. Record suspected
causes separately from observations.

## OBS-003 — Writing paused for a checkpoint review with matching contents

**High priority on macOS.** Verify during a development reload. A matching
checkpoint previously left both panes read-only. The packaged checks did
not cover a frontend rebuild or capture the failing watcher event.

1. Keep a manuscript with an automatic mention beside the linked Lore
   person. During a frontend rebuild, reopen the project if necessary.
   Try Find and Escape before renaming Mira Vale to Mira Shore, Mira Lake,
   Mira Del Rio and Mira Bay in succession. Repeat in Article and Edit.
2. Archive and restore the person and manuscript across a reopen. Create a
   manuscript with its content pane hidden. Choose **New in this manuscript**,
   type `Signal fires dotted the coast.` and immediately try to archive
   the parent. Repeat chapter creation after restoring the parent.
3. Add the restored person to an empty House. Create a new member in a
   second House. Compare rapid edits with a slow run.
4. Local edits should save without an external-change prompt. If editing
   pauses, capture watcher events, checkpoint generations, review snapshots,
   file hashes and actual chapter or member files **before recovery**.
   Compare any **File absent** claim with the files on disk. Cancel, refresh
   and review again. Confirm saved content and links survive reopening.

## OBS-004 — Undo leaves pasted paragraphs in place

**High priority on macOS.** Use a physical keyboard in packaged Writing
and Lore. Simulated input cannot close this check.

1. Note the word count and paste ` Amber start.`, a blank line and
   `Amber end.` together at the end of the document. Press ⌘Z once
   without moving the insertion point. Press ⇧⌘Z to restore the paste.
2. Repeat with fresh text using **Edit → Undo** and the editor’s **More**
   menu. Compare with a normal text field.
3. Repeat in both panes using **Quick Open → Option+Return**, with and
   without dragging the divider. Record focus and failure frequency.
   Undo must remove exactly one paste from the focused editor and Redo
   must restore it. The other document and its history must stay unchanged.

## Desktop retest scenarios

Verify OBS-100 and OBS-102 through OBS-116 in the packaged app. Start
with OBS-109, OBS-110, OBS-112, OBS-102, OBS-105 and OBS-104 for their
effects on saved content, sources and work in progress. Use synthetic
content and limit remote permissions to the test project.

### Timeline

**OBS-100** — Create Landfall on 1850-12-31 with no end or time. Show it
alone beside Writing at [480 px](../ui/TABS.md#narrow-windows) and 522 px.
Click Fit, select Landfall, zoom out three times, then Fit again. Switch
tabs and return. Repeat with a 12:30 start. Check visible digits on the
middle ticks independently of accessibility text and clipped edge ticks.
Compare the [Fit ranges](../ui/UI_UX.md#timeline) including a second event in 1250.
Middle ticks must show distinct, readable dates or times at both widths.

### AI integration desktop QA

Use a disposable **Quay** project with LM Studio and GPT-OSS 20B. For the
remote cases, use OpenRouter with `openrouter/free`. Follow the
[provider setup](../ai/AI_INTEGRATION.md#101-configuration-ownership),
enable AI in **Project → AI**, choose **Use in project**, set the model
and click **Connect**. Leave remote embeddings off. Grant access only to
the test project for cases that need it and revoke it afterwards. Create
a Lore person **Mira Vale** and a Writing manuscript **Nightwatch**. Save
a sentence in each before starting.

- **OBS-102** — Select `a sound` in `Mira heard a sound before dawn.`
  Choose **Generate text**. Inspect Original and accept `the bell`. Repeat
  with ⌘A and `A bell rang.`, then with a caret. Reopen and compare the
  result with [Rewrite selection](../ai/AI_INTEGRATION.md#31-assisted-writing).
  Generate must insert after a selection and preserve the selected text. Rewrite replaces only its displayed original.
- **OBS-103** — Generate immediately after `The fog was very thick.` and
  edit the proposal to ` The keeper lit the lamp.` with one leading space.
  Repeat without it. Compare the editor and `document.md` after saving.
  A whitespace-only proposal must keep acceptance disabled.
  Keep the exact boundary spaces in both representations.
- **OBS-104** — On each provider, ask for a five-paragraph winter storm
  rewrite in Nightwatch. Switch to Project in the same group and back
  during preparation, streaming and after editing the result. Keep the
  settings unchanged and check for a [single request](../ai/AI_INTEGRATION.md#94-streaming-transport).
  Return to the pending request or edited review without resubmitting. Closing or evicting the tab must cancel the request.
- **OBS-105** — Give only Mira the phrase `Golden Quay`. Before the first
  snapshot, select just Project settings and Mira. Click **Write with AI**,
  then select Nightwatch and deselect Mira. Include the Writing plugin
  config if needed. Try both providers. Check the title and notes for
  omitted material before and after regenerating. No snapshot is required.
  Change paths before the request ID arrives and during streaming. Cancel the stale request, restore the prior message and ignore late results. Regeneration must use only the new selection.
- **OBS-106** — With a saved OpenRouter key and **Model listed**, try
  Generate in both editors and Write with AI in Snapshots before granting
  [project consent](../ai/AI_INTEGRATION.md#103-remote-disclosure-policy)
  and after revoking it. Compare with a missing key.
  Keep the approval instruction visible after notifications expire. Distinguish missing permission from failed authentication.
- **OBS-107** — In Mira’s Details, use **Fill with AI** and Retry with
  access denied. Compare with invalid structured output and a successful
  empty response. Wait for notifications to expire before checking the review.
  Retain errors, distinguish an empty success, keep fields unchanged and show one Close action.
- **OBS-108** — With GPT-OSS, leave Embedding model blank, disable Embeddings
  and connect. Compare both indexing controls, then enable Embeddings and
  select MiniLM. Check the controls again after disabling Embeddings.
  Explain both disabled controls. Rebuild after enabling support and check retry after a denial.

### AI prompts, sources and recovery

Use **Harbor** with local `openai/gpt-oss-20b` and keyword search only.
Keep **Orchard** disabled with a separate prompt to check project isolation.
See [proposal and source review](../ai/AI_INTEGRATION.md#11-shared-user-experience).

For OBS-109 through OBS-111, start each test with this saved example.

- Create a Lore person **Selene Brook** with the text
  `Selene Brook is the keeper of Lantern Pier. Only the cobalt bell signals low tide.`
- In a Writing manuscript **The Crossing**, enter
  `The boat passed beneath the old pier. Dawn was quiet.` followed by a
  space. Use **Link to lore entry (@)** to insert Selene Brook with the
  automatic label, then type ` heard it.` Leave **World** empty initially.
- To add a World relationship, open **Details → Relationships**, expand
  **Writing Studio**, search **World** for Selene Brook, press Return and
  choose **Done**. Confirm one linked entry.
- For the source tests, place the caret in the manuscript without selecting
  text. Use **Ask AI → Generate text** with `Which bell signals low tide at Lantern Pier? Give only the color from the linked Selene Brook entry.`

### Review and prompt checks

- **OBS-109** — Select all and request `Repeat the original selection exactly. Keep all existing Markdown and punctuation.`
  If needed, paste the original `document.md` into the proposal using
  the real mention ID. Accept, wait for **Saved locally**, reopen and
  inspect the saved token. Repeat in Lore with `Bryn visited`, the
  mention and `at dawn.` separated by spaces. Follow the link and rename Selene.
  The saved link must retain the entity ID and follow the rename in both the unchanged and edited rewrite.
- **OBS-110** — Add the relationship and open Selene’s source in the
  completed review. Edit the proposal. In another tab change `cobalt` to
  `silver` and wait for save. Return and compare the cited and current lines
  before and after Check again. Retry and repeat with `bronze`.
  Show Changed automatically on each return, retain the quoted source and keep proposal edits.
- **OBS-111** — Start with the original cobalt text. Ask the bell question
  with only a mention, inspect Sources and discard. Repeat with the World
  relationship using the same prose, model and permissions.
  Explain the relationship requirement before sending. Verify the cited evidence against the linked entry.
- **OBS-112** — Save Harbor voice and Ferry voice with Show in menus enabled.
  Use `Use only these two words: Copper moon.` and `Use only these two words: Golden ferry.`
  respectively. Reopen, clear Harbor voice’s Name with ⌘A and Backspace,
  press Tab and reopen again.
  Restore the saved name and instruction without saving a blank. A valid trimmed rename must survive reopening.
- **OBS-113** — Try giving both templates the name Harbor voice on creation
  and rename. In an older duplicate pair, require selection for only the
  first template. Compare both commands and their instructions in Ask AI.
  Reject duplicates including case variants within the same group. Number older duplicates so each instruction remains identifiable.
- **OBS-114** — Generate a sentence in both editors. Change the proposal to
  `Beneath the bridge the third warning bell broke our silence.` Press Tab,
  Retry and Cancel during preparation. Compare the draft and original before acceptance.
  Also cancel during polling and at completion. Preserve the edited sentence and evidence and verify the exact text on acceptance.
- **OBS-115** — Repeat the edit, Tab away and press Escape without retrying.
  Compare with Escape on an untouched proposal and with explicit Discard.
  Escape must retain a manual edit and explain Discard. Only explicit discard should lose the edit.
- **OBS-116** — Rewrite a saved Lore document. Enter `- Slate` and `- Silver`
  on separate lines. Repeat between paragraphs. Remove only the bullet prefixes
  and accept. Compare saved line breaks after reopening and confirm that
  Discard leaves the original intact.
  Explain why list acceptance is disabled. Reopen the corrected prose and compare line breaks.
