// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { Button, Modal } from "@/components/ui";
import {
  addFolder,
  attempt,
  newProject,
  redo,
  rescanAll,
  scan,
  toCompare,
  turnAllOff,
  turnOff,
  turnOn,
  undo,
} from "@/lib/actions";
import { useOverview } from "@/lib/data";
import { cx, emptyFilter, filterCount, plural } from "@/lib/format";
import { asError, ipc, type Trouble } from "@/lib/ipc";
import { type Dialog, get, go, set, show, useStore } from "@/lib/store";
import { keys, OS } from "@/lib/system";
import { flipGround } from "../cabinet/Cabinet";
import { HandoverDialog, OwnedDialog } from "../jobs/JobDialogs";
import { jobFrom, openSample } from "../jobs/Jobs";
import { Settings } from "../settings/Settings";
import { CssDialog, Specimen } from "../specimen/Specimen";
import { saveCollection } from "./Sidebar";
import { BENCHES } from "./TitleBar";

const close = () => show(null);

export function Dialogs() {
  const d = useStore((s) => s.dialog);
  if (!d) return null;
  switch (d.type) {
    case "palette":
      return <Palette />;
    case "shortcuts":
      return <Shortcuts />;
    case "settings":
      return <Settings page={d.page} />;
    case "specimen":
      return <Specimen ids={d.ids} template={d.template} />;
    case "css":
      return <CssDialog ids={d.ids} pair={d.pair} />;
    case "handover":
      return <HandoverDialog id={d.job} />;
    case "owned":
      return <OwnedDialog family={d.family} name={d.name} />;
    case "clashes":
      return <Troubles list={d.list} clash />;
    case "refused":
      return <Troubles list={d.list} />;
    case "name":
      return <Name key={d.title} d={d} />;
    case "confirm":
      return <Confirm d={d} />;
  }
}

function Name({ d }: { d: Extract<Dialog, { type: "name" }> }) {
  const [value, setValue] = useState(d.value);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const name = value.trim();
  return (
    <Modal
      title={d.title}
      width={400}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button main busy={busy} disabled={!name} type="submit" form="name-form">
            {d.action}
          </Button>
        </>
      }
    >
      <form
        id="name-form"
        className="p-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name || busy) return;
          setBusy(true);
          d.run(name).then(
            () => {
              if (get().dialog === d) close();
            },
            (x) => {
              const e = asError(x);
              setProblem([e.message, e.hint].filter(Boolean).join(" "));
              setBusy(false);
            },
          );
        }}
      >
        <label>
          <span className="text-soft">{d.label}</span>
          <input
            // biome-ignore lint/a11y/noAutofocus: the field is the whole point of this dialog
            autoFocus
            data-first
            className="field mt-1 w-full"
            value={value}
            maxLength={80}
            aria-invalid={!!problem}
            onFocus={(e) => e.target.select()}
            onChange={(e) => {
              setValue(e.target.value);
              setProblem(null);
            }}
          />
        </label>
        {problem && (
          <p role="alert" className="mt-1.5 text-red">
            {problem}
          </p>
        )}
      </form>
    </Modal>
  );
}

function Confirm({ d }: { d: Extract<Dialog, { type: "confirm" }> }) {
  const [busy, setBusy] = useState(false);
  return (
    <Modal
      title={d.title}
      width={440}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button
            main
            busy={busy}
            onClick={() => {
              setBusy(true);
              void attempt(d.run).finally(close);
            }}
          >
            {d.action}
          </Button>
        </>
      }
    >
      <p className="p-4">{d.text}</p>
    </Modal>
  );
}

function Troubles({ list, clash }: { list: Trouble[]; clash?: boolean }) {
  return (
    <Modal
      title={
        clash
          ? `${plural(list.length, "font")} would clash`
          : `${plural(list.length, "font")} could not be turned on`
      }
      width={540}
      onClose={close}
      footer={
        clash ? (
          <>
            <Button
              onClick={() => {
                close();
                void turnOn(
                  list.map((t) => t.id),
                  true,
                );
              }}
            >
              Turn on anyway
            </Button>
            <Button main onClick={close}>
              Leave off
            </Button>
          </>
        ) : (
          <Button main onClick={close}>
            Close
          </Button>
        )
      }
    >
      <div className="p-4">
        {clash && (
          <p className="pb-3">
            Another font with the same name is already in use. With both on, programs may show either one, so
            these were left off.
          </p>
        )}
        <ul>
          {list.slice(0, 100).map((t) => (
            <li key={t.id} className="border-rule border-t py-2">
              <div className="font-semibold">{t.label}</div>
              <div className="text-soft">{t.reason}</div>
            </li>
          ))}
        </ul>
        {list.length > 100 && (
          <p className="border-rule border-t pt-2 text-soft">And {list.length - 100} more.</p>
        )}
      </div>
    </Modal>
  );
}

const KEYS: [string, [string, string][]][] = [
  [
    "Anywhere",
    [
      ["Go to or do", keys("Ctrl+K")],
      ["Cabinet, Jobs, Compare, Pairing, Check-up", keys("Ctrl+1 to 5")],
      ["Undo, redo", keys("Ctrl+Z, Ctrl+Y")],
      ["Add a font folder", keys("Ctrl+O")],
      ["Settings", keys("Ctrl+,")],
      ["This list", "F1"],
    ],
  ],
  [
    "Cabinet",
    [
      ["Find a font", keys("Ctrl+F")],
      ["Type sample text", keys("Ctrl+T")],
      ["Bigger or smaller samples", keys("Ctrl+Plus, Ctrl+Minus")],
      ["Samples on black or white", keys("Ctrl+B")],
      ["Show or hide the inspector", keys("Ctrl+I")],
      ["Make a specimen", keys("Ctrl+E")],
    ],
  ],
  [
    "With a family or style selected",
    [
      ["Move", "Arrow keys"],
      ["Open or close the drawer", "Enter"],
      ["Turn on or off", "Space"],
      ["Star", "S"],
      ["Add to compare", "C"],
      ["Select several", keys("Ctrl or Shift and click")],
      ["Select all shown", keys("Ctrl+A")],
      ["Menu", "Shift+F10"],
    ],
  ],
];
function Shortcuts() {
  return (
    <Modal title="Keyboard shortcuts" width={720} onClose={close}>
      <div className="columns-2 gap-10 p-5">
        {KEYS.map(([title, rows]) => (
          <section key={title} className="mb-5 break-inside-avoid">
            <h3 className="pb-1">{title}</h3>
            {rows.map(([what, keys]) => (
              <div key={what} className="flex gap-4 border-rule border-b py-1.5">
                <span className="flex-1">{what}</span>
                <span className="shrink-0 text-soft">{keys}</span>
              </div>
            ))}
          </section>
        ))}
      </div>
    </Modal>
  );
}

interface Command {
  name: string;
  hint?: string;
  keys?: string;
  run: () => void;
}
/** What is selected in the cabinet, or the family being looked at. */
export const selection = () => {
  const s = get();
  return s.picked.length ? s.picked : s.inspect !== null ? [s.inspect] : [];
};

function useCommands(): Command[] {
  const { data: o } = useOverview();
  const bench = useStore((s) => s.bench);
  return useMemo(() => {
    const ids = selection();
    const some = ids.length === 1 ? "this font" : plural(ids.length, "selected font");
    const list: Command[] = [
      ...BENCHES.filter((b) => b.id !== bench).map((b) => ({
        name: b.name,
        hint: "Go to",
        keys: keys(`Ctrl+${BENCHES.indexOf(b) + 1}`),
        run: () => go(b.id),
      })),
      ...(ids.length
        ? [
            { name: `Turn on ${some}`, run: () => void turnOn(ids) },
            { name: `Turn off ${some}`, run: () => void turnOff(ids) },
            {
              name: `Make a specimen of ${some}`,
              keys: keys("Ctrl+E"),
              run: () => show({ type: "specimen", ids }),
            },
            { name: `Get CSS for ${some}`, run: () => show({ type: "css", ids }) },
            { name: `Compare ${some}`, run: () => toCompare(ids) && go("compare") },
            { name: `New project from ${some}`, run: () => newProject(ids) },
          ]
        : []),
      { name: "Add a font folder", keys: keys("Ctrl+O"), run: () => void addFolder() },
      { name: "New job from a client’s files", run: () => void jobFrom() },
      { name: "Open the sample job", run: () => void openSample() },
      { name: "Scan all folders again", run: () => void rescanAll(false) },
      { name: `Scan ${OS} fonts again`, run: () => void scan(null) },
      { name: "New project", run: () => newProject() },
      ...(filterCount(get().filter)
        ? [{ name: "Save filters as a smart collection", run: saveCollection }]
        : []),
      { name: "Turn all fonts off", run: () => void turnAllOff() },
      { name: "Samples on black or white", keys: keys("Ctrl+B"), run: flipGround },
      {
        name: "Show or hide the inspector",
        keys: keys("Ctrl+I"),
        run: () => set({ showInspector: !get().showInspector }),
      },
      { name: "Drawers", hint: "View", run: () => set({ view: "drawers", bench: "cabinet" }) },
      { name: "Waterfall", hint: "View", run: () => set({ view: "waterfall", bench: "cabinet" }) },
      { name: "Close all drawers", run: () => set({ open: [] }) },
      ...(["light", "dark", "system"] as const).map((t) => ({
        name: `${t === "system" ? "System" : t === "light" ? "Light" : "Dark"} theme`,
        run: () => {
          set({ theme: t });
          void attempt(() => ipc.setSetting("theme", t));
        },
      })),
      { name: "Undo", keys: keys("Ctrl+Z"), run: () => void undo() },
      { name: "Redo", keys: keys("Ctrl+Y"), run: () => void redo() },
      { name: "Settings", keys: keys("Ctrl+,"), run: () => show({ type: "settings" }) },
      { name: "Export your data", hint: "Settings", run: () => show({ type: "settings", page: "data" }) },
      { name: "Keyboard shortcuts", keys: "F1", run: () => show({ type: "shortcuts" }) },
    ];
    const at = (hint: string, name: string, scope: string) => ({
      name,
      hint,
      run: () => set({ bench: "cabinet", filter: emptyFilter(scope), cursor: null, picked: [] }),
    });
    for (const [name, scope] of [
      ["All fonts", "all"],
      ["Turned on", "active"],
      ["Starred", "starred"],
      ["Added this month", "recent"],
      [`${OS} fonts`, "windows"],
    ] as const)
      list.push(at("Show", name, scope));
    for (const p of o?.projects ?? []) list.push(at("Project", p.name, `project:${p.id}`));
    for (const [t] of o?.tags ?? []) list.push(at("Tag", t, `tag:${t}`));
    for (const c of o?.collections ?? [])
      list.push({
        name: c.name,
        hint: "Collection",
        run: () =>
          set({ bench: "cabinet", filter: { ...emptyFilter(), ...c.filter }, cursor: null, picked: [] }),
      });
    return list;
  }, [o, bench]);
}

export const matches = (text: string, words: string[]) => words.every((w) => text.includes(w));

function Palette() {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const commands = useCommands();
  const q = query.trim().toLowerCase();
  const text = useDeferredValue(q);
  const { data } = useQuery({
    queryKey: ["find", "palette", text],
    queryFn: () => ipc.find({ ...emptyFilter("any"), text }, "name"),
    enabled: text.length > 1,
    placeholderData: (old) => old,
  });
  const words = q.split(/\s+/).filter(Boolean);
  const hits: Command[] = commands.filter((c) => matches(`${c.hint ?? ""} ${c.name}`.toLowerCase(), words));
  if (q.length > 1)
    for (const f of (data?.families ?? []).slice(0, 30))
      hits.push({
        name: f.name,
        hint: "Font",
        run: () =>
          set({
            bench: "cabinet",
            filter: { ...emptyFilter(f.windows === f.faces.length ? "windows" : "all"), text: f.name },
            cursor: { family: f.key, face: null },
            inspect: f.lead,
            open: [...new Set([...get().open, f.key])],
            picked: [],
          }),
      });
  const now = Math.min(at, Math.max(0, hits.length - 1));
  useEffect(() => {
    list.current?.children[now]?.scrollIntoView({ block: "nearest" });
  }, [now]);
  const run = (c: Command | undefined) => {
    if (!c) return;
    close();
    c.run();
  };
  return (
    <Modal title="Go to or do" width={560} onClose={close}>
      <div className="p-3 pb-2">
        <input
          // biome-ignore lint/a11y/noAutofocus: typing is the only thing to do here
          autoFocus
          data-first
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          aria-activedescendant={hits.length ? `palette-${now}` : undefined}
          aria-label="Type a command, font, project or tag"
          className="field h-9! w-full text-15"
          placeholder="Type a command, font, project or tag"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
            if (d && hits.length) {
              e.preventDefault();
              setAt((now + d + hits.length) % hits.length);
            }
            if (e.key === "Enter") {
              e.preventDefault();
              run(hits[now]);
            }
          }}
        />
      </div>
      <div
        ref={list}
        id="palette-list"
        role="listbox"
        aria-label="Results"
        className="h-[380px] overflow-y-auto px-2 pb-2"
      >
        {hits.map((c, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the field above handles the keys
          <div
            // biome-ignore lint/suspicious/noArrayIndexKey: two projects may share a name, and rows hold no state
            key={`${c.hint}${c.name}${i}`}
            id={`palette-${i}`}
            role="option"
            aria-selected={i === now}
            className={cx("menu-item h-8!", i === now && "bg-wash text-blue")}
            onPointerMove={() => i !== now && setAt(i)}
            onClick={() => run(c)}
          >
            <span className="min-w-0 flex-1 truncate">{c.name}</span>
            <span className="kbd">{c.keys ?? c.hint}</span>
          </div>
        ))}
        {!hits.length && <p className="p-3 text-soft">Nothing matches “{query.trim()}”.</p>}
      </div>
    </Modal>
  );
}
