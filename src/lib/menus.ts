// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// The menu for one or many fonts, shared by drawers, compartments, compare and check-up.
import {
  addToProject,
  attempt,
  copy,
  ident,
  newProject,
  queries,
  removeFromProject,
  sortUnder,
  star,
  tag,
  toCompare,
  toPair,
  turnOff,
  turnOn,
} from "./actions";
import { CLASSES, plural } from "./format";
import { type ClassName, type Face, ipc, type Overview } from "./ipc";
import { get, go, type MenuItem, openMenu, show } from "./store";
import { keys, SHOW_FILE } from "./system";

export function newTag(families: string[]) {
  show({
    type: "name",
    title: families.length === 1 ? "Tag this family" : `Tag ${plural(families.length, "family", "families")}`,
    label: "Tag",
    value: "",
    action: "Add tag",
    run: (name) => tag(families, name, true),
  });
}

export async function fontMenu(x: number, y: number, ids: number[]) {
  const faces = await attempt(() => ipc.rows(ids));
  if (faces?.length) openMenu(x, y, fontItems(faces));
}

export function fontItems(faces: Face[]): MenuItem[] {
  const o = queries.getQueryData<Overview>(["overview"]);
  const ids = faces.map((f) => f.id);
  const own = faces.filter((f) => f.origin !== "windows");
  const on = own.filter((f) => f.active);
  const families = [...new Set(faces.map((f) => f.familyKey))];
  const one = faces.length === 1 ? faces[0] : undefined;
  const lead = faces[0] as Face;
  const scope = get().filter.scope;
  const project = scope.startsWith("project:") ? Number(scope.slice(8)) : null;
  const tagged = new Set<string>();
  for (const q of queries.getQueriesData<{ families: { key: string; tags: string[]; starred: boolean }[] }>({
    queryKey: ["find"],
  }))
    for (const f of q[1]?.families ?? []) if (families.includes(f.key)) for (const t of f.tags) tagged.add(t);
  const starred = queries
    .getQueriesData<{ families: { key: string; starred: boolean }[] }>({ queryKey: ["find"] })
    .some((q) => q[1]?.families.some((f) => families.includes(f.key) && f.starred));
  const count = faces.length > 1 ? ` ${plural(faces.length, "font")}` : "";
  return [
    {
      label: `Turn on${count}`,
      shortcut: "Space",
      disabled: on.length === own.length,
      run: () => void turnOn(ids),
    },
    { label: `Turn off${count}`, disabled: !on.length, run: () => void turnOff(ids) },
    { line: true },
    {
      label: "Add to project",
      items: [
        ...(o?.projects ?? []).map((p) => ({
          label: p.name,
          run: () => void addToProject(p.id, p.name, ids),
        })),
        ...(o?.projects.length ? [{ line: true }] : []),
        { label: "New project…", run: () => newProject(ids) },
      ],
    },
    ...(project
      ? [{ label: "Remove from this project", run: () => void removeFromProject(project, faces.map(ident)) }]
      : []),
    {
      label: "Tags",
      items: [
        ...(o?.tags ?? []).map(([t]) => ({
          label: t,
          checked: tagged.has(t),
          run: () => void tag(families, t, !tagged.has(t)),
        })),
        ...(o?.tags.length ? [{ line: true }] : []),
        { label: "New tag…", run: () => newTag(families) },
      ],
    },
    { label: starred ? "Remove star" : "Add star", shortcut: "S", run: () => void star(families, !starred) },
    ...(families.length === 1
      ? [
          {
            label: "List under",
            items: [
              ...(Object.keys(CLASSES) as ClassName[]).map((c) => ({
                label: CLASSES[c],
                checked: lead.class === c,
                run: () => void sortUnder(lead.familyKey, lead.class, c),
              })),
              { line: true },
              { label: "What the font says", run: () => void sortUnder(lead.familyKey, lead.class, null) },
            ],
          },
        ]
      : []),
    { line: true },
    { label: "Compare", shortcut: "C", run: () => toCompare(ids) && go("compare") },
    ...(one
      ? [
          { label: "Use as pairing heading", run: () => toPair("headingFace", one.id) },
          { label: "Use as pairing text", run: () => toPair("bodyFace", one.id) },
        ]
      : []),
    { line: true },
    { label: "Make a specimen…", shortcut: keys("Ctrl+E"), run: () => show({ type: "specimen", ids }) },
    { label: "Get CSS…", run: () => show({ type: "css", ids }) },
    ...(one
      ? [
          { label: "Copy font name", run: () => void copy(one.fullName, `“${one.fullName}”`) },
          { label: SHOW_FILE, run: () => void attempt(() => ipc.reveal(one.path)) },
        ]
      : []),
  ];
}
