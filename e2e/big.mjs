// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Times a 20,000-font library in the optimised build: node e2e/big.mjs <folder> [--debug]
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { launch, root, serve, stopServing } from "./app.mjs";

const release = !process.argv.includes("--debug");
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
if (!release) await serve();
const memory = (pid) =>
  execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `$all = Get-CimInstance Win32_Process; $ids = @(${pid}); do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId } | ForEach-Object ProcessId) | Select-Object -Unique) } while ($ids.Count -gt $n); $p = $all | Where-Object { $ids -contains $_.ProcessId }; 'app ' + [math]::Round(($p | Where-Object ProcessId -eq ${pid}).WorkingSetSize / 1MB) + ' MB, with WebView2 ' + [math]::Round(($p | Measure-Object WorkingSetSize -Sum).Sum / 1MB) + ' MB in ' + $p.Count + ' processes'`,
    ],
    { encoding: "utf8" },
  ).trim();
let app = await launch({ release });
try {
  let { page } = app;
  const call = (cmd, args) =>
    page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
  const from = Date.now();
  const folder = await call("add_folder", { path: resolve(process.argv[2]) });
  const sum = await page.evaluate(
    (folder) =>
      window.__TAURI_INTERNALS__.invoke("scan", {
        folder,
        progress: `__CHANNEL__:${window.__TAURI_INTERNALS__.transformCallback(() => {})}`,
      }),
    folder,
  );
  console.log(`first scan ${((Date.now() - from) / 1000).toFixed(1)} s`, JSON.stringify(sum).slice(0, 200));
  const { faces } = await call("find", { filter: { scope: "all" }, sort: "name" });
  await wait(1500);
  const time = async (name, cmd, args) => {
    const t = [];
    for (let i = 0; i < 7; i++) {
      t.push(
        await page.evaluate(
          async ([c, a]) => {
            const s = performance.now();
            await window.__TAURI_INTERNALS__.invoke(c, a);
            return performance.now() - s;
          },
          [cmd, args ?? {}],
        ),
      );
    }
    console.log(name, t.map((x) => Math.round(x)).join(" "), "ms");
  };
  await time("find all", "find", { filter: { scope: "all" }, sort: "name" });
  await time("search", "find", { filter: { scope: "all", text: "amber text" }, sort: "name" });
  await time("facets", "facets", { scope: "all" });
  await time("overview", "overview");
  await time("check-up", "checkup");
  const began = Date.now();
  const job = await call("sample_job");
  console.log(`sample job read and matched against ${faces} fonts in ${Date.now() - began} ms`);
  for (let i = 0; i < 3; i++) {
    const t = Date.now();
    await call("job_match", { id: job, key: null });
    console.log(`  matched again in ${Date.now() - t} ms`);
  }
  await time("job view", "job", { id: job });
  await app.close();
  app = await launch({ fresh: false, release });
  page = app.page;
  await page.locator("[role=treeitem]").first().waitFor();
  console.log(`opens again with ${faces} fonts in ${app.openedIn} ms, seen from outside`);
  const frames = await page.evaluate(async () => {
    const el = document.querySelector("#cabinet");
    const t = [];
    let last = performance.now();
    for (let i = 0; i < 240; i++) {
      el.scrollTop += 180;
      await new Promise(requestAnimationFrame);
      const now = performance.now();
      t.push(now - last);
      last = now;
    }
    t.sort((a, b) => a - b);
    return { median: t[120], p95: t[228], worst: t[239], reached: el.scrollTop };
  });
  console.log("scrolling, ms per frame", frames);
  const typed = performance.now();
  await page.locator("#find-font").fill("amber text");
  await page.waitForFunction(() =>
    /amber text/i.test(document.querySelector("[role=treeitem]")?.getAttribute("aria-label") ?? ""),
  );
  console.log(`typing a search to seeing it ${Math.round(performance.now() - typed)} ms`);
  await wait(4000);
  console.log("memory", memory(app.child.pid));
  await app.close();
} catch (e) {
  console.log(String(e).slice(0, 500));
  app.child.kill();
}
stopServing();
process.exit(0);
