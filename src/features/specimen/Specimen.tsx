// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useDeferredValue, useEffect, useMemo, useState } from "react";
import { Button, Choice, Failed, IconButton, Modal, Segmented } from "@/components/ui";
import { attempt, copy, say } from "@/lib/actions";
import { errorOf, useRows } from "@/lib/data";
import { fileName, plural } from "@/lib/format";
import { ipc, type PairCss, type SpecimenRequest, type Template } from "@/lib/ipc";
import { pairRequest } from "@/lib/pair";
import { DEFAULT_TEXT, get, show, useStore } from "@/lib/store";
import { SHOW_FILE } from "@/lib/system";

const COLOURS: { value: string; label: string; ink: string; ground: string }[] = [
  { value: "black", label: "Black on white", ink: "#141416", ground: "#ffffff" },
  { value: "blue", label: "Blue on white", ink: "#1d3fa6", ground: "#ffffff" },
  { value: "reversed", label: "White on black", ink: "#f7f7f7", ground: "#121212" },
  { value: "bluepaper", label: "White on blue", ink: "#ffffff", ground: "#1d3fa6" },
];

export function Specimen({ ids, template: first }: { ids: number[]; template?: Template }) {
  const pair = useStore((s) => s.pair);
  const { data: faces } = useRows(ids);
  const [template, setTemplate] = useState<Template>(first ?? "family");
  const [text, setText] = useState(
    get().text || (first === "waterfall" ? get().compareText : "") || DEFAULT_TEXT,
  );
  const [paper, setPaper] = useState<"a4" | "letter">("a4");
  const [colour, setColour] = useState("black");
  const [page, setPage] = useState(0);
  const [saving, setSaving] = useState<"pdf" | "png" | null>(null);
  const [zoom, setZoom] = useState(false);
  const pairing = template === "pairing";
  const c = COLOURS.find((x) => x.value === colour) ?? (COLOURS[0] as (typeof COLOURS)[0]);
  const request = useMemo<SpecimenRequest | null>(() => {
    if (!faces?.length) return null;
    if (pairing) {
      const [h, b] = [
        faces.find((f) => f.id === ids[0]),
        faces.find((f) => f.id === ids[1] || f.id === ids[0]),
      ];
      const body = faces.find((f) => f.id === ids[1]) ?? b;
      return h && body ? { ...pairRequest(pair, h, body), paper } : null;
    }
    const order = ids.flatMap((id) => faces.find((f) => f.id === id) ?? []);
    return { template, faces: order.map((f) => ({ id: f.id })), text, paper, ink: c.ink, ground: c.ground };
  }, [faces, ids, pairing, pair, template, text, paper, c]);
  const wanted = useDeferredValue(request);
  const [slow, setSlow] = useState(wanted);
  useEffect(() => {
    const t = setTimeout(() => setSlow(wanted), 180);
    return () => clearTimeout(t);
  }, [wanted]);
  const dpi = zoom ? 144 : 96;
  const { data, error, isFetching, refetch } = useQuery({
    queryKey: ["specimen", slow, page, dpi],
    queryFn: () => ipc.specimenPreview(slow as SpecimenRequest, page, dpi),
    enabled: !!slow,
    placeholderData: (old) => old,
    gcTime: 10_000,
  });
  const url = usePicture(data?.picture);
  const pages = data?.pages ?? 1;
  useEffect(() => {
    if (page >= pages) setPage(Math.max(0, pages - 1));
  }, [page, pages]);
  const families = new Set(faces?.map((f) => f.family));
  const name = pairing ? "Pairing" : families.size === 1 ? `${[...families][0]} specimen` : "Specimen";
  const save = (png: boolean) =>
    attempt(async () => {
      if (!request) return;
      setSaving(png ? "png" : "pdf");
      const to = await ipc.specimenSave(request, name, png);
      if (!to) return;
      show(null);
      say(
        `Saved ${fileName(to)}${png && pages > 1 ? ` and ${plural(pages - 1, "more page", "more pages")}` : ""}.`,
        {
          action: { label: "Open", run: () => void attempt(() => ipc.openFile(to)) },
        },
      );
    }).finally(() => setSaving(null));
  return (
    <Modal
      title={pairing ? "Export the pairing" : "Make a specimen"}
      width={920}
      height={680}
      onClose={() => show(null)}
      footer={
        <>
          <p className="min-w-0 flex-1 text-12 text-soft">
            Letters are saved as shapes, so the font file itself is never passed on. Open the PDF to print it.
          </p>
          <Button disabled={!request || !!saving} busy={saving === "png"} onClick={() => void save(true)}>
            Save PNG…
          </Button>
          <Button
            main
            disabled={!request || !!saving}
            busy={saving === "pdf"}
            onClick={() => void save(false)}
          >
            Save PDF…
          </Button>
        </>
      }
    >
      <div className="flex h-full min-h-[380px]">
        <div className="w-[260px] shrink-0 space-y-4 overflow-y-auto border-rule border-r p-4">
          {!pairing && (
            <>
              <Field label="Layout">
                <Choice
                  label="Layout"
                  className="w-full justify-between!"
                  value={template}
                  onChange={(t) => {
                    setTemplate(t);
                    setPage(0);
                  }}
                  options={[
                    { value: "family", label: "Family overview" },
                    { value: "waterfall", label: "Waterfall of sizes" },
                    { value: "glyphs", label: "Glyph chart" },
                  ]}
                />
              </Field>
              {template !== "glyphs" && (
                <Field label="Text">
                  <textarea
                    className="field w-full"
                    aria-label="Specimen text"
                    rows={5}
                    maxLength={2000}
                    value={text}
                    onChange={(e) => setText(e.target.value)}
                  />
                </Field>
              )}
              <Field label="Colours">
                <Choice
                  label="Colours"
                  className="w-full justify-between!"
                  value={colour}
                  onChange={setColour}
                  options={COLOURS}
                />
              </Field>
            </>
          )}
          <Field label="Paper">
            <Segmented
              label="Paper"
              value={paper}
              onChange={setPaper}
              options={[
                { value: "a4", label: "A4" },
                { value: "letter", label: "US Letter" },
              ]}
            />
          </Field>
          <div className="text-12 text-soft">
            {faces ? plural(faces.length, "font") : ""}
            {families.size > 1 && ` from ${families.size} families`}
          </div>
        </div>
        <div className="flex min-w-0 flex-1 flex-col bg-well">
          <div className="min-h-0 flex-1 overflow-auto p-5">
            {error ? (
              <Failed error={errorOf(error)} retry={() => void refetch()} />
            ) : url ? (
              <button
                type="button"
                aria-label={zoom ? "Show the whole page" : "Zoom in"}
                className={zoom ? "mx-auto block cursor-zoom-out" : "mx-auto block h-full cursor-zoom-in"}
                onClick={() => setZoom(!zoom)}
              >
                <img
                  src={url}
                  alt={`Page ${page + 1} of the specimen`}
                  className={`mx-auto shadow-[0_2px_10px_var(--shade)] ${zoom ? "max-w-none" : "max-h-full max-w-full"}`}
                />
              </button>
            ) : (
              <p className="grid h-full place-items-center text-soft">Setting the page</p>
            )}
          </div>
          <div className="flex h-10 shrink-0 items-center justify-center gap-2 border-rule border-t bg-front">
            <IconButton label="Previous page" disabled={page === 0} onClick={() => setPage(page - 1)}>
              <IconChevronLeft size={16} />
            </IconButton>
            <span className="min-w-28 text-center" aria-live="polite">
              Page {page + 1} of {pages}
              {isFetching && "…"}
            </span>
            <IconButton label="Next page" disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>
              <IconChevronRight size={16} />
            </IconButton>
          </div>
        </div>
      </div>
    </Modal>
  );
}

function usePicture(blob: Blob | undefined) {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!blob) return;
    const u = URL.createObjectURL(blob);
    setUrl(u);
    return () => URL.revokeObjectURL(u);
  }, [blob]);
  return url;
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <div className="pb-1 text-soft">{label}</div>
      {children}
    </div>
  );
}

export function CssDialog({ ids, pair }: { ids: number[]; pair?: PairCss }) {
  const { data, error } = useQuery({
    queryKey: ["css", ids, pair],
    queryFn: () => ipc.css(ids, pair ?? null),
  });
  const save = () =>
    attempt(async () => {
      const to = await ipc.cssSave(ids, pair ?? null);
      if (!to) return;
      show(null);
      say("Saved fonts.css and the font files.", {
        action: { label: SHOW_FILE, run: () => void attempt(() => ipc.reveal(to)) },
      });
    });
  return (
    <Modal
      title="CSS for these fonts"
      width={620}
      onClose={() => show(null)}
      footer={
        <>
          <Button disabled={!data} onClick={() => void save()}>
            Save with font files…
          </Button>
          <Button main disabled={!data} onClick={() => data && void copy(data.css, "the CSS")}>
            Copy CSS
          </Button>
        </>
      }
    >
      {error ? (
        <Failed error={errorOf(error)} />
      ) : (
        <div className="p-4">
          {!!data?.check.length && (
            <div className="mb-3 rounded-[3px] bg-[var(--red-wash)] px-3 py-2">
              <b>Check the licence before you put these on a website.</b>
              <p>
                {data.check.slice(0, 4).join(", ")}
                {data.check.length > 4 && ` and ${data.check.length - 4} more`}{" "}
                {data.check.length === 1 ? "does" : "do"} not state an open licence.
              </p>
            </div>
          )}
          <textarea
            className="field w-full"
            readOnly
            rows={16}
            aria-label="CSS"
            value={data?.css ?? ""}
            onFocus={(e) => e.target.select()}
            spellCheck={false}
          />
        </div>
      )}
    </Modal>
  );
}
