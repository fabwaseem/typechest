// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// The main job in the real app: a client's files, the closest font, fonts on, handover, fonts
// off. Uses the shipped sample fonts only and turns every one off again.
//   node e2e/jobs.mjs [folder for pictures]
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, root, serve, stopServing } from "./app.mjs";

const shots = resolve(process.argv[2] ?? resolve(root, ".fixtures/jobs"));
mkdirSync(shots, { recursive: true });
let bad = 0;
const check = async (name, work) => {
  const t = performance.now();
  try {
    await work();
    console.log(`ok   ${name} (${Math.round(performance.now() - t)} ms)`);
  } catch (e) {
    bad++;
    console.log(
      `FAIL ${name}\n     ${String(e.message ?? e)
        .split("\n")
        .slice(0, 6)
        .join("\n     ")}`,
    );
  }
};
const same = (a, b) => {
  if (JSON.stringify(a) !== JSON.stringify(b))
    throw new Error(`${JSON.stringify(a)} is not ${JSON.stringify(b)}`);
};

await serve();
const app = await launch({ folder: "jobs" });
const { page } = app;
const call = (cmd, args = {}) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
const shot = async (name) => {
  for (const colorScheme of ["light", "dark"]) {
    await page.evaluate(async (t) => (await import("/src/lib/store.ts")).set({ theme: t }), colorScheme);
    await page.waitForTimeout(250);
    await page.screenshot({ path: resolve(shots, `${name}-${colorScheme}.png`) });
  }
};
/** Playwright does not wait for an answer that is a promise, so this asks again itself. */
const until = async (test, arg) => {
  for (let i = 0; i < 150; i++) {
    if (await page.evaluate(test, arg)) return;
    await page.waitForTimeout(100);
  }
  throw new Error(`never true: ${String(test).slice(0, 120)}`);
};
const pick = (...files) => writeFileSync(resolve(dir, "pick.txt"), files.join("\n"));
const asks = async (id) => (await call("job", { id })).asks;
const button = (name) => page.getByRole("button", { name, exact: false });
let job;
try {
  await page.getByRole("button", { name: "Try it with sample fonts" }).click();
  await until(async () => {
    const { get } = await import("/src/lib/store.ts");
    return !get().scan && (await window.__TAURI_INTERNALS__.invoke("overview")).all > 25;
  });
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await shot("01-first");

  await check("the sample job opens and names what is missing", async () => {
    await button("Try the sample job").click();
    await page.getByRole("heading", { name: "Closest fonts you have" }).waitFor({ timeout: 30000 });
    [job] = await call("jobs");
    same([job.files, job.fonts, job.missing], [2, 3, 2]);
    await page.waitForTimeout(700);
    await shot("02-missing");
  });
  await check("one step fills every gap with one family", async () => {
    await button("Use the closest for 2").click();
    await page.getByText("Stands in", { exact: true }).waitFor();
    const s = (await asks(job.id)).filter((a) => a.swap).map((a) => a.swap.family);
    same(s.length, 2);
    same(new Set(s).size, 1);
    await page.waitForTimeout(500);
    await shot("03-filled");
  });
  await check("undo and redo bring stand-ins back and forth", async () => {
    await page.keyboard.press("Control+z");
    await page.waitForFunction(
      async (id) => !(await window.__TAURI_INTERNALS__.invoke("job", { id })).asks.some((a) => a.swap),
      job.id,
    );
    await page.keyboard.press("Control+y");
    await page.waitForFunction(
      async (id) =>
        (await window.__TAURI_INTERNALS__.invoke("job", { id })).asks.filter((a) => a.swap).length === 2,
      job.id,
    );
  });
  await check("get ready turns on exactly the fonts of the job", async () => {
    await button("Get fonts ready").click();
    await button("Put fonts away").waitFor({ timeout: 20000 });
    const on = (await call("overview")).active;
    const v = await call("job", { id: job.id });
    if (!v.ready || on < 2 || on > 4) throw new Error(`${on} on`);
    await page.waitForTimeout(400);
    await shot("04-ready");
  });
  await check("the handover holds the report, list, fonts, licences and new copies", async () => {
    const out = resolve(dir, "handover");
    rmSync(out, { recursive: true, force: true });
    mkdirSync(out);
    pick(out);
    await button("Hand over…").click();
    await page.getByRole("dialog").waitFor();
    await shot("05-handover");
    await page.getByRole("dialog").getByRole("button", { name: "Save handover…" }).click();
    await page.getByText("Handover saved").waitFor({ timeout: 30000 });
    await shot("06-saved");
    await page.getByRole("dialog").getByRole("button", { name: "Close", exact: true }).click();
    const [folder] = readdirSync(out);
    same(readdirSync(resolve(out, folder)).sort(), [
      "Documents with stand-ins",
      "Font report.pdf",
      "Fonts",
      "Fonts.csv",
    ]);
    for (const f of readdirSync(resolve(out, folder, "Fonts")))
      if (!readdirSync(resolve(out, folder, "Fonts", f)).some((x) => /ofl|licen/i.test(x)))
        throw new Error(`${f} has no licence`);
  });
  await check("a licence note changes the ruling", async () => {
    await page.locator(".ask-row", { hasText: "Cormorant" }).click();
    await button("Note your licence…").click();
    await page.getByLabel("Bought from").fill("Example Type Shop");
    await page.getByLabel("Order number").fill("A-1042");
    await page.getByLabel("Ends on").fill("2020-01-31");
    await shot("07-licence");
    await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
    await page.getByText("ended on 2020-01-31").first().waitFor();
    await shot("08-ended");
    await page.keyboard.press("Control+z");
    await page.getByText("ended on 2020-01-31").first().waitFor({ state: "detached" });
  });
  await check("put away turns the same fonts off", async () => {
    await button("Put fonts away").click();
    await button("Get fonts ready").waitFor({ timeout: 20000 });
    same((await call("overview")).active, 0);
  });
  await check("a job of one's own, from InDesign and Photoshop files", async () => {
    const a = resolve(root, ".fixtures/adobe");
    if (!existsSync(a)) return;
    await page.getByRole("button", { name: "Jobs", exact: true }).nth(1).click();
    await shot("09-list");
    pick(resolve(a, "4-pages.idml"), resolve(a, "4-pages.indd"), resolve(a, "text.psd"));
    await button("New job").click();
    await page.locator(".ask-row", { hasText: "Minion" }).first().waitFor({ timeout: 30000 });
    await page.waitForTimeout(600);
    await shot("10-adobe");
  });
  await check("another job of one’s own can be added", async () => {
    await page.getByRole("button", { name: "Jobs", exact: true }).nth(1).click();
    await button("New job").click();
    await until(async () => (await window.__TAURI_INTERNALS__.invoke("jobs")).length === 3);
  });
  await check("deleting a job can be undone", async () => {
    await page.getByRole("button", { name: /^Delete 4-pages/ }).click();
    await page.getByText("Deleted the job").waitFor();
    same((await call("jobs")).length, 2);
    await page.keyboard.press("Control+z");
    await until(async () => (await window.__TAURI_INTERNALS__.invoke("jobs")).length === 3);
  });
  same(app.problems, []);
} catch (e) {
  bad++;
  console.log(`FAIL ${e.message}`);
  await page.screenshot({ path: resolve(shots, "fail.png") }).catch(() => {});
} finally {
  await call("deactivate_all").catch(() => {});
  await app.close();
  execFileSync(resolve(root, "src-tauri/target/debug/typechest.exe"), ["--deactivate-all"], {
    env: { ...process.env, TYPECHEST_DATA_DIR: resolve(dir, "jobs") },
  });
  stopServing();
}
console.log(bad ? `${bad} failed` : "all passed");
process.exit(bad ? 1 : 0);
