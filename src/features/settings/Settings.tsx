// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Modal, Row, Segmented, Sort } from "@/components/ui";
import { attempt, refresh, rescanAll, say, turnAllOff } from "@/lib/actions";
import { useOverview } from "@/lib/data";
import { fileName, plural } from "@/lib/format";
import { ipc } from "@/lib/ipc";
import { set, show, useStore } from "@/lib/store";
import { keys, OS, SHOW_FILE, windows } from "@/lib/system";

const PAGES = [
  { id: "appearance", name: "Appearance" },
  { id: "fonts", name: "Turning fonts on" },
  { id: "data", name: "Your data" },
  { id: "about", name: "About" },
] as const;

export function Settings({ page: first }: { page?: string }) {
  const [page, setPage] = useState(first ?? "appearance");
  return (
    <Modal title="Settings" width={760} height={520} onClose={() => show(null)}>
      <div className="flex h-full">
        <nav aria-label="Settings pages" className="w-[180px] shrink-0 border-rule border-r p-2">
          {PAGES.map((p) => (
            <button
              key={p.id}
              type="button"
              className="side-row"
              aria-current={page === p.id || undefined}
              onClick={() => setPage(p.id)}
            >
              {p.name}
            </button>
          ))}
        </nav>
        <div className="min-w-0 flex-1 overflow-y-auto px-6 py-3">
          {page === "appearance" && <Appearance />}
          {page === "fonts" && <Fonts />}
          {page === "data" && <Data />}
          {page === "about" && <About />}
        </div>
      </div>
    </Modal>
  );
}

function Appearance() {
  const theme = useStore((s) => s.theme);
  const ground = useStore((s) => s.ground);
  return (
    <>
      <Row label="Theme" hint={`System follows the light or dark setting in ${OS}.`}>
        <Segmented
          label="Theme"
          value={theme}
          options={[
            { value: "system", label: "System" },
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
          ]}
          onChange={(t) => {
            set({ theme: t });
            void attempt(() => ipc.setSetting("theme", t));
          }}
        />
      </Row>
      <Row label="Behind font samples" hint={keys("You can also press Ctrl+B.")}>
        <Segmented
          label="Behind font samples"
          value={ground}
          options={[
            { value: "theme", label: "Same as theme" },
            { value: "white", label: "White" },
            { value: "black", label: "Black" },
          ]}
          onChange={(g) => set({ ground: g })}
        />
      </Row>
    </>
  );
}

const useSettings = () => useQuery({ queryKey: ["settings"], queryFn: ipc.settings });

function Fonts() {
  const { data: o } = useOverview();
  const { data: s } = useSettings();
  const { data: a } = useQuery({ queryKey: ["about"], queryFn: ipc.about });
  const keep = s?.keepActive !== "false";
  const [busy, setBusy] = useState(false);
  return (
    <>
      <Row
        label="Keep fonts on after a restart"
        hint={
          keep
            ? "Fonts you turn on stay on until you turn them off, even when Typechest is closed."
            : windows
              ? "Fonts you turn on now go off by themselves when you sign out of Windows."
              : "Fonts you turn on now go off when you open Typechest after restarting the computer."
        }
      >
        <Sort
          state={keep}
          label="Keep fonts on after a restart"
          onChange={(on) =>
            void attempt(async () => {
              await ipc.setSetting("keepActive", on ? "true" : "false");
              await refresh();
            })
          }
        />
      </Row>
      <Row
        label={o?.active ? `${plural(o.active, "font")} on` : "No fonts are on"}
        hint={`This gives ${OS} back exactly the fonts it had without Typechest.`}
      >
        <Button
          disabled={!o?.active}
          busy={busy}
          onClick={() => {
            setBusy(true);
            void turnAllOff().finally(() => setBusy(false));
          }}
        >
          Turn all off
        </Button>
      </Row>
      <div className="py-3 text-soft">
        <p>
          Typechest turns on a copy of the font for your account only. It needs no administrator rights, and
          it never touches the fonts that came with {OS} or that you installed yourself. Uninstalling
          Typechest turns everything off first.
        </p>
        <p className="text-select mt-2 text-12 break-all">Copies are kept in {a?.activeFolder}</p>
      </div>
    </>
  );
}

function Data() {
  const { data: a } = useQuery({ queryKey: ["about"], queryFn: ipc.about });
  return (
    <>
      <Row label="Data folder" hint={a?.dataFolder}>
        <Button onClick={() => a && void attempt(() => ipc.reveal(a.dataFolder))}>Open folder</Button>
      </Row>
      <Row
        label="Export"
        hint="Saves your folders, projects, jobs, licence notes, tags, stars, collections, pairings and settings to one file. Font files are not included."
      >
        <Button
          onClick={() =>
            void attempt(async () => {
              const to = await ipc.exportData();
              if (to)
                say(`Saved ${fileName(to)}.`, {
                  action: { label: SHOW_FILE, run: () => void attempt(() => ipc.reveal(to)) },
                });
            })
          }
        >
          Export…
        </Button>
      </Row>
      <Row label="Import" hint="Adds what is in an exported file. Nothing you have now is removed.">
        <Button
          onClick={() =>
            void attempt(async () => {
              const count = await ipc.importData();
              if (count === null) return;
              await refresh();
              say(count ? `Imported ${plural(count, "item")}.` : "Everything in that file is already here.");
              await rescanAll();
            })
          }
        >
          Import…
        </Button>
      </Row>
      <p className="py-3 text-soft">
        Everything stays on this PC. Typechest has no account and sends nothing anywhere.
      </p>
    </>
  );
}

const OWNER = "https://fabwaseem.com/";
const SOURCE = "https://github.com/fabwaseem/typechest";
function About() {
  const { data: a } = useQuery({ queryKey: ["about"], queryFn: ipc.about });
  return (
    <>
      <Row label="Typechest" hint={a ? `Version ${a.version}` : undefined}></Row>
      <div className="space-y-2 py-3 text-soft">
        <p>
          Fonts are read in separate helper processes with limited memory, so a damaged file cannot harm your
          library. Your files are moved, renamed or changed only when you ask for it.
        </p>
        <p>
          The interface is set in Geist by Vercel. The sample fonts come from Google Fonts and Adobe. All are
          free under the SIL Open Font License or the Apache License, and each licence is stored beside its
          fonts.
        </p>
      </div>
      <Row label="Source code" hint="Read it, change it, or report a problem on GitHub.">
        <Button onClick={() => void attempt(() => ipc.openLink(SOURCE))}>Open GitHub</Button>
      </Row>
      <Row label="Licence" hint="The full text of the AGPL, which covers Typechest itself.">
        <Button onClick={() => void attempt(() => ipc.openNotices("licence"))}>Open the licence</Button>
      </Row>
      <Row label="Work by other people" hint="The components inside Typechest, with their licences.">
        <Button onClick={() => void attempt(() => ipc.openNotices("others"))}>Open the list</Button>
      </Row>
      <div className="space-y-1 py-3 text-soft">
        <p>
          Made by Waseem Anjum,{" "}
          <button type="button" className="link" onClick={() => void attempt(() => ipc.openLink(OWNER))}>
            fabwaseem.com
          </button>
        </p>
        <p>
          Copyright © 2026 Waseem Anjum. Free software under the GNU Affero General Public License, version 3.
          It comes without any warranty.
        </p>
      </div>
    </>
  );
}
