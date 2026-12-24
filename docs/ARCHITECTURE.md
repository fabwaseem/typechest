# Architecture

Typechest is a [Tauri 2](https://v2.tauri.app) app: a Rust program with a window that runs a React page.

| Folder | What is in it |
| --- | --- |
| `src-tauri/src/core` | Pure logic: reading fonts and documents, comparing letters, licences, filters, PDF. It knows nothing about Tauri, the database or the system |
| `src-tauri/src/service` | Work on the library: scanning, activation, jobs, handover, check-up |
| `src-tauri/src/platform` | Everything that differs between systems |
| `src-tauri/src/db` | SQLite and its migrations |
| `src-tauri/src/commands` | What the page may ask for |
| `src-tauri/src/worker.rs` | The helper processes |
| `src/features` | One folder for each part of the window |
| `src/lib` | State, commands and helpers for the page |

## Helper processes

Fonts and client files come from anywhere, so the main process does not parse them. It starts copies of its own program with `--worker` and talks to them over pipes. A helper that crashes or takes too long is ended and replaced, and only that file is reported as bad.

On Windows, helpers live in a job object with a memory limit and end with the app. On Linux and macOS, each helper sets its own limit and ends when the app is gone. macOS ignores the memory limit.

## Turning a font on

The trait `FontSystem` in `platform/mod.rs` has one version for Windows and one for Linux and macOS.

1. The change is written to the database.
2. A checked copy of the font goes to the app's `active` folder.
3. The system gets the copy.
4. The change is marked as done.

A crash between two steps is undone at the next start. Turning off follows the exact path of the copy, so it cannot reach a font that Typechest did not add.

- **Windows:** `AddFontResourceEx` loads the copy, and a value in the current user's font list keeps it for the next sign-in.
- **Linux and macOS:** the copy goes to a `Typechest` folder inside the user's font folder, which the system reads by itself. On Linux, `fc-cache` then refreshes the list.

## Finding the closest font

Letters in a PDF are stored as outlines and widths. Typechest first ranks all fonts by the widths of a few letters, which were noted when each font was first read. It then lays the outlines of the 48 most likely over the client's letters and measures the area that differs. The change in text length comes from the real words of the file.

## The window

The page has no rights to files, the shell or the network. Fonts reach it through the app's own `face:` address, which only serves fonts from the library. The content policy is in `src-tauri/tauri.conf.json`.
