// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Accessibility of every main screen: axe-core in both themes, the whole main job by keyboard
// alone, focus in dialogs, large text, and Windows contrast themes.
//   node e2e/access.mjs
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, root, serve, stopServing } from "./app.mjs";

const axe = readFileSync(resolve(root, "node_modules/axe-core/axe.min.js"), "utf8");
const out = resolve(root, ".fixtures/access");
mkdirSync(out, { recursive: true });
await serve();
const app = await launch({ folder: "access" });
const { page } = app;
const call = (cmd, args = {}) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const state = (next) => page.evaluate(async (n) => (await import("/src/lib/store.ts")).set(n), next);
const wait = (ms) => page.waitForTimeout(ms);
const until = async (test, arg) => {
  for (let i = 0; i < 200; i++) {
    if (await page.evaluate(test, arg)) return;
    await wait(100);
  }
  throw new Error(`never true: ${String(test).slice(0, 140)}`);
};
let bad = 0;
const check = async (name, work) => {
  try {
    await work();
    console.log(`ok   ${name}`);
  } catch (e) {
    bad++;
    console.log(
      `FAIL ${name}\n     ${String(e.message ?? e)
        .split("\n")
        .slice(0, 5)
        .join("\n     ")}`,
    );
  }
};
// Looked at by hand and left as they are. docs/ACCESSIBILITY.md says why.
const REVIEWED = [
  // A row's spoken name starts with the family name on it, then says styles, kind and on or off
  // in words, in place of the drawn sample and the switch inside the row.
  { id: "label-content-name-mismatch", target: /^#(family|font)-/ },
  // The two width handles are named separators between the regions they resize.
  { id: "region", target: /Library width|Inspector width/ },
];
let reviewed = 0;
const report = [];
async function audit(name) {
  for (const theme of ["light", "dark"]) {
    await state({ theme });
    await wait(350);
    if (!(await page.evaluate(() => !!window.axe))) await page.evaluate(axe);
    const found = await page.evaluate(async () => {
      const r = await window.axe.run(document, {
        runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
      });
      return {
        passes: r.passes.length,
        // What axe could not decide, for a person to look at.
        unsure: r.incomplete.map((v) => `${v.id} (${v.nodes.length})`),
        bad: r.violations.map((v) => ({
          id: v.id,
          impact: v.impact,
          nodes: v.nodes.map((n) => `${n.target.join(" ")} | ${n.failureSummary?.split("\n")[1]?.trim()}`),
        })),
      };
    });
    report.push({ name, theme, ...found });
    found.bad = found.bad.flatMap((v) => {
      const nodes = v.nodes.filter((n) => !REVIEWED.some((r) => r.id === v.id && r.target.test(n)));
      reviewed += v.nodes.length - nodes.length;
      return nodes.length ? [{ ...v, nodes }] : [];
    });
    if (found.bad.length) {
      bad++;
      console.log(`FAIL axe ${name} ${theme}`);
      for (const v of found.bad) console.log(`     ${v.impact} ${v.id}\n       ${v.nodes.join("\n       ")}`);
    } else console.log(`ok   axe ${name} ${theme}: ${found.passes} rules passed`);
  }
}
const focused = () =>
  page.evaluate(() => {
    const e = document.activeElement;
    return (e?.getAttribute("aria-label") ?? e?.textContent ?? "").trim().slice(0, 60);
  });
/** Presses Tab until the wanted control has the focus, as a person without a mouse would. */
async function tabTo(want, most = 60) {
  for (let i = 0; i < most; i++) {
    if (want.test(await focused())) {
      const seen = await page.evaluate(() => {
        const s = getComputedStyle(document.activeElement);
        return s.outlineStyle !== "none" && Number.parseFloat(s.outlineWidth) > 0;
      });
      if (!seen) throw new Error(`no visible focus on ${await focused()}`);
      return i;
    }
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reached ${want}, now on “${await focused()}”`);
}
const press = (k) => page.keyboard.press(k);

try {
  await audit("welcome");
  await page.getByRole("button", { name: "Try it with sample fonts" }).click();
  await until(async () => (await window.__TAURI_INTERNALS__.invoke("overview")).all > 25);
  await until(async () => !(await import("/src/lib/store.ts")).get().scan);
  await press("Control+2");
  await audit("jobs, first visit");

  await check("the whole main job works from the keyboard alone", async () => {
    await press("Control+1");
    await press("Control+2");
    await tabTo(/^Try the sample job/);
    await press("Enter");
    await page.getByRole("heading", { name: "Closest fonts you have" }).waitFor({ timeout: 30000 });
    await tabTo(/^Use the closest/);
    await press("Enter");
    await page.getByText("Stands in", { exact: true }).waitFor();
    await tabTo(/^Get fonts ready/);
    await press("Enter");
    await page.getByRole("button", { name: "Put fonts away" }).waitFor({ timeout: 20000 });
    await tabTo(/^DM Sans/);
    await press("ArrowDown");
    await press("ArrowDown");
    if (!/^Cormorant/.test(await focused())) throw new Error(`arrows went to ${await focused()}`);
    const to = resolve(dir, "keyboard");
    mkdirSync(to, { recursive: true });
    writeFileSync(resolve(dir, "pick.txt"), to);
    await tabTo(/^Hand over/, 90);
    await press("Enter");
    await page.getByRole("dialog").waitFor();
    // Tab stays inside while a dialog is open.
    for (let i = 0; i < 14; i++) {
      await press("Tab");
      if (
        !(await page.evaluate(
          () => !!document.activeElement?.closest('[role="dialog"], [data-base-ui-focus-guard]'),
        ))
      )
        throw new Error(`focus left the dialog for “${await focused()}”`);
    }
    await tabTo(/^Save handover/);
    await press("Enter");
    await page.getByText("Handover saved").waitFor({ timeout: 30000 });
    await press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    await wait(300);
    if (!/^Hand over/.test(await focused())) throw new Error(`focus came back to “${await focused()}”`);
    await tabTo(/^Put fonts away/, 90);
    await press("Enter");
    await page.getByRole("button", { name: "Get fonts ready" }).waitFor({ timeout: 20000 });
    if ((await call("overview")).active) throw new Error("fonts stayed on");
  });
  await state({ ask: "dmsans" });
  await audit("a job");
  await state({ ask: "cormorantgaramond" });
  await audit("a job, licence");
  await state({ job: 0 });
  await audit("list of jobs");
  await state({ bench: "cabinet", open: [], showInspector: true });
  await wait(700);
  await press("ArrowDown");
  await press("ArrowRight");
  await audit("cabinet");
  const ids = (
    await call("find", {
      filter: await page.evaluate(async () => (await import("/src/lib/format.ts")).emptyFilter()),
      sort: "name",
    })
  ).families.map((f) => f.lead);
  await state({ bench: "compare", compare: ids.slice(0, 3) });
  await audit("compare");
  await state({ bench: "pairing" });
  await audit("pairing");
  await state({ bench: "checkup" });
  await wait(800);
  await audit("check-up");
  for (const d of [
    { type: "palette" },
    { type: "shortcuts" },
    { type: "settings", page: "general" },
    { type: "specimen", ids: ids.slice(0, 1) },
    { type: "css", ids: ids.slice(0, 1) },
    { type: "handover", job: 1 },
    { type: "owned", family: "rubik", name: "Rubik" },
  ]) {
    await state({ dialog: d });
    await page.getByRole("dialog").waitFor();
    await wait(500);
    await audit(`dialog ${d.type} ${d.page ?? ""}`.trim());
    await state({ dialog: null });
    await page.getByRole("dialog").waitFor({ state: "detached" });
  }
  const cdp = await page.context().newCDPSession(page);
  await state({ bench: "jobs", job: 1, ask: "dmsans", theme: "light" });
  await check("Windows contrast theme and no motion", async () => {
    await cdp.send("Emulation.setEmulatedMedia", {
      features: [
        { name: "forced-colors", value: "active" },
        { name: "prefers-reduced-motion", value: "reduce" },
      ],
    });
    await wait(500);
    await page.screenshot({ path: resolve(out, "contrast-job.png") });
    await state({ bench: "cabinet" });
    await wait(600);
    await page.screenshot({ path: resolve(out, "contrast-cabinet.png") });
    const moving = await page.evaluate(
      () => document.getAnimations().filter((a) => (a.effect?.getComputedTiming().duration ?? 0) > 20).length,
    );
    if (moving) throw new Error(`${moving} still moving`);
    await cdp.send("Emulation.setEmulatedMedia", { features: [] });
  });
  await check("text at 200%: nothing on the main job is cut off", async () => {
    await state({ bench: "jobs" });
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width: 720,
      height: 450,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await wait(600);
    await page.screenshot({ path: resolve(out, "double-job.png") });
    const wide = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth + 1);
    await cdp.send("Emulation.clearDeviceMetricsOverride");
    if (wide) throw new Error("the page scrolls sideways");
  });
} catch (e) {
  bad++;
  console.log(`FAIL ${e.message}`);
  await page.screenshot({ path: resolve(out, "fail.png") }).catch(() => {});
} finally {
  writeFileSync(resolve(out, "axe.json"), JSON.stringify(report, null, 1));
  await call("deactivate_all").catch(() => {});
  await app.close();
  stopServing();
}
const unsure = [...new Set(report.flatMap((r) => r.unsure))];
console.log(`${reviewed} places left as reviewed exceptions`);
console.log(`axe left to a person: ${unsure.join(", ") || "nothing"}`);
console.log(bad ? `${bad} failed` : "all passed");
process.exit(bad ? 1 : 0);
