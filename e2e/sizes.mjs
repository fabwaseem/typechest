// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Looks for clipped, overflowing or hidden controls at four window sizes, and for faint text in both
// themes, with long names. Pictures go to .fixtures/sizes. Usage: node e2e/sizes.mjs [part]
import { cpSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, pick, root, serve, stopServing } from "./app.mjs";
import { makeDocuments } from "./files.mjs";

const out = resolve(root, ".fixtures/sizes");
mkdirSync(out, { recursive: true });
process.on("uncaughtException", async (e) => {
  console.log(String(e).split("\n")[0]);
  await app.page.screenshot({ path: resolve(out, "failed.png") }).catch(() => {});
  app.child.kill();
  stopServing();
  process.exit(1);
});
await serve();
const app = await launch();
const { page } = app;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const state = (s) =>
  page.evaluate(async (s) => {
    const { set } = await import("/src/lib/store.ts");
    set(s);
  }, s);
const call = (cmd, args) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
let bad = 0;

const faults = () =>
  page.evaluate(() => {
    const found = [];
    const top = [...document.querySelectorAll('[role="dialog"]')].at(-1) ?? document.body;
    const name = (e) => (e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 50);
    for (const e of top.querySelectorAll("button, input, select, label, h1, h2, h3, p, [role=tab], span")) {
      const r = e.getBoundingClientRect();
      if (!r.width || !r.height || e.closest(".sr-only, .sample")) continue;
      const s = getComputedStyle(e);
      if (s.visibility !== "visible" || s.writingMode.startsWith("vertical")) continue;
      const scrolls = (p) => {
        for (; p && p !== document.body; p = p.parentElement)
          if (/auto|scroll/.test(getComputedStyle(p).overflowX + getComputedStyle(p).overflowY)) return true;
        return false;
      };
      if ((r.right > innerWidth + 1 || r.bottom > innerHeight + 1) && !scrolls(e))
        found.push(`outside the window: ${name(e)}`);
      const cut = e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && s.overflowX !== "visible";
      if (cut && s.textOverflow !== "ellipsis" && !/INPUT|SELECT/.test(e.tagName))
        found.push(`cut off: ${name(e)}`);
      if (/BUTTON/.test(e.tagName) && e.scrollWidth > e.clientWidth + 1 && s.overflowX === "visible")
        found.push(`spills out: ${name(e)}`);
    }
    // Buttons cut off by a box that does not scroll.
    for (const e of top.querySelectorAll("button")) {
      const r = e.getBoundingClientRect();
      if (!r.width || getComputedStyle(e).visibility !== "visible") continue;
      for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
        const o = getComputedStyle(p);
        if (/auto|scroll/.test(o.overflowX + o.overflowY)) break;
        const b = p.getBoundingClientRect();
        const next = p.nextElementSibling?.getBoundingClientRect();
        if (
          r.right > b.right + 1 &&
          (o.overflowX === "hidden" ||
            (next && next.left < r.right && next.top < r.bottom && next.bottom > r.top))
        )
          found.push(`covered: ${name(e)}`);
      }
    }
    if (document.documentElement.scrollWidth > innerWidth) found.push("the page scrolls sideways");
    return [...new Set(found)];
  });
/** Text below 4.5 to 1 against what is behind it. */
const contrast = () =>
  page.evaluate(() => {
    const cv = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const px = (c) => {
      cv.clearRect(0, 0, 1, 1);
      cv.fillStyle = c;
      cv.fillRect(0, 0, 1, 1);
      const d = cv.getImageData(0, 0, 1, 1).data;
      return [d[0], d[1], d[2], d[3] / 255];
    };
    const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
    const lum = ([r, g, b]) => {
      const f = (v) => {
        v /= 255;
        return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      };
      return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
    };
    const bad = {};
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (w.nextNode()) {
      const n = w.currentNode;
      if (!n.textContent.trim()) continue;
      const e = n.parentElement;
      const r = e.getBoundingClientRect();
      if (!r.width || !r.height || r.bottom < 0 || r.top > innerHeight) continue;
      const cs = getComputedStyle(e);
      if (cs.visibility !== "visible") continue;
      // The drawn overlay is a picture. tests/contrast.test.ts checks its two colours.
      if (e.closest(":disabled,[data-disabled],.sr-only,svg")) continue;
      let layers = [],
        o = 1;
      for (let p = e; p; p = p.parentElement) {
        const s = getComputedStyle(p);
        o *= +s.opacity;
        const b = px(s.backgroundColor);
        if (b[3] > 0) {
          layers.push(b);
          if (b[3] === 1) break;
        }
      }
      let bg = [255, 255, 255, 1];
      for (const l of layers.reverse()) bg = over(l, bg);
      const fg = over(
        px(cs.color).map((v, i) => (i === 3 ? v * o : v)),
        bg,
      );
      const [a, b] = [lum(fg), lum(bg)].sort((x, y) => y - x);
      const c = (a + 0.05) / (b + 0.05);
      if (c < 4.5)
        bad[`${(e.className || e.tagName).toString().slice(0, 60)} | ${n.textContent.trim().slice(0, 25)}`] =
          c.toFixed(2);
    }
    return bad;
  });
async function look(name) {
  for (const [w, h] of [
    // 1440 x 900 at 150% scaling.
    [960, 600],
    [1024, 700],
    [1440, 900],
    [2560, 1440],
  ]) {
    await page.setViewportSize({ width: w, height: h });
    await wait(200);
    await page.screenshot({ path: resolve(out, `${name}-${w}.png`) });
    for (const f of await faults()) {
      bad++;
      console.log(`${name} at ${w}: ${f}`);
    }
  }
  for (const colorScheme of ["dark", "light"]) {
    await state({ theme: colorScheme });
    await wait(500);
    // Taking a picture makes the page draw, so no colour is read half way through a fade.
    await page.screenshot({ path: resolve(out, `${name}-${colorScheme}.png`) });
    for (const [where, ratio] of Object.entries(await contrast())) {
      bad++;
      console.log(`${name}, ${colorScheme}: contrast ${ratio} on ${where}`);
    }
  }
}

await look("welcome");
// A long path with long font names.
const long = resolve(
  dir,
  "Client work 2027",
  "Northern Lights festival, final artwork and approved typefaces",
  "Fonts supplied by the printer",
);
cpSync(resolve(root, ".fixtures/set"), long, { recursive: true });
await page.getByRole("button", { name: "Try it with sample fonts" }).click();
await page.locator('[role=treeitem][data-name="Cormorant Garamond"]').waitFor();
pick(long);
await page.keyboard.press("Control+o");
await page.locator("footer").getByText("damaged").first().waitFor();
const all = (await call("find", { filter: { scope: "all" }, sort: "name" })).families;
const ids = (n) => all.find((f) => f.name === n).faces;
const project = await call("save_project", {
  id: null,
  name: "Northern Lights festival 2027 posters, programme and signs",
});
await call("project_add", { project, ids: ids("Zilla Slab"), members: [] });
await call("tag", { families: ["poppins"], tag: "approved by the client for headings only", on: true });
await page.evaluate(async () => (await import("/src/lib/actions.ts")).refresh());
await state({
  open: [all[1].key],
  picked: ids("Zilla Slab"),
  filter: { ...(await filter()), classes: ["sans", "serif", "slab", "display"], weights: [400] },
});
async function filter() {
  return page.evaluate(async () => (await import("/src/lib/store.ts")).get().filter);
}
await look("cabinet");
await state({ ground: "black" });
await look("ground");
await state({ ground: "theme" });
await state({ view: "waterfall", picked: [] });
await look("waterfall");
await state({ view: "drawers" });
await page.getByRole("tab", { name: "Metrics" }).click();
await look("metrics");
await state({ bench: "compare", compare: all.slice(0, 8).map((f) => f.lead) });
await look("compare");
await state({ bench: "pairing" });
await wait(900);
await look("pairing");
await state({ bench: "jobs", job: 0 });
await look("jobs-first");
await page.getByRole("button", { name: "Try the sample job" }).click();
await page.getByRole("heading", { name: "Closest fonts you have" }).waitFor({ timeout: 30000 });
await look("job-missing");
await page.getByRole("button", { name: /^Use the closest/ }).click();
await page.getByText("Stands in", { exact: true }).waitFor();
await page.locator(".ask-row", { hasText: "Cormorant" }).click();
await wait(400);
await page.getByRole("button", { name: "Note your licence…" }).waitFor();
await look("job-licence");
const docs = resolve(dir, "docs");
mkdirSync(docs, { recursive: true });
pick(makeDocuments(docs).join("\n"));
await state({ job: 0 });
await page.getByRole("button", { name: "New job" }).click();
await page.getByText("Broken.pdf was not read.").waitFor({ timeout: 30000 });
await wait(400);
await look("job-own");
await state({ job: 0 });
await look("jobs-list");
await state({ bench: "checkup" });
await wait(500);
for (const p of ["Damaged", "Clashes", "Exact copies", "Small faults"]) {
  await page.getByRole("button", { name: new RegExp(`^${p}`) }).click();
  await look(`checkup-${p}`);
}
for (const d of [
  { type: "handover", job: 1 },
  { type: "owned", family: "rubik", name: "Rubik" },
  { type: "settings", page: "fonts" },
  { type: "settings", page: "data" },
  { type: "shortcuts" },
  { type: "palette" },
  { type: "css", ids: ids("Zilla Slab") },
  { type: "specimen", ids: ids("Zilla Slab") },
]) {
  await state({ dialog: d });
  await wait(d.type === "specimen" ? 1500 : 300);
  await look(`dialog-${d.type}${d.page ? `-${d.page}` : ""}`);
  await state({ dialog: null });
  await wait(200);
}
console.log(bad ? `${bad} faults` : "no faults");
await app.close();
stopServing();
process.exit(bad ? 1 : 0);
