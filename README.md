# Daena Archive

![Daena Archive logo](static/branding/logo.png)

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Status: Pre-release](https://img.shields.io/badge/status-pre--release-orange.svg)](#current-status)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey.svg)](https://github.com/daena-archive/daena/releases)
[![GitHub downloads](https://img.shields.io/github/downloads/daena-archive/daena/total.svg)](https://github.com/daena-archive/daena/releases)

> "Daena" (Avestan pronunciation: [dʌeːnaː]) is a Zoroastrian concept
> representing insight and revelation.
>
> - [Wikipedia](https://en.wikipedia.org/wiki/Daena)

Daena Archive is a free, open-source desktop app for building fictional worlds
and writing stories in them. Create a city once, pin it on a map, link it to a
battle on your timeline, and mention it in a chapter. Each link takes you back
to the same entry.

Daena works offline and keeps each project in a folder on your computer.
You don’t need an account or subscription.

## Current status

Daena is **pre-release software**. Project formats and plugin APIs may change
before 1.0. Make a [separate backup](#your-data-and-backups) before upgrading.
Some features described here may be ahead of the latest release.

## Download

On [GitHub Releases](https://github.com/daena-archive/daena/releases),
download the **`daena-` archive** for your computer and extract it.
Daena uses `updater.json` and `updater-` files for in-app updates.
Windows and Linux ARM64 builds start with the first alpha after
`v0.1.0-alpha.8`. Intel Macs are unsupported.

| Platform | Archive ending | Open |
| --- | --- | --- |
| macOS on Apple Silicon | `macos-aarch64.zip` | Open the `.dmg`, drag Daena Archive to Applications and launch it there |
| Windows x86_64 | `windows-x86_64.zip` | The `.exe` installer |
| Windows ARM64 | `windows-aarch64.zip` | The `.exe` installer |
| Linux x86_64 | `linux-x86_64.tar.gz` | Run `./Daena.AppImage` |
| Linux ARM64 | `linux-aarch64.tar.gz` | Run `./Daena.AppImage` |

On Linux, keep the AppImage in a folder you can write to. If needed, run
`chmod +x Daena.AppImage` before launching it. See the release notes for
first-launch instructions or [build from source](README.DEV.md#setup).

### Updating Daena

If your version predates in-app installation, [install a newer version
manually](#download) once. For subsequent updates, open **Settings →
General → Updates** and select **Check for update**. The **Auto** channel
follows your installed version. **Automatically check for updates** is
off by default. If enabled, Daena checks GitHub at most once every 24 hours
while open. Checks never download or install anything automatically.

[Back up your projects](#your-data-and-backups) before upgrading. Choose
**Download update** and wait for Daena to verify the package. Confirm
**Install and restart** to save your work, close the open project and
restart Daena. **Later** keeps the download for this session. Quitting
discards it. If in-app installation is unavailable, choose **View release**
for the manual download. See [update controls and recovery](docs/ui/UI_UX.md#application-updates).

## Features

- **Lore and [Houses](docs/houses/HOUSES.md)** — Connect characters, places, and factions. Trace family trees, define custom fields, and track traits and resources with [Profiles](docs/lore/LORE_PROFILES.md#27-current-product).
- **Writing Studio** — Organize series, books, and chapters. Use `@` to mention entries or keep a character sheet [beside your draft](docs/ui/TABS.md).
- **Timeline** — Place events and eras on a Gregorian or custom calendar and explore them in Chronology.
- **[Maps](docs/maps/MAPS.md)** — Draw over an image, arrange maps on a canvas, or generate a physical world. Export Atlas maps as PNG, SVG, or PDF.
- **[Language](docs/language/LANGUAGE_MODULE.md)** — Build a lexicon, describe sounds and grammar, and add glossed examples.
- **[Import](docs/import/EXTERNAL_IMPORT_SYSTEM.md)** — Review entries and attachments before adding Markdown, plain text, HTML, DOCX, ZIP archives, Obsidian vault folders, or MediaWiki XML.
- **[Optional AI assistance](docs/ai/AI_INTEGRATION.md#101-configuration-ownership)** — Review suggestions from local models, OpenAI-compatible services, or Anthropic. You control remote access per project. Generate [images locally](docs/ai/AI_IMAGE_GENERATION.md) with ComfyUI.
- **[Extensions](docs/plugins/PLUGIN_SDK.md)** — Install plugins from a file or the [catalog](docs/plugins/PLUGIN_REGISTRY.md) and review their permissions per project.

## Your data and backups

**Autosave keeps edits on this device.** In **Project Center → Data & recovery**,
create a [portable backup](docs/storage/STORAGE.md#portable-and-recovery-backups)
to move your project or a recovery backup to include saved edits still awaiting
export. Keep a copy outside the project folder.

With Git installed, use **Project Center → Snapshots** to save selected changes
and browse earlier drafts. [Remote backup](docs/git/GIT_INTEGRATION.md#what-snapshots-supports-today)
is optional and one-way. It uploads committed history, including deleted files.
[Restoring on a new device and syncing changes](docs/plans/snapshots.md) are still planned.

## About Daena

I started Daena to organize the worlds I imagined during daydreams and
sleepless nights.

Daena will always be free and open source under the [Apache License 2.0](LICENSE).
You can help by [reporting bugs](https://github.com/daena-archive/daena/issues),
[contributing code](README.DEV.md), or sharing it with another worldbuilder.
