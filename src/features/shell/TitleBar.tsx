// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconSearch } from "@tabler/icons-react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { type Bench, go, show, useStore } from "@/lib/store";
import { keys, mac } from "@/lib/system";
import { Mark } from "./Mark";

/** The maximise button is covered by a small system window, which reports its state here. */
function useMaximize() {
  const [maximized, setMaximized] = useState(false);
  const [state, setState] = useState("idle");
  useEffect(() => {
    const w = getCurrentWindow();
    const read = () => void w.isMaximized().then(setMaximized);
    read();
    const stops = [w.onResized(read), listen<string>("maximize-button", (e) => setState(e.payload))];
    return () => {
      for (const s of stops) void s.then((f) => f());
    };
  }, []);
  return { maximized, state };
}

export const BENCHES: { id: Bench; name: string }[] = [
  { id: "cabinet", name: "Cabinet" },
  { id: "jobs", name: "Jobs" },
  { id: "compare", name: "Compare" },
  { id: "pairing", name: "Pairing" },
  { id: "checkup", name: "Check-up" },
];

const button =
  "grid h-10 w-[46px] shrink-0 place-items-center text-soft hover:bg-[var(--press)] hover:text-ink";

export function TitleBar() {
  const w = getCurrentWindow();
  const { maximized, state } = useMaximize();
  const bench = useStore((s) => s.bench);
  const comparing = useStore((s) => s.compare.length);
  return (
    <header data-tauri-drag-region className="relative z-10 flex h-10 shrink-0 items-center bg-carcass">
      <div
        data-tauri-drag-region
        className={`flex shrink-0 items-center gap-2 pr-3 ${mac ? "pl-[84px]" : "pl-3"}`}
      >
        <Mark size={18} />
        <span data-tauri-drag-region className="font-semibold">
          Typechest
        </span>
      </div>
      <nav aria-label="Benches" className="flex shrink-0">
        {BENCHES.map((b, i) => (
          <button
            key={b.id}
            type="button"
            className="bench-tab"
            aria-current={bench === b.id ? "page" : undefined}
            title={keys(`${b.name} (Ctrl+${i + 1})`)}
            onClick={() => go(b.id)}
          >
            {b.name}
            {b.id === "compare" && comparing > 0 && (
              <span className="ml-1.5 text-12 text-faint">{comparing}</span>
            )}
          </button>
        ))}
      </nav>
      <div data-tauri-drag-region className="h-full min-w-4 flex-1" />
      <button
        type="button"
        className="mr-3 flex h-7 w-[220px] min-w-0 shrink items-center gap-2 rounded-[3px] border border-strong bg-front px-2 text-soft hover:bg-hover"
        onClick={() => show({ type: "palette" })}
      >
        <IconSearch size={14} className="shrink-0" />
        <span className="flex-1 truncate text-left">Go to or do</span>
        <span className="kbd">{keys("Ctrl+K")}</span>
      </button>
      {/* macOS draws its own three buttons over the left end of this bar. */}
      {!mac && (
        <>
          <button type="button" aria-label="Minimize" className={button} onClick={() => void w.minimize()}>
            <svg width="10" height="10" aria-hidden="true">
              <path d="M0 5.5h10" stroke="currentColor" />
            </svg>
          </button>
          <button
            type="button"
            aria-label={maximized ? "Restore" : "Maximize"}
            data-state={state}
            className={`${button} data-[state=hover]:bg-[var(--press)] data-[state=pressed]:bg-rule`}
            onClick={() => void w.toggleMaximize()}
          >
            <svg width="10" height="10" fill="none" stroke="currentColor" aria-hidden="true">
              {maximized ? <path d="M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z" /> : <path d="M.5.5h9v9h-9z" />}
            </svg>
          </button>
          <button
            type="button"
            aria-label="Close"
            className={`${button} hover:bg-[#c42b1c]! hover:text-white!`}
            onClick={() => void w.close()}
          >
            <svg width="10" height="10" aria-hidden="true">
              <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" />
            </svg>
          </button>
        </>
      )}
    </header>
  );
}
