# Writing Studio desktop checks

## Manual checks

Check the isolated view and its grants (slice 1) before testing slices
2, 3b, 4 and 5 together in the packaged app. Test windowed and full-screen
views. Repeat close and quit (3a) across desktop platforms.
Follow the [Writing bridge rules](../plugins/PLUGIN_PLATFORM.md#bundled-editor-boundaries),
[editor save contract](../storage/STORAGE.md#editor-saves) and
[tab checks](../ui/TABS_DESKTOP.md#desktop-checks).

1. **Editing and saving (2 and 5).** Create a manuscript with an opening
   note, then try a refused note save. Verify the entry remains and the
   failure is visible. Open a Lore entry and a Map note in the shell.
   Edit both a manuscript and a reference page. Check pending, saving and
   saved states, Article and Edit, and immediate navigation to another
   entry, collection or module. Reopen and compare the text.
2. **Long documents.** Load and edit more than 256 KiB. Exercise chunked
   draft transfer above 128 KiB. Interrupt the transfer and confirm a
   failed save blocks departure until retry.
3. **Conflicts.** Race a draft with a competing save. Try Reload, Keep
   mine and a recovery copy separately. Edit `document.md` externally
   and check [portable review](../storage/STORAGE.md#reviewing-portable-changes)
   preserves both versions.
4. **Shell integration (3b).**
   - Use Edit identity and Archive from the header. Check confirmation,
     cancellation, focus return, title changes and caret preservation.
   - Try Quick Open, New, Back and Forward from the focused editor.
     Check Alt+Left and Alt+Right against platform word navigation.
   - Enter and exit full screen with the toggle and Escape, then select
     another entry. Check deferred shell notices and visible save errors.
   - Open and dismiss dialogs and overlapping menus. Recheck the inspector,
     relationships, assets, Show on map and Fill empty fields. Verify
     document and field changes save together.
5. **AI (4).** Follow the [integrated checks](ai.md#integrated-save-and-index-checks).
   Try Custom instruction with and without a selection. Compare current
   selection with saved retrieval context during autosave. Test cancellation,
   Escape, retry, semantic search and keyword fallback. Disable AI and check
   the menu disappears. Distinguish a retained tab from a replaced entry
   or closed webview under the [request lifecycle](../ai/AI_INTEGRATION.md#94-streaming-transport).
6. **Editor content.** Insert images, mention and rename entities, open
   links with the button and Cmd/Ctrl+click, and follow external links.
   Check refreshed labels and references after switching entries.
7. **Quit (3a).** Quit immediately after typing. Repeat with the window
   close button and project close. Reopen and compare the text, then run
   the [Phase 5 failure cases](save-reliability.md#phase-5--failure-and-recovery-matrix).
