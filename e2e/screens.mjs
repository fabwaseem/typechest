// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Pictures of every screen, dialog, empty and error state, light and dark.
// Usage: node e2e/screens.mjs [outFolder] [width height]
import { cpSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, pick, root, serve, stopServing } from "./app.mjs";
import { makeDocuments } from "./files.mjs";

const out = resolve(root, process.argv[2] ?? ".fixtures/screens");
const size = process.argv[3] ? { width: Number(process.argv[3]), height: Number(process.argv[4]) } : null;
mkdirSync(out, { recursive: true });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
await serve();
const app = await launch();
const { page } = app;
const limit = setTimeout(() => {
  console.log("time limit");
  app.child.kill();
  process.exit(1);
}, 170000);
try {
  if (size) {
    const c = await page.context().newCDPSession(page);
    await c.send("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: 1.5, mobile: false });
  }
  const key = (k) => page.keyboard.press(k);
  const theme = (t) =>
    page.evaluate(async (t) => {
      const { set } = await import("/src/lib/store.ts");
      set({ theme: t, notice: null });
    }, t);
  const state = (s) =>
    page.evaluate(async (s) => {
      const { set } = await import("/src/lib/store.ts");
      set(s);
    }, s);
  const call = (cmd, args) =>
    page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
  /** The same view in both themes. */
  const both = async (name) => {
    for (const t of ["light", "dark"]) {
      await theme(t);
      await wait(350);
      await page.screenshot({ path: resolve(out, `${name}-${t}.png`) });
    }
  };
  const close = async () => {
    await key("Escape");
    await wait(250);
  };
  const fam = (n) => page.locator(`[role=treeitem][data-name="${n}"]`);
  await both("00-welcome");
  await page.getByRole("button", { name: "Try it with sample fonts" }).click();
  await fam("Cormorant Garamond").waitFor();
  await wait(1500);
  const all = (await call("find", { filter: { scope: "all" }, sort: "name" })).families;
  const ids = (n) => all.find((f) => f.name === n).faces;
  const p = await call("save_project", { id: null, name: "Harbour café menu" });
  await call("project_add", {
    project: p,
    ids: [...ids("Fraunces"), ...ids("Work Sans"), ...ids("Pacifico")],
    members: [],
  });
  await call("save_project", { id: null, name: "Northern Lights festival 2027 posters and programme" });
  await call("star", { families: ["fraunces", "zilla slab"], on: true });
  await call("tag", { families: ["poppins", "rubik"], tag: "web", on: true });
  await call("save_collection", {
    id: null,
    name: "Slab serifs",
    filter: { scope: "all", classes: ["slab"] },
  });
  await page.evaluate(async () => (await import("/src/lib/actions.ts")).refresh());
  await both("01-cabinet");
  await fam("Zilla Slab").count();
  await state({ open: [all.find((f) => f.name === "Zilla Slab").key], cursor: null });
  await page.locator("#cabinet").evaluate((e) => e.scrollTo(0, 99999));
  await wait(600);
  await both("02-drawer");
  await state({ view: "waterfall" });
  await both("03-waterfall");
  await state({ view: "drawers", open: [], ground: "black" });
  await page.locator("#cabinet").evaluate((e) => e.scrollTo(0, 0));
  await both("04-ground");
  await state({ ground: "theme" });
  await page.getByRole("button", { name: "Language", exact: true }).click();
  await both("05-filter");
  await close();
  await page.locator("#find-font").fill("zzzz");
  await wait(500);
  await both("06-nothing-found");
  await page.getByRole("button", { name: "Clear filters" }).click();
  await page.getByRole("button", { name: /^Northern/ }).click();
  await wait(300);
  await both("07-empty-project");
  await page.getByRole("button", { name: /^All fonts/ }).click();
  await fam("Anton").click();
  await fam("Caveat").click({ modifiers: ["Control"] });
  await fam("Caveat").click({ button: "right" });
  await wait(300);
  await both("08-menu");
  await close();
  await fam("Fraunces").click();
  for (const t of ["Glyphs", "Features", "Axes", "Metrics", "Licence"]) {
    await page.getByRole("tab", { name: t }).click();
    await wait(400);
    if (t === "Glyphs")
      await page
        .getByRole("button", { name: /^Glyph / })
        .nth(8)
        .click();
    await both(`09-inspector-${t.toLowerCase()}`);
  }
  await page.getByRole("tab", { name: "About" }).click();
  await key("Control+3");
  await wait(300);
  await state({ compare: [] });
  await both("10-compare-empty");
  await state({ compare: [ids("Abril Fatface")[0], ids("Fraunces")[0], ids("Work Sans")[0]] });
  await wait(700);
  await both("11-compare");
  await state({ compareMode: "rows" });
  await both("12-compare-rows");
  await state({ compareMode: "overlay" });
  await both("13-compare-overlay");
  await key("Control+4");
  await wait(1200);
  await state({ compareMode: "columns" });
  await page.evaluate(
    async ([h, b]) => {
      const { get, set } = await import("/src/lib/store.ts");
      set({ pair: { ...get().pair, headingFace: h, bodyFace: b } });
    },
    [ids("Fraunces")[0], ids("Work Sans")[0]],
  );
  await wait(600);
  await both("14-pairing");
  await page.getByRole("button", { name: "Export PDF or PNG" }).click();
  await wait(1500);
  await both("15-pairing-export");
  await close();
  await key("Control+2");
  await both("16-jobs-first");
  await page.getByRole("button", { name: "Try the sample job" }).click();
  await page.getByRole("heading", { name: "Closest fonts you have" }).waitFor({ timeout: 30000 });
  await wait(700);
  await both("17-job-missing");
  await page.getByRole("button", { name: /^Use the closest/ }).click();
  await page.getByText("Stands in", { exact: true }).waitFor();
  await both("18-job-filled");
  await page.locator(".ask-row", { hasText: "Cormorant" }).click();
  await wait(500);
  await both("18a-job-licence");
  await page.getByRole("button", { name: "Note your licence…" }).click();
  await wait(300);
  await both("18b-licence-note");
  await close();
  await page.getByRole("button", { name: "Hand over…" }).click();
  await wait(300);
  await both("18c-handover");
  await close();
  mkdirSync(resolve(dir, "docs"), { recursive: true });
  pick(makeDocuments(resolve(dir, "docs")).join("\n"));
  await page.getByRole("button", { name: "Jobs", exact: true }).last().click();
  await page.getByRole("button", { name: "New job" }).click();
  await page.getByText("Broken.pdf was not read.").waitFor({ timeout: 30000 });
  await wait(500);
  await both("18d-job-own");
  await page.getByRole("button", { name: "Jobs", exact: true }).last().click();
  await both("18e-jobs-list");
  await key("Control+5");
  await wait(600);
  await both("19-checkup-clear");
  cpSync(resolve(root, ".fixtures/set"), resolve(dir, "fonts"), { recursive: true });
  pick(resolve(dir, "fonts"));
  await key("Control+o");
  await page.locator("footer").getByText("damaged").first().waitFor();
  await key("Control+5");
  await wait(900);
  await both("20-checkup-damaged");
  await page.getByRole("button", { name: /^Clashes/ }).click();
  await both("21-checkup-clashes");
  await page.getByRole("button", { name: /^Exact copies/ }).click();
  await page.getByRole("button", { name: "Tick all but one of each" }).click();
  await both("22-checkup-copies");
  await key("Control+1");
  await state({ dialog: { type: "specimen", ids: ids("Fraunces"), template: "family" } });
  await wait(1800);
  await both("23-specimen");
  await close();
  await state({ dialog: { type: "css", ids: ids("Fraunces") } });
  await wait(500);
  await both("24-css");
  await close();
  await key("Control+k");
  await wait(300);
  await both("25-palette");
  await close();
  await key("F1");
  await wait(300);
  await both("26-shortcuts");
  await close();
  for (const s of ["appearance", "fonts", "data", "about"]) {
    await state({ dialog: { type: "settings", page: s } });
    await wait(300);
    await both(`27-settings-${s}`);
    await state({ dialog: null });
    await wait(200);
  }
  await state({
    dialog: {
      type: "clashes",
      list: [{ id: 1, label: "Fraunces Regular", reason: "Windows already has this font installed." }],
    },
  });
  await wait(300);
  await both("28-clash");
  await close();
  console.log("done", app.problems);
  await app.close();
} catch (e) {
  console.log(String(e).slice(0, 400));
  await page.screenshot({ path: resolve(out, "failed.png") }).catch(() => {});
  app.child.kill();
}
clearTimeout(limit);
stopServing();
process.exit(0);
