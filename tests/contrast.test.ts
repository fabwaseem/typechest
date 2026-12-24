// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

// Every text colour on every ground it is used on, in both themes. WCAG 2.2 AA asks 4.5 to 1 for
// text and 3 to 1 for the edges of controls.
const css = readFileSync("src/styles/tokens.css", "utf8");
const block = (start: string) => {
  const from = css.indexOf(start);
  return css.slice(from, css.indexOf("}", from));
};
const read = (s: string) =>
  Object.fromEntries([...s.matchAll(/--([\w-]+): (#\w{6})/g)].map((m) => [m[1], m[2]]));
const light = read(block(":root {"));
const themes = { light, dark: { ...light, ...read(block(':root[data-theme="dark"]')) } };
const shine = (hex: string) =>
  [1, 3, 5]
    .map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
    .reduce((sum, c, i) => sum + c * ([0.2126, 0.7152, 0.0722][i] ?? 0), 0);
const ratio = (a: string, b: string) => {
  const [x, y] = [shine(a), shine(b)].sort((p, q) => q - p) as [number, number];
  return (x + 0.05) / (y + 0.05);
};

test.each(Object.entries(themes))("text can be read in the %s theme", (_, t) => {
  const low: string[] = [];
  const need = (ink: string, grounds: string[], least: number) => {
    for (const g of grounds) {
      const r = ratio(t[ink] ?? "", t[g] ?? "");
      if (!(r >= least)) low.push(`${ink} on ${g}: ${r.toFixed(2)}`);
    }
  };
  need(
    "ink",
    ["carcass", "front", "sheet", "well", "hover", "press", "blue-wash", "red-wash", "brass-card"],
    4.5,
  );
  need("soft", ["carcass", "front", "sheet", "hover", "blue-wash", "brass-card"], 4.5);
  need("faint", ["carcass", "front", "sheet", "hover"], 4.5);
  need("blue", ["carcass", "front", "sheet", "hover", "blue-wash"], 4.5);
  need("red", ["front", "sheet", "red-wash", "blue-wash"], 4.5);
  need("on-blue", ["blue", "blue-deep"], 4.5);
  need("paper-ink", ["paper"], 4.5);
  need("paper-faint", ["paper"], 4.5);
  need("paper-red", ["paper"], 4.5);
  need("reg-new", ["paper"], 4.5);
  need("reg-own", ["paper"], 3);
  need("brass", ["carcass", "front"], 2.5);
  expect(low).toEqual([]);
});
