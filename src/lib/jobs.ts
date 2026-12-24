// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// What the interface can do with a client job. Every change can be undone.
import { attempt, push, queries, refresh, say, undo } from "./actions";
import { fileName, plural } from "./format";
import { asError, type Candidate, ipc, type JobView, type Owned, type Switched, type Use } from "./ipc";
import { get, set, show } from "./store";

const undoButton = { label: "Undo", run: () => void undo() };

export const USES: { id: Use; name: string; hint: string }[] = [
  { id: "pdf", name: "Print or PDF", hint: "Printed work, and PDFs with the fonts inside" },
  {
    id: "office",
    name: "Editable Office file",
    hint: "A Word or PowerPoint file with the fonts stored inside",
  },
  { id: "web", name: "Website", hint: "The font loads on a web page" },
  { id: "app", name: "App or game", hint: "The font ships inside software" },
  { id: "send", name: "Font files", hint: "The files themselves go to a printer or colleague" },
];
export const nameOf = (u: Use) => USES.find((x) => x.id === u)?.name ?? u;

async function during<T>(what: string, work: () => Promise<T>) {
  set({ working: what });
  try {
    return await work();
  } finally {
    set({ working: "" });
  }
}

export const lookAgain = (id: number) =>
  attempt(async () => {
    await during("Comparing letters…", () => ipc.jobMatch(id, null));
    await refresh();
  });

/** Reads files into a job, or into a new one named after the first file. */
export async function addFiles(paths: string[], job = 0) {
  if (!paths.length || get().working) return;
  const first = fileName(paths[0] ?? "");
  let id = job;
  try {
    if (!id) id = await ipc.newJob(first.replace(/\.[^.]+$/, "") || "New job");
  } catch (e) {
    const x = asError(e);
    say(x.message, { kind: "error", hint: x.hint });
    return;
  }
  set({ bench: "jobs", job: id, ...(job ? {} : { ask: "" }) });
  await refresh();
  await attempt(async () => {
    const before = new Set((await ipc.job(id)).files.map((f) => f.path));
    const read = await during(
      `Reading ${paths.length === 1 ? first : plural(paths.length, "file")} and comparing letters…`,
      () => ipc.jobFiles(id, paths),
    );
    // Files after a stop were not read, so they are not in the job.
    const fresh = paths.slice(0, read).filter((p) => !before.has(p));
    if (job && fresh.length)
      push({
        label: `added ${plural(fresh.length, "file")}`,
        undo: () => ipc.jobDropFiles(id, fresh),
        redo: () => ipc.jobFiles(id, fresh),
      });
    await refresh();
    if (read < paths.length)
      say(`Stopped. ${plural(read, "file")} of ${paths.length} read and kept.`, {
        action: { label: "Read the rest", run: () => void addFiles(paths.slice(read), id) },
      });
  });
}

export const dropFile = (id: number, path: string) =>
  attempt(async () => {
    await ipc.jobDropFiles(id, [path]);
    push({
      label: `took out ${fileName(path)}`,
      undo: () => ipc.jobFiles(id, [path]),
      redo: () => ipc.jobDropFiles(id, [path]),
    });
    await refresh();
    say(`Took ${fileName(path)} out of the job. The file itself was not touched.`, { action: undoButton });
  });

/** Chooses a stand-in. `null` goes back to none. */
export const choose = (id: number, key: string, face: number | null, known = "") =>
  attempt(async () => {
    const [row] = !known && face ? await ipc.rows([face]) : [];
    const label = known || (row ? `${row.family} ${row.style}` : "the font");
    const was = await ipc.jobSwap(id, key, face);
    push({
      label: face ? `chose ${label}` : `removed the stand-in ${label}`,
      undo: () => ipc.jobSwap(id, key, null, was),
      redo: () => ipc.jobSwap(id, key, face),
    });
    await refresh();
    say(face ? `${label} stands in now.` : "The stand-in was removed.", { action: undoButton });
  });

export const fill = (id: number) =>
  attempt(async () => {
    const keys = await ipc.jobFill(id);
    if (!keys.length) return say("Nothing in your library comes close enough to suggest.");
    const chosen: [string, Candidate | null][] = (await ipc.job(id)).asks
      .filter((a) => keys.includes(a.key))
      .map((a) => [a.key, a.swap]);
    push({
      label: `chose ${plural(keys.length, "stand-in")}`,
      undo: async () => {
        for (const k of keys) await ipc.jobSwap(id, k, null);
      },
      redo: async () => {
        for (const [k, c] of chosen) await ipc.jobSwap(id, k, null, c);
      },
    });
    await refresh();
    say(`Chose ${plural(keys.length, "stand-in")}. Look at each before you deliver.`, { action: undoButton });
  });

function tell(r: Switched, good: string) {
  if (r.clashes.length) show({ type: "clashes", list: r.clashes });
  else if (r.refused.length) show({ type: "refused", list: r.refused });
  if (!r.refused.length) say(good, { action: undoButton });
}
export const getReady = (j: JobView) =>
  attempt(async () => {
    const r = await during("Turning fonts on…", () => ipc.jobReady(j.id));
    push({
      label: `got ${j.name} ready`,
      undo: () => ipc.jobAway(j.id),
      redo: () => ipc.jobReady(j.id),
    });
    await refresh();
    tell(
      r,
      r.changed.length
        ? `${plural(r.changed.length, "font")} turned on for ${j.name}.`
        : j.asks.some((a) => a.status === "missing")
          ? "Nothing to turn on yet. The missing fonts need a stand-in first."
          : `Every font for ${j.name} was already on.`,
    );
  });
export const putAway = (j: JobView) =>
  attempt(async () => {
    const r = await during("Turning fonts off…", () => ipc.jobAway(j.id));
    push({
      label: `put ${j.name} away`,
      undo: () => ipc.jobReady(j.id),
      redo: () => ipc.jobAway(j.id),
    });
    await refresh();
    tell(
      r,
      r.changed.length
        ? `${plural(r.changed.length, "font")} turned off. Fonts you turned on yourself stay on.`
        : `${j.name} is put away. No other font changed.`,
    );
  });

export const edit = (j: JobView, next: Partial<Pick<JobView, "name" | "client" | "uses">>) =>
  attempt(async () => {
    const to = { ...j, ...next };
    // The buttons answer at once. The saved job follows.
    queries.setQueryData(["job", j.id], to);
    await ipc.jobEdit(j.id, to.name, to.client, to.uses);
    await refresh();
  });

export const remove = (id: number, name: string) =>
  attempt(async () => {
    const old = await ipc.deleteJob(id);
    push({
      label: `deleted the job ${name}`,
      undo: () => ipc.restoreJob(old),
      redo: () => ipc.deleteJob(id),
    });
    if (get().job === id) set({ job: 0, ask: "" });
    await refresh();
    say(`Deleted the job ${name}. The client’s files were not touched.`, { action: undoButton });
  });

export async function saveOwned(family: string, name: string, next: Owned | null) {
  const was = await ipc.setLicence(family, next);
  push({
    label: `${next ? "noted" : "removed"} the licence of ${name}`,
    undo: () => ipc.setLicence(family, was),
    redo: () => ipc.setLicence(family, next),
  });
  await refresh();
  say(next ? `Noted your licence for ${name}.` : `Removed the licence note for ${name}.`, {
    action: undoButton,
  });
}
