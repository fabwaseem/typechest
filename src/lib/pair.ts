// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Choosing two faces that work together, and turning a pairing into the shapes Rust expects.
import type { ClassName, Face, Family, PairCss, SpecimenRequest } from "./ipc";
import type { PairState } from "./store";

/** Classes that make a clear contrast with each heading class, best first. */
const MATES: Record<ClassName, ClassName[]> = {
  sans: ["serif", "slab"],
  serif: ["sans"],
  slab: ["sans", "serif"],
  mono: ["sans", "serif"],
  script: ["serif", "sans"],
  display: ["sans", "serif"],
  symbol: ["sans", "serif"],
  unsorted: ["sans", "serif"],
};
export function candidates(heading: Family | undefined, all: Family[]): Family[] {
  const mates = MATES[heading?.class ?? "unsorted"];
  return all
    .filter((f) => f.key !== heading?.key && !f.damaged && !f.leadSample && mates.includes(f.class))
    .sort((a, b) => score(b, heading, mates) - score(a, heading, mates));
}
const score = (f: Family, heading: Family | undefined, mates: ClassName[]) =>
  (f.class === mates[0] ? 3 : 0) +
  // Text needs an italic and a bold, so families with some depth come first.
  (f.variable || f.faces.length >= 4 ? 2 : 0) +
  (f.foundry && f.foundry === heading?.foundry ? 1 : 0) +
  (f.windows ? 0 : 1);

const channel = (v: number) => {
  const c = v / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};
const light = (hex: string) => {
  const n = Number.parseInt(hex.slice(1), 16);
  return 0.2126 * channel(n >> 16) + 0.7152 * channel((n >> 8) & 255) + 0.0722 * channel(n & 255);
};
/** WCAG contrast, 1 to 21. */
export function contrast(a: string, b: string) {
  const [x, y] = [light(a), light(b)].sort((p, q) => q - p) as [number, number];
  return (x + 0.05) / (y + 0.05);
}

const wght = (f: Face) => f.axes.find((a) => a.tag === "wght");
export function weightOf(f: Face, chosen: number | null) {
  const a = wght(f);
  return a ? Math.min(a.max, Math.max(a.min, chosen ?? a.default)) : f.weight;
}
export const axesOf = (f: Face, chosen: number | null): [string, number][] =>
  wght(f) ? [["wght", weightOf(f, chosen)]] : [];

export function pairRequest(p: PairState, heading: Face, body: Face): SpecimenRequest {
  return {
    template: "pairing",
    faces: [
      { id: heading.id, axes: axesOf(heading, p.headingWeight) },
      { id: body.id, axes: axesOf(body, p.bodyWeight) },
    ],
    text: "",
    paper: "a4",
    ink: p.ink,
    ground: p.ground,
    pairing: {
      heading: p.heading,
      deck: p.deck,
      body: p.body,
      headingSize: p.headingSize,
      bodySize: p.bodySize,
      headingLeading: p.headingLeading,
      bodyLeading: p.bodyLeading,
    },
  };
}
export const pairCss = (p: PairState, heading: Face, body: Face): PairCss => ({
  headingFamily: heading.family,
  headingWeight: Math.round(weightOf(heading, p.headingWeight)),
  headingItalic: heading.italic,
  headingSize: p.headingSize,
  headingLeading: p.headingLeading,
  bodyFamily: body.family,
  bodyWeight: Math.round(weightOf(body, p.bodyWeight)),
  bodyItalic: body.italic,
  bodySize: p.bodySize,
  bodyLeading: p.bodyLeading,
});
