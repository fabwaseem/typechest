// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconAlertTriangle, IconCheck } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Modal, Waiting } from "@/components/ui";
import { attempt, refresh } from "@/lib/actions";
import { fileName, plainName, plural } from "@/lib/format";
import { asError, type Handover, ipc, type Owned, type Use } from "@/lib/ipc";
import { edit, saveOwned, USES } from "@/lib/jobs";
import { show } from "@/lib/store";

const close = () => show(null);

const Line = ({ list, text }: { list: { key: string; name: string }[]; text: string }) =>
  list.length ? (
    <li className="flex gap-2">
      <IconAlertTriangle size={16} className="mt-0.5 shrink-0 text-red" aria-hidden="true" />
      <span>
        <strong>{list.map((a) => plainName(a.name)).join(", ")}</strong>: {text}
      </span>
    </li>
  ) : null;

export function HandoverDialog({ id }: { id: number }) {
  const { data: j } = useQuery({ queryKey: ["job", id], queryFn: () => ipc.job(id) });
  const [copies, setCopies] = useState(true);
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<Handover | null>(null);
  const [problem, setProblem] = useState("");
  if (!j) return <Waiting text="Opening the job…" />;
  const replaced = j.asks.filter((a) => a.status === "swapped").length;
  const missing = j.asks.filter((a) => a.status === "missing");
  const no = j.asks.filter((a) => a.rulings.some((r) => r.verdict === "no"));
  const check = j.asks.filter((a) => !no.includes(a) && a.rulings.some((r) => r.verdict === "check"));
  const swapped = j.asks.some((a) => a.swap) && j.files.some((f) => f.canCopy);
  const save = async () => {
    setBusy(true);
    setProblem("");
    try {
      const h = await ipc.jobHandover(id, copies && swapped);
      if (h) setMade(h);
      await refresh();
    } catch (e) {
      const x = asError(e);
      setProblem([x.message, x.hint].filter(Boolean).join(" "));
    }
    setBusy(false);
  };
  if (made)
    return (
      <Modal
        title="Handover saved"
        width={500}
        onClose={close}
        footer={
          <>
            <Button onClick={close}>Close</Button>
            <Button main onClick={() => void attempt(() => ipc.openHandover(id)).then(close)}>
              Open the folder
            </Button>
          </>
        }
      >
        <div className="space-y-2 p-4">
          <p className="font-semibold break-words">{fileName(made.folder)}</p>
          <p>
            It holds a font report as PDF and a list as CSV
            {made.sent ? `, and ${plural(made.sent, "font file")} with the licence of each` : ""}.
          </p>
          {made.kept > 0 && j.uses.includes("send") && (
            <p>{plural(made.kept, "font")} left out. The report says why for each one.</p>
          )}
        </div>
      </Modal>
    );
  return (
    <Modal
      title={`Hand over ${j.name}`}
      width={540}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button main busy={busy} onClick={() => void save()}>
            {busy ? "Saving…" : "Save handover…"}
          </Button>
        </>
      }
    >
      <div className="space-y-5 p-4">
        <fieldset>
          <legend className="pb-1.5 font-semibold">What will it be used for?</legend>
          {USES.map((u) => (
            <label key={u.id} className="flex min-h-7 items-center gap-2">
              <input
                type="checkbox"
                checked={j.uses.includes(u.id)}
                onChange={(e) =>
                  void edit(j, {
                    uses: e.target.checked ? [...j.uses, u.id] : j.uses.filter((x) => x !== u.id),
                  })
                }
              />
              <span className="w-[140px]">{u.name}</span>
              <span className="min-w-0 flex-1 text-soft">{u.hint}</span>
            </label>
          ))}
        </fieldset>
        <section aria-live="polite">
          <h3 className="pb-1.5 font-semibold">Before you send it</h3>
          <ul className="space-y-1.5">
            <Line list={missing} text="still missing, with no stand-in." />
            <Line list={no} text="a licence does not allow one of these uses." />
            <Line list={check} text="check the licence for one of these uses." />
            {!missing.length && !no.length && !check.length && (
              <li className="flex gap-2">
                <IconCheck size={16} className="mt-0.5 shrink-0" aria-hidden="true" />
                {replaced
                  ? `Nothing is missing, with ${plural(replaced, "stand-in")}. All are allowed for these uses.`
                  : "Every font is here and allowed for these uses."}
              </li>
            )}
          </ul>
        </section>
        <section>
          <h3 className="pb-1.5 font-semibold">What the folder holds</h3>
          <ul className="list-disc space-y-1 pl-5">
            <li>A font report (PDF) and a list for spreadsheets (CSV)</li>
            {j.uses.includes("send") && <li>The font files that may be passed on, with their licences</li>}
          </ul>
          {swapped && (
            <label className="mt-2 flex items-start gap-2">
              <input
                type="checkbox"
                className="mt-0.5"
                checked={copies}
                onChange={(e) => setCopies(e.target.checked)}
              />
              <span>
                Copies of the Word, PowerPoint and SVG files that use the stand-ins. The client’s files stay
                as they are.
              </span>
            </label>
          )}
        </section>
        {problem && (
          <p role="alert" className="text-red">
            {problem}
          </p>
        )}
      </div>
    </Modal>
  );
}

const NONE: Owned = { seller: "", order: "", seats: null, covers: ["pdf"], until: "", proof: "", note: "" };

export function OwnedDialog({ family, name }: { family: string; name: string }) {
  const { data } = useQuery({ queryKey: ["owned", family], queryFn: () => ipc.ownedLicence(family) });
  if (data === undefined) return null;
  return <OwnedForm family={family} name={name} old={data} />;
}

function OwnedForm({ family, name, old }: { family: string; name: string; old: Owned | null }) {
  const [o, setO] = useState(old ?? NONE);
  const [problem, setProblem] = useState("");
  const put = (x: Partial<Owned>) => setO((was) => ({ ...was, ...x }));
  const save = (next: Owned | null) =>
    saveOwned(family, name, next).then(close, (e) => {
      const x = asError(e);
      setProblem([x.message, x.hint].filter(Boolean).join(" "));
    });
  const text = (label: string, key: "seller" | "order", first?: boolean) => (
    <label className="min-w-[180px] flex-1">
      <span className="text-soft">{label}</span>
      <input
        className="field mt-1 w-full"
        data-first={first || undefined}
        maxLength={200}
        value={o[key]}
        onChange={(e) => put({ [key]: e.target.value })}
      />
    </label>
  );
  return (
    <Modal
      title={`Your licence for ${name}`}
      width={540}
      onClose={close}
      footer={
        <>
          {old && (
            <Button danger className="mr-auto" onClick={() => void save(null)}>
              Remove note
            </Button>
          )}
          <Button onClick={close}>Cancel</Button>
          <Button main type="submit" form="owned">
            Save
          </Button>
        </>
      }
    >
      <form
        id="owned"
        className="space-y-4 p-4"
        onSubmit={(e) => {
          e.preventDefault();
          void save(o);
        }}
      >
        <p className="text-soft">It applies to the whole family and stays on this PC.</p>
        <div className="flex flex-wrap gap-3">
          {text("Bought from", "seller", true)}
          {text("Order number", "order")}
        </div>
        <div className="flex flex-wrap gap-3">
          <label className="min-w-[180px] flex-1">
            <span className="text-soft">Computers it covers</span>
            <input
              type="number"
              min={1}
              max={100000}
              className="field mt-1 w-full"
              value={o.seats ?? ""}
              onChange={(e) =>
                put({ seats: e.target.value ? Math.max(1, Math.round(Number(e.target.value))) : null })
              }
            />
          </label>
          <label className="min-w-[180px] flex-1">
            <span className="text-soft">Ends on (empty if it does not)</span>
            <input
              type="date"
              className="field mt-1 w-full"
              value={o.until}
              onChange={(e) => put({ until: e.target.value })}
            />
          </label>
        </div>
        <fieldset>
          <legend className="pb-1 text-soft">It allows</legend>
          <div className="flex flex-wrap gap-x-5 gap-y-1">
            {USES.map((u) => (
              <label key={u.id} className="flex min-h-6 items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={o.covers.includes(u.id)}
                  onChange={(e) =>
                    put({
                      covers: e.target.checked
                        ? [...o.covers, u.id]
                        : o.covers.filter((x: Use) => x !== u.id),
                    })
                  }
                />
                {u.name}
              </label>
            ))}
          </div>
        </fieldset>
        <div>
          <p className="text-soft">Receipt or licence file</p>
          <div className="mt-1 flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate" title={o.proof}>
              {o.proof ? fileName(o.proof) : "None"}
            </span>
            {o.proof && <Button onClick={() => void attempt(() => ipc.reveal(o.proof))}>Show</Button>}
            <Button
              onClick={() =>
                void attempt(async () => {
                  const p = await ipc.pickProof();
                  if (p) put({ proof: p });
                })
              }
            >
              Choose…
            </Button>
          </div>
        </div>
        <label className="block">
          <span className="text-soft">Note</span>
          <textarea
            rows={2}
            maxLength={2000}
            className="field mt-1 w-full"
            value={o.note}
            onChange={(e) => put({ note: e.target.value })}
          />
        </label>
        {problem && (
          <p role="alert" className="text-red">
            {problem}
          </p>
        )}
      </form>
    </Modal>
  );
}
