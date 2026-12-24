// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { Button, Empty, Failed, Waiting } from "@/components/ui";
import { attempt, refresh, say, setAside, toCompare, turnOff } from "@/lib/actions";
import { errorOf } from "@/lib/data";
import { cx, fileName, n, ORIGINS, parentPath, plural, shortVersion } from "@/lib/format";
import { type CopyGroup, type FontCopy, ipc, type Checkup as Report, type Sick } from "@/lib/ipc";
import { go, set } from "@/lib/store";
import { OS, SHOW_FILE } from "@/lib/system";

type Part = "damaged" | "flawed" | "duplicates" | "clashes";
const PARTS: { id: Part; name: string; text: string; good: string }[] = [
  {
    id: "damaged",
    name: "Damaged",
    text: "These files could not be read safely, so they stay off. Get a fresh copy from where you bought or downloaded them.",
    good: "Every font file can be read.",
  },
  {
    id: "clashes",
    name: "Clashes",
    text: "Different files that call themselves the same font. Programs pick one at random when both are on, so keep only one turned on.",
    good: "No two fonts share a name.",
  },
  {
    id: "duplicates",
    name: "Exact copies",
    text: "The same file in more than one place. Tick the copies you do not need and move them to a folder you choose. Typechest always leaves one behind and deletes nothing.",
    good: "Every font file is stored once.",
  },
  {
    id: "flawed",
    name: "Small faults",
    text: "These work, but something in the file is not right. Where a safe fix exists you can save a corrected copy beside the original.",
    good: "No faults found.",
  },
];

export function Checkup() {
  const { data, error, refetch, isFetching } = useQuery({ queryKey: ["checkup"], queryFn: ipc.checkup });
  const [part, setPart] = useState<Part | null>(null);
  if (error) return <Failed error={errorOf(error)} retry={() => void refetch()} />;
  if (!data)
    return (
      <section className="min-w-0 flex-1 bg-front">
        <Waiting text="Checking every font" />
      </section>
    );
  if (!data.checked && !data.damaged.length)
    return (
      <section aria-label="Check-up" className="min-w-0 flex-1 bg-front">
        <Empty
          title="Nothing to check yet"
          text="Add a folder of fonts first. Check-up then finds damaged files, clashes and exact copies."
        >
          <Button main onClick={() => go("cabinet")}>
            Go to the cabinet
          </Button>
        </Empty>
      </section>
    );
  const at =
    PARTS.find((p) => p.id === (part ?? PARTS.find((x) => data[x.id].length)?.id)) ??
    (PARTS[0] as (typeof PARTS)[0]);
  return (
    <section aria-label="Check-up" className="flex min-w-0 flex-1 bg-front">
      <div className="flex w-[220px] shrink-0 flex-col border-rule border-r p-1.5">
        {PARTS.map((p) => (
          <button
            key={p.id}
            type="button"
            className="side-row h-8!"
            aria-current={p === at || undefined}
            onClick={() => setPart(p.id)}
          >
            <span className="flex-1">{p.name}</span>
            <span
              className={cx(
                "font-normal",
                data[p.id].length ? (p.id === "damaged" ? "text-red" : "text-ink") : "text-faint",
              )}
            >
              {n(data[p.id].length)}
            </span>
          </button>
        ))}
        <p className="px-2.5 pt-3 text-12 text-soft">
          Checked {plural(data.checked, "font")}. Nothing is changed unless you press a button here.
        </p>
        <Button className="mx-2.5 mt-3" busy={isFetching} onClick={() => void refetch()}>
          Check again
        </Button>
      </div>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="border-rule border-b px-5 py-3.5">
          <h2 className="text-20 leading-7 font-semibold">{at.name}</h2>
          <p className="max-w-[640px] text-soft">{at.text}</p>
        </div>
        {!data[at.id].length ? (
          <Empty
            title={PARTS.some((p) => data[p.id].length) ? at.good : "Your library is in good order"}
            text={`Typechest looked at ${plural(data.checked, "font")} on this PC.`}
          />
        ) : at.id === "duplicates" ? (
          <Copies key="d" data={data} />
        ) : at.id === "clashes" ? (
          <Clashes data={data} />
        ) : (
          <SickList list={data[at.id]} />
        )}
      </div>
    </section>
  );
}

const PAGE = 200;
/** Long lists open a page at a time, so thousands of findings stay quick. */
function useShown<T>(list: T[]): [T[], ReactNode] {
  const [max, setMax] = useState(PAGE);
  return [
    list.slice(0, max),
    list.length > max ? (
      <div key="more" className="p-4 text-center">
        <Button onClick={() => setMax(max + PAGE)}>Show {n(Math.min(PAGE, list.length - max))} more</Button>
      </div>
    ) : null,
  ];
}

function SickList({ list }: { list: Sick[] }) {
  const [shown, more] = useShown(list);
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      {shown.map((s) => (
        <div key={`${s.file}-${s.face}`} className="flex items-center gap-4 border-rule border-b px-5 py-2.5">
          <div className="min-w-0 flex-1">
            <div className="truncate font-semibold">{s.label}</div>
            {s.problems.map((p) => (
              <div key={p.text}>{p.text}</div>
            ))}
            <div className="text-select truncate text-12 text-soft" title={s.path}>
              {s.path}
            </div>
          </div>
          {s.fixable && s.face !== null && (
            <Button
              title="Writes a new file with the checksums worked out again. The original stays."
              onClick={() =>
                void attempt(async () => {
                  const to = await ipc.saveRepaired(s.face as number);
                  if (!to) return;
                  await refresh();
                  say(`Saved ${fileName(to)}.`, {
                    action: { label: SHOW_FILE, run: () => void attempt(() => ipc.reveal(to)) },
                  });
                })
              }
            >
              Save corrected copy…
            </Button>
          )}
          <Button plain onClick={() => void attempt(() => ipc.reveal(s.path))}>
            {SHOW_FILE}
          </Button>
        </div>
      ))}
      {more}
    </div>
  );
}

const canMove = (c: FontCopy) => c.origin === "folder";
/** Keeps the copy that is on, then the oldest, and offers the others. */
export function spare(g: CopyGroup): number[] {
  const keep = [...g.copies].sort(
    (a, b) =>
      Number(canMove(a)) - Number(canMove(b)) || Number(b.active) - Number(a.active) || a.added - b.added,
  )[0];
  return g.copies.filter((c) => c !== keep && canMove(c)).map((c) => c.file);
}

function Copies({ data }: { data: Report }) {
  const [ticked, setTicked] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [shown, more] = useShown(data.duplicates);
  const all = data.duplicates.flatMap(spare);
  const live = ticked.filter((f) => data.duplicates.some((g) => g.copies.some((c) => c.file === f)));
  return (
    <>
      {data.duplicates.length > 0 && (
        <div className="flex items-center gap-2 border-rule border-b px-5 py-2.5">
          <Button
            main
            busy={busy}
            disabled={!live.length}
            onClick={() => {
              setBusy(true);
              void setAside(live).finally(() => {
                setBusy(false);
                setTicked([]);
              });
            }}
          >
            {live.length ? `Move ${plural(live.length, "copy", "copies")}…` : "Move ticked copies…"}
          </Button>
          <Button disabled={!all.length} onClick={() => setTicked(all)}>
            Tick all but one of each
          </Button>
          <Button plain disabled={!live.length} onClick={() => setTicked([])}>
            Untick all
          </Button>
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {shown.map((g) => {
          const left = g.copies.filter((c) => !live.includes(c.file)).length;
          return (
            <fieldset key={g.copies[0]?.file} className="border-rule border-b px-5 py-2.5">
              <legend className="contents">
                <span className="font-semibold">{g.label}</span>
              </legend>
              {g.copies.map((c) => {
                const on = live.includes(c.file);
                // The last copy cannot be ticked.
                const locked = !canMove(c) || (!on && left < 2);
                return (
                  <label key={c.file} className="flex h-7 items-center gap-2.5">
                    <input
                      type="checkbox"
                      className="accent-[var(--blue)]"
                      checked={on}
                      disabled={locked}
                      title={
                        !canMove(c)
                          ? `${OS} and sample fonts stay where they are`
                          : locked
                            ? "One copy always stays"
                            : undefined
                      }
                      onChange={() => setTicked(on ? live.filter((f) => f !== c.file) : [...live, c.file])}
                    />
                    <span
                      className={cx("min-w-0 truncate", on ? "text-soft line-through" : "")}
                      title={c.path}
                    >
                      {parentPath(c.path)}
                    </span>
                    <span className="shrink-0 text-12 text-faint">
                      {fileName(c.path)}
                      {c.active ? ", on" : ""}
                    </span>
                  </label>
                );
              })}
            </fieldset>
          );
        })}
        {more}
      </div>
    </>
  );
}

function Clashes({ data }: { data: Report }) {
  const [shown, more] = useShown(data.clashes);
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      {shown.map((g) => {
        const faces = g.copies.flatMap((c) => (c.face === null ? [] : [c.face]));
        const on = g.copies.filter((c) => c.active || c.origin === "windows");
        const newest = [...g.copies].sort((a, b) =>
          shortVersion(b.version).localeCompare(shortVersion(a.version), "en", { numeric: true }),
        )[0];
        const others = g.copies
          .filter((c) => c !== newest && c.active)
          .flatMap((c) => (c.face === null ? [] : [c.face]));
        return (
          <div key={faces.join()} className="border-rule border-b px-5 py-2.5">
            <div className="flex items-center gap-3">
              <span className="font-semibold">{g.label}</span>
              <span className={cx("flex-1 text-12", on.length > 1 ? "text-red" : "text-soft")}>
                {on.length > 1
                  ? `${on.length} are on now, so programs may pick either`
                  : on.length
                    ? "One is on, so nothing clashes now"
                    : "All are off, so nothing clashes now"}
              </span>
              {others.length > 0 && on.length > 1 && (
                <Button className="h-6! px-2! text-12" onClick={() => void turnOff(others)}>
                  Turn off the older ones
                </Button>
              )}
              <Button
                className="h-6! px-2! text-12"
                onClick={() => {
                  set({ compare: [] });
                  toCompare(faces);
                  go("compare");
                }}
              >
                Compare
              </Button>
            </div>
            <table className="mt-1 w-full table-fixed">
              <tbody>
                {g.copies.map((c) => (
                  <tr key={`${c.file}-${c.face}`} className="h-6">
                    <td className="truncate pr-3" title={c.path}>
                      {c.path}
                    </td>
                    <td className="w-[110px]">Version {shortVersion(c.version)}</td>
                    <td className="w-[90px] text-soft">{plural(c.glyphs, "glyph")}</td>
                    <td className={cx("w-[80px] text-right", c.active ? "text-blue" : "text-soft")}>
                      {c.origin === "windows" ? ORIGINS.windows : c.active ? "On" : "Off"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
      })}
      {more}
    </div>
  );
}
