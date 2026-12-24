// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconAlertTriangle, IconX } from "@tabler/icons-react";
import { useFound, useOverview } from "@/lib/data";
import { n, plural } from "@/lib/format";
import { ipc } from "@/lib/ipc";
import { set, show, useStore } from "@/lib/store";

/** Progress and messages have this strip to themselves, so they never cover the work. */
export function StatusBar() {
  const scan = useStore((s) => s.scan);
  const notice = useStore((s) => s.notice);
  const { data: o } = useOverview();
  return (
    <footer className="flex h-7 shrink-0 items-center gap-3 border-rule border-t bg-carcass px-3 text-12">
      <div className="flex min-w-0 flex-1 items-center gap-2" role="status" aria-live="polite">
        {scan ? (
          <>
            <div className="h-1.5 w-40 shrink-0 bg-rule">
              <div
                className="h-full bg-blue"
                style={{ width: `${scan.total ? (100 * scan.done) / scan.total : 0}%` }}
              />
            </div>
            <span className="shrink-0">
              {scan.total
                ? `Reading ${n(scan.done)} of ${plural(scan.total, "file")}`
                : "Looking for font files"}
            </span>
            <button
              type="button"
              className="shrink-0 text-blue underline underline-offset-2"
              onClick={() => void ipc.stopScan()}
            >
              Stop
            </button>
            <span className="truncate text-faint">{scan.current}</span>
          </>
        ) : notice ? (
          <>
            {notice.kind === "error" && <IconAlertTriangle size={14} className="shrink-0 text-red" />}
            <span className="truncate" title={[notice.text, notice.hint].filter(Boolean).join(" ")}>
              {notice.text}
              {notice.hint && <span className="text-soft"> {notice.hint}</span>}
            </span>
            {notice.action && (
              <button
                type="button"
                className="shrink-0 text-blue underline underline-offset-2"
                onClick={() => {
                  notice.action?.run();
                  set({ notice: null });
                }}
              >
                {notice.action.label}
              </button>
            )}
            <button
              type="button"
              aria-label="Dismiss message"
              className="shrink-0 text-soft hover:text-ink"
              onClick={() => set({ notice: null })}
            >
              <IconX size={13} />
            </button>
          </>
        ) : (
          <Shown />
        )}
      </div>
      {o && o.active > 0 && (
        <button
          type="button"
          className="shrink-0 text-soft hover:text-ink"
          onClick={() => show({ type: "settings", page: "fonts" })}
        >
          {plural(o.active, "font")} on
        </button>
      )}
    </footer>
  );
}

/** How much of the library the cabinet shows now. */
function Shown() {
  const bench = useStore((s) => s.bench);
  const filter = useStore((s) => s.filter);
  const sort = useStore((s) => s.sort);
  const { data } = useFound(filter, sort);
  return (
    <span className="truncate text-soft">
      {bench === "cabinet" && data?.faces
        ? `${plural(data.families.length, "family", "families")}, ${plural(data.faces, "font")}`
        : "Typechest reads your fonts where they are."}
    </span>
  );
}
