// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));

import { sampleText } from "@/features/cabinet/Cabinet";
import { spare } from "@/features/checkup/Checkup";
import { meaning } from "@/features/jobs/Jobs";
import { lineOf } from "@/features/jobs/Register";
import { matches } from "@/features/shell/Dialogs";
import { cssAxes, ident } from "@/lib/actions";
import {
  emptyFilter,
  featureName,
  fileName,
  filterCount,
  parentPath,
  plainName,
  plural,
  shortVersion,
} from "@/lib/format";
import type { Alike, Candidate, Face, Family, FontCopy } from "@/lib/ipc";
import { axesOf, candidates, contrast, pairCss, weightOf } from "@/lib/pair";
import { firstPair } from "@/lib/store";

const family = (name: string, more: Partial<Family> = {}): Family => ({
  key: name.toLowerCase(),
  name,
  class: "sans",
  foundry: "",
  faces: [1],
  lead: 1,
  leadSample: null,
  active: 0,
  windows: 0,
  damaged: 0,
  variable: false,
  starred: false,
  tags: [],
  added: 0,
  ...more,
});
const wght = { tag: "wght", name: "Weight", min: 300, default: 400, max: 700 };
const face = (more: Partial<Face> = {}) =>
  ({
    id: 1,
    family: "Test",
    weight: 500,
    italic: false,
    axes: [],
    psName: "Test-Medium",
    fullName: "Test Medium",
    ...more,
  }) as Face;

describe("text", () => {
  it("formats counts, paths and versions", () => {
    expect(plural(1, "family", "families")).toBe("1 family");
    expect(plural(12345, "font")).toBe("12,345 fonts");
    expect(fileName("C:\\Fonts\\A b.ttf")).toBe("A b.ttf");
    expect(parentPath("C:\\Fonts\\A b.ttf")).toBe("C:\\Fonts");
    expect(shortVersion("Version 2.116;gftools")).toBe("2.116");
  });
  it("names OpenType features", () => {
    expect(featureName("smcp")).toBe("Small caps");
    expect(featureName("ss07")).toBe("Stylistic set 7");
    expect(featureName("cv11")).toBe("Character variant 11");
    expect(featureName("zzzz")).toBe("Other feature");
  });
  it("shows a script's own letters only when the user's words cannot be set", () => {
    expect(sampleText("", null, "Anton")).toBe("Anton");
    expect(sampleText("Hello", null, "Anton")).toBe("Hello");
    expect(sampleText("Hello", "हिन्दी", "Tiro")).toBe("हिन्दी");
    expect(sampleText("नमस्ते", "हिन्दी", "Tiro")).toBe("नमस्ते");
  });
});

describe("filters and palette", () => {
  it("counts what is set", () => {
    expect(filterCount(emptyFilter())).toBe(0);
    expect(filterCount({ ...emptyFilter(), text: " a ", weights: [400, 700] })).toBe(3);
  });
  it("matches every word in any order", () => {
    expect(matches("turn all fonts off", ["off", "all"])).toBe(true);
    expect(matches("turn all fonts off", ["on"])).toBe(true);
    expect(matches("turn all fonts off", ["xyz"])).toBe(false);
  });
});

describe("pairing", () => {
  it("suggests a contrasting class, own and deep families first", () => {
    const heading = family("Head", { class: "serif" });
    const all = [
      heading,
      family("Windows Sans", { windows: 1 }),
      family("Deep Sans", { faces: [1, 2, 3, 4] }),
      family("Another Serif", { class: "serif" }),
      family("Broken Sans", { damaged: 1 }),
    ];
    expect(candidates(heading, all).map((f) => f.name)).toEqual(["Deep Sans", "Windows Sans"]);
  });
  it("measures contrast as WCAG does", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 1);
    expect(contrast("#ffffff", "#ffffff")).toBeCloseTo(1, 5);
    expect(contrast("#767676", "#ffffff")).toBeCloseTo(4.54, 1);
  });
  it("keeps a chosen weight inside the font's range", () => {
    const f = face({ axes: [wght] });
    expect(weightOf(f, 900)).toBe(700);
    expect(weightOf(f, null)).toBe(400);
    expect(axesOf(face(), 900)).toEqual([]);
    expect(pairCss({ ...firstPair, headingWeight: 640 }, f, face()).headingWeight).toBe(640);
    expect(cssAxes([["wght", 640]])).toBe('"wght" 640');
    expect(cssAxes([])).toBe("normal");
  });
});

describe("check-up", () => {
  const copy = (file: number, more: Partial<FontCopy> = {}): FontCopy => ({
    file,
    face: file,
    path: `C:\\${file}.ttf`,
    origin: "folder",
    version: "1",
    active: false,
    glyphs: 1,
    added: file,
    ...more,
  });
  it("always leaves one copy, and never offers Windows files", () => {
    expect(spare({ label: "", copies: [copy(1), copy(2), copy(3)] })).toEqual([2, 3]);
    expect(spare({ label: "", copies: [copy(1), copy(2, { active: true })] })).toEqual([1]);
    expect(spare({ label: "", copies: [copy(1), copy(2, { origin: "windows" })] })).toEqual([1]);
  });
  it("identifies a font the same way for any spelling", () => {
    expect(ident(face({ psName: "Zilla-Slab Bold" }))).toBe("zillaslabbold");
  });
});

describe("jobs", () => {
  const letters = [..."Harbourlights"].map((c) => ({ c, n: 1, adv: 0.5, path: "M0 0Z" }));
  it("shows only words whose letters the proof holds", () => {
    expect(lineOf("9 oh Harbour lights 8 that", letters)).toBe("Harbour lights");
    expect(lineOf("ÆØ", letters)).toBe("Harboulights".slice(0, 16));
    expect(lineOf("Harbour ".repeat(20), letters).length).toBeLessThanOrEqual(24);
  });
  it("says what a stand-in does to the layout", () => {
    const c = (a: Partial<Alike>, why = "") =>
      ({
        alike: { shape: 90, longer: 0, sameWidths: false, size: 100, lacks: "", wght: null, ...a },
        why,
      }) as Candidate;
    expect(meaning(c({ longer: 1.84, size: 98.2 }))).toBe(
      "Text runs 1.8% longer. Set it at 98.2% to keep the length.",
    );
    expect(meaning(c({ longer: -2, size: 102 }))).toContain("2.0% shorter");
    expect(meaning(c({ sameWidths: true }))).toContain("no line breaks differently");
    expect(meaning(c({ longer: null }, "A related design."))).toBe("A related design.");
  });
});

it("names from files are written the way people write them", () => {
  expect(
    ["DMSans-Bold", "ArialMT", "TimesNewRomanPSMT", "Cormorant Garamond", "Arial"].map(plainName),
  ).toEqual(["DM Sans Bold", "Arial MT", "Times New Roman PSMT", "Cormorant Garamond", "Arial"]);
});
