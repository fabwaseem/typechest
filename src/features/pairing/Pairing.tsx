// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconArrowsUpDown, IconDots, IconWand } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button, IconButton, NumberField, Slider } from "@/components/ui";
import { attempt, cssAxes, push, queries, refresh, say } from "@/lib/actions";
import { useRows } from "@/lib/data";
import { faceName, useFace } from "@/lib/fonts";
import { cx, emptyFilter } from "@/lib/format";
import { type Face, ipc } from "@/lib/ipc";
import { axesOf, candidates, contrast, pairCss, weightOf } from "@/lib/pair";
import { firstPair, get, openMenu, type PairState, set, show, useStore } from "@/lib/store";
import { keys } from "@/lib/system";
import { FacePicker } from "./FacePicker";

const change = (p: Partial<PairState>) => set({ pair: { ...get().pair, ...p } });
const INKS: [string, string, string][] = [
  ["Black on white", "#16181d", "#ffffff"],
  ["Blue on white", "#1d3fa6", "#ffffff"],
  ["White on black", "#f5f5f5", "#101112"],
  ["White on blue", "#ffffff", "#1d3fa6"],
  ["Dark red on pale grey", "#7a1f16", "#eeefef"],
  ["Black on yellow", "#16181d", "#f3c93c"],
];

export function Pairing() {
  const pair = useStore((s) => s.pair);
  const ids = [pair.headingFace, pair.bodyFace].flatMap((i) => (i === null ? [] : [i]));
  const { data } = useRows(ids);
  const heading = data?.find((f) => f.id === pair.headingFace);
  const body = data?.find((f) => f.id === pair.bodyFace);
  useFirstPair(pair, ids.length === 0 || (!!data && data.length < ids.length));
  return (
    <section aria-label="Pairing" className="flex min-w-0 flex-1 bg-front">
      <div className="flex w-[272px] shrink-0 flex-col border-rule border-r">
        <div className="min-h-0 flex-1 overflow-y-auto">
          <Role title="Heading" face={heading} part="heading" pair={pair} />
          <div className="flex items-center gap-1.5 px-4 pb-3">
            <Button
              className="flex-1"
              onClick={() =>
                change({
                  headingFace: pair.bodyFace,
                  bodyFace: pair.headingFace,
                  headingWeight: pair.bodyWeight,
                  bodyWeight: pair.headingWeight,
                })
              }
            >
              <IconArrowsUpDown size={14} />
              Swap
            </Button>
            <Suggest heading={heading} body={body} />
          </div>
          <div className="border-rule border-t" />
          <Role title="Text" face={body} part="body" pair={pair} />
          <Colours pair={pair} />
          <Saved />
        </div>
        <div className="flex gap-2 border-rule border-t px-4 py-3">
          <Button
            main
            className="flex-1"
            disabled={!heading || !body}
            onClick={() =>
              heading && body && show({ type: "specimen", ids: [heading.id, body.id], template: "pairing" })
            }
          >
            Export PDF or PNG
          </Button>
          <Button
            disabled={!heading || !body}
            onClick={() =>
              heading &&
              body &&
              show({ type: "css", ids: [heading.id, body.id], pair: pairCss(pair, heading, body) })
            }
          >
            CSS
          </Button>
        </div>
      </div>
      <div className="min-w-0 flex-1 overflow-auto" style={{ background: pair.ground, color: pair.ink }}>
        <div className="mx-auto max-w-[820px] px-12 py-14 max-[1100px]:px-8">
          <Words
            label="Heading"
            face={heading}
            weight={pair.headingWeight}
            size={pair.headingSize}
            leading={pair.headingLeading}
            value={pair.heading}
            onChange={(v) => change({ heading: v })}
          />
          <Words
            label="Introduction"
            face={body}
            weight={pair.bodyWeight}
            size={Math.round(pair.bodySize * 1.35)}
            leading={1.4}
            value={pair.deck}
            onChange={(v) => change({ deck: v })}
            className="mt-5 max-w-[640px]"
          />
          <Words
            label="Text"
            face={body}
            weight={pair.bodyWeight}
            size={pair.bodySize}
            leading={pair.bodyLeading}
            value={pair.body}
            onChange={(v) => change({ body: v })}
            className="mt-8 max-w-[640px]"
          />
        </div>
      </div>
    </section>
  );
}

/** Fills an empty board with two of the user's own fonts, or replaces ones that left the library. */
function useFirstPair(pair: PairState, needed: boolean) {
  const busy = useRef(false);
  useEffect(() => {
    if (!needed || busy.current) return;
    busy.current = true;
    void attempt(async () => {
      const all = (await ipc.find(emptyFilter("any"), "name")).families;
      const have = new Set(
        (await ipc.rows([pair.headingFace, pair.bodyFace].flatMap((i) => (i === null ? [] : [i])))).map(
          (f) => f.id,
        ),
      );
      const own = all.filter((f) => !f.damaged && !f.leadSample);
      const heads = own.filter((f) => f.class === "display" || f.class === "serif");
      const first = heads.find((f) => !f.windows) ?? heads[0] ?? own[0];
      const mate = candidates(first, own)[0] ?? own[1] ?? first;
      change({
        headingFace:
          pair.headingFace !== null && have.has(pair.headingFace) ? pair.headingFace : (first?.lead ?? null),
        bodyFace: pair.bodyFace !== null && have.has(pair.bodyFace) ? pair.bodyFace : (mate?.lead ?? null),
      });
    }).finally(() => {
      busy.current = false;
    });
  }, [needed, pair.headingFace, pair.bodyFace]);
}

function Words({
  label,
  face,
  weight,
  size,
  leading,
  value,
  onChange,
  className,
}: {
  label: string;
  face: Face | undefined;
  weight: number | null;
  size: number;
  leading: number;
  value: string;
  onChange: (v: string) => void;
  className?: string;
}) {
  const state = useFace(face?.id);
  return (
    <textarea
      aria-label={`${label}, editable`}
      placeholder={label}
      spellCheck={false}
      rows={1}
      maxLength={6000}
      className={cx(
        "block w-full resize-none overflow-hidden rounded-[2px] outline-offset-8 select-text [field-sizing:content] placeholder:opacity-50",
        className,
      )}
      style={{
        fontFamily: face ? `"${faceName(face.id)}", "Missing"` : undefined,
        fontVariationSettings: face ? cssAxes(axesOf(face, weight)) : undefined,
        fontWeight: 400,
        fontSynthesis: "none",
        fontOpticalSizing: "none",
        fontSize: size,
        lineHeight: leading,
        // Tight lines would cut off descenders at the edge of the field.
        paddingBottom: "0.2em",
        marginBottom: "-0.2em",
        visibility: state === "ready" ? undefined : "hidden",
      }}
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

function Role({
  title,
  face,
  part,
  pair,
}: {
  title: string;
  face: Face | undefined;
  part: "heading" | "body";
  pair: PairState;
}) {
  const size = part === "heading" ? pair.headingSize : pair.bodySize;
  const leading = part === "heading" ? pair.headingLeading : pair.bodyLeading;
  const own = part === "heading" ? pair.headingWeight : pair.bodyWeight;
  const axis = face?.axes.find((a) => a.tag === "wght");
  const [lo, hi] = part === "heading" ? [16, 160] : [9, 40];
  const put = (k: "Size" | "Leading" | "Weight", v: number) => change({ [`${part}${k}`]: v });
  return (
    <div className="px-4 py-3">
      <h2 className="pb-1.5">{title}</h2>
      <FacePicker
        label={title}
        face={face}
        onPick={(id) =>
          change(
            part === "heading"
              ? { headingFace: id, headingWeight: null }
              : { bodyFace: id, bodyWeight: null },
          )
        }
      />
      <div className="pt-2">
        <Setting name="Size">
          <Slider
            label={`${title} size`}
            className="flex-1"
            min={lo}
            max={hi}
            value={size}
            onChange={(v) => put("Size", v)}
          />
          <NumberField
            label={`${title} size in pixels`}
            min={6}
            max={300}
            value={size}
            onChange={(v) => put("Size", v)}
          />
        </Setting>
        <Setting name="Line">
          <Slider
            label={`${title} line height`}
            className="flex-1"
            min={0.8}
            max={2.2}
            step={0.05}
            value={leading}
            onChange={(v) => put("Leading", v)}
          />
          <NumberField
            label={`${title} line height value`}
            min={0.6}
            max={3}
            step={0.05}
            value={leading}
            onChange={(v) => put("Leading", v)}
          />
        </Setting>
        {axis && face && (
          <Setting name="Weight">
            <Slider
              label={`${title} weight`}
              className="flex-1"
              min={axis.min}
              max={axis.max}
              value={weightOf(face, own)}
              onChange={(v) => put("Weight", v)}
            />
            <NumberField
              label={`${title} weight value`}
              min={axis.min}
              max={axis.max}
              value={weightOf(face, own)}
              onChange={(v) => put("Weight", v)}
            />
          </Setting>
        )}
      </div>
    </div>
  );
}
function Setting({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="flex h-8 items-center gap-2.5">
      <span className="w-11 shrink-0 text-soft">{name}</span>
      {children}
    </div>
  );
}

/** Walks through families that contrast with the heading, closest in small-letter height first. */
function Suggest({ heading, body }: { heading: Face | undefined; body: Face | undefined }) {
  const [busy, setBusy] = useState(false);
  const run = () =>
    attempt(async () => {
      if (!heading) return;
      setBusy(true);
      const all = (await ipc.find(emptyFilter("any"), "name")).families;
      const list = candidates(
        all.find((f) => f.key === heading.familyKey),
        all,
      ).slice(0, 16);
      const ratio = async (id: number) => {
        const s = await queries.fetchQuery({ queryKey: ["sheet", id], queryFn: () => ipc.sheet(id) });
        return s.xHeight ? s.xHeight / s.upem : 0.5;
      };
      const want = await ratio(heading.id);
      const ranked = (
        await Promise.all(list.map(async (f) => ({ f, off: Math.abs((await ratio(f.lead)) - want) })))
      ).sort((a, b) => a.off - b.off);
      const now = ranked.findIndex((r) => r.f.key === body?.familyKey);
      const next = ranked[(now + 1) % Math.max(1, ranked.length)];
      if (!next)
        return say("The library has no family to contrast with this heading.", {
          hint: "Add more fonts, or pick one yourself.",
        });
      const before = get().pair;
      change({ bodyFace: next.f.lead, bodyWeight: null });
      const off = Math.round((next.off / want) * 100);
      say(
        `${next.f.name}: a contrasting style whose small letters are ${off < 3 ? "almost the same height" : `${off}% different in height`}.`,
        {
          action: {
            label: "Undo",
            run: () => change({ bodyFace: before.bodyFace, bodyWeight: before.bodyWeight }),
          },
        },
      );
    }).finally(() => setBusy(false));
  return (
    <Button
      className="flex-1"
      busy={busy}
      disabled={!heading}
      title="Try the next text face that suits this heading"
      onClick={() => void run()}
    >
      <IconWand size={14} />
      Suggest text
    </Button>
  );
}

function Colours({ pair }: { pair: PairState }) {
  const ratio = contrast(pair.ink, pair.ground);
  return (
    <div className="border-rule border-t px-4 py-3">
      <h2 className="pb-2">Colours</h2>
      <div className="flex gap-1.5">
        {INKS.map(([name, ink, ground]) => (
          <button
            key={name}
            type="button"
            aria-label={name}
            aria-pressed={pair.ink === ink && pair.ground === ground}
            title={name}
            className="h-7 flex-1 rounded-[3px] border border-strong text-12 font-semibold aria-pressed:outline-2 aria-pressed:outline-blue aria-pressed:outline-offset-1"
            style={{ background: ground, color: ink }}
            onClick={() => change({ ink, ground })}
          >
            Aa
          </button>
        ))}
      </div>
      <div className="flex items-center gap-4 pt-2.5">
        {(["ink", "ground"] as const).map((k) => (
          <label key={k} className="flex items-center gap-2">
            <input
              type="color"
              className="h-6 w-8 border border-strong bg-sheet p-0.5"
              value={pair[k]}
              onChange={(e) => change({ [k]: e.target.value })}
            />
            {k === "ink" ? "Letters" : "Page"}
          </label>
        ))}
      </div>
      <p className={cx("pt-2 text-12", ratio < 4.5 ? "text-red" : "text-soft")}>
        Contrast {ratio.toFixed(1)} to 1.{" "}
        {ratio >= 7
          ? "Comfortable for long text."
          : ratio >= 4.5
            ? "Enough for text."
            : ratio >= 3
              ? "Enough for large headings only."
              : "Too low to read easily."}
      </p>
    </div>
  );
}

const usePairings = () => useQuery({ queryKey: ["pairings"], queryFn: ipc.pairings });

function Saved() {
  const { data } = usePairings();
  const save = () => {
    const { pair } = get();
    show({
      type: "name",
      title: "Save this pairing",
      label: "Name",
      value: "",
      action: "Save pairing",
      run: async (name) => {
        await ipc.savePairing(null, name, pair);
        await refresh();
        say(`Saved ${name}.`);
      },
    });
  };
  const remove = (p: { id: number; name: string; data: unknown }) =>
    attempt(async () => {
      await ipc.deletePairing(p.id);
      let id = p.id;
      const undo = async () => {
        id = await ipc.savePairing(null, p.name, p.data);
      };
      push({ label: `deleted ${p.name}`, undo, redo: () => ipc.deletePairing(id) });
      await refresh();
      say(keys(`Deleted ${p.name}. Press Ctrl+Z to bring it back.`));
    });
  return (
    <div className="border-rule border-t px-4 py-3">
      <div className="flex items-center pb-1">
        <h2 className="flex-1">Saved pairings</h2>
        <Button className="h-6! px-2! text-12" onClick={save}>
          Save
        </Button>
      </div>
      {data?.map((p) => (
        <div key={p.id} className="-mx-2 flex items-center">
          <button
            type="button"
            className="side-row min-w-0 flex-1"
            onClick={() => change({ ...firstPair, ...(p.data as Partial<PairState>) })}
          >
            <span className="truncate">{p.name}</span>
          </button>
          <IconButton
            label={`More for ${p.name}`}
            className="h-6! w-6!"
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              openMenu(r.left, r.bottom, [
                {
                  label: "Replace with this board",
                  run: () =>
                    void attempt(async () => {
                      await ipc.savePairing(p.id, p.name, get().pair);
                      await refresh();
                      say(`Updated ${p.name}.`);
                    }),
                },
                { label: "Delete", danger: true, run: () => void remove(p) },
              ]);
            }}
          >
            <IconDots size={14} />
          </IconButton>
        </div>
      ))}
      {data?.length === 0 && <p className="text-12 text-faint">Save a board to come back to it later.</p>}
    </div>
  );
}
