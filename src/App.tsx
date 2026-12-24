// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Tooltip } from "@base-ui/react/tooltip";
import { QueryClientProvider } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { mod } from "@/lib/system";
import { Failed, Grip } from "./components/ui";
import { Cabinet, flipGround } from "./features/cabinet/Cabinet";
import { Checkup } from "./features/checkup/Checkup";
import { Compare } from "./features/compare/Compare";
import { Inspector, useInspectGuard } from "./features/inspector/Inspector";
import { Jobs, jobFrom } from "./features/jobs/Jobs";
import { Pairing } from "./features/pairing/Pairing";
import { ContextMenu } from "./features/shell/ContextMenu";
import { Dialogs, selection } from "./features/shell/Dialogs";
import { Sidebar } from "./features/shell/Sidebar";
import { StatusBar } from "./features/shell/StatusBar";
import { BENCHES, TitleBar } from "./features/shell/TitleBar";
import { Welcome } from "./features/shell/Welcome";
import { addFolder, attempt, queries, redo, rescanAll, say, scan, undo, wasStopped } from "./lib/actions";
import { errorOf, useOverview } from "./lib/data";
import { parentPath, plural } from "./lib/format";
import { type AppError, asError, ipc } from "./lib/ipc";
import { get, go, restore, set, show, useStore } from "./lib/store";

export function App() {
  return (
    <QueryClientProvider client={queries}>
      <Tooltip.Provider delay={500}>
        <Shell />
      </Tooltip.Provider>
    </QueryClientProvider>
  );
}

const DOCUMENT = /\.(docx|pptx|pdf|svg|indd|idml|ai|psd|psb)$/i;
const FONT = /\.(otf|ttf|ttc|otc|woff2?)$/i;

export async function dropped(paths: string[]) {
  const docs = paths.filter((p) => DOCUMENT.test(p));
  if (docs.length) return jobFrom(docs);
  // A dropped font file means the folder it lives in.
  const folders = new Set(paths.map((p) => (FONT.test(p) ? parentPath(p) : p)));
  for (const p of folders) await addFolder(p);
}

function useTheme() {
  const theme = useStore((s) => s.theme);
  const ready = useStore((s) => s.ready);
  const [dark, setDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const m = matchMedia("(prefers-color-scheme: dark)");
    const read = () => setDark(m.matches);
    m.addEventListener("change", read);
    return () => m.removeEventListener("change", read);
  }, []);
  const is = theme === "system" ? (dark ? "dark" : "light") : theme;
  // Set during render, so buttons that read it are right in the same pass.
  document.documentElement.dataset.theme = is;
  useEffect(() => {
    if (ready) void ipc.windowTheme(theme).catch(() => {});
  }, [theme, ready]);
}

const typing = (e: KeyboardEvent) =>
  e.target instanceof HTMLElement &&
  !!e.target.closest("input:not([type=checkbox]), textarea, [contenteditable]");

function keys(e: KeyboardEvent) {
  if (e.defaultPrevented) return;
  if (e.key === "F1") {
    e.preventDefault();
    return show({ type: "shortcuts" });
  }
  if (!mod(e) || e.altKey) return;
  const k = e.key.toLowerCase();
  // While a dialog is open only its own keys work.
  if (get().dialog) {
    if (k === "k") {
      e.preventDefault();
      show(get().dialog?.type === "palette" ? null : { type: "palette" });
    }
    return;
  }
  const focus = (id: string) => {
    if (id === "find-font") go("cabinet");
    setTimeout(() => {
      const el = document.getElementById(id) as HTMLInputElement | null;
      el?.focus();
      el?.select();
    });
  };
  const size = (d: number) => {
    const s = get();
    if (s.bench === "compare") set({ compareSize: Math.min(400, Math.max(8, s.compareSize + d)) });
    else set({ size: Math.min(300, Math.max(8, s.size + d)) });
  };
  const run: Record<string, () => unknown> = {
    k: () => show({ type: "palette" }),
    f: () => focus("find-font"),
    t: () => focus("sample-text"),
    i: () => set({ showInspector: !get().showInspector }),
    b: flipGround,
    o: () => void addFolder(),
    e: () => {
      const ids = selection();
      if (ids.length) show({ type: "specimen", ids });
      else say("Select a font first.");
    },
    ",": () => show({ type: "settings" }),
    "+": () => size(4),
    "=": () => size(4),
    "-": () => size(-4),
    ...(typing(e) ? {} : { z: () => void (e.shiftKey ? redo() : undo()), y: () => void redo() }),
  };
  BENCHES.forEach((b, i) => {
    run[String(i + 1)] = () => go(b.id);
  });
  if (run[k]) {
    e.preventDefault();
    run[k]();
  }
}

function useStart() {
  const [error, setError] = useState<AppError | null>(null);
  const began = useRef(false);
  useEffect(() => {
    if (began.current) return;
    began.current = true;
    void (async () => {
      try {
        await restore();
        await queries.prefetchQuery({ queryKey: ["overview"], queryFn: ipc.overview });
      } catch (e) {
        setError(asError(e));
      }
      setTimeout(() => void getCurrentWindow().show(), 30);
      await attempt(async () => {
        const s = await ipc.started();
        if (s.ended.length)
          say(`${plural(s.ended.length, "font")} turned off, because the file is gone.`, {
            kind: "error",
            hint: s.ended.slice(0, 3).join(", "),
          });
        await scan(null, true);
        await rescanAll();
      });
    })();
  }, []);
  return error;
}

function Shell() {
  useTheme();
  useInspectGuard();
  const failed = useStart();
  const ready = useStore((s) => s.ready);
  const bench = useStore((s) => s.bench);
  const { sidebar, inspector, showInspector, ground } = useStore();
  const [over, setOver] = useState(false);
  const { data: o, error, refetch } = useOverview();
  useEffect(() => {
    window.addEventListener("keydown", keys);
    // The browser's own menu has nothing to offer here, except in text fields.
    const menu = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLElement && e.target.closest("input, textarea, .text-select")))
        e.preventDefault();
    };
    window.addEventListener("contextmenu", menu);
    const stops = [
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        setOver(payload.type === "enter" || payload.type === "over");
        if (payload.type === "drop") void dropped(payload.paths);
      }),
      listen<number[]>("folders-changed", async ({ payload }) => {
        for (const id of payload) if (!wasStopped(id)) await scan(id, true);
      }),
    ];
    return () => {
      window.removeEventListener("keydown", keys);
      window.removeEventListener("contextmenu", menu);
      for (const s of stops) void s.then((f) => f());
    };
  }, []);
  useEffect(() => {
    document.documentElement.dataset.bench = bench;
  }, [bench]);
  const problem = failed ?? (error ? errorOf(error) : null);
  const empty = !!o && !o.all && !o.folders.some((f) => f.origin !== "windows") && bench === "cabinet";
  return (
    <div className="relative flex h-full flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1 border-rule border-t">
        {problem ? (
          <Failed error={problem} retry={() => void refetch()} />
        ) : !ready || !o ? (
          <div className="flex-1 bg-front" />
        ) : empty ? (
          <Welcome />
        ) : (
          <>
            {bench === "cabinet" && (
              <>
                <Sidebar />
                <Grip
                  label="Library width"
                  value={sidebar}
                  min={180}
                  max={360}
                  side="left"
                  onChange={(v) => set({ sidebar: v })}
                />
              </>
            )}
            <main data-ground={ground === "theme" ? undefined : ground} className="flex min-w-0 flex-1">
              <h1 className="sr-only">{BENCHES.find((b) => b.id === bench)?.name}</h1>
              {bench === "cabinet" && <Cabinet />}
              {bench === "compare" && <Compare />}
              {bench === "pairing" && <Pairing />}
              {bench === "jobs" && <Jobs />}
              {bench === "checkup" && <Checkup />}
            </main>
            {bench === "cabinet" && showInspector && (
              <>
                <Grip
                  label="Inspector width"
                  value={inspector}
                  min={300}
                  max={520}
                  side="right"
                  onChange={(v) => set({ inspector: v })}
                />
                <div data-ground={ground === "theme" ? undefined : ground} className="flex">
                  <Inspector />
                </div>
              </>
            )}
          </>
        )}
      </div>
      <StatusBar />
      {over && (
        <div className="pointer-events-none absolute inset-x-0 top-10 bottom-7 z-50 grid place-items-center border-3 border-blue bg-front/90">
          <p className="text-20 font-semibold">
            Drop a font folder to add it, or a client’s files to start a job
          </p>
        </div>
      )}
      <Dialogs />
      <ContextMenu />
    </div>
  );
}
