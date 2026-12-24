// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconExternalLink } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  Fragment,
  type ReactNode,
  useDeferredValue,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Button, Choice, Empty, Failed, Sample, Slider, Sort, Waiting } from "@/components/ui";
import { attempt, copy, cssAxes, toCompare, toPair, turnOff, turnOn } from "@/lib/actions";
import { errorOf, useFound, useLanguages, useRows, useSheet } from "@/lib/data";
import {
  CLASSES,
  cx,
  DEFAULT_ON,
  EMBEDDING,
  FORMATS,
  featureName,
  LICENCES,
  n,
  ORIGINS,
  plural,
  shortVersion,
} from "@/lib/format";
import { type Face, type Glyph, ipc, type Sheet } from "@/lib/ipc";
import { fontMenu } from "@/lib/menus";
import { DEFAULT_TEXT, set, show, useStore } from "@/lib/store";
import { OS, SHOW_FILE } from "@/lib/system";
import { sampleText } from "../cabinet/Cabinet";

type Tab = "about" | "glyphs" | "features" | "axes" | "metrics" | "licence";
const TABS: { id: Tab; name: string }[] = [
  { id: "about", name: "About" },
  { id: "glyphs", name: "Glyphs" },
  { id: "features", name: "Features" },
  { id: "axes", name: "Axes" },
  { id: "metrics", name: "Metrics" },
  { id: "licence", name: "Licence" },
];

export function Inspector() {
  const id = useStore((s) => s.inspect);
  const width = useStore((s) => s.inspector);
  const filter = useStore((s) => s.filter);
  const sort = useStore((s) => s.sort);
  // An empty project or search has nothing to inspect.
  const { data: found } = useFound(filter, sort);
  const bare = found?.faces === 0;
  const { data } = useRows(id === null || bare ? [] : [id]);
  const face = bare ? undefined : data?.find((f) => f.id === id);
  return (
    <aside
      aria-label="Inspector"
      style={{ width, maxWidth: "max(300px, 30vw)" }}
      className="flex shrink-0 flex-col bg-front"
    >
      {face ? (
        <Body key={face.id} face={face} />
      ) : (
        <Empty
          title="Nothing selected"
          text="Select a font to see its glyphs, features, metrics and licence."
        />
      )}
    </aside>
  );
}

function Body({ face }: { face: Face }) {
  const { data: sheet, error, refetch } = useSheet(face.id);
  const [tab, setTab] = useState<Tab>(() => (lastTab === "axes" && !face.axes.length ? "about" : lastTab));
  const [axes, setAxes] = useState<Record<string, number>>({});
  const [features, setFeatures] = useState<Record<string, number>>({});
  const text = useStore((s) => s.text);
  const list = useMemo<[string, number][]>(
    () => face.axes.map((a) => [a.tag, axes[a.tag] ?? a.default]),
    [face.axes, axes],
  );
  const settings =
    Object.entries(features)
      .map(([t, v]) => `"${t}" ${v}`)
      .join(", ") || undefined;
  const style = {
    fontVariationSettings: face.axes.length ? cssAxes(list) : undefined,
    fontFeatureSettings: settings,
  };
  const damaged = face.problems.some((p) => p.severity === "damaged");
  const tabs = TABS.filter((t) => t.id !== "axes" || face.axes.length);
  return (
    <>
      <div className="border-rule border-b px-4 pt-3 pb-2">
        <div className="flex items-start gap-2">
          <div className="min-w-0 flex-1">
            <h2 className="text-select truncate text-15" title={face.family}>
              {face.family}
            </h2>
            <p className="truncate text-soft">{face.style}</p>
          </div>
          {face.origin === "windows" ? (
            <span className="pt-0.5 text-12 text-soft">In {OS}</span>
          ) : (
            <span className="flex items-center gap-2 pt-1 text-12 text-soft">
              {face.active ? "On" : "Off"}
              <Sort
                state={face.active}
                disabled={damaged}
                label={
                  damaged ? "Damaged fonts stay off" : `Turn ${face.active ? "off" : "on"} ${face.fullName}`
                }
                onChange={(on) => void (on ? turnOn([face.id]) : turnOff([face.id]))}
              />
            </span>
          )}
        </div>
        <div className="-mx-4 mt-2 flex h-[92px] items-center overflow-hidden border-rule border-y bg-paper px-4">
          <Sample
            id={face.id}
            text={sampleText(text || DEFAULT_TEXT, face.sample, face.family)}
            size={38}
            fit={16}
            className="min-w-0 flex-1"
            style={style}
          />
        </div>
        <div className="mt-2 flex gap-1.5">
          <Button className="h-6! px-2! text-12" onClick={() => toCompare([face.id])}>
            Compare
          </Button>
          <Button className="h-6! px-2! text-12" onClick={() => toPair("headingFace", face.id)}>
            Pair
          </Button>
          <Button className="h-6! px-2! text-12" onClick={() => show({ type: "specimen", ids: [face.id] })}>
            Specimen
          </Button>
          <Button
            className="h-6! px-2! text-12"
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              void fontMenu(r.left, r.bottom + 4, [face.id]);
            }}
          >
            More
          </Button>
        </div>
      </div>
      <div role="tablist" aria-label="Font details" className="flex shrink-0 border-rule border-b px-2">
        {tabs.map((t, i) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={tab === t.id}
            tabIndex={tab === t.id ? 0 : -1}
            className={cx(
              "h-8 flex-auto px-1 text-12",
              tab === t.id ? "font-semibold shadow-[inset_0_-2px_0_var(--blue)]" : "text-soft hover:text-ink",
            )}
            onClick={() => {
              lastTab = t.id;
              setTab(t.id);
            }}
            onKeyDown={(e) => {
              const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
              const next = d && tabs[(i + d + tabs.length) % tabs.length];
              if (next) {
                lastTab = next.id;
                setTab(next.id);
                (
                  e.currentTarget.parentElement?.children[tabs.indexOf(next)] as HTMLElement | undefined
                )?.focus();
              }
            }}
          >
            {t.name}
          </button>
        ))}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto" role="tabpanel">
        {error ? (
          <Failed error={errorOf(error)} retry={() => void refetch()} />
        ) : !sheet ? (
          <Waiting text="Reading the font" />
        ) : tab === "about" ? (
          <About face={face} sheet={sheet} />
        ) : tab === "glyphs" ? (
          <Glyphs face={face} sheet={sheet} axes={list} />
        ) : tab === "features" ? (
          <Features face={face} on={features} set={setFeatures} />
        ) : tab === "axes" ? (
          <Axes face={face} sheet={sheet} values={axes} set={setAxes} />
        ) : tab === "metrics" ? (
          <Metrics face={face} sheet={sheet} style={style} />
        ) : (
          <Licence face={face} sheet={sheet} />
        )}
      </div>
    </>
  );
}
let lastTab: Tab = "about";

function Facts({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <dl className="px-4 py-2">
      {rows
        .filter(([, v]) => v !== "" && v !== null && v !== undefined)
        .map(([k, v]) => (
          <div key={k} className="flex gap-3 py-1">
            <dt className="w-24 shrink-0 text-soft">{k}</dt>
            <dd className="text-select min-w-0 flex-1 break-words">{v}</dd>
          </div>
        ))}
    </dl>
  );
}

/** Breaks long paths after a folder, not inside a name. */
function Path({ path }: { path: string }) {
  const mark = path.includes("\\") ? "\\" : "/";
  return path.split(mark).map((p, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one path never move
    <Fragment key={i}>
      {i > 0 && mark}
      {i > 0 && <wbr />}
      {p}
    </Fragment>
  ));
}
function weightText(f: Face) {
  const a = f.axes.find((x) => x.tag === "wght");
  return a ? `weights ${a.min} to ${a.max}` : `weight ${f.weight}`;
}

function Link({ url }: { url: string }) {
  if (!url) return null;
  const full = /^https?:\/\//.test(url) ? url : `https://${url}`;
  return (
    <button
      type="button"
      className="inline-flex max-w-full items-center gap-1 text-blue underline underline-offset-2"
      onClick={() => void attempt(() => ipc.openLink(full))}
    >
      <span className="truncate">{url.replace(/^https?:\/\//, "")}</span>
      <IconExternalLink size={12} className="shrink-0" />
    </button>
  );
}

function About({ face, sheet }: { face: Face; sheet: Sheet }) {
  const names = useLanguages().data ?? [];
  const bits = BigInt(`0x${sheet.meta.langs || "0"}`);
  const langs = names.filter((_, i) => (bits >> BigInt(i)) & 1n);
  return (
    <>
      {face.problems.length > 0 && (
        <ul className="m-3 rounded-[3px] bg-[var(--red-wash)] px-3 py-2">
          {face.problems.map((p) => (
            <li key={p.text} className="py-0.5">
              {p.text}
            </li>
          ))}
        </ul>
      )}
      <Facts
        rows={[
          ["Style", `${CLASSES[face.class]}, ${weightText(face)}${face.italic ? ", italic" : ""}`],
          ["Foundry", face.foundry],
          ["Designer", sheet.meta.designer],
          [
            "Website",
            sheet.vendorUrl || sheet.designerUrl ? (
              <Link key="l" url={sheet.vendorUrl || sheet.designerUrl} />
            ) : null,
          ],
          ["Version", shortVersion(face.version)],
          ["Glyphs", `${n(face.glyphs)} for ${plural(sheet.characters, "character")}`],
          ["Format", `${FORMATS[face.format]}, ${sheet.outlines}`],
          ["From", ORIGINS[face.origin]],
          ["PostScript", face.psName],
          ["File", <Path key="p" path={face.path} />],
        ]}
      />
      <div className="px-4 pb-2">
        <Button className="h-6! px-2! text-12" onClick={() => void attempt(() => ipc.reveal(face.path))}>
          {SHOW_FILE}
        </Button>
      </div>
      <h3 className="border-rule border-t px-4 pt-3">
        {langs.length ? `Sets ${plural(langs.length, "language")}` : "Languages"}
      </h3>
      <p className="text-select px-4 pt-1 pb-4 text-soft">
        {langs.length
          ? langs.join(", ")
          : `Covers none of the ${names.length} languages Typechest checks in full.`}
      </p>
      {sheet.description && (
        <p className="text-select border-rule border-t px-4 py-3 whitespace-pre-wrap text-soft">
          {sheet.description}
        </p>
      )}
    </>
  );
}

const PAGE = 120;
function Glyphs({ face, sheet, axes }: { face: Face; sheet: Sheet; axes: [string, number][] }) {
  const box = useRef<HTMLDivElement>(null);
  const [find, setFind] = useState("");
  const query = useDeferredValue(find);
  const [chosen, setChosen] = useState<Glyph | null>(null);
  const [cols, setCols] = useState(6);
  const settled = useDeferredValue(axes);
  const { data: first } = useQuery({
    queryKey: ["glyphs", face.id, settled, query, 0],
    queryFn: () => ipc.glyphs(face.id, settled, 0, PAGE, query),
    placeholderData: (old) => old,
  });
  const total = first?.total ?? 0;
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setCols(Math.max(4, Math.floor(el.clientWidth / 52))));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const v = useVirtualizer({
    count: Math.ceil(total / cols),
    getScrollElement: () => box.current,
    estimateSize: () => 56,
    overscan: 4,
  });
  return (
    <div className="flex h-full flex-col">
      <div className="px-3 py-2">
        <input
          type="search"
          className="field h-7 w-full"
          placeholder="A letter, a name or U+00E9"
          aria-label="Find a glyph"
          value={find}
          onChange={(e) => {
            setFind(e.target.value);
            box.current?.scrollTo(0, 0);
          }}
        />
      </div>
      {chosen && <Big glyph={chosen} sheet={sheet} />}
      <div ref={box} className="min-h-0 flex-1 overflow-y-auto border-rule border-t bg-paper">
        {first && !total && <p className="p-4 text-[var(--paper-faint)]">No glyph matches.</p>}
        <div className="relative" style={{ height: v.getTotalSize() }}>
          {v.getVirtualItems().map((r) => (
            <div
              key={r.key}
              className="absolute flex w-full"
              style={{ transform: `translateY(${r.start}px)`, height: 56 }}
            >
              {Array.from({ length: cols }, (_, i) => r.index * cols + i)
                .filter((i) => i < total)
                .map((i) => (
                  <GlyphCell
                    key={i}
                    face={face}
                    sheet={sheet}
                    axes={settled}
                    query={query}
                    index={i}
                    chosen={chosen?.id}
                    choose={setChosen}
                    cols={cols}
                  />
                ))}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

const hex = (c: number) => `U+${c.toString(16).toUpperCase().padStart(4, "0")}`;

function Outline({ g, sheet }: { g: Glyph; sheet: Sheet }) {
  const top = Math.max(sheet.ascender, sheet.upem * 0.8) * 1.08;
  const height = top - Math.min(sheet.descender, -sheet.upem * 0.2) * 1.08;
  const w = Math.max(g.advance, sheet.upem * 0.3);
  return (
    <svg viewBox={`0 ${-top} ${w} ${height}`} className="h-full w-full" aria-hidden="true">
      <path d={g.path} transform="scale(1 -1)" fill="var(--paper-ink)" />
    </svg>
  );
}

function GlyphCell({
  face,
  sheet,
  axes,
  query,
  index,
  chosen,
  choose,
  cols,
}: {
  face: Face;
  sheet: Sheet;
  axes: [string, number][];
  query: string;
  index: number;
  chosen?: number;
  choose: (g: Glyph) => void;
  cols: number;
}) {
  const start = Math.floor(index / PAGE) * PAGE;
  const { data } = useQuery({
    queryKey: ["glyphs", face.id, axes, query, start],
    queryFn: () => ipc.glyphs(face.id, axes, start, PAGE, query),
    placeholderData: (old) => old,
  });
  const g = data?.glyphs[index - start];
  const char = g?.chars[0];
  return (
    <button
      type="button"
      style={{ width: `${100 / cols}%` }}
      className={cx(
        "border-rule border-r border-b p-1 hover:bg-wash",
        g && g.id === chosen && "bg-wash shadow-[inset_0_0_0_2px_var(--blue)]",
      )}
      title={g ? [g.name, char !== undefined && hex(char)].filter(Boolean).join("  ") : undefined}
      aria-label={g ? `Glyph ${g.name || g.id}` : "Glyph"}
      onClick={() => g && choose(g)}
      onDoubleClick={() =>
        char !== undefined && void copy(String.fromCodePoint(char), String.fromCodePoint(char))
      }
    >
      {g && <Outline g={g} sheet={sheet} />}
    </button>
  );
}

function Big({ glyph: g, sheet }: { glyph: Glyph; sheet: Sheet }) {
  const char = g.chars[0];
  return (
    <div className="flex h-[132px] shrink-0 gap-3 border-rule border-t px-3 py-2">
      <div className="h-full w-[116px] shrink-0 border border-rule bg-paper p-1">
        <Outline g={g} sheet={sheet} />
      </div>
      <div className="min-w-0 flex-1 text-12">
        <div className="text-select truncate text-13 font-semibold" title={g.name}>
          {g.name || `Glyph ${g.id}`}
        </div>
        <div className="text-select text-soft">
          {g.chars.length ? g.chars.slice(0, 3).map(hex).join(", ") : "Reached through a feature"}
        </div>
        <div className="text-soft">Number {g.id}</div>
        <div className="text-soft">Width {n(Math.round(g.advance))}</div>
        {char !== undefined && (
          <Button
            className="mt-1.5 h-6! px-2! text-12"
            onClick={() => void copy(String.fromCodePoint(char), "the character")}
          >
            Copy character
          </Button>
        )}
      </div>
    </div>
  );
}

function Features({
  face,
  on,
  set: change,
}: {
  face: Face;
  on: Record<string, number>;
  set: (v: Record<string, number>) => void;
}) {
  const tags = face.features.split(" ").filter(Boolean);
  if (!tags.length)
    return (
      <Empty
        title="No OpenType features"
        text="This font has no ligatures, small caps or other extras to switch."
      />
    );
  const css = Object.entries(on)
    .map(([t, v]) => `"${t}" ${v}`)
    .join(", ");
  return (
    <div className="pb-4">
      <p className="px-4 pt-3 pb-1 text-soft">Switch features to see them in the sample above.</p>
      {tags.map((t) => {
        const usual = DEFAULT_ON.has(t);
        const now = (on[t] ?? (usual ? 1 : 0)) > 0;
        return (
          <label key={t} className="flex h-7 items-center gap-2 px-4 hover:bg-hover">
            <input
              type="checkbox"
              className="accent-[var(--blue)]"
              checked={now}
              onChange={() => {
                const next = { ...on, [t]: now ? 0 : 1 };
                if (!!next[t] === usual) delete next[t];
                change(next);
              }}
            />
            <span className="min-w-0 flex-1 truncate">{featureName(t)}</span>
            <span className="text-12 text-faint">{t}</span>
          </label>
        );
      })}
      {css && (
        <div className="px-4 pt-3">
          <Button onClick={() => void copy(`font-feature-settings: ${css};`, "the CSS")}>Copy CSS</Button>
          <Button plain onClick={() => change({})}>
            Reset
          </Button>
        </div>
      )}
    </div>
  );
}

function Axes({
  face,
  sheet,
  values,
  set: change,
}: {
  face: Face;
  sheet: Sheet;
  values: Record<string, number>;
  set: (v: Record<string, number>) => void;
}) {
  const now = face.axes.map((a) => values[a.tag] ?? a.default);
  const at = sheet.instances.findIndex(
    (i) => i.coords.length === now.length && i.coords.every((c, k) => Math.abs(c - (now[k] ?? 0)) < 0.01),
  );
  return (
    <div className="px-4 py-3">
      {face.axes.map((a, i) => (
        <div key={a.tag} className="pb-2">
          <div className="flex items-baseline">
            <span className="flex-1">{a.name}</span>
            <span className="pr-2 text-12 text-faint">{a.tag}</span>
            <span className="w-12 text-right">{Math.round((now[i] ?? 0) * 100) / 100}</span>
          </div>
          <Slider
            label={a.name}
            min={a.min}
            max={a.max}
            step={a.max - a.min > 20 ? 1 : 0.01}
            value={now[i] ?? a.default}
            onChange={(v) => change({ ...values, [a.tag]: v })}
          />
        </div>
      ))}
      {sheet.instances.length > 0 && (
        <div className="flex items-center gap-2 pb-3">
          <span className="text-soft">Named style</span>
          <Choice
            label="Named style"
            className="min-w-0 flex-1 justify-between!"
            value={String(at)}
            options={[
              ...(at < 0 ? [{ value: "-1", label: "Your own" }] : []),
              ...sheet.instances.map((s, k) => ({ value: String(k), label: s.name || `Style ${k + 1}` })),
            ]}
            onChange={(k) => {
              const s = sheet.instances[Number(k)];
              if (s) change(Object.fromEntries(face.axes.map((a, i) => [a.tag, s.coords[i] ?? a.default])));
            }}
          />
        </div>
      )}
      <Button
        onClick={() =>
          void copy(
            `font-variation-settings: ${cssAxes(face.axes.map((a, i) => [a.tag, now[i] ?? a.default]))};`,
            "the CSS",
          )
        }
      >
        Copy CSS
      </Button>
      <Button plain disabled={!Object.keys(values).length} onClick={() => change({})}>
        Reset
      </Button>
    </div>
  );
}

function Metrics({ face, sheet, style }: { face: Face; sheet: Sheet; style: React.CSSProperties }) {
  const size = 96;
  const k = size / sheet.upem;
  const top = 18 + sheet.ascender * k;
  const lines: [string, number][] = [
    ["Ascender", sheet.ascender],
    ["Capitals", sheet.capHeight ?? 0],
    ["Small letters", sheet.xHeight ?? 0],
    ["Baseline", 0],
    ["Descender", sheet.descender],
  ];
  const shown = lines.filter(([name, v]) => name === "Baseline" || v !== 0);
  const r = (v: number) => n(Math.round(v));
  return (
    <>
      <div
        className="relative overflow-hidden border-rule border-b bg-paper"
        style={{ height: 40 + (sheet.ascender - sheet.descender) * k }}
      >
        {shown.map(([name, v]) => (
          <div
            key={name}
            className="absolute inset-x-0 border-t border-dashed border-[var(--brass)]"
            style={{ top: top - v * k }}
          >
            <span className="absolute right-2 bottom-0 text-11 text-[var(--paper-faint)]">{name}</span>
          </div>
        ))}
        <Sample
          id={face.id}
          text={face.sample?.slice(0, 4) ?? "Hxgp"}
          size={size}
          className="absolute left-4 overflow-visible!"
          // The line box is centred on ascender plus descender, so this lands on the baseline.
          style={{ ...style, lineHeight: 0, top: top - ((sheet.ascender + sheet.descender) / 2) * k }}
        />
      </div>
      <Facts
        rows={[
          ["Units per em", r(sheet.upem)],
          ["Ascender", r(sheet.ascender)],
          ["Descender", r(sheet.descender)],
          ["Line gap", r(sheet.lineGap)],
          ["Capitals", sheet.capHeight === null ? "Not stated" : r(sheet.capHeight)],
          [
            "Small letters",
            sheet.xHeight === null
              ? "Not stated"
              : `${r(sheet.xHeight)}${sheet.capHeight ? `, ${Math.round((100 * sheet.xHeight) / sheet.capHeight)}% of capitals` : ""}`,
          ],
          ["Windows line", sheet.win ? `${r(sheet.win[0])} up, ${r(-sheet.win[1])} down` : null],
          ["Typo line", sheet.typo ? sheet.typo.map(r).join(", ") : null],
          ["Slant", sheet.italicAngle ? `${Math.round(sheet.italicAngle * 10) / 10}°` : "None"],
          ["Underline", sheet.underline ? `${r(sheet.underline[0])}, ${r(sheet.underline[1])} thick` : null],
          ["Average width", sheet.averageWidth === null ? null : r(sheet.averageWidth)],
        ]}
      />
      <details className="border-rule border-t px-4 py-3">
        <summary className="text-soft">{plural(sheet.tables.length, "table")} in the file</summary>
        <div className="text-select grid grid-cols-2 gap-x-6 pt-2 text-12">
          {sheet.tables.map(([t, len]) => (
            <div key={t} className="flex justify-between">
              <span>{t}</span>
              <span className="text-soft">{n(len)}</span>
            </div>
          ))}
        </div>
      </details>
    </>
  );
}

function Licence({ face, sheet }: { face: Face; sheet: Sheet }) {
  return (
    <>
      <Facts
        rows={[
          ["Licence", LICENCES[face.licence]],
          ["Embedding", EMBEDDING[face.embedding]],
          ["Link", sheet.licenceUrl ? <Link key="l" url={sheet.licenceUrl} /> : null],
          ["Copyright", sheet.copyright],
          ["Trademark", sheet.trademark],
        ]}
      />
      <Yours face={face} />
      <p className="border-rule border-t px-4 pt-3 text-12 text-soft">
        This is what the font file says. Your purchase terms may differ.
      </p>
      <p className="text-select px-4 pt-2 pb-4 break-words whitespace-pre-wrap">
        {sheet.licenceText || "The file contains no licence text."}
      </p>
    </>
  );
}

/** What the user noted about the licence they bought. */
function Yours({ face }: { face: Face }) {
  const { data } = useQuery({
    queryKey: ["owned", face.familyKey],
    queryFn: () => ipc.ownedLicence(face.familyKey),
  });
  const open = () => show({ type: "owned", family: face.familyKey, name: face.family });
  return (
    <div className="flex items-center gap-3 border-rule border-t px-4 py-3">
      <p className="min-w-0 flex-1 break-words">
        {data
          ? [
              data.seller && `Bought from ${data.seller}`,
              data.order && `order ${data.order}`,
              data.seats && plural(data.seats, "computer"),
              data.until && `until ${data.until}`,
            ]
              .filter(Boolean)
              .join(", ") || "Your licence is noted."
          : "No licence of yours is noted."}
      </p>
      <Button onClick={open}>{data ? "Change…" : "Note it…"}</Button>
    </div>
  );
}

/** Resets the shown font when its file leaves the library. */
export function useInspectGuard() {
  const id = useStore((s) => s.inspect);
  const { data, isPlaceholderData } = useRows(id === null ? [] : [id]);
  useEffect(() => {
    if (id !== null && data && !isPlaceholderData && !data.length) set({ inspect: null });
  }, [id, data, isPlaceholderData]);
}
