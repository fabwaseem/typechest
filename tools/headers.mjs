// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Checks that every hand-written source file starts with the licence header.
//   node tools/headers.mjs          lists files without it and fails
//   node tools/headers.mjs --fix    adds it
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, relative, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const TEXT = ["SPDX-License-Identifier: AGPL-3.0-only", "Copyright (C) 2026 Waseem Anjum"];
const slash = (l) => `// ${l}`;
const hash = (l) => `# ${l}`;
const STYLE = {
  ".rs": slash,
  ".ts": slash,
  ".tsx": slash,
  ".mjs": slash,
  ".css": (l) => `/* ${l} */`,
  ".py": hash,
  ".ps1": hash,
  ".nsh": (l) => `; ${l}`,
};
const PLACES = ["src", "tests", "e2e", "tools", "src-tauri/src", "src-tauri/tests", "src-tauri/examples"];
const files = [
  ...PLACES.flatMap((p) =>
    readdirSync(resolve(root, p), { recursive: true, withFileTypes: true })
      .filter((f) => f.isFile())
      .map((f) => resolve(f.parentPath, f.name)),
  ),
  ...["vite.config.ts", "src-tauri/build.rs", "src-tauri/installer.nsh"].map((f) => resolve(root, f)),
].filter((f) => STYLE[extname(f)]);

const missing = [];
for (const f of files) {
  const text = readFileSync(f, "utf8");
  const header = TEXT.map(STYLE[extname(f)]).join("\n");
  const shebang = /^#!.*\n/.exec(text)?.[0] ?? "";
  const own = extname(f) === ".rs" ? "" : shebang;
  if (text.slice(own.length).replace(/\r\n/g, "\n").startsWith(header)) continue;
  if (process.argv.includes("--fix")) writeFileSync(f, `${own}${header}\n${text.slice(own.length)}`);
  else missing.push(relative(root, f));
}
if (missing.length) {
  console.log(`No licence header in:\n${missing.join("\n")}`);
  process.exit(1);
}
console.log(`${files.length} files have the licence header`);
