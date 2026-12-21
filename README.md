# Daena Archive

![Daena Archive logo](static/branding/logo.png)

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Version: v0.1.0-beta](https://img.shields.io/badge/version-v0.1.0--beta-orange.svg)](#current-status)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)](../../releases)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB.svg)](https://tauri.app)

> "Daena" (Avestan pronunciation: [dʌeːnaː]) is a Zoroastrian concept
> representing insight and revelation.
>
> - [Wikipedia](https://en.wikipedia.org/wiki/Daena)

Daena Archive is a free, open-source desktop app for building fictional worlds
and writing stories in them. It gives your notes, characters, places, history,
maps, languages, and manuscripts one connected home.

Daena works offline and keeps each project in a folder on your computer. You do
not need an account or a subscription.

## Current status

Daena is in active development (**v0.1.0-beta**) and is **not production
ready**. APIs, storage, and plugin contracts may change before `v1.0`. Track
progress in [GitHub Releases](../../releases) and [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Download

**Option 1 — Download the beta (recommended):**

1. Go to [Releases](../../releases) and download the installer for your OS.
2. Install and open Daena Archive, then create a new project folder.

**Option 2 — Build from source:**

```bash
deno install --node-modules-dir=auto
deno task tauri build
```

See [`README.DEV.md`](README.DEV.md) for full prerequisites.

## Features

- **Build a world bible** — Organize characters, places, factions, cultures, and custom entries with documents, structured details, relationships, and reversible archiving.
- **Houses and family trees** — Track families, lineages, and typed relationships with explorable tree views linked to Lore.
- **Connect your ideas** — Link entries in both directions, record relationship details, and preview related entries with hover cards.
- **Write stories alongside your notes** — Draft manuscripts with series → book → chapter outlines and reference pages, with inline `@` mentions to world entries.
- **Keep track of history** — Organize events and eras with Gregorian or custom calendars (including BCE) in a synced chronology view.
- **Create fictional languages** — Build lexicons, sounds, writing systems, grammar, word forms, and glossed examples without linguistics expertise.
- **Make maps part of the story** — Attach entries to offline vector, image-backed, or generated physical maps with Atlas tiles and PNG/SVG/PDF export (beta).
- **Bring in notes you already have** — Import Markdown, text, ZIP, HTML, DOCX, Obsidian vaults, and MediaWiki XML via a review-before-commit pipeline.
- **Make Daena match your world** — Customize types, fields, templates, and relationship metadata per project with live impact previews.
- **Find your way around** — Search with Quick Open, arrange [workspace tabs](docs/ui/TABS.md) side by side, and navigate each tab’s history independently. Workspace guides, light and dark themes, and Project Center are also available.
- **Optional AI assistance** — Review editable suggestions and their sources. Choose a local text server such as LM Studio or Ollama, an OpenAI-compatible service, or Anthropic Messages. Image generation uses local ComfyUI.
- **Keep your work under your control** — Stay offline with portable files, backups, [optional Git snapshots](#snapshots-and-backup), update channels, and rebuildable indexes.
- **Add more through plugins** — Extend with permission-scoped plugins without changing your core project. See [`docs/plugins/PLUGIN_SDK.md`](./docs/plugins/PLUGIN_SDK.md) and [`docs/plugins/PLUGIN_PLATFORM.md`](docs/plugins/PLUGIN_PLATFORM.md).

## Snapshots and backup

With Git installed, open **Project Center → Snapshots** and choose **Enable
snapshots** if prompted. Review the changes, select what to include, add a
message and choose **Create snapshot**. Local history works offline. Expand
a snapshot to compare changes or [open it read-only](docs/git/GIT_INTEGRATION.md#65-open-read-only)
without disturbing your current draft.

To keep a second copy, open **Backup & repository** and choose
**Connect repository**. Enter the address of an existing Git repository.
We recommend a private one. Public history can expose earlier drafts,
deleted files and author details.
**Check destination…** reads the remote branch without sending snapshots.
Choose **Back up now…** to upload committed history and verify the result.

**Back up after each snapshot** is a separate opt-in on this device. If
you already have snapshots, confirm the current history with **Back up now…**
first. Open **Project Status** to see the last confirmed backup and any
pending uploads. Autosave keeps edits on this device. Include them in a
new snapshot to back them up.

Backup is one-way. Daena does not yet pull updates from another device
or restore a new project from a remote. Review the
[backup limits](docs/git/GIT_INTEGRATION.md#backup-limits) and keep a
[separate recovery copy](docs/storage/STORAGE.md#portable-and-recovery-backups).

## Set up AI assistance

1. Open **Settings → AI providers → Add provider**. Choose a preset or
   compatible service, check its API base address and select **Save provider**.
2. For a remote service, choose **Add key** and enter the key in the native
   prompt. Daena saves it in your operating system's credential store. You
   can save different keys for different providers without setting an
   environment variable. Local loopback servers need no key.
3. Open **Project Center → AI** and choose **Use in project**. Select
   **Connect** to list models or enter a chat model ID. Enable AI for this
   project and review **Allow remote provider** before sending project text.

Saving a key does not grant access to any project. Remote providers may
charge for requests. See [provider setup and key sharing](docs/ai/AI_INTEGRATION.md#101-configuration-ownership)
and [Anthropic Messages](docs/ai/AI_INTEGRATION.md#anthropic-messages) for
custom addresses, permissions and retrieval limits.

## About Daena

Daena is, and forever will be, free and open source. It has no subscriptions,
paid features, or any other forms of monetization. If you find it useful, you
can help by [reporting bugs](../../issues), contributing code, or sharing it
with someone who enjoys worldbuilding.

Daena began as a personal attempt to organize the worlds created during
daydreams and sleepless nights. When I failed to find an application that suited
all my needs, I decided to create my own app.

## License

Daena is licensed under the [Apache License 2.0](LICENSE).
