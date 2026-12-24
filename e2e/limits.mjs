// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Checks the edges in the real app: stopping a scan, a folder that goes away, a locked
// PDF, the foundry filter and a second copy of the program. No fonts are turned on.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, renameSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, pick, root, serve, stopServing } from "./app.mjs";

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let failed = 0;
async function check(name, run) {
  try {
    await run();
    console.log(`ok    ${name}`);
  } catch (e) {
    failed++;
    console.log(`FAIL  ${name}\n      ${String(e).split("\n").slice(0, 3).join(" ")}`);
    await app.page.screenshot({ path: resolve(root, `.fixtures/shots/limit-${failed}.png`) }).catch(() => {});
    await app.page.keyboard.press("Escape");
  }
}
await serve();
const app = await launch();
const { page } = app;
const foot = (t) => page.locator("footer").getByText(t).first();
const call = (cmd, args) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
const found = async () => (await call("find", { filter: { scope: "all" }, sort: "name" })).faces;

const many = resolve(dir, "many");
mkdirSync(many, { recursive: true });
const small = resolve(root, "src-tauri/resources/sample/monoton/Monoton-Regular.ttf");
for (let i = 0; i < 2000; i++) copyFileSync(small, resolve(many, `Monoton copy ${i}.ttf`));

await check("stop: a scan ends at once and keeps what it read", async () => {
  pick(many);
  await page.keyboard.press("Control+o");
  // Reading is quick, so the click comes from the page itself, the moment files are being read.
  await page.evaluate(async () => {
    for (;;) {
      const f = document.querySelector("footer");
      const b = [...f.querySelectorAll("button")].find((x) => x.textContent === "Stop");
      if (b && /Reading [1-9][\d,]* of 2,?000/.test(f.textContent)) return b.click();
      await new Promise(requestAnimationFrame);
    }
  });
  await foot(/^Stopped/).waitFor({ timeout: 6000 });
  const all = async () => (await call("overview")).all;
  const n = await all();
  await wait(4000);
  const later = await all();
  if (n >= 2000 || later !== n) throw new Error(`${n} fonts after stopping, ${later} a little later`);
});
await check("reading the rest shows all 2,000 fonts", async () => {
  await foot("Read the rest").click();
  await page.waitForFunction(() => /2,?000 fonts/.test(document.querySelector("footer").textContent), null, {
    timeout: 60000,
  });
  if ((await found()) !== 2000) throw new Error(`${await found()} shown`);
});
await check("foundry filter", async () => {
  const f = await call("facets", { scope: "all" });
  const [name] = Object.keys(f.foundries);
  await page.getByRole("button", { name: /^Foundry/ }).click();
  await page
    .getByRole("checkbox", { name: new RegExp(name.replace(/[^\w ]/g, ".")) })
    .first()
    .click();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: `Remove filter ${name}` }).click();
});
await check("a folder that goes away keeps its fonts, says so, and comes back", async () => {
  renameSync(many, `${many} away`);
  await page.evaluate(async () => {
    const a = await import("/src/lib/actions.ts");
    await a.refresh();
    await a.rescanAll(true);
  });
  await page.locator("aside, nav").locator('[title*="cannot be reached"]').first().waitFor();
  if ((await found()) !== 2000) throw new Error(`${await found()} left`);
  await page.screenshot({ path: resolve(root, ".fixtures/shots/away.png") });
  renameSync(`${many} away`, many);
  await page.evaluate(async () => (await import("/src/lib/actions.ts")).refresh());
  await page.locator('[title*="cannot be reached"]').first().waitFor({ state: "detached" });
});
await check("a PDF with a password is refused with a reason", async () => {
  const file = resolve(dir, "locked.pdf");
  writeFileSync(
    resolve(dir, "lock.py"),
    "import sys\nfrom pypdf import PdfWriter\nw=PdfWriter(); w.add_blank_page(200,200); w.encrypt('secret'); w.write(sys.argv[1])\n",
  );
  execFileSync("python", [resolve(dir, "lock.py"), file]);
  pick(file);
  await page.keyboard.press("Control+2");
  await page.getByRole("button", { name: "Choose the client’s files" }).click();
  await page
    .getByText(/password/)
    .first()
    .waitFor();
});
await check("a second copy hands over to the first and closes", async () => {
  const two = spawn(resolve(root, "src-tauri/target/debug/typechest.exe"), {
    stdio: "ignore",
    env: {
      ...process.env,
      TYPECHEST_DATA_DIR: resolve(dir, "data"),
      WEBVIEW2_USER_DATA_FOLDER: resolve(dir, "webview"),
    },
  });
  const gone = await Promise.race([new Promise((r) => two.once("exit", () => r(true))), wait(8000)]);
  if (!gone) {
    two.kill();
    throw new Error("Two copies are running");
  }
});
console.log(app.problems.length ? `console: ${app.problems}` : "no console errors");
await app.close();
stopServing();
process.exit(failed ? 1 : 0);
