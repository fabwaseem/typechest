// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// What the interface can do. Each change that can be undone pushes its own undo.
import { QueryClient } from "@tanstack/react-query";
import { resetFaces } from "./fonts";
import { emptyFilter, plural } from "./format";
import type { ClassName, Face, Filter, Member, Switched } from "./ipc";
import { asError, ipc } from "./ipc";
import { type Dialog, get, type Notice, set, show } from "./store";
import { OS } from "./system";

export const queries = new QueryClient({
  defaultOptions: {
    queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false },
  },
});
export const refresh = () => queries.invalidateQueries();

let notices = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
export function say(text: string, more: Partial<Notice> = {}) {
  clearTimeout(timer);
  const notice: Notice = { id: ++notices, kind: "info", text, ...more };
  set({ notice });
  // Messages that need nothing from the user go away by themselves.
  if (notice.kind === "info")
    timer = setTimeout(() => get().notice?.id === notice.id && set({ notice: null }), 8000);
}
export function fail(e: unknown) {
  const x = asError(e);
  if (x.kind === "cancelled") return;
  say(x.message, { kind: "error", hint: x.hint });
}
/** Runs work and reports a failure in the status bar. */
export async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (e) {
    fail(e);
    return undefined;
  }
}

interface Step {
  label: string;
  undo: () => Promise<unknown>;
  redo: () => Promise<unknown>;
}
const done: Step[] = [];
const undone: Step[] = [];
let moving = false;
export function push(step: Step) {
  done.push(step);
  if (done.length > 100) done.shift();
  undone.length = 0;
}
async function step(from: Step[], to: Step[], way: "undo" | "redo") {
  const s = from.at(-1);
  if (moving) return;
  if (!s) return say(way === "undo" ? "Nothing to undo." : "Nothing to redo.");
  moving = true;
  try {
    await s[way]();
    from.pop();
    to.push(s);
    say(`${way === "undo" ? "Undone" : "Done again"}: ${s.label}`);
  } catch (e) {
    fail(e);
  } finally {
    moving = false;
    await refresh();
  }
}
export const undo = () => step(done, undone, "undo");
export const redo = () => step(undone, done, "redo");
const undoButton = { label: "Undo", run: () => void undo() };

async function busy<T>(ids: number[], work: () => Promise<T>) {
  const mark = (on: boolean) => {
    const next = new Set(get().busy);
    for (const i of ids) on ? next.add(String(i)) : next.delete(String(i));
    set({ busy: next });
  };
  mark(true);
  try {
    return await work();
  } finally {
    mark(false);
  }
}

function report(r: Switched, on: boolean) {
  const word = on ? "on" : "off";
  const later: Dialog | null = r.clashes.length
    ? { type: "clashes", list: r.clashes }
    : r.refused.length
      ? { type: "refused", list: r.refused }
      : null;
  if (later) show(later);
  if (r.changed.length) say(`${plural(r.changed.length, "font")} turned ${word}.`, { action: undoButton });
  else if (!later) say(`Nothing to turn ${word}.`);
}

export async function turnOn(ids: number[], force = false) {
  if (!ids.length) return;
  await attempt(() =>
    busy(ids, async () => {
      const r = await ipc.activate(ids, force);
      if (r.changed.length)
        push({
          label: `turned on ${plural(r.changed.length, "font")}`,
          undo: () => ipc.deactivate(r.changed),
          redo: () => ipc.activate(r.changed, true),
        });
      await refresh();
      report(r, true);
    }),
  );
}
export async function turnOff(ids: number[]) {
  if (!ids.length) return;
  await attempt(() =>
    busy(ids, async () => {
      const r = await ipc.deactivate(ids);
      if (r.changed.length)
        push({
          label: `turned off ${plural(r.changed.length, "font")}`,
          undo: () => ipc.activate(r.changed, true),
          redo: () => ipc.deactivate(r.changed),
        });
      await refresh();
      report(r, false);
    }),
  );
}
export async function turnAllOff() {
  await attempt(async () => {
    const ids = (await ipc.find(emptyFilter("active"), "name")).families.flatMap((f) => f.faces);
    const left = await ipc.deactivateAll();
    if (ids.length)
      push({
        label: `turned off ${plural(ids.length, "font")}`,
        undo: () => ipc.activate(ids, true),
        redo: () => ipc.deactivateAll(),
      });
    await refresh();
    if (left)
      say(`${plural(left, "font")} could not be turned off.`, {
        kind: "error",
        hint: "Close programs that use them, then try again.",
      });
    else
      say(
        ids.length ? "All fonts turned off." : "No fonts were on.",
        ids.length ? { action: undoButton } : {},
      );
  });
}

export async function star(families: string[], on: boolean) {
  await attempt(async () => {
    await ipc.star(families, on);
    push({
      label: on ? "added a star" : "removed a star",
      undo: () => ipc.star(families, !on),
      redo: () => ipc.star(families, on),
    });
    await refresh();
  });
}
export async function tag(families: string[], name: string, on: boolean) {
  await attempt(async () => {
    await ipc.tag(families, name, on);
    push({
      label: `${on ? "tagged" : "removed the tag"} “${name}”`,
      undo: () => ipc.tag(families, name, !on),
      redo: () => ipc.tag(families, name, on),
    });
    await refresh();
    say(on ? `Tagged “${name}”.` : `Removed the tag “${name}”.`, { action: undoButton });
  });
}
export async function deleteTag(name: string) {
  await attempt(async () => {
    const had = await ipc.renameTag(name, null);
    push({
      label: `deleted the tag “${name}”`,
      undo: () => ipc.tag(had, name, true),
      redo: () => ipc.renameTag(name, null),
    });
    leave(`tag:${name}`);
    await refresh();
    say(`Deleted the tag “${name}”.`, { action: undoButton });
  });
}
export async function sortUnder(family: string, before: ClassName | null, cls: ClassName | null) {
  await attempt(async () => {
    await ipc.setClass(family, cls);
    push({
      label: "changed the style",
      undo: () => ipc.setClass(family, before),
      redo: () => ipc.setClass(family, cls),
    });
    await refresh();
  });
}

/** Back to all fonts when the place being shown is removed. */
function leave(scope: string) {
  if (get().filter.scope === scope) set({ filter: emptyFilter() });
}

export async function addToProject(project: number, name: string, ids: number[]) {
  await attempt(async () => {
    const added = await ipc.projectAdd(project, ids);
    await refresh();
    if (!added.length) return say(`Already in ${name}.`);
    push({
      label: `added ${plural(added.length, "font")} to ${name}`,
      undo: () =>
        ipc.projectRemove(
          project,
          added.map((m) => m.ident),
        ),
      redo: () => ipc.projectAdd(project, [], added),
    });
    say(`Added ${plural(added.length, "font")} to ${name}.`, { action: undoButton });
  });
}
export function newProject(ids: number[] = [], value = "") {
  show({
    type: "name",
    title: "New project",
    label: "Project name",
    value,
    action: "Create project",
    run: async (name) => {
      const id = await ipc.saveProject(null, name);
      if (ids.length) await ipc.projectAdd(id, ids);
      await refresh();
      set({ filter: emptyFilter(`project:${id}`), bench: "cabinet" });
      say(
        ids.length
          ? `Created ${name} with ${plural(ids.length, "font")}.`
          : `Created ${name}. Right-click any font to add it.`,
      );
    },
  });
}
export async function removeFromProject(project: number, idents: string[]) {
  await attempt(async () => {
    const gone: Member[] = await ipc.projectRemove(project, idents);
    push({
      label: `removed ${plural(gone.length, "font")} from the project`,
      undo: () => ipc.projectAdd(project, [], gone),
      redo: () => ipc.projectRemove(project, idents),
    });
    await refresh();
    say(`Removed ${plural(gone.length, "font")} from the project.`, { action: undoButton });
  });
}
export async function deleteProject(id: number) {
  await attempt(async () => {
    const p = await ipc.deleteProject(id);
    push({
      label: `deleted ${p.name}`,
      undo: () => ipc.restoreProject(p),
      redo: () => ipc.deleteProject(id),
    });
    leave(`project:${id}`);
    await refresh();
    say(`Deleted ${p.name}. Its fonts are still in the library.`, { action: undoButton });
  });
}
export async function deleteCollection(id: number, name: string, filter: Filter) {
  await attempt(async () => {
    await ipc.deleteCollection(id);
    push({
      label: `deleted ${name}`,
      undo: () => ipc.saveCollection(id, name, filter),
      redo: () => ipc.deleteCollection(id),
    });
    await refresh();
    say(`Deleted ${name}.`, { action: undoButton });
  });
}
export async function setAside(files: number[]) {
  await attempt(async () => {
    const r = await ipc.setAside(files);
    if (!r) return;
    if (r.ids.length)
      push({
        label: `moved ${plural(r.ids.length, "copy", "copies")}`,
        undo: async () => {
          const failed = await ipc.moveBack(r.ids);
          await rescanAll();
          if (failed[0]) throw { kind: "io", message: failed[0] };
        },
        redo: async () => {
          throw { kind: "input", message: "Choose the copies again to move them." };
        },
      });
    await refresh();
    if (r.failed.length)
      say(r.failed[0] ?? "", {
        kind: "error",
        hint: r.failed.length > 1 ? `And ${r.failed.length - 1} more.` : undefined,
      });
    else say(`Moved ${plural(r.ids.length, "copy", "copies")}.`, { action: undoButton });
  });
}

// Scans run one after another.
let line: Promise<unknown> = Promise.resolve();
/** Folders whose scan was stopped by hand. Small changes in them must not start it again. */
const stopped = new Set<number | null>();
export const wasStopped = (folder: number) => stopped.has(folder);

export function scan(folder: number | null, quiet = false) {
  const run = async () => {
    let last = 0;
    try {
      const s = await ipc.scan(folder, (p) => {
        if (!quiet || p.total > 50) set({ scan: p });
        const now = Date.now();
        // Fonts show up while the scan is still running.
        if (p.done && now - last > 2000) {
          last = now;
          void refresh();
        }
      });
      if (s.read) resetFaces();
      if (s.read || s.removed || !quiet) await refresh();
      if (s.stopped) stopped.add(folder);
      else stopped.delete(folder);
      if (s.stopped)
        say(`Stopped. ${plural(s.read, "file")} read and kept.`, {
          action: { label: "Read the rest", run: () => void scan(folder) },
        });
      else if (!quiet) {
        const parts = [
          s.read ? `Read ${plural(s.fonts, "font")} from ${plural(s.read, "file")}` : "Nothing new to read",
        ];
        if (s.removed) parts.push(`${plural(s.removed, "file")} gone`);
        if (s.damaged) parts.push(`${plural(s.damaged, "file")} damaged`);
        say(
          `${parts.join(", ")}.`,
          s.damaged ? { action: { label: "Open check-up", run: () => set({ bench: "checkup" }) } } : {},
        );
      }
      if (s.skipped && !quiet)
        say(`${OS} would not open ${plural(s.skipped, "folder")} inside.`, {
          kind: "error",
          hint: "Fonts in there are not listed.",
        });
      return s;
    } catch (e) {
      if (!quiet) fail(e);
      return undefined;
    } finally {
      set({ scan: null });
    }
  };
  const next = line.then(run);
  line = next;
  return next;
}
export async function rescanAll(quiet = true) {
  const o = await ipc.overview();
  for (const f of o.folders) if (f.online) await scan(f.id, quiet);
}
export async function addFolder(path?: string) {
  await attempt(async () => {
    const p = path ?? (await ipc.pickFolder());
    if (!p) return;
    const id = await ipc.addFolder(p);
    set({ bench: "cabinet", filter: emptyFilter() });
    await refresh();
    await scan(id);
  });
}
export async function addSample() {
  await attempt(async () => {
    const id = await ipc.addSample();
    await refresh();
    await scan(id, true);
    const found = await ipc.find(emptyFilter(), "name");
    // Start with one drawer open, so the idea is clear at once.
    const first = found.families.find((f) => f.name === "Cormorant Garamond") ?? found.families[0];
    if (first)
      set({
        open: [first.key],
        cursor: { family: first.key, face: null },
        inspect: first.lead,
        filter: emptyFilter(),
      });
    say("These are sample fonts with open licences. Remove them any time under Folders.");
  });
}

export function toCompare(ids: number[]) {
  const all = [...new Set([...get().compare, ...ids])];
  if (all.length > 8) say("Compare holds eight fonts. Remove one to add another.");
  set({ compare: all.slice(0, 8) });
  return all.length <= 8;
}
export function toPair(role: "headingFace" | "bodyFace", id: number) {
  set({
    pair: { ...get().pair, [role]: id, [role === "headingFace" ? "headingWeight" : "bodyWeight"]: null },
    bench: "pairing",
  });
}
export async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    say(`Copied ${what}.`);
  } catch {
    say(`${OS} would not copy that.`, {
      kind: "error",
      hint: "Another program may be using the clipboard. Try again.",
    });
  }
}
export const cssAxes = (axes: [string, number][]) =>
  axes.map(([t, v]) => `"${t}" ${v}`).join(", ") || "normal";
export const ident = (f: Face) => (f.psName || f.fullName).toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
