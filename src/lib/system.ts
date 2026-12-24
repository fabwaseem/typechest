// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Names and keys that differ between Windows, macOS and Linux.
const agent = navigator.userAgent;
export const mac = /Mac OS X|Macintosh/.test(agent);
export const windows = agent.includes("Windows");
/** The system's name in a sentence. */
export const OS = windows ? "Windows" : mac ? "macOS" : "Linux";
export const SHOW_FILE = windows ? "Show in Explorer" : mac ? "Show in Finder" : "Show in folder";

/** The key that starts a shortcut: Command on a Mac, Ctrl elsewhere. */
export const mod = (e: { ctrlKey: boolean; metaKey: boolean }) => (mac ? e.metaKey : e.ctrlKey);
/** Writes a shortcut the way the system does. */
export const keys = (text: string) =>
  mac
    ? text
        .replace(/Ctrl\+Y/g, "⇧⌘Z")
        .replace(/Ctrl(\+| )?/g, "⌘")
        .replace(/⌘or /, "⌘ or ")
    : text;
