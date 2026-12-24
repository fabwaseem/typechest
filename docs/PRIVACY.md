# Privacy

Typechest has no account, no telemetry and no advertising. The app makes no network requests by itself.

## What it stores

One data file on your computer holds your list of fonts, projects, jobs, stars, tags, licence notes and settings. Jobs keep the names of the client's files, the fonts in them and a sample of their words and letters. The file is not encrypted.

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\com.typechest.desktop` |
| Linux | `~/.local/share/com.typechest.desktop` |
| macOS | `~/Library/Application Support/com.typechest.desktop` |

Copies of fonts that are on lie in the `active` folder inside it. Linux and macOS also have the font folder named in [Installing](INSTALL.md#removing-typechest). The web view keeps its own cache.

Delete a job in the app to remove what it stored. Delete the folder to remove everything, after turning all fonts off.

## What leaves your computer

Nothing, unless you do it:

- Links to a font's maker, to GitHub or to the author open in your browser when you click them.
- The Windows installer downloads WebView2 from Microsoft if it is missing.
- A handover folder contains the client's words, font names and, where allowed, fonts. Look through it before you send it.
