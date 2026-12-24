// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconChevronDown } from "@tabler/icons-react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useDeferredValue, useMemo, useRef, useState } from "react";
import { Choice, Pop, Sample } from "@/components/ui";
import { attempt } from "@/lib/actions";
import { useFamily, useFound } from "@/lib/data";
import { emptyFilter } from "@/lib/format";
import type { Face } from "@/lib/ipc";

/** Picks a family by its own look, then one of its styles. */
export function FacePicker({
  label,
  face,
  onPick,
}: {
  label: string;
  face: Face | undefined;
  onPick: (id: number) => void;
}) {
  const { data: styles } = useFamily(face?.familyKey);
  return (
    <div className="space-y-1.5">
      <Pop
        width={300}
        trigger={
          <button
            type="button"
            className="btn w-full justify-between!"
            aria-label={`${label}: ${face?.family ?? "choose a font"}`}
          >
            <span className="truncate">{face?.family ?? "Choose a font"}</span>
            <IconChevronDown size={13} className="text-faint" />
          </button>
        }
      >
        {(close) => (
          <Families
            choose={(id) => {
              onPick(id);
              close();
            }}
          />
        )}
      </Pop>
      {face && styles && (
        <Choice
          label={`${label} style`}
          className="w-full justify-between!"
          value={String(face.id)}
          options={styles.map((s) => ({ value: String(s.id), label: s.style }))}
          onChange={(id) => onPick(Number(id))}
        />
      )}
    </div>
  );
}

export function Families({ choose }: { choose: (id: number) => void }) {
  const [find, setFind] = useState("");
  const text = useDeferredValue(find);
  const own = useFound(
    useMemo(() => ({ ...emptyFilter("any"), text }), [text]),
    "name",
  );
  const list = own.data?.families ?? [];
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({
    count: list.length,
    getScrollElement: () => box.current,
    estimateSize: () => 44,
    overscan: 4,
  });
  const [at, setAt] = useState(0);
  const take = (i: number) => {
    const f = list[i];
    if (f) void attempt(async () => choose(f.lead));
  };
  return (
    <>
      <div className="p-2">
        <input
          // biome-ignore lint/a11y/noAutofocus: the field is what the user opened the list for
          autoFocus
          className="field w-full"
          placeholder="Find a family"
          aria-label="Find a family"
          value={find}
          onChange={(e) => {
            setFind(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
            if (d) {
              e.preventDefault();
              const next = Math.min(list.length - 1, Math.max(0, at + d));
              setAt(next);
              v.scrollToIndex(next);
            }
            if (e.key === "Enter" && find === text) take(at);
          }}
        />
      </div>
      <div ref={box} className="h-[360px] min-h-0 overflow-y-auto border-rule border-t bg-paper">
        {!list.length && <p className="p-3 text-soft">{own.data ? "No family matches." : "Loading"}</p>}
        <div className="relative" style={{ height: v.getTotalSize() }}>
          {v.getVirtualItems().map((r) => {
            const f = list[r.index];
            if (!f) return null;
            return (
              <button
                key={f.key}
                type="button"
                tabIndex={-1}
                className={`absolute inset-x-0 flex items-center gap-3 px-3 text-left hover:bg-wash ${r.index === at ? "bg-wash" : ""}`}
                style={{ height: 44, transform: `translateY(${r.start}px)` }}
                onClick={() => take(r.index)}
              >
                <Sample id={f.lead} text={f.leadSample ?? f.name} size={19} className="min-w-0 flex-1" />
                <span className="max-w-[100px] truncate text-11 text-[var(--paper-faint)]">{f.name}</span>
              </button>
            );
          })}
        </div>
      </div>
    </>
  );
}
