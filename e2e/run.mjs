// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Drives the real app through every feature. Turns on sample fonts only, and turns all of them
// off again even when a check fails. Usage: node e2e/run.mjs
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "@playwright/test";
import { dir, launch, pick, root, serve, stopServing } from "./app.mjs";
import { makeDocuments } from "./files.mjs";

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const exe = resolve(root, "src-tauri/target/debug/typechest.exe");
const env = { ...process.env, TYPECHEST_DATA_DIR: resolve(dir, "data") };
/** Asks a separate process, so the answer is what other programs see. */
const windowsHas = (...families) =>
  execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `Add-Type -AssemblyName System.Drawing; $f=(New-Object System.Drawing.Text.InstalledFontCollection).Families.Name; ${families.map((x) => `[string]($f -contains '${x}')`).join(";")}`,
    ],
    { encoding: "utf8" },
  )
    .trim()
    .split(/\s+/)
    .map((x) => x === "True");
const registry = () =>
  execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      "(Get-Item 'HKCU:\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts').Property -join '|'",
    ],
    { encoding: "utf8" },
  ).trim();

let passed = 0;
const failed = [];
let app;
async function check(name, run) {
  try {
    await run();
    passed++;
    console.log(`ok    ${name}`);
  } catch (e) {
    failed.push(name);
    console.log(`FAIL  ${name}\n      ${String(e).split("\n").slice(0, 3).join(" ")}`);
    await app?.page
      .screenshot({ path: resolve(root, `.fixtures/shots/fail-${failed.length}.png`) })
      .catch(() => {});
    await app?.page.keyboard.press("Escape").catch(() => {});
    await app?.page.keyboard.press("Escape").catch(() => {});
  }
}
const is = (got, want, what = "") => {
  if (JSON.stringify(got) !== JSON.stringify(want))
    throw new Error(`${what} got ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
};
const ok = (v, what) => {
  if (!v) throw new Error(what);
};

const before = registry();
try {
  await serve();
  app = await launch();
  const { page } = app;
  const key = (k) => page.keyboard.press(k);
  const foot = (t) => page.locator("footer").getByText(t).first().waitFor();
  const fam = (n) => page.locator(`[role=treeitem][data-name="${n}"]`);
  /** Scrolls the cabinet until a family is drawn, as a person would. */
  const see = async (n) => {
    const tree = page.locator("#cabinet");
    await tree.evaluate((e) => e.scrollTo(0, 0));
    for (let i = 0; i < 60; i++) {
      await wait(60);
      if (await fam(n).count()) return fam(n);
      await tree.evaluate((e) => e.scrollBy(0, 300));
    }
    throw new Error(`${n} is not in the cabinet`);
  };
  const call = (cmd, args) =>
    page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
  const count = async () =>
    Number(((await page.locator("footer [role=status]").innerText()).match(/(\d+) famil/) ?? [])[1]);
  const quiet = async () => {
    const x = page.getByRole("button", { name: "Dismiss message" });
    if (await x.count()) await x.click();
  };
  const menu = async (...path) => {
    for (const p of path) await page.getByRole("menuitem", { name: p, exact: true }).click();
  };
  const work = resolve(dir, "fonts");
  cpSync(resolve(root, ".fixtures/set"), work, { recursive: true });

  await check("first run: sample fonts give a full cabinet", async () => {
    await page.getByRole("button", { name: "Try it with sample fonts" }).click();
    await fam("Cormorant Garamond").waitFor();
    await foot("sample fonts with open licences");
  });
  await check("index: a folder with OTF, TTF, TTC, WOFF, WOFF2 and damaged files", async () => {
    pick(work);
    await key("Control+o");
    await foot("9 files damaged");
    const f = await call("facets", { scope: "all" });
    for (const k of ["ttf", "otf", "ttc", "woff", "woff2"]) ok(f.formats[k] > 0, `no ${k}`);
    is(readdirSync(resolve(work, "good")).length, 8, "source files");
  });
  await check("index: new and deleted files show up by themselves", async () => {
    const file = resolve(work, "good/Later.ttf");
    cpSync(resolve(root, "src-tauri/resources/sample/anton/Anton-Regular.ttf"), file);
    const has = async () =>
      (await call("checkup")).duplicates.some((d) => d.copies.some((c) => c.path.endsWith("Later.ttf")));
    for (let i = 0; !(await has()); i++) ok(i < 40 && !(await wait(250)), "never appeared");
    rmSync(file);
    for (let i = 0; await has(); i++) ok(i < 40 && !(await wait(250)), "never left");
  });
  await check("browse: own text, size, black ground, waterfall", async () => {
    await quiet();
    await key("Control+t");
    await page.keyboard.type("Riverside 42");
    await fam("Anton").getByText("Riverside 42").waitFor();
    await key("Control+=");
    is(await page.getByLabel("Sample size in pixels").inputValue(), "44");
    await key("Control+-");
    await key("Control+b");
    ok(await page.locator("[data-ground=black]").count(), "ground");
    await key("Control+b");
    await page.getByRole("button", { name: /^Waterfall/ }).click();
    await page.getByText("96", { exact: true }).first().waitFor();
    await page.getByRole("button", { name: "Drawers" }).click();
    await page.getByLabel("Sample text").fill("");
  });
  await check("drawers: keyboard opens, moves through and closes a family", async () => {
    await (await see("Amiri")).click();
    await key("Enter");
    await page.getByRole("treeitem", { name: "Amiri Bold" }).waitFor();
    await key("ArrowDown");
    is(
      await page
        .locator("#cabinet")
        .getAttribute("aria-activedescendant")
        .then((x) => x.startsWith("font-")),
      true,
    );
    await key("Escape");
    await key("Enter");
    is(await page.getByRole("treeitem", { name: "Amiri Bold" }).count(), 0);
  });
  await check("filters: style, language, feature, licence, search and clear", async () => {
    await quiet();
    const all = await count();
    const use = async (button, option) => {
      await page.getByRole("button", { name: button, exact: true }).click();
      await page.locator("label", { hasText: option }).first().click();
      await key("Escape");
      await wait(400);
    };
    await use("Style", "Slab serif");
    is(await count(), 5, "slab"); // Zilla Slab and four fixtures made from Roboto Slab
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await use("Language", "Arabic");
    const arabic = await count();
    ok(arabic > 0 && arabic < all, `arabic ${arabic}`);
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await use("Features", "Small caps (smcp)");
    ok((await count()) < all, "smcp");
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await use("Licence", "Open Font License");
    ok((await count()) > 5, "ofl");
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await key("Control+f");
    await page.keyboard.type("zilla");
    await fam("Zilla Slab").waitFor();
    await wait(400);
    is(await count(), 1, "search");
  });
  await check("smart collection: saved from filters, listed, renamed, deleted, undone", async () => {
    await page.getByRole("button", { name: "Save as smart collection" }).click();
    await page.getByLabel("Collection name").fill("Slabs");
    await key("Enter");
    const row = page.locator("aside[aria-label=Library]").getByRole("button", { name: /^Slabs/ });
    await row.waitFor();
    await page.getByRole("button", { name: "Clear", exact: true }).click();
    await row.click({ button: "right" });
    await menu("Delete collection");
    await row.waitFor({ state: "detached" });
    await key("Control+z");
    await row.waitFor();
  });
  await check("tags, star and undo", async () => {
    await page.getByRole("button", { name: /^All fonts/ }).click();
    await (await see("Rubik")).click();
    await key("s");
    await page.getByRole("button", { name: /^Starred [1-9]/ }).waitFor();
    await (await see("Rubik")).click({ button: "right" });
    await menu("Tags", "New tag…");
    await page.getByLabel("Tag", { exact: true }).fill("web");
    await key("Enter");
    await page.getByRole("button", { name: /^web 1/ }).waitFor();
    await key("Control+z");
    await page.getByRole("button", { name: /^web 1/ }).waitFor({ state: "detached" });
    await key("Control+y");
    await page.getByRole("button", { name: /^web 1/ }).waitFor();
  });

  await check("turn on one font: other programs see it, and off again", async () => {
    is(windowsHas("Abril Fatface"), [false], "already there");
    await (await see("Abril Fatface")).getByRole("switch").click();
    await foot("1 font turned on");
    is(windowsHas("Abril Fatface"), [true], "on");
    await (await see("Abril Fatface")).getByRole("switch").click();
    await foot("1 font turned off");
    is(windowsHas("Abril Fatface"), [false], "off");
  });
  await check("turn on a family with the space bar, then undo", async () => {
    await (await see("Amiri")).click();
    await key("Space");
    await foot("2 fonts turned on");
    is(windowsHas("Amiri"), [true]);
    await key("Control+z");
    await foot("Undone");
    is(windowsHas("Amiri"), [false]);
  });
  await check("project: made from a selection, turned on and off as one", async () => {
    await quiet();
    await (await see("Anton")).click();
    await (await see("Pacifico")).click({ modifiers: ["Control"] });
    await (await see("Zilla Slab")).click({ modifiers: ["Control"] });
    await page.getByRole("button", { name: "Add to project" }).click();
    await menu("New project…");
    await page.getByLabel("Project name").fill("Café menu");
    await key("Enter");
    await foot("Created Café menu");
    await page.getByRole("switch", { name: /^Café menu/ }).click();
    await foot("turned on");
    is(windowsHas("Pacifico", "Zilla Slab"), [true, true]);
    await page.getByRole("switch", { name: /^Café menu/ }).click();
    await foot("turned off");
    is(windowsHas("Pacifico", "Zilla Slab"), [false, false]);
  });
  await check("clash: a second version is held back until confirmed", async () => {
    await page.getByRole("button", { name: /^All fonts/ }).click();
    const found = await call("find", { filter: { scope: "all", text: "TC Fixture One" }, sort: "name" });
    await call("activate", { ids: found.families[0].faces, force: false });
    await page.getByRole("button", { name: /^All fonts/ }).click();
    await key("Control+f");
    await page.keyboard.type("TC Fixture One");
    await wait(500);
    await (await see("TC Fixture One")).click();
    await key("Space");
    await page.getByText("would clash").waitFor();
    await page.getByRole("button", { name: "Leave off" }).click();
    await key("Control+k");
    await page.keyboard.type("turn all fonts off");
    await key("Enter");
    await foot(/turned off|No fonts were on/);
    // The message may still be the one from the step before, so the count itself is awaited.
    for (let i = 0; i < 40 && (await call("overview")).active; i++) await wait(100);
    is((await call("overview")).active, 0);
    await page.getByRole("button", { name: "Clear", exact: true }).click();
  });

  await check("inspector: glyph search, features, axes, metrics, licence", async () => {
    await page.getByRole("button", { name: /^All fonts/ }).click();
    await key("Control+f");
    await page.keyboard.type("Cormorant");
    await wait(500);
    await (await see("Cormorant Garamond")).click();
    const tab = (n) => page.getByRole("tab", { name: n }).click();
    await tab("Glyphs");
    await page.getByLabel("Find a glyph").fill("U+00E9");
    await page.getByRole("button", { name: "Glyph eacute" }).click();
    await page.getByRole("button", { name: "Copy character" }).click();
    is(await page.evaluate(() => window.__copied), "é");
    await tab("Features");
    await page.locator("aside label", { hasText: "smcp" }).first().click();
    ok(
      (await page.locator("aside[aria-label=Inspector] .sample").first().getAttribute("style")).includes(
        '"smcp"',
      ),
      "smcp not applied",
    );
    await tab("Axes");
    await page.getByRole("button", { name: /^Named style/ }).click();
    await menu("Bold");
    await page.getByRole("button", { name: "Copy CSS" }).click();
    is(await page.evaluate(() => window.__copied), 'font-variation-settings: "wght" 700;');
    await tab("Metrics");
    await page.getByText("Units per em").waitFor();
    await tab("Licence");
    await page.getByText("Allowed without limits").waitFor();
    await tab("About");
    await page.getByRole("button", { name: "Clear", exact: true }).click();
  });
  await check("compare: columns, rows, overlay, guides", async () => {
    for (const f of ["Abril Fatface", "Anton", "Fraunces"]) {
      await (await see(f)).click();
      await key("c");
    }
    await key("Control+3");
    is(await page.getByRole("article").count(), 3);
    await page.getByRole("button", { name: "One above the other" }).click();
    await page.getByRole("button", { name: "Guides" }).click();
    await page.getByRole("button", { name: "On top of each other" }).click();
    await page.getByLabel("Text to compare").fill("Rag");
    // Three fonts, each at reading size and large.
    is(await page.locator(".sample", { hasText: "Rag" }).count(), 6);
    await page.getByRole("button", { name: "Side by side" }).click();
  });
  await check("pairing: pick, suggest, weight, colours, save and load", async () => {
    await key("Control+4");
    await page.getByRole("button", { name: /^Heading: / }).click();
    await page.getByLabel("Find a family").fill("fraunces");
    await page
      .locator("button", { has: page.locator(".sample", { hasText: "Fraunces" }) })
      .first()
      .waitFor();
    await wait(300);
    await key("Enter");
    await page.getByRole("button", { name: "Heading: Fraunces" }).waitFor();
    await page.getByRole("button", { name: "Suggest text" }).click();
    await foot("contrasting style");
    await page.getByRole("button", { name: "White on blue" }).click();
    await page.getByLabel("Heading, editable").fill("Spring list");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await page.getByLabel("Name", { exact: true }).fill("Spring");
    await key("Enter");
    await foot("Saved Spring");
    await page.getByRole("button", { name: "Black on white" }).click();
    await page.getByLabel("Heading, editable").fill("Changed");
    await page.getByRole("button", { name: "Spring", exact: true }).click();
    is(await page.getByLabel("Heading, editable").inputValue(), "Spring list");
  });
  await check("export: pairing PDF, pairing CSS", async () => {
    const pdf = resolve(dir, "pairing.pdf");
    pick(pdf);
    await page.getByRole("button", { name: "Export PDF or PNG" }).click();
    await page.getByAltText("Page 1 of the specimen").waitFor();
    await page.getByRole("button", { name: "Save PDF…" }).click();
    await foot("Saved pairing.pdf");
    ok(readFileSync(pdf, "latin1").startsWith("%PDF"), "not a PDF");
    await page.getByRole("button", { name: "CSS", exact: true }).click();
    await wait(500);
    ok(
      (await page.getByRole("textbox", { name: "CSS" }).inputValue()).includes("h1, h2, h3"),
      "no heading rule",
    );
    await key("Escape");
  });
  await check("specimen: three layouts, PNG at 300 dpi, CSS with files", async () => {
    await key("Control+1");
    await (await see("Fraunces")).click();
    await key("Control+e");
    for (const l of ["Waterfall of sizes", "Glyph chart", "Family overview"]) {
      await page.getByRole("button", { name: /^Layout/ }).click();
      await menu(l);
      await wait(900);
      await page.getByAltText("Page 1 of the specimen").waitFor();
    }
    const png = resolve(dir, "sheet.png");
    pick(png);
    await page.getByRole("button", { name: "Save PNG…" }).click();
    await foot("Saved sheet.png");
    const b = readFileSync(png);
    is([b.readUInt32BE(16), b.readUInt32BE(20)], [2480, 3508], "size");
    const web = resolve(dir, "web");
    mkdirSync(web, { recursive: true });
    pick(web);
    await (await see("Fraunces")).click({ button: "right" });
    await menu("Get CSS…");
    await page.getByRole("button", { name: "Save with font files…" }).click();
    await foot("Saved fonts.css");
    ok(existsSync(resolve(web, "fonts.css")) && readdirSync(web).length > 1, "files");
  });
  await check("jobs: DOCX, PPTX, SVG, a browser-made PDF and a broken PDF", async () => {
    const docs = resolve(dir, "docs");
    mkdirSync(docs, { recursive: true });
    const list = makeDocuments(docs);
    const b = await chromium.launch({ channel: "msedge" });
    const p = await b.newPage();
    const font = readFileSync(
      resolve(root, "src-tauri/resources/sample/poppins/Poppins-Regular.ttf"),
    ).toString("base64");
    await p.setContent(
      `<style>@font-face{font-family:P;src:url(data:font/ttf;base64,${font})}</style><p style="font-family:P">Hello</p>`,
    );
    await p.evaluate(() => document.fonts.ready);
    await p.pdf({ path: resolve(docs, "Printed.pdf") });
    await b.close();
    pick([...list, resolve(docs, "Printed.pdf")].join("\n"));
    await key("Control+2");
    await page.getByRole("button", { name: "Choose the client’s files" }).click();
    await page.getByText("Broken.pdf was not read.").waitFor({ timeout: 30000 });
    const [mine] = (await call("jobs")).filter((j) => !j.sample);
    const v = await call("job", { id: mine.id });
    is(
      v.asks.map((a) => `${a.name}: ${a.status}`),
      [
        "Abril Fatface: library",
        "Arial: windows",
        "Halcyon Grotesque: missing",
        "Pacifico: library",
        "Poppins: library",
        "Work Sans: library",
      ],
    );
    ok(v.asks[4].check?.alike.shape > 97.5, "the PDF's letters are not Poppins");
    is(v.asks[4].files.length, 2);
    await page.getByRole("button", { name: "Get fonts ready" }).click();
    await page.getByRole("button", { name: "Put fonts away" }).waitFor({ timeout: 20000 });
    ok(windowsHas("Work Sans")[0], "not on");
    await key("Control+z");
    await foot("Undone");
    is(windowsHas("Work Sans"), [false]);
  });
  await check("check-up: findings, corrected copy, copies moved and moved back", async () => {
    await key("Control+5");
    await page.getByRole("button", { name: /^Damaged 9/ }).waitFor();
    await page.getByRole("button", { name: /^Small faults/ }).click();
    const fixed = resolve(work, "damaged/corrected.ttf");
    const source = resolve(work, "damaged/wrong checksum.ttf");
    const was = readFileSync(source);
    pick(fixed);
    await page.getByRole("button", { name: "Save corrected copy…" }).click();
    await foot("Saved corrected.ttf");
    ok(readFileSync(source).equals(was), "original changed");
    ok(statSync(fixed).size > 0, "no copy");
    const aside = resolve(dir, "aside");
    mkdirSync(aside, { recursive: true });
    pick(aside);
    await page.getByRole("button", { name: /^Exact copies/ }).click();
    await page.getByRole("button", { name: "Tick all but one of each" }).click();
    await page.getByRole("button", { name: /^Move \d+ cop/ }).click();
    await foot(/Moved \d+ cop/);
    ok(readdirSync(aside).length > 0, "nothing moved");
    await key("Control+z");
    await foot("Undone");
    is(readdirSync(aside).length, 0, "left behind");
  });
  await check("settings: theme, export and import of all user data", async () => {
    await key("Control+,");
    await page.getByRole("button", { name: "Appearance" }).click();
    await page.getByRole("button", { name: "Dark", exact: true }).click();
    is(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    await page.getByRole("button", { name: "System", exact: true }).click();
    await page.getByRole("button", { name: "Your data" }).click();
    const file = resolve(dir, "backup.json");
    pick(file);
    await page.getByRole("button", { name: "Export…" }).click();
    await foot("Saved backup.json");
    ok(readFileSync(file, "utf8").includes("Café menu"), "project missing");
    await page.getByRole("button", { name: "Import…" }).click();
    await foot("already here");
    await key("Escape");
  });
  await check("palette, shortcuts sheet, bench keys", async () => {
    await key("Control+k");
    await page.keyboard.type("poppins");
    await page
      .getByRole("option", { name: /Poppins/ })
      .first()
      .waitFor();
    await key("Enter");
    await fam("Poppins").waitFor();
    await key("F1");
    await page.getByRole("heading", { name: "Keyboard shortcuts" }).waitFor();
    await key("Escape");
  });
  await check("restart: view, projects and a font left on are all kept", async () => {
    await page.getByRole("button", { name: /^All fonts/ }).click();
    await (await see("Abril Fatface")).getByRole("switch").click();
    await foot("1 font turned on");
    await wait(700);
    await app.close();
    is(windowsHas("Abril Fatface"), [true], "after closing");
    app = await launch({ fresh: false });
    await app.page
      .locator('[role=treeitem][data-name="Abril Fatface"] [role=switch][aria-checked=true]')
      .waitFor();
    ok(await app.page.getByRole("button", { name: /^Café menu/ }).count(), "project");
    await app.page.keyboard.press("Control+k");
    await app.page.keyboard.type("turn all fonts off");
    await app.page.keyboard.press("Enter");
    await app.page.locator("footer").getByText("All fonts turned off").waitFor();
    is(windowsHas("Abril Fatface"), [false]);
  });
  await check("no errors in the console", async () => is(app.problems, []));
  await app.close();
  app = null;
} catch (e) {
  failed.push("the run itself");
  console.log(e);
} finally {
  app?.child.kill();
  await wait(500);
  // Whatever happened, no test font stays on.
  execFileSync(exe, ["--deactivate-all"], { env });
  await check("Windows has exactly the user fonts it had before", async () => {
    is(registry(), before);
    is(windowsHas("Abril Fatface", "Amiri", "Pacifico", "Work Sans", "TC Fixture One"), [
      false,
      false,
      false,
      false,
      false,
    ]);
  });
  stopServing();
}
console.log(`\n${passed} passed, ${failed.length} failed`);
process.exit(failed.length ? 1 : 0);
