// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Writes the licences of everything inside the shipped app to src-tauri/resources/notices.txt and
// stops when a licence cannot be combined with AGPL-3.0. Usage: node tools/notices.mjs
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const rust = resolve(root, "src-tauri");
const SYSTEMS = [
  "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu",
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
];
const cargo = (...a) => execFileSync("cargo", a, { cwd: rust, encoding: "utf8", maxBuffer: 1e9 });
const texts = (dir) =>
  readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && !/\.(rs|js|ts|json)$/i.test(f))
    .flatMap((f) => {
      try {
        return [readFileSync(resolve(dir, f), "utf8").trim()];
      } catch {
        return [];
      }
    });

const used = new Set(
  SYSTEMS.flatMap((t) =>
    cargo("tree", "-e", "normal", "--prefix", "none", "--format", "{p}", "--target", t)
      .split("\n")
      .map((l) => l.trim().split(" ").slice(0, 2).join(" ")),
  ),
);
const meta = JSON.parse(cargo("metadata", "--format-version", "1"));
const list = meta.packages
  .filter((p) => p.source && used.has(`${p.name} v${p.version}`))
  .map((p) => ({
    name: p.name,
    version: p.version,
    licence: p.license ?? "see text",
    by: p.authors.map((a) => a.replace(/\s*<[^>]*>/g, "")).filter(Boolean),
    home: p.repository ?? p.homepage ?? "",
    texts: texts(dirname(p.manifest_path)),
  }));

const seen = new Set();
const npm = (name, from) => {
  let dir = from;
  while (!existsSync(resolve(dir, "node_modules", name, "package.json"))) {
    if (dirname(dir) === dir) return;
    dir = dirname(dir);
  }
  const at = execFileSync(process.execPath, [
    "-p",
    `require("fs").realpathSync(${JSON.stringify(resolve(dir, "node_modules", name))})`,
  ])
    .toString()
    .trim();
  if (seen.has(at)) return;
  seen.add(at);
  const p = JSON.parse(readFileSync(resolve(at, "package.json"), "utf8"));
  const by = typeof p.author === "string" ? p.author : p.author?.name;
  list.push({
    name,
    version: p.version,
    licence: p.license ?? "see text",
    by: by ? [by.replace(/\s*[<(].*$/, "")] : [],
    home: (p.repository?.url ?? p.repository ?? "").toString().replace(/^git\+|\.git$/g, ""),
    texts: texts(at),
  });
  for (const d of Object.keys(p.dependencies ?? {})) npm(d, at);
};
for (const d of Object.keys(JSON.parse(readFileSync(resolve(root, "package.json"), "utf8")).dependencies))
  npm(d, root);

// One choice in “A OR B” is enough, every part of “A AND B” counts.
const refused = /\bGPL-[12]\.[01](-only)?$|SSPL|BUSL|CC-BY-(NC|ND)|Commons-Clause|proprietary|UNLICENSED/i;
const bad = list.filter((p) =>
  p.licence.split(/\s+OR\s+|\//).every((l) => refused.test(l.replace(/[()]/g, "").trim())),
);
if (bad.length) {
  console.log("These cannot be combined with AGPL-3.0:", bad.map((p) => `${p.name} ${p.licence}`).join(", "));
  process.exit(1);
}
list.sort((a, b) => a.name.localeCompare(b.name));
const shared = new Map();
for (const p of list)
  for (const t of p.texts) shared.set(t, [...(shared.get(t) ?? []), `${p.name} ${p.version}`]);
const line = "=".repeat(78);
const out = [
  "Typechest itself is under the GNU Affero General Public License, version 3. Its text is in LICENSE.txt.",
  "It contains work by other people, under the licences below. Thank you.",
  "",
  "The fonts: Geist, Copyright 2024 The Geist Project Authors, under the SIL Open Font License 1.1.",
  "Each sample family has its licence beside it in the folder resources/sample.",
  "The sample job holds a few letters of DM Sans and Cormorant Garamond, both under the same licence.",
  "The list covers Windows, Linux and macOS, so not every component is in every version.",
  "",
  "Every component, its version, licence, authors and source. A few come without a licence text of their",
  "own. The licence named here applies to them, and its text stands below with other components.",
  "",
  ...list.map(
    (p) => `${p.name} ${p.version}: ${p.licence}${p.by.length ? `. ${p.by.join(", ")}` : ""}. ${p.home}`,
  ),
  "",
  ...[...shared].flatMap(([t, who]) => [
    line,
    `For ${who.join(", ")}`,
    line,
    "",
    t.replace(/\r\n/g, "\n"),
    "",
  ]),
].join("\n");
copyFileSync(resolve(root, "LICENSE"), resolve(rust, "resources/LICENSE.txt"));
writeFileSync(resolve(rust, "resources/notices.txt"), out.replace(/\n/g, "\r\n"));
const kinds = {};
for (const p of list) kinds[p.licence] = (kinds[p.licence] ?? 0) + 1;
console.log(`${list.length} components, ${Math.round(out.length / 1024)} KB`);
console.log(kinds);
console.log(
  "without a licence text of their own:",
  list
    .filter((p) => !p.texts.length)
    .map((p) => `${p.name} (${p.licence})`)
    .join(", "),
);
