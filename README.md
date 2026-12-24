<div align="center">
<img src="assets/logo.svg" width="96" height="96" alt="">

# Typechest

A font manager that gets a client's fonts ready and finds the closest font you own for each missing one.

[![CI](https://github.com/fabwaseem/typechest/actions/workflows/ci.yml/badge.svg)](https://github.com/fabwaseem/typechest/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/fabwaseem/typechest?include_prereleases)](https://github.com/fabwaseem/typechest/releases)
[![Licence: AGPL-3.0-only](https://img.shields.io/badge/licence-AGPL--3.0--only-1d3fa6)](LICENSE)

</div>

![A client job. Two fonts are missing. The client's letters are printed in grey with the closest owned font over them in blue.](docs/screenshots/job-missing.png)

## Why it exists

A client sends a layout, and two of its fonts are not on your computer. You then guess at a replacement, and learn about the reflowed text later. Typechest reads the letters stored in the client's PDF and measures them against every font you own. It prints the closest one over them and tells you how much longer or shorter the text will run.

It is also an everyday font manager: it lists the fonts in your folders, shows them in your own words and turns them on only when you need them.

Typechest is version 0.1.0. Nobody outside the project has tried it yet, so expect rough edges.

## What it does

**Jobs.** Add PDF, Word, PowerPoint, SVG, InDesign, IDML or Photoshop files. Typechest lists their fonts, turns on the ones you have and offers the closest match for the rest. It checks each font's licence for the use you name. The handover folder holds a report, the fonts that may be sent, and copies of Word, PowerPoint and SVG files that use the replacements.

![The same job with every gap filled](docs/screenshots/job-filled.png)

**Cabinet.** Every family in your own words, at any size, on white or black. Filter by style, weight, width, language, OpenType feature, foundry and licence. Look inside a font at its glyphs, axes and metrics.

**Compare.** Put fonts side by side, or print them on top of each other to see where they differ.

![Three fonts printed over each other](docs/screenshots/compare.png)

**Pairing, specimens and CSS.** Try a heading font with a text font, save a specimen as PDF or PNG, and export the CSS.

![The pairing board](docs/screenshots/pairing.png)

**Check-up.** Finds damaged files, clashing versions and exact copies. Nothing is repaired or moved unless you ask.

## Download

Get the newest version from the [releases page](https://github.com/fabwaseem/typechest/releases).

| System | File |
| --- | --- |
| Windows 10 and 11, 64-bit | `Typechest_0.1.0_x64-setup.exe` |
| Linux | Planned |
| macOS | Planned |

The installer is not signed, so Windows will warn you. [Installing](docs/INSTALL.md) explains the warning and how to check your download.

## First steps

1. Choose **Try a sample client job** to see the main feature without your own files.
2. Choose **Add a font folder** and pick the folder with your fonts. They stay where they are.
3. Open **Jobs** and drop a client's files on the window. Add a PDF if you can, because it holds the letters.

The [user guide](docs/USER_GUIDE.md) covers the rest. Press F1 in the app for the shortcuts.

## Platform support

| System | Status |
| --- | --- |
| Windows 10 and 11 | Supported. Tried in the real app on Windows 11 |
| Linux | Planned. The code compiles, but it has never been run there |
| macOS | Planned. The code compiles, but it has never been run there |

Turning a font on needs no administrator rights, and Typechest can always undo it.

## Privacy

No account, no telemetry and no network requests by the app itself. Links open in your browser when you click them. See [Privacy](docs/PRIVACY.md).

## Building from source

You need [Rust](https://rustup.rs) 1.94.1 or later, [Node.js](https://nodejs.org) 22 or later, pnpm, and [Tauri's system packages](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev
pnpm tauri build
```

More in [Development](docs/DEVELOPMENT.md) and [Architecture](docs/ARCHITECTURE.md).

## Contributing

Bug reports, font files that confuse Typechest and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems [privately](SECURITY.md).

## Licence and author

Made by [Waseem Anjum](https://fabwaseem.com/). Copyright © 2026 Waseem Anjum.

Typechest is free software under the [GNU Affero General Public License, version 3 only](LICENSE). It contains work by other people under their own licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
