# Work by other people

Typechest contains 409 components across its code for Windows, Linux and macOS. The full list, with versions, authors, sources and licence texts, is in [src-tauri/resources/notices.txt](src-tauri/resources/notices.txt). It is installed with the app and opens from Settings, About.

`node tools/notices.mjs` writes that file again and fails if a licence cannot be combined with AGPL-3.0.

## Fonts

| What | Source | Licence |
| --- | --- | --- |
| Geist, used by the interface and in PDF reports | npm `@fontsource-variable/geist` and `src-tauri/resources/Geist.ttf` | SIL Open Font License 1.1 |
| 15 sample families in `src-tauri/resources/sample` | [google/fonts](https://github.com/google/fonts) | SIL Open Font License 1.1, with the text beside each family |
| A few letters of DM Sans and Cormorant Garamond inside the sample proof in `src-tauri/resources/sample-job` | [google/fonts](https://github.com/google/fonts) | SIL Open Font License 1.1 |

`src/assets/missing.ttf` was made for Typechest. The people, places and events in the sample job are invented.

## Used only by tests

`tools/fetch-fonts.mjs` downloads Fira Sans Condensed, Libre Barcode 39 and Tiro Devanagari Hindi (OFL 1.1), Roboto Slab (Apache 2.0) and Source Serif 4 (OFL 1.1) from fixed versions and checks each file. They are not in this repository.
