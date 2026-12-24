// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Loads fonts for display, only while they are on screen. At most 220 stay in memory.
import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useSyncExternalStore } from "react";

const LIMIT = 220;
const AT_ONCE = 6;
type State = "loading" | "ready" | "failed";
interface Slot {
  state: State;
  users: number;
  used: number;
  font?: FontFace;
}

const slots = new Map<number, Slot>();
const listeners = new Set<() => void>();
let waiting: number[] = [];
let running = 0;
let clock = 0;
let round = 0;

const tell = () => {
  for (const l of listeners) l();
};
export const faceName = (id: number) => `face-${id}-${round}`;

function pump() {
  while (running < AT_ONCE && waiting.length) {
    // The newest request first: it is what the user is looking at now.
    const id = waiting.pop() as number;
    const slot = slots.get(id);
    if (!slot || slot.font) continue;
    if (!slot.users) {
      slots.delete(id);
      continue;
    }
    running++;
    const mine = round;
    const font = new FontFace(faceName(id), `url(${convertFileSrc(String(id), "face")})`);
    slot.font = font;
    font
      .load()
      .then(
        () => {
          if (mine !== round) return;
          document.fonts.add(font);
          slot.state = "ready";
        },
        () => {
          slot.state = "failed";
        },
      )
      .finally(() => {
        running--;
        trim();
        tell();
        pump();
      });
  }
}

function trim() {
  if (slots.size <= LIMIT) return;
  const spare = [...slots]
    .filter(([, s]) => !s.users && s.state !== "loading")
    .sort((a, b) => a[1].used - b[1].used);
  for (const [id, s] of spare.slice(0, slots.size - LIMIT)) {
    if (s.font) document.fonts.delete(s.font);
    slots.delete(id);
  }
}

/** Forgets everything, after files on disk changed. */
export function resetFaces() {
  for (const s of slots.values()) if (s.font) document.fonts.delete(s.font);
  const wanted = [...slots].filter(([, s]) => s.users).map(([id, s]) => [id, s.users] as const);
  slots.clear();
  round++;
  waiting = [];
  for (const [id, users] of wanted) {
    slots.set(id, { state: "loading", users, used: ++clock });
    waiting.push(id);
  }
  tell();
  pump();
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

export function useFace(id: number | null | undefined): State {
  useEffect(() => {
    if (id == null) return;
    let slot = slots.get(id);
    if (!slot) {
      slot = { state: "loading", users: 0, used: 0 };
      slots.set(id, slot);
      waiting.push(id);
    }
    slot.users++;
    slot.used = ++clock;
    // Wait a moment, so rows that fly past while scrolling are never loaded.
    const t = setTimeout(pump, 40);
    return () => {
      clearTimeout(t);
      const s = slots.get(id);
      if (!s) return;
      s.users--;
      if (!s.users && !s.font) {
        slots.delete(id);
        waiting = waiting.filter((w) => w !== id);
      }
    };
  }, [id]);
  return useSyncExternalStore(subscribe, () =>
    id == null ? "loading" : (slots.get(id)?.state ?? "loading"),
  );
}

export const loadedCount = () => slots.size;
