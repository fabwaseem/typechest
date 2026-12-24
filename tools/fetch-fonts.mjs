// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Downloads the openly licensed fonts used by the sample library and the tests.
// Source: github.com/google/fonts (OFL 1.1 or Apache 2.0) and github.com/adobe-fonts (OFL 1.1).
// Every font is checked against tools/fonts.sha256.json.
//   node tools/fetch-fonts.mjs
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const google = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9";
/** folder in google/fonts, files, and where they go: the shipped sample or test fixtures only */
const SAMPLE = {
  "ofl/fraunces": ["Fraunces[SOFT,WONK,opsz,wght].ttf", "Fraunces-Italic[SOFT,WONK,opsz,wght].ttf"],
  "ofl/worksans": ["WorkSans[wght].ttf", "WorkSans-Italic[wght].ttf"],
  "ofl/spacegrotesk": ["SpaceGrotesk[wght].ttf"],
  "ofl/abrilfatface": ["AbrilFatface-Regular.ttf"],
  "ofl/cormorantgaramond": ["CormorantGaramond[wght].ttf", "CormorantGaramond-Italic[wght].ttf"],
  "ofl/jetbrainsmono": ["JetBrainsMono[wght].ttf"],
  "ofl/zillaslab": [
    "ZillaSlab-Light.ttf",
    "ZillaSlab-Regular.ttf",
    "ZillaSlab-Italic.ttf",
    "ZillaSlab-Medium.ttf",
    "ZillaSlab-SemiBold.ttf",
    "ZillaSlab-Bold.ttf",
  ],
  "ofl/caveat": ["Caveat[wght].ttf"],
  "ofl/poppins": [
    "Poppins-Light.ttf",
    "Poppins-Regular.ttf",
    "Poppins-Italic.ttf",
    "Poppins-Medium.ttf",
    "Poppins-SemiBold.ttf",
    "Poppins-Bold.ttf",
    "Poppins-Black.ttf",
  ],
  "ofl/anton": ["Anton-Regular.ttf"],
  "ofl/unifrakturmaguntia": ["UnifrakturMaguntia-Book.ttf"],
  "ofl/monoton": ["Monoton-Regular.ttf"],
  "ofl/pacifico": ["Pacifico-Regular.ttf"],
  "ofl/amiri": ["Amiri-Regular.ttf", "Amiri-Bold.ttf"],
  "ofl/rubik": ["Rubik[wght].ttf"],
};
const TEST = {
  "ofl/firasanscondensed": ["FiraSansCondensed-Regular.ttf", "FiraSansCondensed-Bold.ttf"],
  "ofl/tirodevanagarihindi": ["TiroDevanagariHindi-Regular.ttf"],
  "ofl/librebarcode39": ["LibreBarcode39-Regular.ttf"],
  "apache/robotoslab": ["RobotoSlab[wght].ttf"],
};

const hashes = JSON.parse(readFileSync(resolve(root, "tools/fonts.sha256.json"), "utf8"));
async function get(url, to) {
  if (existsSync(to)) return;
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${r.status} ${url}`);
  const bytes = Buffer.from(await r.arrayBuffer());
  const name = `${basename(dirname(to))}/${basename(to)}`;
  if (!name.endsWith(".txt") && createHash("sha256").update(bytes).digest("hex") !== hashes[name])
    throw new Error(`${name} is not the expected file. It was not saved.`);
  writeFileSync(to, bytes);
}
const jobs = [];
for (const [set, base] of [
  [SAMPLE, "src-tauri/resources/sample"],
  [TEST, ".fixtures/fonts"],
]) {
  for (const [dir, files] of Object.entries(set)) {
    const out = resolve(root, base, dir.split("/")[1]);
    mkdirSync(out, { recursive: true });
    for (const f of files)
      jobs.push(
        get(
          `${google}/${dir}/${f
            .split("")
            .map((c) => ("[],".includes(c) ? encodeURIComponent(c) : c))
            .join("")}`,
          resolve(out, f),
        ),
      );
    if (base.endsWith("sample")) jobs.push(get(`${google}/${dir}/OFL.txt`, resolve(out, "OFL.txt")));
  }
}
const adobe = resolve(root, ".fixtures/fonts/sourceserif");
mkdirSync(adobe, { recursive: true });
for (const f of ["SourceSerif4-Regular.otf", "SourceSerif4-Bold.otf"])
  jobs.push(
    get(
      `https://raw.githubusercontent.com/adobe-fonts/source-serif/80d3f8894c09c937bebfa9011247d2e1c79fd6f4/OTF/${f}`,
      resolve(adobe, f),
    ),
  );
await Promise.all(jobs);
