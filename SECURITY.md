# Security

## Reporting a problem

Please do not open a public issue. Use [private vulnerability reporting](https://github.com/fabwaseem/typechest/security/advisories/new) on GitHub. Say what happens, on which system, and how to repeat it. A small file that shows the problem helps most.

Typechest is looked after by one person in their own time, so no reply time is promised. Fixes go into the newest version only.

## What stands in the way of an attack

| Way in | Protection |
| --- | --- |
| A damaged or hostile font | Read in Rust, in a separate helper process with a time limit, and with a memory limit on Windows and Linux. Fonts found damaged are not turned on |
| A hostile document | The same helpers, with limits on file size, unpacked size, pages and drawing steps. Macros, scripts and links are never followed |
| Text inside a font or document | Shown as text only. The window runs only the app's own scripts |
| Text written to the CSV report | Cells that a spreadsheet would run as a formula are made plain text |
| Font or job names used as file names | Path characters and reserved names are removed. A handover never overwrites a file |
| Web addresses stored in fonts | Only `http` and `https` open, and only in the browser |
| An imported data file | It cannot turn fonts on or open folders |

The window itself has no right to files, the shell or the network.

## What it cannot protect you from

Once a font is on, the system and other programs read it with their own code. Turn on fonts only from sources you trust.

The library file is not encrypted. Anyone who can use your account can read it.

## What was tested

On Windows: 2,400 fonts and 900 client documents damaged at random caused no crash. Helpers that crash, hang or use too much memory are replaced. This is the project's own testing. Nobody independent has audited Typechest, and long fuzzing runs are still missing.
