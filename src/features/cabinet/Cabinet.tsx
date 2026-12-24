// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  IconArrowsSort,
  IconLayoutSidebarRight,
  IconMoon,
  IconRulerMeasure,
  IconSearch,
  IconStack2,
  IconStarFilled,
  IconSun,
} from "@tabler/icons-react";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Button,
  Choice,
  Empty,
  Failed,
  IconButton,
  NumberField,
  Sample,
  Segmented,
  Slider,
  Sort,
  Waiting,
} from "@/components/ui";
import { addFolder, addToProject, newProject, star, toCompare, turnOff, turnOn } from "@/lib/actions";
import { errorOf, useFound, useOverview, useRows } from "@/lib/data";
import { CLASSES, emptyFilter, filterCount, plural } from "@/lib/format";
import type { Face, Family } from "@/lib/ipc";
import { fontMenu } from "@/lib/menus";
import { DEFAULT_TEXT, get, go, openMenu, set, show, useStore } from "@/lib/store";
import { keys, mod, OS } from "@/lib/system";
import { Filters } from "./Filters";

const FALL = [96, 72, 56, 44, 36, 28, 22, 18, 14, 12];
const FALL_HEIGHT = 52 + FALL.reduce((s, v) => s + Math.ceil(v * 1.32) + 4, 0);
const CELL = 104;

/** The user's words, the font's own name, or letters the font really has. */
export const sampleText = (text: string, own: string | null, name: string) =>
  own && !/[^\p{ASCII}]/u.test(text) ? own : text || name;

export function Cabinet() {
  const filter = useStore((s) => s.filter);
  const sort = useStore((s) => s.sort);
  const view = useStore((s) => s.view);
  const { data, error, refetch, isPlaceholderData } = useFound(filter, sort);
  return (
    <section aria-label="Cabinet" className="flex min-w-0 flex-1 flex-col bg-front">
      <Toolbar />
      <div className="relative min-h-0 flex-1">
        {error ? (
          <Failed error={errorOf(error)} retry={() => void refetch()} />
        ) : !data ? (
          <Waiting text="Opening the cabinet" />
        ) : data.families.length === 0 && !isPlaceholderData ? (
          <NoFonts />
        ) : (
          <Drawers families={data.families} view={view} />
        )}
      </div>
      <Selection />
    </section>
  );
}

function Toolbar() {
  const { text, size, ground, sort, view, showInspector, filter } = useStore();
  const [find, setFind] = useState(filter.text);
  useEffect(() => setFind(filter.text), [filter.text]);
  useEffect(() => {
    if (find === get().filter.text) return;
    const t = setTimeout(() => set({ filter: { ...get().filter, text: find }, cursor: null }), 120);
    return () => clearTimeout(t);
  }, [find]);
  return (
    <div className="@container shrink-0 border-rule border-b px-3.5 pt-2.5 pb-2">
      <div className="flex items-center gap-2">
        <input
          id="sample-text"
          className="field h-8! min-w-24 flex-1 text-15"
          aria-label="Sample text"
          title={keys("The words every font is shown in (Ctrl+T)")}
          placeholder={`Type your own words, such as “${DEFAULT_TEXT}”`}
          value={text}
          maxLength={400}
          onChange={(e) => set({ text: e.target.value })}
        />
        <Slider
          label="Sample size"
          className="w-28 shrink-0 max-[1100px]:hidden"
          min={12}
          max={200}
          value={size}
          onChange={(v) => set({ size: v })}
        />
        <NumberField
          label="Sample size in pixels"
          min={8}
          max={300}
          value={size}
          onChange={(v) => set({ size: v })}
        />
        <Segmented
          label="View"
          value={view}
          onChange={(v) => set({ view: v })}
          options={[
            { value: "drawers", label: "", tip: "Drawers", icon: <IconStack2 size={16} stroke={1.6} /> },
            {
              value: "waterfall",
              label: "",
              tip: "Waterfall: every size from 96 to 12",
              icon: <IconRulerMeasure size={16} stroke={1.6} />,
            },
          ]}
        />
        <GroundButton ground={ground} />
        <IconButton
          label={showInspector ? "Hide the inspector" : "Show the inspector"}
          keys={keys("Ctrl+I")}
          pressed={showInspector}
          onClick={() => set({ showInspector: !showInspector })}
        >
          <IconLayoutSidebarRight size={17} stroke={1.6} />
        </IconButton>
      </div>
      <div className="mt-2 flex flex-wrap items-center gap-x-1.5 gap-y-1">
        <label className="relative order-1 mr-1 w-36 shrink-0 @max-[640px]:w-auto @max-[640px]:flex-1">
          <IconSearch size={13} className="absolute top-[6px] left-2 text-faint" aria-hidden="true" />
          <input
            id="find-font"
            type="search"
            className="field h-6! w-full pl-6! text-12"
            placeholder="Find a font"
            aria-label="Find a font by name, foundry or designer"
            title={keys("Name, foundry, designer or file (Ctrl+F)")}
            value={find}
            onChange={(e) => setFind(e.target.value)}
          />
        </label>
        <Filters />
        <span className="order-3 ml-auto flex shrink-0 items-center text-soft @max-[640px]:order-2">
          <Choice
            label="Sort by"
            icon={<IconArrowsSort size={14} stroke={1.6} />}
            className="h-6! border-transparent! bg-transparent! px-1.5! text-12"
            value={sort}
            onChange={(v) => set({ sort: v })}
            options={[
              { value: "name", label: "By name" },
              { value: "newest", label: "Newest first" },
              { value: "styles", label: "Most styles" },
              { value: "class", label: "By style" },
              { value: "foundry", label: "By foundry" },
            ]}
          />
        </span>
      </div>
    </div>
  );
}

export function GroundButton({ ground }: { ground: "theme" | "black" | "white" }) {
  const dark = document.documentElement.dataset.theme === "dark";
  const black = ground === "black" || (ground === "theme" && dark);
  return (
    <IconButton
      label={black ? "Show samples on white" : "Show samples on black"}
      keys={keys("Ctrl+B")}
      onClick={flipGround}
    >
      {black ? <IconSun size={17} stroke={1.6} /> : <IconMoon size={17} stroke={1.6} />}
    </IconButton>
  );
}
export function flipGround() {
  const dark = document.documentElement.dataset.theme === "dark";
  const g = get().ground;
  const black = g === "black" || (g === "theme" && dark);
  // Going back to what the theme gives keeps later theme changes working.
  set({ ground: black ? (dark ? "white" : "theme") : dark ? "theme" : "black" });
}

function NoFonts() {
  const scanning = useStore((s) => !!s.scan);
  const filter = useStore((s) => s.filter);
  const { data: o } = useOverview();
  const scope = filter.scope;
  if (filterCount(filter))
    return (
      <Empty title="No fonts match" text="Take away a filter, or search for part of a name.">
        <Button onClick={() => set({ filter: emptyFilter(scope) })}>Clear filters</Button>
      </Empty>
    );
  if (scope === "active")
    return (
      <Empty
        title="No fonts are turned on"
        text="Turn a font on with its switch and every program on this PC can use it. Turn it off and it is gone again."
      />
    );
  if (scope === "starred")
    return <Empty title="No stars yet" text="Select a family and press S to keep it here." />;
  if (scope === "recent")
    return <Empty title="Nothing added this month" text="Fonts you add in the last 30 days show up here." />;
  if (scope === "windows")
    return (
      <Empty
        title={`${OS} fonts are not listed yet`}
        text={`Right-click ${OS} fonts in the sidebar and choose Scan now.`}
      />
    );
  if (scope.startsWith("project:"))
    return (
      <Empty
        title="This project is empty"
        text="Right-click any font and choose Add to project. To collect the fonts of a client’s files, open them in Jobs."
      >
        <Button onClick={() => set({ filter: emptyFilter() })}>Browse all fonts</Button>
        <Button onClick={() => go("jobs")}>Open Jobs</Button>
      </Empty>
    );
  if (scope.startsWith("folder:"))
    return (
      <Empty
        title="No fonts in this folder"
        text="Typechest looks for OTF, TTF, TTC, WOFF and WOFF2 files, in folders inside it too."
      />
    );
  if (scanning)
    return <Empty title="Filling the drawers" text="Fonts show up here as soon as they are read." />;
  return (
    <Empty
      title="The cabinet is empty"
      text={
        o?.windows
          ? "Add a folder of fonts. Files stay exactly where they are."
          : "Add a folder of fonts to begin."
      }
    >
      <Button main onClick={() => void addFolder()}>
        Add a font folder
      </Button>
    </Empty>
  );
}

type Item = { kind: "front" | "fall"; f: Family } | { kind: "case"; f: Family };

function Drawers({ families, view }: { families: Family[]; view: "drawers" | "waterfall" }) {
  const box = useRef<HTMLDivElement>(null);
  const size = useStore((s) => s.size);
  const text = useStore((s) => s.text);
  const open = useStore((s) => s.open);
  const cursor = useStore((s) => s.cursor);
  const picked = useStore((s) => s.picked);
  const [width, setWidth] = useState(800);
  const [moving, setMoving] = useState(false);
  const cols = Math.max(1, Math.floor(width / 216));
  const front = Math.max(66, Math.ceil(size * 1.3) + 20);

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setWidth(el.clientWidth));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  const items = useMemo(() => {
    const pulled = new Set(open);
    return families.flatMap<Item>((f) =>
      view === "waterfall"
        ? [{ kind: "fall", f }]
        : pulled.has(f.key)
          ? [
              { kind: "front", f },
              { kind: "case", f },
            ]
          : [{ kind: "front", f }],
    );
  }, [families, open, view]);
  const height = useCallback(
    (i: number) => {
      const it = items[i];
      if (it?.kind === "fall") return FALL_HEIGHT;
      return it?.kind === "case" ? Math.ceil(it.f.faces.length / cols) * CELL + 8 : front;
    },
    [items, cols, front],
  );
  const v = useVirtualizer({
    count: items.length,
    getScrollElement: () => box.current,
    estimateSize: height,
    getItemKey: (i) => `${items[i]?.kind}:${items[i]?.f.key}`,
    overscan: 3,
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new height function means new sizes
  useLayoutEffect(() => v.measure(), [height]);

  const flip = useCallback((key: string, want?: boolean) => {
    const now = get().open;
    const is = now.includes(key);
    if (want === is) return;
    setMoving(true);
    setTimeout(() => setMoving(false), 200);
    set({ open: is ? now.filter((k) => k !== key) : [...now, key] });
  }, []);

  const move = (family: string, face: number | null) => {
    const f = families.find((x) => x.key === family);
    set({ cursor: { family, face }, picked: face === null ? [] : [face], inspect: face ?? f?.lead ?? null });
    const at = items.findIndex(
      (i) => i.f.key === family && (face === null ? i.kind !== "case" : i.kind === "case"),
    );
    if (at < 0) return;
    if (face === null) return v.scrollToIndex(at, { align: "auto" });
    // A case can be taller than the window, so aim for the compartment itself.
    const el = box.current;
    const start = v.measurementsCache[at]?.start ?? 0;
    const top = start + Math.floor((f?.faces.indexOf(face) ?? 0) / cols) * CELL;
    if (el && top < el.scrollTop) el.scrollTop = top - front;
    else if (el && top + CELL > el.scrollTop + el.clientHeight)
      el.scrollTop = top + CELL + 8 - el.clientHeight;
  };

  const target = (): number[] => {
    if (picked.length) return picked;
    return families.find((x) => x.key === cursor?.family)?.faces ?? [];
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.target !== e.currentTarget || e.altKey || !families.length) return;
    const at = families.findIndex((f) => f.key === cursor?.family);
    const f = families[at];
    const isOpen = !!f && view === "drawers" && open.includes(f.key);
    const face = f && cursor?.face != null ? f.faces.indexOf(cursor.face) : -1;
    const page = Math.max(1, Math.floor((box.current?.clientHeight ?? 400) / front) - 1);
    const to = (i: number) => {
      const next = families[Math.min(families.length - 1, Math.max(0, i))];
      if (next) move(next.key, null);
    };
    const key = e.key;
    if (key === "a" && mod(e)) {
      set({ picked: families.flatMap((x) => x.faces) });
    } else if (mod(e)) return;
    else if (key === "ArrowDown") {
      if (!f) to(0);
      else if (isOpen && face < 0) move(f.key, f.faces[0] ?? null);
      else if (isOpen && face + cols < f.faces.length) move(f.key, f.faces[face + cols] ?? null);
      else to(at + 1);
    } else if (key === "ArrowUp") {
      if (!f) to(0);
      else if (face >= cols) move(f.key, f.faces[face - cols] ?? null);
      else if (face >= 0) move(f.key, null);
      else to(at - 1);
    } else if (key === "ArrowRight") {
      if (!f || view !== "drawers") return;
      if (!isOpen) flip(f.key, true);
      else if (face + 1 < f.faces.length) move(f.key, f.faces[face + 1] ?? null);
    } else if (key === "ArrowLeft") {
      if (!f) return;
      if (face > 0) move(f.key, f.faces[face - 1] ?? null);
      else if (face === 0) move(f.key, null);
      else flip(f.key, false);
    } else if (key === "Home") to(0);
    else if (key === "End") to(families.length - 1);
    else if (key === "PageDown") to(at + page);
    else if (key === "PageUp") to(at - page);
    else if (key === "Enter" && f) flip(f.key);
    else if (key === " " && f) {
      const ids = target();
      const all = families.filter((x) => x.faces.some((i) => ids.includes(i)));
      // One press turns on whatever is off. When everything is on, it turns off.
      const on =
        face >= 0
          ? !!document.querySelector(`[data-face="${cursor?.face}"][data-active]`)
          : all.every((x) => x.active >= x.faces.length);
      void (on ? turnOff(ids) : turnOn(ids));
    } else if (key === "s" && f) void star([f.key], !f.starred);
    else if (key === "c" && f) toCompare(picked.length ? picked : [f.lead]);
    else if (key === "Escape") set({ picked: [], cursor: f ? { family: f.key, face: null } : null });
    else if (key === "ContextMenu" || (key === "F10" && e.shiftKey)) {
      const r = box.current?.getBoundingClientRect();
      if (f && r) void fontMenu(r.left + 240, r.top + 80, target());
    } else if (key.length === 1 && /[\p{L}\p{N}]/u.test(key)) {
      // Typing jumps to the first family with that letter.
      const from = [...families.slice(at + 1), ...families.slice(0, at + 1)];
      const hit = from.find((x) => x.key.startsWith(key.toLowerCase()));
      if (hit) move(hit.key, null);
    } else return;
    e.preventDefault();
  };

  return (
    <div
      ref={box}
      id="cabinet"
      role="tree"
      aria-label="Font families"
      aria-multiselectable="true"
      aria-activedescendant={
        cursor ? (cursor.face === null ? `family-${cursor.family}` : `font-${cursor.face}`) : undefined
      }
      tabIndex={0}
      className="cabinet h-full overflow-y-auto overflow-x-hidden bg-paper outline-none"
      data-moving={moving || undefined}
      onKeyDown={onKey}
      onFocus={(e) => {
        const first = families[0];
        if (
          e.target === e.currentTarget &&
          !get().cursor &&
          first &&
          e.currentTarget.matches(":focus-visible")
        )
          move(first.key, null);
      }}
    >
      <div className="relative w-full" style={{ height: v.getTotalSize() }}>
        {v.getVirtualItems().map((row) => {
          const it = items[row.index];
          if (!it) return null;
          return (
            <div
              key={row.key}
              className="cabinet-row"
              style={{
                height: row.size,
                transform: `translateY(${row.start}px)`,
                zIndex: it.kind === "case" ? 0 : 1,
              }}
            >
              {it.kind === "case" ? (
                <Case f={it.f} cols={cols} text={text} />
              ) : it.kind === "front" ? (
                <Front f={it.f} open={open.includes(it.f.key)} text={text} size={size} flip={flip} />
              ) : (
                <Fall f={it.f} text={text} />
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

const focusList = () => document.getElementById("cabinet")?.focus({ preventScroll: true });

function pick(e: MouseEvent, ids: number[]) {
  const now = get().picked;
  const all = ids.every((i) => now.includes(i));
  if (e.ctrlKey || e.metaKey)
    return all ? now.filter((i) => !ids.includes(i)) : [...new Set([...now, ...ids])];
  return ids;
}

function familySwitch(f: Family) {
  const own = f.faces.length - f.windows;
  if (own <= 0) return null;
  return <FamilySort key={f.key} f={f} own={own} />;
}
function FamilySort({ f, own }: { f: Family; own: number }) {
  const busy = useStore((s) => f.faces.some((i) => s.busy.has(String(i))));
  return (
    <Sort
      tabIndex={-1}
      busy={busy}
      state={f.active === 0 ? false : f.active >= own ? true : "mixed"}
      label={f.active ? `${f.name}: ${f.active} of ${own} on` : `Turn on ${f.name}`}
      onChange={(on) => void (on ? turnOn(f.faces) : turnOff(f.faces))}
    />
  );
}

function frontMenu(e: MouseEvent, f: Family) {
  e.preventDefault();
  const now = get().picked;
  // The menu acts on the whole selection when it was opened inside it.
  const inside = now.length > 1 && f.faces.some((i) => now.includes(i));
  if (!inside) set({ cursor: { family: f.key, face: null }, inspect: f.lead, picked: [] });
  void fontMenu(e.clientX, e.clientY, inside ? now : f.faces);
}

function Holder({ f, onClick }: { f: Family; onClick: () => void }) {
  return (
    <button
      type="button"
      tabIndex={-1}
      className="holder"
      // The row around it says the same and more, and opens with the arrow keys.
      aria-hidden="true"
      onClick={onClick}
      title={f.name}
    >
      <span className="holder-name">{f.name}</span>
      <span className="flex items-center gap-1 truncate text-11 text-soft">
        {f.starred && <IconStarFilled size={10} className="shrink-0 text-brass" />}
        <span className="truncate">
          {f.faces.length === 1 ? "1 style" : `${f.faces.length} styles`}
          {f.variable && ", variable"}
        </span>
      </span>
    </button>
  );
}

/** What a screen reader says for a row: name, styles, kind, and whether it is on. */
const spoken = (f: Family) =>
  [
    f.name,
    plural(f.faces.length, "style"),
    CLASSES[f.class],
    f.faces.length === f.windows ? `in ${OS}` : f.active ? `${f.active} on` : "off",
    ...(f.damaged ? [`${f.damaged} damaged`] : []),
  ].join(", ");

function Front({
  f,
  open,
  text,
  size,
  flip,
}: {
  f: Family;
  open: boolean;
  text: string;
  size: number;
  flip: (k: string) => void;
}) {
  const here = useStore((s) => s.cursor?.family === f.key && s.cursor.face === null);
  const picked = useStore((s) => s.picked.length > 1 && f.faces.every((i) => s.picked.includes(i)));
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: the tree handles every key
    <div
      role="treeitem"
      id={`family-${f.key}`}
      aria-label={spoken(f)}
      data-name={f.name}
      aria-expanded={open}
      aria-selected={here || picked}
      className="drawer"
      data-open={open || undefined}
      data-cursor={here || undefined}
      data-picked={picked || undefined}
      onClick={(e) => {
        set({
          cursor: { family: f.key, face: null },
          inspect: f.lead,
          picked: mod(e) ? pick(e, f.faces) : [],
        });
        focusList();
      }}
      onDoubleClick={() => flip(f.key)}
      onContextMenu={(e) => frontMenu(e, f)}
    >
      <Holder f={f} onClick={() => flip(f.key)} />
      <Sample id={f.lead} text={sampleText(text, f.leadSample, f.name)} size={size} />
      <div className="flex items-center gap-3 pr-4 pl-3 text-12 text-[var(--paper-faint)]">
        {f.damaged > 0 && <span className="text-[var(--paper-red)]">Damaged</span>}
        <span className="max-w-32 truncate max-[1240px]:hidden">{CLASSES[f.class]}</span>
        {familySwitch(f) ?? <span title={`Installed in ${OS}. Typechest leaves it alone.`}>{OS}</span>}
      </div>
    </div>
  );
}

function Case({ f, cols, text }: { f: Family; cols: number; text: string }) {
  const { data } = useRows(f.faces);
  return (
    <div role="group" aria-label={`${f.name} styles`} className="case">
      <div
        className="case-inner"
        style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, gridAutoRows: CELL, paddingTop: 0 }}
      >
        {(data ?? []).map((face) => (
          <Cell key={face.id} face={face} text={text} name={f.name} />
        ))}
      </div>
    </div>
  );
}

function Cell({ face, text, name }: { face: Face; text: string; name: string }) {
  const here = useStore((s) => s.cursor?.face === face.id);
  const picked = useStore((s) => s.picked.includes(face.id));
  const busy = useStore((s) => s.busy.has(String(face.id)));
  const damaged = face.problems.some((p) => p.severity === "damaged");
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: the tree handles every key
    <div
      role="treeitem"
      id={`font-${face.id}`}
      aria-label={`${face.family} ${face.style}, ${damaged ? "damaged" : face.origin === "windows" ? `in ${OS}` : face.active ? "on" : "off"}`}
      aria-selected={picked}
      data-face={face.id}
      data-active={face.active || undefined}
      data-cursor={here || undefined}
      data-picked={picked || undefined}
      className="cell"
      onClick={(e) => {
        const now = get();
        let next = pick(e, [face.id]);
        // Shift takes everything between the last font and this one.
        if (e.shiftKey && now.cursor?.face) {
          const all = [...document.querySelectorAll<HTMLElement>("[data-face]")].map((x) =>
            Number(x.dataset.face),
          );
          const [a, b] = [all.indexOf(now.cursor.face), all.indexOf(face.id)].sort((x, y) => x - y);
          if (a !== undefined && b !== undefined && a >= 0) next = all.slice(a, b + 1);
        }
        set({ cursor: { family: face.familyKey, face: face.id }, picked: next, inspect: face.id });
        focusList();
      }}
      onDoubleClick={() => void (face.active ? turnOff([face.id]) : turnOn([face.id]))}
      onContextMenu={(e) => {
        e.preventDefault();
        const inside = picked && get().picked.length > 1;
        if (!inside)
          set({ cursor: { family: face.familyKey, face: face.id }, picked: [face.id], inspect: face.id });
        void fontMenu(e.clientX, e.clientY, inside ? get().picked : [face.id]);
      }}
    >
      <div className="flex items-center gap-2 px-3 pt-2.5">
        <span className="min-w-0 flex-1 truncate text-12 text-[var(--paper-ink)]" title={face.fullName}>
          {face.style}
        </span>
        {damaged ? (
          <span className="text-12 text-[var(--paper-red)]">Damaged</span>
        ) : (
          <span className="text-11 text-[var(--paper-faint)]">
            {face.axes.length ? "Variable" : face.weight}
          </span>
        )}
        {face.origin === "windows" ? (
          <span className="text-11 text-[var(--paper-faint)]">{OS}</span>
        ) : (
          <Sort
            tabIndex={-1}
            busy={busy}
            disabled={damaged}
            state={face.active}
            label={damaged ? "Damaged fonts stay off" : `Turn ${face.active ? "off" : "on"} ${face.fullName}`}
            onChange={(on) => void (on ? turnOn([face.id]) : turnOff([face.id]))}
          />
        )}
      </div>
      <Sample
        id={face.id}
        text={sampleText(text, face.sample, name)}
        size={30}
        fit={15}
        className="mt-auto px-3 pb-3"
      />
    </div>
  );
}

function Fall({ f, text }: { f: Family; text: string }) {
  const here = useStore((s) => s.cursor?.family === f.key);
  const words = sampleText(text || DEFAULT_TEXT, f.leadSample, f.name);
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: the tree handles every key
    <div
      role="treeitem"
      id={`family-${f.key}`}
      aria-label={spoken(f)}
      data-name={f.name}
      aria-selected={here}
      data-cursor={here || undefined}
      className="drawer block! overflow-hidden py-3 pr-4 pl-4"
      onClick={() => {
        set({ cursor: { family: f.key, face: null }, inspect: f.lead, picked: [] });
        focusList();
      }}
      onContextMenu={(e) => frontMenu(e, f)}
    >
      <div className="flex h-7 items-center gap-3 border-rule border-b pb-1.5">
        <b className="truncate text-[var(--paper-ink)]">{f.name}</b>
        <span className="flex-1 text-12 text-[var(--paper-faint)]">{plural(f.faces.length, "style")}</span>
        {familySwitch(f)}
      </div>
      {FALL.map((s) => (
        <div key={s} className="flex items-baseline gap-3" style={{ height: Math.ceil(s * 1.32) + 4 }}>
          <span className="w-5 shrink-0 text-right text-11 text-[var(--paper-faint)]">{s}</span>
          <Sample id={f.lead} text={words} size={s} className="fades min-w-0 flex-1" />
        </div>
      ))}
    </div>
  );
}

/** Appears only when more than one font is selected. */
function Selection() {
  const picked = useStore((s) => s.picked);
  const { data: o } = useOverview();
  if (picked.length < 2) return null;
  return (
    <div
      className={
        "flex min-h-11 shrink-0 flex-wrap items-center gap-1.5 border-rule border-t bg-front px-3.5 py-2"
      }
    >
      <b className="mr-2 whitespace-nowrap">{plural(picked.length, "font")} selected</b>
      <Button onClick={() => void turnOn(picked)}>Turn on</Button>
      <Button onClick={() => void turnOff(picked)}>Turn off</Button>
      <Button
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          openMenu(r.left, r.top, [
            ...(o?.projects ?? []).map((p) => ({
              label: p.name,
              run: () => void addToProject(p.id, p.name, picked),
            })),
            ...(o?.projects.length ? [{ line: true }] : []),
            { label: "New project…", run: () => newProject(picked) },
          ]);
        }}
      >
        Add to project
      </Button>
      <Button onClick={() => toCompare(picked) && go("compare")}>Compare</Button>
      <Button onClick={() => show({ type: "specimen", ids: picked })}>Specimen</Button>
      <span className="flex-1" />
      <Button plain onClick={() => set({ picked: [] })}>
        Clear selection
      </Button>
    </div>
  );
}
