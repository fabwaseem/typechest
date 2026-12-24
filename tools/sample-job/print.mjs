// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Prints the sample proof to PDF with Edge, the way a client would.
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";

const root = resolve(import.meta.dirname, "../..");
const b = await chromium.launch({ channel: "msedge" });
const p = await b.newPage();
await p.goto(pathToFileURL(resolve(root, ".fixtures/sample-job/proof.html")).href);
await p.evaluate(() => document.fonts.ready);
await p.pdf({
  path: resolve(root, "src-tauri/resources/sample-job/Programme proof.pdf"),
  preferCSSPageSize: true,
});
await b.close();
