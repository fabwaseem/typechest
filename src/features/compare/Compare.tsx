// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconLayersIntersect, IconLayoutColumns, IconLayoutRows, IconX } from "@tabler/icons-react";
import { Button, Empty, IconButton, NumberField, Sample, Segmented, Slider, Sort } from "@/components/ui";
import { turnOff, turnOn } from "@/lib/actions";
import { useRows, useSheet } from "@/lib/data";
import { cx } from "@/lib/format";
import type { Face } from "@/lib/ipc";
import { go, set, show, useStore } from "@/lib/store";
import { GroundButton } from "../cabinet/Cabinet";

const INKS = ["#1d3fa6", "#c4481c", "#1a7a4c", "#8a2a86", "#8a6a12", "#0e7490", "#b3123f", "#4b5563"];

export function Compare() {
  const { compare, compareText: text, compareSize: size, compareMode: mode, guides, ground } = useStore();
  const { data } = useRows(compare);
  const faces = compare.flatMap((id) => data?.find((f) => f.id === id) ?? []);
  if (!compare.length)
    return (
      <section className="min-w-0 flex-1 bg-front">
        <Empty
          title="Nothing to compare yet"
          text="Select fonts in the cabinet and press C. Up to eight can sit side by side here."
        >
          <Button main onClick={() => go("cabinet")}>
            Choose fonts
          </Button>
        </Empty>
      </section>
    );
  return (
    <section aria-label="Compare" className="flex min-w-0 flex-1 flex-col bg-front">
      <div className="flex shrink-0 items-center gap-2 border-rule border-b px-3.5 py-2.5">
        <input
          id="sample-text"
          className="field h-8! min-w-24 flex-1 text-15"
          aria-label="Text to compare"
          value={text}
          maxLength={400}
          onChange={(e) => set({ compareText: e.target.value })}
        />
        <Slider
          label="Size"
          className="w-32 shrink-0"
          min={12}
          max={240}
          value={size}
          onChange={(v) => set({ compareSize: v })}
        />
        <NumberField
          label="Size in pixels"
          min={8}
          max={400}
          value={size}
          onChange={(v) => set({ compareSize: v })}
        />
        <Segmented
          label="Arrangement"
          value={mode}
          onChange={(v) => set({ compareMode: v })}
          options={[
            {
              value: "columns",
              label: "",
              tip: "Side by side",
              icon: <IconLayoutColumns size={16} stroke={1.6} />,
            },
            {
              value: "rows",
              label: "",
              tip: "One above the other",
              icon: <IconLayoutRows size={16} stroke={1.6} />,
            },
            {
              value: "overlay",
              label: "",
              tip: "On top of each other",
              icon: <IconLayersIntersect size={16} stroke={1.6} />,
            },
          ]}
        />
        <Button
          aria-pressed={guides && mode !== "overlay"}
          disabled={mode === "overlay"}
          className={cx(guides && "border-blue! text-blue!")}
          onClick={() => set({ guides: !guides })}
        >
          Guides
        </Button>
        {mode !== "overlay" && <GroundButton ground={ground} />}
        <Button onClick={() => show({ type: "specimen", ids: compare, template: "waterfall" })}>
          Specimen
        </Button>
        <Button plain onClick={() => set({ compare: [] })}>
          Clear
        </Button>
      </div>
      {mode === "overlay" ? (
        <Overlay faces={faces} text={text} size={size} />
      ) : (
        <div
          className={cx(
            "min-h-0 flex-1 bg-paper",
            mode === "columns" ? "flex overflow-x-auto" : "overflow-y-auto",
          )}
        >
          {faces.map((f) => (
            <Panel
              key={f.id}
              face={f}
              text={text || f.family}
              size={size}
              guides={guides}
              columns={mode === "columns"}
            />
          ))}
        </div>
      )}
    </section>
  );
}

const drop = (id: number) => set({ compare: useStore.getState().compare.filter((x) => x !== id) });

function Head({ face, ink }: { face: Face; ink?: string }) {
  return (
    <div className="flex h-9 shrink-0 items-center gap-2 border-rule border-b bg-front pr-1.5 pl-3">
      {ink && <span className="h-3 w-3 shrink-0 rounded-[1px]" style={{ background: ink }} />}
      <button
        type="button"
        className="min-w-0 flex-1 truncate text-left hover:text-blue"
        title={face.fullName}
        onClick={() => set({ inspect: face.id, showInspector: true })}
      >
        <b>{face.family}</b> {face.style}
      </button>
      {face.origin !== "windows" && (
        <Sort
          state={face.active}
          label={`Turn ${face.active ? "off" : "on"} ${face.fullName}`}
          onChange={(on) => void (on ? turnOn([face.id]) : turnOff([face.id]))}
        />
      )}
      <IconButton label="Remove from compare" className="h-6! w-6!" onClick={() => drop(face.id)}>
        <IconX size={14} />
      </IconButton>
    </div>
  );
}

function Panel({
  face,
  text,
  size,
  guides,
  columns,
}: {
  face: Face;
  text: string;
  size: number;
  guides: boolean;
  columns: boolean;
}) {
  const { data: sheet } = useSheet(face.id);
  const k = sheet ? size / sheet.upem : 0;
  const words = face.sample && !/[^\p{ASCII}]/u.test(text) ? face.sample : text;
  const lines: [string, number][] = sheet
    ? [
        ["Capitals", sheet.capHeight ?? 0],
        ["Small letters", sheet.xHeight ?? 0],
        ["Baseline", 0],
      ]
    : [];
  // Labels that would touch move below their line.
  const tight = !!sheet && ((sheet.capHeight ?? 0) - (sheet.xHeight ?? 0)) * k < 13;
  // Where the first baseline sits in a line box centred on ascender and descender.
  const line = size * 1.3;
  const base = sheet ? 16 + line / 2 + ((sheet.ascender + sheet.descender) / 2) * k : 0;
  return (
    <article
      aria-label={face.fullName}
      className={cx("flex flex-col border-rule", columns ? "min-w-[260px] flex-1 border-r" : "border-b")}
    >
      <Head face={face} />
      <div
        className={cx(
          "relative min-h-0 py-4 pl-4",
          guides ? "pr-[84px]" : "pr-4",
          columns && "flex-1 overflow-y-auto",
        )}
      >
        {guides &&
          lines
            .filter(([l, v]) => l === "Baseline" || v)
            .map(([l, v]) => (
              <div
                key={l}
                className="pointer-events-none absolute inset-x-0 border-t border-dashed border-[var(--brass)]"
                style={{ top: base - v * k }}
              >
                <span
                  className={cx(
                    "absolute right-1.5 text-11 leading-none text-[var(--paper-faint)]",
                    l === "Baseline" || (l === "Small letters" && tight) ? "top-px" : "bottom-px",
                  )}
                >
                  {l}
                </span>
              </div>
            ))}
        <Sample id={face.id} text={words} size={size} lines />
        <div className="mt-6 space-y-3">
          {[24, 16, 12].map((s) => (
            <Sample key={s} id={face.id} text={words} size={s} lines />
          ))}
        </div>
        {sheet && (
          <p className="mt-6 text-12 text-[var(--paper-faint)]">
            {sheet.xHeight && sheet.capHeight
              ? `Small letters are ${Math.round((100 * sheet.xHeight) / sheet.capHeight)}% of the capitals. `
              : ""}
            Weight {face.weight}. {face.glyphs.toLocaleString("en-US")} glyphs.
          </p>
        )}
      </div>
    </article>
  );
}

function Overlay({ faces, text, size }: { faces: Face[]; text: string; size: number }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="grid shrink-0 grid-cols-[repeat(auto-fit,minmax(240px,1fr))]">
        {faces.map((f, i) => (
          <Head key={f.id} face={f} ink={INKS[i]} />
        ))}
      </div>
      {/* Overlapping inks only read on white, so this view is always white. */}
      <div data-ground="white" className="relative min-h-0 flex-1 overflow-auto bg-paper">
        {/* The chosen size, then three times as large, where small differences show. */}
        {[
          { at: size, top: 48 },
          { at: size * 3, top: 88 + size * 1.4 },
        ].map((r) =>
          faces.map((f, i) => (
            <Layer
              key={`${f.id}:${r.top}`}
              face={f}
              text={text || f.family}
              size={r.at}
              top={r.top}
              ink={INKS[i] ?? "#000"}
            />
          )),
        )}
      </div>
    </div>
  );
}

function Layer(p: { face: Face; text: string; size: number; top: number; ink: string }) {
  const { face, text, size, ink } = p;
  const { data: sheet } = useSheet(face.id);
  if (!sheet) return null;
  const k = size / sheet.upem;
  return (
    <Sample
      id={face.id}
      text={text}
      size={size}
      className="absolute left-8 overflow-visible!"
      style={{
        color: ink,
        opacity: 0.6,
        mixBlendMode: "multiply",
        lineHeight: 0,
        top: p.top + size - ((sheet.ascender + sheet.descender) / 2) * k,
      }}
    />
  );
}
