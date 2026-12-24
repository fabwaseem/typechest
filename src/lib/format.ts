// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { ClassName, Face, Filter, LicenceKind, Origin } from "./ipc";
import { OS } from "./system";

export const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(" ");
export const n = (v: number) => v.toLocaleString("en-US");
export const plural = (v: number, one: string, many = `${one}s`) => `${n(v)} ${v === 1 ? one : many}`;
export const fileName = (p: string) => p.slice(Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/")) + 1);
export const parentPath = (p: string) => p.slice(0, Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/")));
export const shortVersion = (v: string) => /\d+(\.\d+)*/.exec(v)?.[0] ?? "unknown";

export const CLASSES: Record<ClassName, string> = {
  sans: "Sans serif",
  serif: "Serif",
  slab: "Slab serif",
  mono: "Monospaced",
  script: "Script",
  display: "Display",
  symbol: "Symbols",
  unsorted: "Not sorted",
};
export const WEIGHTS: Record<number, string> = {
  100: "Thin",
  200: "Extra light",
  300: "Light",
  400: "Regular",
  500: "Medium",
  600: "Semibold",
  700: "Bold",
  800: "Extra bold",
  900: "Black",
};
export const WIDTHS: Record<string, string> = {
  condensed: "Condensed",
  normal: "Normal",
  expanded: "Expanded",
};
export const STYLES: Record<string, string> = { upright: "Upright", italic: "Italic", variable: "Variable" };
export const LICENCES: Record<LicenceKind, string> = {
  ofl: "Open Font License",
  apache: "Apache",
  free: "Other free licence",
  commercial: "Own terms",
  unknown: "Not stated",
};
export const FORMATS: Record<string, string> = {
  ttf: "TrueType (.ttf)",
  otf: "OpenType (.otf)",
  ttc: "Collection (.ttc)",
  woff: "Web font (.woff)",
  woff2: "Web font (.woff2)",
};
export const EMBEDDING: Record<Face["embedding"], string> = {
  installable: "Allowed without limits",
  editable: "Allowed in documents that stay editable",
  preview: "Allowed only for viewing and printing",
  restricted: "Not allowed without the owner's permission",
};
export const ORIGINS: Record<Origin, string> = {
  folder: "Your folder",
  sample: "Sample fonts",
  windows: OS,
};

const FEATURES: Record<string, string> = {
  aalt: "All alternates",
  c2sc: "Small caps from capitals",
  calt: "Contextual alternates",
  case: "Capital-height punctuation",
  ccmp: "Joined accents",
  cpsp: "Capital spacing",
  curs: "Cursive joining",
  dlig: "Rare ligatures",
  dnom: "Denominators",
  frac: "Fractions",
  hist: "Historical forms",
  hlig: "Historical ligatures",
  dist: "Spacing between letters",
  abvm: "Marks above",
  blwm: "Marks below",
  afrc: "Stacked fractions",
  clig: "Contextual ligatures",
  rvrn: "Required variants",
  cswh: "Contextual swashes",
  unic: "Mixed-height letters",
  pcap: "Petite caps",
  c2pc: "Petite caps from capitals",
  ruby: "Ruby forms",
  vert: "Vertical forms",
  vrt2: "Vertical forms, rotated",
  hwid: "Half widths",
  fwid: "Full widths",
  jp78: "JIS 78 forms",
  trad: "Traditional forms",
  init: "Initial forms",
  fina: "Final forms",
  medi: "Middle forms",
  isol: "Isolated forms",
  kern: "Kerning",
  liga: "Ligatures",
  rlig: "Required ligatures",
  lnum: "Lining figures",
  locl: "Local forms",
  mark: "Accent placing",
  mkmk: "Stacked accents",
  numr: "Numerators",
  onum: "Old-style figures",
  ordn: "Ordinals",
  ornm: "Ornaments",
  pnum: "Proportional figures",
  salt: "Alternates",
  sinf: "Scientific inferiors",
  smcp: "Small caps",
  subs: "Subscript",
  sups: "Superscript",
  swsh: "Swashes",
  titl: "Titling forms",
  tnum: "Tabular figures",
  zero: "Slashed zero",
};
export function featureName(tag: string) {
  const set = /^ss(\d\d)$/.exec(tag);
  if (set) return `Stylistic set ${Number(set[1])}`;
  const variant = /^cv(\d\d)$/.exec(tag);
  if (variant) return `Character variant ${Number(variant[1])}`;
  return FEATURES[tag] ?? "Other feature";
}
/** On in browsers and design apps unless turned off. */
export const DEFAULT_ON = new Set([
  "calt",
  "ccmp",
  "clig",
  "curs",
  "fina",
  "init",
  "isol",
  "kern",
  "liga",
  "locl",
  "mark",
  "medi",
  "mkmk",
  "rlig",
]);

export const emptyFilter = (scope = "all"): Filter => ({
  scope,
  text: "",
  classes: [],
  weights: [],
  widths: [],
  styles: [],
  langs: [],
  features: [],
  foundries: [],
  licences: [],
  tags: [],
  formats: [],
});
export type ListKey = Exclude<keyof Filter, "scope" | "text">;
export const LIST_KEYS: ListKey[] = [
  "classes",
  "weights",
  "widths",
  "styles",
  "langs",
  "features",
  "foundries",
  "licences",
  "tags",
  "formats",
];
export const filterCount = (f: Filter) => LIST_KEYS.reduce((s, k) => s + f[k].length, f.text.trim() ? 1 : 0);

/** “DMSans-Bold”, as files store it, in the way people write it: “DM Sans Bold”. */
export const plainName = (name: string) =>
  name.includes(" ")
    ? name
    : name
        .replace(/[-_,]+/g, " ")
        .replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2")
        .replace(/(\p{Lu})(\p{Lu}\p{Ll})/gu, "$1 $2")
        .trim() || name;
