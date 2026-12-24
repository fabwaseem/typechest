// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { create } from "zustand";
import { emptyFilter } from "./format";
import type { Filter, PairCss, PairingText, Progress, Template, Trouble } from "./ipc";
import { ipc } from "./ipc";

export type Bench = "cabinet" | "compare" | "pairing" | "jobs" | "checkup";
export type Dialog =
  | { type: "palette" }
  | { type: "shortcuts" }
  | { type: "settings"; page?: string }
  | { type: "specimen"; ids: number[]; template?: Template }
  | { type: "css"; ids: number[]; pair?: PairCss }
  | { type: "handover"; job: number }
  | { type: "owned"; family: string; name: string }
  | { type: "clashes"; list: Trouble[] }
  | { type: "refused"; list: Trouble[] }
  | {
      type: "name";
      title: string;
      label: string;
      value: string;
      action: string;
      run: (name: string) => Promise<void>;
    }
  | {
      type: "confirm";
      title: string;
      text: string;
      action: string;
      danger?: boolean;
      run: () => Promise<void>;
    };

export interface Notice {
  id: number;
  kind: "info" | "error";
  text: string;
  hint?: string;
  action?: { label: string; run: () => void };
}
export interface MenuItem {
  label?: string;
  line?: boolean;
  shortcut?: string;
  checked?: boolean;
  disabled?: boolean;
  danger?: boolean;
  run?: () => void;
  items?: MenuItem[];
}
export interface PairState extends PairingText {
  headingFace: number | null;
  bodyFace: number | null;
  /** Weight on the axis of a variable font. Null keeps the font's own. */
  headingWeight: number | null;
  bodyWeight: number | null;
  ink: string;
  ground: string;
}
export const firstPair: PairState = {
  headingFace: null,
  bodyFace: null,
  headingWeight: null,
  bodyWeight: null,
  heading: "Every letter has its place",
  deck: "Four hundred years of letters, one drawer at a time.",
  body: "A type case keeps every letter within reach. Capitals once lived in the upper case and small letters in the lower, and printers learned the place of each by touch. The letters used most sit in the largest compartments, close to the hand.\n\nChoosing two faces that work together is the same craft. Give the heading a voice of its own, and let the text face stay quiet enough to read for an hour. Look at the height of the small letters, the weight of the strokes and the shape of the curves. If they agree on one of these and differ on another, the page usually holds together.",
  headingSize: 52,
  bodySize: 16,
  headingLeading: 1.05,
  bodyLeading: 1.5,
  ink: "#16181d",
  ground: "#ffffff",
};

export const DEFAULT_TEXT = "Sphinx of black quartz";

interface State {
  ready: boolean;
  bench: Bench;
  filter: Filter;
  sort: string;
  view: "drawers" | "waterfall";
  text: string;
  size: number;
  ground: "theme" | "black" | "white";
  open: string[];
  cursor: { family: string; face: number | null } | null;
  picked: number[];
  inspect: number | null;
  sidebar: number;
  inspector: number;
  showInspector: boolean;
  compare: number[];
  compareMode: "columns" | "rows" | "overlay";
  compareText: string;
  compareSize: number;
  guides: boolean;
  pair: PairState;
  /** The open job, or 0 for the list of jobs. */
  job: number;
  ask: string;
  /** What a job is doing now, such as reading files. */
  working: string;
  theme: "system" | "light" | "dark";
  dialog: Dialog | null;
  menu: { x: number; y: number; items: MenuItem[] } | null;
  notice: Notice | null;
  scan: Progress | null;
  busy: Set<string>;
}

export const useStore = create<State>()(() => ({
  ready: false,
  bench: "cabinet",
  filter: emptyFilter(),
  sort: "name",
  view: "drawers",
  text: "",
  size: 40,
  ground: "theme",
  open: [],
  cursor: null,
  picked: [],
  inspect: null,
  sidebar: 232,
  inspector: 344,
  showInspector: true,
  compare: [],
  compareMode: "columns",
  compareText: "Hamburg 0123",
  compareSize: 48,
  guides: true,
  pair: firstPair,
  job: 0,
  ask: "",
  working: "",
  theme: "system",
  dialog: null,
  menu: null,
  notice: null,
  scan: null,
  busy: new Set(),
}));
export const set = useStore.setState;
export const get = useStore.getState;

export const show = (dialog: Dialog | null) => set({ dialog });
export const go = (bench: Bench) => set({ bench });
export const openMenu = (x: number, y: number, items: MenuItem[]) => set({ menu: { x, y, items } });

const KEPT = [
  "bench",
  "filter",
  "sort",
  "view",
  "text",
  "size",
  "ground",
  "sidebar",
  "inspector",
  "showInspector",
  "compare",
  "compareMode",
  "compareText",
  "compareSize",
  "guides",
  "pair",
  "job",
  "ask",
] as const;

/** Brings back the view from last time, ignoring anything that no longer fits. */
export async function restore() {
  const s = await ipc.settings();
  const next: Partial<State> = {};
  try {
    const old = JSON.parse(s.view ?? "{}") as Record<string, unknown>;
    const now = get() as unknown as Record<string, unknown>;
    for (const k of KEPT)
      if (typeof old[k] === typeof now[k] && old[k] !== null) Object.assign(next, { [k]: old[k] });
  } catch {
    // An unreadable view starts fresh.
  }
  // Jobs took the place of an earlier bench.
  if ((next.bench as string) === "documents") next.bench = "jobs";
  next.filter = { ...emptyFilter(), ...next.filter };
  next.pair = { ...firstPair, ...next.pair };
  if (s.theme === "light" || s.theme === "dark") next.theme = s.theme;
  set({ ...next, ready: true });
  let timer: ReturnType<typeof setTimeout> | undefined;
  let last = "";
  useStore.subscribe((state) => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const value = JSON.stringify(Object.fromEntries(KEPT.map((k) => [k, state[k]])));
      if (value !== last) {
        last = value;
        void ipc.setSetting("view", value).catch(() => {});
      }
    }, 400);
  });
  return s;
}
