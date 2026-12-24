// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconChevronDown, IconX } from "@tabler/icons-react";
import { useMemo, useState } from "react";
import { Button, Pop } from "@/components/ui";
import { useFacets, useLanguages } from "@/lib/data";
import {
  CLASSES,
  cx,
  emptyFilter,
  FORMATS,
  featureName,
  filterCount,
  LICENCES,
  type ListKey,
  n,
  STYLES,
  WEIGHTS,
  WIDTHS,
} from "@/lib/format";
import type { Facets, Filter } from "@/lib/ipc";
import { set, useStore } from "@/lib/store";
import { saveCollection } from "../shell/Sidebar";

interface Kind {
  key: ListKey;
  /** Where the counts come from. */
  facet: keyof Facets;
  name: (v: string, langs: string[]) => string;
  order?: string[];
  numeric?: boolean;
}
const from = (m: Record<string, string>) => (v: string) => m[v] ?? v;
const KINDS = {
  classes: { key: "classes", facet: "classes", name: from(CLASSES), order: Object.keys(CLASSES) },
  weights: {
    key: "weights",
    facet: "weights",
    name: (v) => `${WEIGHTS[Number(v)]} ${v}`,
    order: Object.keys(WEIGHTS),
    numeric: true,
  },
  widths: { key: "widths", facet: "widths", name: from(WIDTHS), order: Object.keys(WIDTHS) },
  styles: { key: "styles", facet: "styles", name: from(STYLES), order: Object.keys(STYLES) },
  langs: { key: "langs", facet: "langs", name: (v, l) => l[Number(v)] ?? v, numeric: true },
  features: { key: "features", facet: "features", name: (v) => `${featureName(v)} (${v})` },
  foundries: { key: "foundries", facet: "foundries", name: (v) => v },
  licences: { key: "licences", facet: "licences", name: from(LICENCES), order: Object.keys(LICENCES) },
  formats: { key: "formats", facet: "formats", name: from(FORMATS), order: Object.keys(FORMATS) },
} satisfies Record<string, Kind>;

const BUTTONS: { label: string; tip?: string; kinds: Kind[] }[] = [
  { label: "Style", kinds: [KINDS.classes] },
  { label: "Weight", kinds: [KINDS.weights] },
  { label: "Width", kinds: [KINDS.widths, KINDS.styles] },
  { label: "Language", tip: "Fonts that can set every language you pick", kinds: [KINDS.langs] },
  { label: "Features", tip: "Fonts that have every feature you pick", kinds: [KINDS.features] },
  { label: "Foundry", kinds: [KINDS.foundries] },
  { label: "Licence", kinds: [KINDS.licences, KINDS.formats] },
];

function toggle(filter: Filter, kind: Kind, value: string) {
  const v = kind.numeric ? Number(value) : value;
  const list = filter[kind.key] as (string | number)[];
  set({
    filter: { ...filter, [kind.key]: list.includes(v) ? list.filter((x) => x !== v) : [...list, v] },
    cursor: null,
  });
}

function List({ kinds, tip }: { kinds: Kind[]; tip?: string }) {
  const filter = useStore((s) => s.filter);
  const { data } = useFacets(filter.scope, true);
  const langs = useLanguages().data ?? [];
  const [find, setFind] = useState("");
  const groups = useMemo(
    () =>
      kinds.map((k) => {
        const counts: Record<string, number> = data?.[k.facet] ?? {};
        const chosen = (filter[k.key] as (string | number)[]).map(String);
        const values = [...new Set([...Object.keys(counts), ...chosen])].map((v) => ({
          v,
          name: k.name(v, langs),
          count: counts[v] ?? 0,
        }));
        const order = k.order;
        values.sort((a, b) =>
          order
            ? order.indexOf(a.v) - order.indexOf(b.v)
            : k.key === "foundries"
              ? b.count - a.count
              : a.name.localeCompare(b.name),
        );
        return { k, chosen, values };
      }),
    [kinds, data, langs, filter],
  );
  const long = groups.some((g) => g.values.length > 12);
  const q = find.trim().toLowerCase();
  return (
    <>
      {long && (
        <div className="p-2 pb-1">
          <input
            // biome-ignore lint/a11y/noAutofocus: the field is what the user opened the list for
            autoFocus
            className="field w-full"
            placeholder="Find in this list"
            aria-label="Find in this list"
            value={find}
            onChange={(e) => setFind(e.target.value)}
          />
        </div>
      )}
      {tip && <p className="px-3 pt-1.5 text-12 text-soft">{tip}</p>}
      <div className="min-h-0 overflow-y-auto p-1">
        {!data && <p className="p-3 text-soft">Counting…</p>}
        {groups.map(({ k, chosen, values }, i) => (
          <div key={k.key} className={cx(i > 0 && "mt-1 border-rule border-t pt-1")}>
            {values
              .filter((v) => v.name.toLowerCase().includes(q))
              .slice(0, 400)
              .map((v) => (
                <label key={v.v} className="menu-item hover:bg-wash">
                  <input
                    type="checkbox"
                    className="accent-[var(--blue)]"
                    checked={chosen.includes(v.v)}
                    onChange={() => toggle(filter, k, v.v)}
                  />
                  <span className="min-w-0 flex-1 truncate" title={v.name}>
                    {v.name}
                  </span>
                  <span className="pl-3 text-12 text-faint">{n(v.count)}</span>
                </label>
              ))}
          </div>
        ))}
        {data && groups.every((g) => !g.values.some((v) => v.name.toLowerCase().includes(q))) && (
          <p className="p-3 text-soft">{q ? "Nothing in this list matches." : "None of these fonts say."}</p>
        )}
      </div>
    </>
  );
}

export function Filters() {
  const filter = useStore((s) => s.filter);
  const langs = useLanguages().data ?? [];
  const chips = Object.values(KINDS as Record<string, Kind>).flatMap((k) =>
    (filter[k.key] as (string | number)[]).map((v) => ({ k, v: String(v), name: k.name(String(v), langs) })),
  );
  return (
    <>
      <div className="order-2 flex flex-wrap items-center gap-x-0.5 gap-y-1 @max-[640px]:order-3 @max-[640px]:-ml-1.5 @max-[640px]:basis-full @max-[640px]:gap-x-0 @max-[640px]:[&_svg]:hidden">
        {BUTTONS.map((b) => {
          const used = b.kinds.reduce((s, k) => s + filter[k.key].length, 0);
          return (
            <Pop
              key={b.label}
              width={280}
              trigger={
                <button
                  type="button"
                  className={cx("btn h-6! gap-0.5! px-1.5! text-12", used > 0 && "border-blue! text-blue!")}
                  data-plain={used === 0 || undefined}
                >
                  {b.label}
                  {used > 0 && <b>{used}</b>}
                  <IconChevronDown size={12} />
                </button>
              }
            >
              {() => <List kinds={b.kinds} tip={b.tip} />}
            </Pop>
          );
        })}
      </div>
      {filterCount(filter) > 0 && (
        <div className="order-4 flex basis-full flex-wrap items-center gap-1">
          {filter.text.trim() && (
            <Chip name={`“${filter.text.trim()}”`} remove={() => set({ filter: { ...filter, text: "" } })} />
          )}
          {chips.map((c) => (
            <Chip key={`${c.k.key}${c.v}`} name={c.name} remove={() => toggle(filter, c.k, c.v)} />
          ))}
          <Button
            plain
            className="h-6! px-2! text-12"
            onClick={() => set({ filter: { ...emptyFilter(filter.scope) } })}
          >
            Clear
          </Button>
          <Button plain className="h-6! px-2! text-12" onClick={saveCollection}>
            Save as smart collection
          </Button>
        </div>
      )}
    </>
  );
}

function Chip({ name, remove }: { name: string; remove: () => void }) {
  return (
    <span className="flex h-6 max-w-[260px] items-center gap-1 rounded-[3px] bg-wash pl-2 text-12 text-blue">
      <span className="truncate">{name}</span>
      <button
        type="button"
        className="grid h-6 w-5 place-items-center hover:text-ink"
        aria-label={`Remove filter ${name}`}
        onClick={remove}
      >
        <IconX size={12} />
      </button>
    </span>
  );
}
