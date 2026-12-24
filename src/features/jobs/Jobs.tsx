// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  IconAlertTriangle,
  IconCheck,
  IconChevronDown,
  IconFileAlert,
  IconFileText,
  IconPlus,
  IconX,
} from "@tabler/icons-react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useRef } from "react";
import { Button, Empty, Failed, IconButton, MenuButton, Pop, Sample, Waiting } from "@/components/ui";
import { attempt, copy, newProject, refresh, turnOn } from "@/lib/actions";
import { errorOf, useRows } from "@/lib/data";
import { cx, plainName, plural } from "@/lib/format";
import { type Ask, type Candidate, ipc, type JobView, type Ruling } from "@/lib/ipc";
import {
  addFiles,
  choose,
  dropFile,
  edit,
  fill,
  getReady,
  lookAgain,
  nameOf,
  putAway,
  remove,
  USES,
} from "@/lib/jobs";
import { get, set, show, useStore } from "@/lib/store";
import { OS } from "@/lib/system";
import { Families } from "../pairing/FacePicker";
import { lineOf, Register } from "./Register";

/** Files dropped while a job is open join it. Otherwise they start one. */
export async function jobFrom(paths?: string[]) {
  const { bench, job } = get();
  await attempt(async () =>
    addFiles(paths ?? (await ipc.pickDocuments()), paths && bench === "jobs" ? job : 0),
  );
}
export async function openSample() {
  set({ bench: "jobs", working: "Opening the sample client’s files…" });
  await attempt(async () => {
    const id = await ipc.sampleJob();
    set({ job: id, ask: "" });
    await refresh();
  });
  set({ working: "" });
}

export function Jobs() {
  const id = useStore((s) => s.job);
  const { data: jobs, error } = useQuery({ queryKey: ["jobs"], queryFn: ipc.jobs });
  const known = !jobs || jobs.some((j) => j.id === id);
  return (
    <section aria-label="Jobs" className="flex min-w-0 flex-1 flex-col bg-front">
      {error ? (
        <Failed error={errorOf(error)} retry={() => void refresh()} />
      ) : !jobs ? (
        <Waiting text="Opening your jobs…" />
      ) : id && known ? (
        <Open id={id} />
      ) : jobs.length ? (
        <List />
      ) : (
        <First />
      )}
    </section>
  );
}

/** This part has its own Stop, in the status bar. */
export const SAMPLE_FONTS = "Reading the sample fonts…";
const Working = () => {
  const working = useStore((s) => s.working);
  return (
    <div className={cx("flex items-center gap-3", working && "py-2")}>
      <p aria-live="polite" className="text-blue">
        {working}
      </p>
      {working && working !== SAMPLE_FONTS && (
        <button type="button" className="link" onClick={() => void attempt(ipc.jobHalt)}>
          Stop
        </button>
      )}
    </div>
  );
};

function First() {
  const working = useStore((s) => !!s.working);
  return (
    <div className="grid flex-1 place-items-center overflow-auto p-8">
      <div className="w-full max-w-[620px]">
        <h2 className="text-20 font-semibold">Open a client’s files with the right fonts</h2>
        <p className="mt-2 text-soft">
          Add their InDesign, Illustrator, Photoshop, PDF, Word, PowerPoint or SVG files, or drop them here.
          Nothing leaves this PC.
        </p>
        <dl className="mt-6 grid grid-cols-[auto_1fr] gap-x-6 gap-y-3 border-brass-dim border-y py-4">
          <dt className="font-semibold">Get ready</dt>
          <dd className="text-soft">
            Turns on exactly the fonts those files need, and turns them off again later.
          </dd>
          <dt className="font-semibold">Fill gaps</dt>
          <dd className="text-soft">
            Reads the letters inside a PDF proof and finds the closest font you own, measured on the client’s
            own words.
          </dd>
          <dt className="font-semibold">Hand over</dt>
          <dd className="text-soft">
            Checks each licence, then packs a font report and the files you may send.
          </dd>
        </dl>
        <div className="mt-6 flex flex-wrap gap-2">
          <Button main busy={working} onClick={() => void jobFrom()}>
            Choose the client’s files
          </Button>
          <Button busy={working} onClick={() => void openSample()}>
            Try the sample job
          </Button>
        </div>
        <Working />
      </div>
    </div>
  );
}

function List() {
  const { data: jobs = [] } = useQuery({ queryKey: ["jobs"], queryFn: ipc.jobs });
  const working = useStore((s) => !!s.working);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex flex-wrap items-center gap-2 border-rule border-b px-5 py-3">
        <h2 className="flex-1 text-20 font-semibold">Jobs</h2>
        {!jobs.some((j) => j.sample) && (
          <Button plain busy={working} onClick={() => void openSample()}>
            Try the sample job
          </Button>
        )}
        <Button main busy={working} onClick={() => void jobFrom()}>
          <IconPlus size={15} /> New job
        </Button>
      </header>
      <div className="px-5">
        <Working />
      </div>
      <ul className="min-h-0 flex-1 overflow-y-auto">
        {jobs.map((j) => (
          <li key={j.id} className="flex items-center border-rule border-b pr-4 hover:bg-hover">
            <button
              type="button"
              className="flex min-h-14 min-w-0 flex-1 items-center gap-4 py-2 pl-5 text-left"
              onClick={() => set({ job: j.id, ask: "" })}
            >
              <span className="min-w-0 flex-1">
                <span className="block truncate text-15 font-semibold">{j.name}</span>
                <span className="block truncate text-soft">
                  {[j.client, plural(j.files, "file"), plural(j.fonts, "font")].filter(Boolean).join(", ")}
                </span>
              </span>
              <span className={j.missing ? "text-red" : j.ready ? "text-blue" : "text-soft"}>
                {j.missing ? `${j.missing} missing` : j.ready ? "Fonts are on" : "Nothing missing"}
              </span>
            </button>
            <IconButton label={`Delete ${j.name}`} onClick={() => void remove(j.id, j.name)}>
              <IconX size={14} />
            </IconButton>
          </li>
        ))}
      </ul>
    </div>
  );
}

const ORDER: Ask["status"][] = ["missing", "swapped", "library", "on", "windows"];

function Open({ id }: { id: number }) {
  const { data: j, error } = useQuery({
    queryKey: ["job", id],
    queryFn: () => ipc.job(id),
    placeholderData: keepPreviousData,
  });
  const at = useStore((s) => s.ask);
  const working = useStore((s) => !!s.working);
  // Fonts that arrive while the job is open may be the ones it lacks, or closer to them.
  const scanning = useStore((s) => !!s.scan);
  const was = useRef(scanning);
  const gaps = !!j?.asks.some((a) => a.status === "missing" || a.swap);
  useEffect(() => {
    if (was.current && !scanning && gaps)
      void ipc.jobMatch(id, null).then(
        () => refresh(),
        () => {},
      );
    was.current = scanning;
  }, [scanning, gaps, id]);
  if (error) return <Failed error={errorOf(error)} retry={() => void refresh()} />;
  if (!j) return <Waiting text="Opening the job…" />;
  const asks = [...j.asks].sort((a, b) => ORDER.indexOf(a.status) - ORDER.indexOf(b.status));
  const ask = asks.find((a) => a.key === at) ?? asks[0];
  const missing = asks.filter((a) => a.status === "missing");
  const offered = missing.filter((a) => a.offer);
  const next = offered.length ? "fill" : j.ready ? "hand" : "ready";
  return (
    <>
      <header className="border-rule border-b px-5 pt-3 pb-3">
        <div className="flex flex-wrap items-start gap-x-6 gap-y-2">
          <div className="min-w-[240px] flex-1">
            <h2 className="flex min-w-0 items-center gap-1 text-20 leading-7 font-semibold">
              <button type="button" className="link shrink-0" onClick={() => set({ job: 0, ask: "" })}>
                Jobs
              </button>
              <span aria-hidden="true" className="text-faint">
                /
              </span>
              <span className="truncate" title={j.name}>
                {j.name}
              </span>
            </h2>
            <Summary j={j} missing={missing.length} />
          </div>
          <div className="flex flex-wrap gap-2">
            {offered.length > 0 && (
              <Button main busy={working} onClick={() => void fill(j.id)}>
                Use the closest for {plural(offered.length, "missing font")}
              </Button>
            )}
            <Button
              main={next === "ready"}
              busy={working}
              disabled={!asks.length}
              onClick={() => void (j.ready ? putAway(j) : getReady(j))}
            >
              {j.ready ? "Put fonts away" : "Get fonts ready"}
            </Button>
            <Button
              main={next === "hand"}
              busy={working}
              disabled={!asks.length}
              onClick={() => show({ type: "handover", job: j.id })}
            >
              Hand over…
            </Button>
            <More j={j} missing={missing} />
          </div>
        </div>
        <Files j={j} />
        {j.files
          .filter((f) => f.problem)
          .map((f) => (
            <p key={f.path} className="mt-1.5 text-red">
              {f.name} was not read. {f.problem}
            </p>
          ))}
        <Working />
      </header>
      {asks.length === 0 ? (
        <div className="flex-1">
          {!working && (
            <Empty
              title={j.files.length ? "No fonts named in these files" : "This job has no files"}
              text={
                j.files.length
                  ? "They may hold only pictures, or text that was turned into shapes. Add another file of the same job."
                  : "Add the client’s files, or drop them on this window."
              }
            >
              <Button onClick={() => void attempt(async () => addFiles(await ipc.pickDocuments(), j.id))}>
                Add files
              </Button>
            </Empty>
          )}
        </div>
      ) : (
        <div className="flex min-h-0 flex-1">
          <div className="flex w-[clamp(250px,32%,400px)] shrink-0 flex-col border-rule border-r">
            <AskList asks={asks} current={ask?.key} />
          </div>
          <div className="min-w-0 flex-1 overflow-y-auto">
            {ask && <Detail key={`${j.id}${ask.key}`} j={j} ask={ask} />}
          </div>
        </div>
      )}
    </>
  );
}

function Summary({ j, missing }: { j: JobView; missing: number }) {
  const worst = j.asks.flatMap((a) => a.rulings).filter((r) => r.verdict === "no").length;
  const swapped = j.asks.filter((a) => a.status === "swapped").length;
  const text = !j.asks.length
    ? ""
    : missing
      ? `${plural(missing, "font")} of ${j.asks.length} missing.`
      : j.ready
        ? `Every font is on${swapped ? `, ${swapped} of them ${swapped === 1 ? "a stand-in" : "stand-ins"}` : ""}. Open the files now.`
        : swapped
          ? `${plural(swapped, "font")} replaced by a stand-in, ${j.asks.length > swapped ? "the rest here" : "none of the originals here"}.`
          : "Every font is here.";
  return (
    <p className="mt-0.5 text-soft">
      {j.client && <span>{j.client}. </span>}
      <span className={missing ? "text-red" : undefined}>{text}</span>
      {worst > 0 && <span> {plural(worst, "use")} not allowed by a licence.</span>}
    </p>
  );
}

function More({ j, missing }: { j: JobView; missing: Ask[] }) {
  const faces = [...new Set(j.asks.flatMap((a) => (a.swap?.face ? [a.swap.face] : a.faces)))];
  const name = (label: string, value: string, run: (v: string) => Promise<unknown>) =>
    show({
      type: "name",
      title: label,
      label: "Name",
      value,
      action: "Save",
      run: async (v) => {
        await run(v);
      },
    });
  return (
    <MenuButton
      label="More for this job"
      align="end"
      items={() => [
        { label: "Rename job…", run: () => name("Rename job", j.name, (v) => edit(j, { name: v })) },
        { label: "Set the client…", run: () => name("Client", j.client, (v) => edit(j, { client: v })) },
        { line: true },
        {
          label: "Read all files again",
          run: () =>
            void addFiles(
              j.files.map((f) => f.path),
              j.id,
            ),
        },
        {
          label: "Look for stand-ins again",
          run: () => void lookAgain(j.id),
        },
        {
          label: "Copy the missing names",
          disabled: !missing.length,
          run: () => void copy(missing.map((a) => a.name).join("\n"), "the names of the missing fonts"),
        },
        {
          label: "Make a project of these fonts…",
          disabled: !faces.length,
          run: () => newProject(faces, j.name),
        },
        ...(j.handovers[0]
          ? [
              {
                label: "Open the last handover",
                run: () => void attempt(() => ipc.openHandover(j.id)),
              },
            ]
          : []),
        { line: true },
        { label: "Delete job", danger: true, run: () => void remove(j.id, j.name) },
      ]}
    >
      More <IconChevronDown size={13} className="text-faint" />
    </MenuButton>
  );
}

function Files({ j }: { j: JobView }) {
  return (
    <ul className="mt-2 flex flex-wrap items-center gap-1.5" aria-label="Files in this job">
      {j.files.map((f) => {
        const note = f.problem
          ? f.problem
          : f.state === "gone"
            ? "The file is no longer there. What was read from it is kept."
            : f.state === "changed"
              ? "The file changed since it was read."
              : `${f.kind}\n${f.path}`;
        const bad = !!f.problem || f.state !== "same";
        return (
          <li
            key={f.path}
            className={cx(
              "flex h-7 items-center rounded-[3px] border pl-2",
              bad ? "border-red" : "border-rule",
            )}
          >
            {bad ? (
              <IconFileAlert size={15} className="shrink-0 text-red" aria-hidden="true" />
            ) : (
              <IconFileText size={15} className="shrink-0 text-soft" aria-hidden="true" />
            )}
            <span className="max-w-[240px] truncate pl-1.5" title={note}>
              {f.name}
            </span>
            {bad && (
              <span className="pl-1.5 text-12 text-red">
                {f.problem ? "not read" : f.state === "gone" ? "not found" : "changed"}
              </span>
            )}
            {f.state === "changed" && (
              <button type="button" className="link pl-1.5" onClick={() => void addFiles([f.path], j.id)}>
                Read again
              </button>
            )}
            <IconButton
              label={`Take ${f.name} out of the job`}
              className="h-6! w-6!"
              onClick={() => void dropFile(j.id, f.path)}
            >
              <IconX size={12} />
            </IconButton>
          </li>
        );
      })}
      <li>
        <Button plain onClick={() => void attempt(async () => addFiles(await ipc.pickDocuments(), j.id))}>
          <IconPlus size={14} /> Add files
        </Button>
      </li>
    </ul>
  );
}

function status(a: Ask): { text: string; tone: string } {
  switch (a.status) {
    case "missing":
      return { text: "Missing", tone: "text-red" };
    case "swapped":
      return { text: a.swap?.face ? `${a.swap.label} stands in` : `${a.swap?.label} is gone`, tone: "" };
    case "library":
      return { text: "In your library, off", tone: "text-soft" };
    case "on":
      return { text: "On", tone: "text-blue" };
    case "windows":
      return { text: `In ${OS}`, tone: "text-soft" };
  }
}
const worst = (r: Ruling[]) =>
  r.some((x) => x.verdict === "no") ? "no" : r.some((x) => x.verdict === "check") ? "check" : null;

function AskList({ asks, current }: { asks: Ask[]; current?: string }) {
  const scanning = useStore((x) => !!x.scan);
  const move = (e: React.KeyboardEvent) => {
    const way = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!way) return;
    e.preventDefault();
    const i = asks.findIndex((a) => a.key === current) + way;
    const to = asks[Math.max(0, Math.min(asks.length - 1, i))];
    if (!to) return;
    set({ ask: to.key });
    document.getElementById(`ask-${to.key}`)?.focus();
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the buttons inside take the focus, the list only hears the arrows
    <div className="min-h-0 flex-1 overflow-y-auto" onKeyDown={move}>
      <h3 className="px-5 pt-3 pb-1.5 text-12 text-soft">Fonts these files need</h3>
      {scanning && (
        <p className="px-5 pb-2 text-12">Still reading your fonts. This list updates when that is done.</p>
      )}
      <ul>
        {asks.map((a) => {
          const s = status(a);
          const w = worst(a.rulings);
          return (
            <li key={a.key}>
              <button
                type="button"
                id={`ask-${a.key}`}
                className="ask-row"
                aria-current={a.key === current || undefined}
                tabIndex={a.key === current ? 0 : -1}
                onClick={() => set({ ask: a.key })}
              >
                <span className="block truncate font-semibold" title={a.name}>
                  {plainName(a.name)}
                </span>
                <span className="flex items-center gap-1.5">
                  <span className={cx("min-w-0 truncate", s.tone)}>{s.text}</span>
                  {a.versions && <Flag>other version</Flag>}
                  {w && <Flag bad={w === "no"}>{w === "no" ? "licence says no" : "check licence"}</Flag>}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
const Flag = ({ children, bad }: { children: ReactNode; bad?: boolean }) => (
  <span className={cx("ml-auto flex shrink-0 items-center gap-1 text-12", bad ? "text-red" : "text-soft")}>
    <IconAlertTriangle size={13} aria-hidden="true" />
    {children}
  </span>
);

const signed = (v: number) => `${Math.abs(v).toFixed(1)}%`;

/** What a comparison means for the layout, in one sentence. */
export function meaning(c: Candidate): string {
  const a = c.alike;
  if (a.sameWidths) return "Every letter is as wide, so no line breaks differently.";
  if (a.longer === null) return c.why || "No letters to compare.";
  if (Math.abs(a.longer) < 0.05) return "Text keeps its length.";
  return `Text runs ${signed(a.longer)} ${a.longer > 0 ? "longer" : "shorter"}. Set it at ${a.size?.toFixed(1)}% to keep the length.`;
}
const weight = (c: Candidate) => (c.alike.wght ? `, weight ${c.alike.wght}` : "");

function Detail({ j, ask }: { j: JobView; ask: Ask }) {
  const { data: d, error } = useQuery({
    queryKey: ["ask", j.id, ask.key],
    queryFn: () => ipc.jobDetail(j.id, ask.key),
  });
  if (error) return <Failed error={errorOf(error)} retry={() => void refresh()} />;
  if (!d) return <Waiting text="Setting the letters…" />;
  const shaped = ask.shapes > 0;
  const text = shaped
    ? lineOf(d.words, d.letters)
    : d.words.slice(0, 34).replace(/ \S*$/, "") || "Hamburgefonstiv";
  const where = ask.files.map((i) => j.files[i]?.name).filter(Boolean);
  const own = ask.status !== "missing" && ask.status !== "swapped";
  const listed = d.offers.some((c) => c.ident === ask.swap?.ident);
  const used = ask.swap ?? ask.check;
  return (
    <div className="mx-auto max-w-[980px] px-6 pt-4 pb-10">
      <h3 className="text-20 leading-7 font-semibold break-words" title={ask.name}>
        {plainName(ask.name)}
      </h3>
      <p className="text-soft">
        Used in {where.join(", ")}.
        {ask.near.length > 0 && ` You have other styles of this family: ${ask.near.join(", ")}.`}
      </p>

      {shaped && (own || (ask.swap && !listed)) && (
        <figure className="proof mt-4">
          <Register
            text={text}
            letters={d.letters}
            face={used?.face ?? null}
            wght={used?.alike.wght ?? null}
            name={used?.label ?? ""}
          />
          <Key source={d.source} name={used?.face ? `${used.label}${weight(used)}` : ""} />
        </figure>
      )}

      {ask.status === "swapped" && ask.swap && !listed && (
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <p className="min-w-[220px] flex-1">
            <strong>{ask.swap.label}</strong> stands in{weight(ask.swap)}.{" "}
            {ask.swap.face ? meaning(ask.swap) : "It has left your library. Choose another font."}
          </p>
          <Button onClick={() => void choose(j.id, ask.key, null, ask.swap?.label ?? "")}>
            Remove stand-in
          </Button>
        </div>
      )}
      {own && <Same ask={ask} />}

      {(ask.status === "missing" || ask.status === "swapped") && (
        <section aria-labelledby="closest" className="mt-6">
          <div className="flex flex-wrap items-end gap-3 border-brass-dim border-b pb-2">
            <div className="min-w-[240px] flex-1">
              <h4 id="closest" className="text-15 font-semibold">
                Closest fonts you have
              </h4>
              <p className="text-soft">
                {shaped
                  ? `Compared on ${plural(ask.letters, "letter")} from the client’s proof.`
                  : ask.letters
                    ? "The proof gives only letter widths, not shapes, so these are matched by width."
                    : "Matched by name and description only."}
              </p>
            </div>
            <Pop
              width={300}
              align="end"
              trigger={
                <button type="button" className="btn">
                  Choose another font <IconChevronDown size={13} className="text-faint" />
                </button>
              }
            >
              {(close) => (
                <Families
                  choose={(id) => {
                    close();
                    void choose(j.id, ask.key, id);
                  }}
                />
              )}
            </Pop>
          </div>
          {!ask.letters && (
            <p className="mt-3 border-brass border-l-2 pl-3">
              Add a PDF of the same work. A proof usually carries the letters of its fonts, and Typechest can
              then find the closest match by shape.{" "}
              <button
                type="button"
                className="link"
                onClick={() => void attempt(async () => addFiles(await ipc.pickDocuments(), j.id))}
              >
                Add a PDF
              </button>
            </p>
          )}
          {d.offers.length === 0 && !ask.compared && (
            <p className="flex items-center gap-3 py-6">
              <span className="text-soft">The search was stopped before this font.</span>
              <Button onClick={() => void lookAgain(j.id)}>Look for stand-ins</Button>
            </p>
          )}
          {d.offers.length === 0 && ask.compared && (
            <p className="py-6 text-soft">
              Nothing in your library is close enough to suggest. Choose a font yourself, or ask the client
              for the file “{ask.name}”.
            </p>
          )}
          {shaped && d.offers.length > 0 && (
            <Key source={d.source} name="The font you own, printed over them" />
          )}
          <ol>
            {d.offers.map((c) => (
              <Offer
                key={c.ident}
                c={c}
                onRemove={() => void choose(j.id, ask.key, null, c.label)}
                chosen={ask.swap?.ident === c.ident}
                onChoose={() => void choose(j.id, ask.key, c.face, c.label)}
              >
                {shaped ? (
                  <Register
                    text={text}
                    letters={d.letters}
                    face={c.face}
                    wght={c.alike.wght}
                    name={c.label}
                  />
                ) : (
                  c.face !== null && <Sample id={c.face} text={text} size={34} fit={16} className="block" />
                )}
              </Offer>
            ))}
          </ol>
        </section>
      )}

      {ask.label && <Rights j={j} ask={ask} />}
    </div>
  );
}

const Key = ({ source, name }: { source: string | null; name: string }) => (
  <figcaption className="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-12 text-soft">
    <span className="flex items-center gap-1.5">
      <i className="swatch reg-own" /> The client’s letters, from {source}
    </span>
    {name && (
      <span className="flex items-center gap-1.5">
        <i className="swatch reg-new" /> {name}
      </span>
    )}
  </figcaption>
);

function Offer({
  c,
  chosen,
  onChoose,
  onRemove,
  children,
}: {
  c: Candidate;
  chosen: boolean;
  onChoose: () => void;
  onRemove: () => void;
  children: ReactNode;
}) {
  return (
    <li className="border-rule border-b py-3">
      <div className="proof">{children}</div>
      <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1">
        <div className="min-w-[230px] flex-1">
          <p>
            <strong>{c.label}</strong>
            {weight(c)}
            {c.alike.shape !== null && (
              <span className="text-soft">, {Math.round(c.alike.shape)}% overlap</span>
            )}
          </p>
          <p className="text-soft">
            {meaning(c)}
            {c.why && c.alike.longer !== null && ` ${c.why}`}
          </p>
          {c.alike.lacks && <p className="text-red">Has no {[...c.alike.lacks].slice(0, 12).join(" ")}</p>}
        </div>
        {chosen ? (
          <>
            <span className="flex items-center gap-1.5 font-semibold text-blue">
              <IconCheck size={15} aria-hidden="true" /> Stands in
            </span>
            <Button onClick={onRemove}>
              Remove <span className="sr-only">{c.label}</span>
            </Button>
          </>
        ) : (
          <Button disabled={c.face === null} onClick={onChoose}>
            {c.face === null ? "No longer in your library" : "Use"}
            <span className="sr-only">{c.label}</span>
          </Button>
        )}
      </div>
    </li>
  );
}

/** For a font of the right name: is it really the same one? */
function Same({ ask }: { ask: Ask }) {
  const { data: rows } = useRows(ask.faces);
  const off = rows?.filter((r) => !r.active) ?? [];
  const c = ask.check;
  const same = c && (c.alike.shape ?? 0) >= 97.5 && Math.abs(c.alike.longer ?? 0) < 0.3;
  return (
    <div className="mt-3 space-y-2">
      <div className="flex flex-wrap items-center gap-3">
        <p className="min-w-[220px] flex-1">
          {ask.status === "windows" ? `${OS} has this font, so nothing needs to be turned on.` : null}
          {ask.status === "on" ? "This font is on." : null}
          {ask.status === "library" ? "You own this font. It is off now." : null}
          {c &&
            (same
              ? " Its letters match the client’s proof."
              : ` The name is right, but the letters differ from the client’s proof. ${meaning(c)}`)}
        </p>
        {off.length > 0 && ask.status === "library" && (
          <Button onClick={() => void turnOn(off.map((r) => r.id))}>
            Turn on {off.length === 1 ? "this font" : plural(off.length, "style")}
          </Button>
        )}
      </div>
      {ask.versions && (
        <p className="border-brass border-l-2 pl-3">
          The client used version {ask.versions[0]}, you have {ask.versions[1]}. Lines may break differently.
          Ask for their file if the layout must not move.
        </p>
      )}
    </div>
  );
}

const VERDICT = {
  yes: { text: "Allowed", tone: "text-soft", icon: <IconCheck size={15} aria-hidden="true" /> },
  check: { text: "Check first", tone: "", icon: <IconAlertTriangle size={15} aria-hidden="true" /> },
  no: { text: "Not allowed", tone: "text-red", icon: <IconX size={15} aria-hidden="true" /> },
} as const;

function Rights({ j, ask }: { j: JobView; ask: Ask }) {
  return (
    <section aria-labelledby="rights" className="mt-8">
      <div className="flex flex-wrap items-end gap-3 border-brass-dim border-b pb-2">
        <div className="min-w-[240px] flex-1">
          <h4 id="rights" className="text-15 font-semibold">
            Licence
          </h4>
          <p className="text-soft">
            {ask.label ? `What ${ask.label} may be used for.` : "Choose a font first."}
          </p>
        </div>
        {ask.family && (
          <Button
            onClick={() => show({ type: "owned", family: ask.family ?? "", name: ask.label ?? ask.name })}
          >
            Note your licence…
          </Button>
        )}
      </div>
      <fieldset className="mt-3 flex flex-wrap gap-x-5 gap-y-1.5">
        <legend className="mb-1 text-12 text-soft">This job will be used as</legend>
        {USES.map((u) => (
          <label key={u.id} className="flex min-h-6 items-center gap-1.5" title={u.hint}>
            <input
              type="checkbox"
              checked={j.uses.includes(u.id)}
              onChange={(e) =>
                void edit(j, {
                  uses: e.target.checked ? [...j.uses, u.id] : j.uses.filter((x) => x !== u.id),
                })
              }
            />
            {u.name}
          </label>
        ))}
      </fieldset>
      {ask.label && (
        <dl className="mt-3">
          {ask.rulings.map((r) => {
            const v = VERDICT[r.verdict];
            return (
              <div key={r.use} className="flex flex-wrap gap-x-4 gap-y-0.5 border-rule border-t py-2">
                <dt className="w-[150px] font-semibold">{nameOf(r.use)}</dt>
                <dd className={cx("flex w-[110px] items-center gap-1.5", v.tone)}>
                  {v.icon}
                  {v.text}
                </dd>
                <dd className="min-w-[220px] flex-1">{r.why}</dd>
              </div>
            );
          })}
        </dl>
      )}
      <p className="mt-2 text-12 text-soft">
        Read from the font file and your own notes. This is a check, not legal advice.
      </p>
    </section>
  );
}
