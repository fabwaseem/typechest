// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useState } from "react";
import { Button } from "@/components/ui";
import { openSample, SAMPLE_FONTS } from "@/features/jobs/Jobs";
import { addFolder, addSample } from "@/lib/actions";
import { set } from "@/lib/store";

const LINES: [string, string][] = [
  ["Browse", "Every family is a drawer. Pull one open to see each style in your own words."],
  ["Turn on", "Use a font in any program without installing it, and put it back just as easily."],
  [
    "Client jobs",
    "Add a client’s files. Get their exact fonts ready, and the closest you own for the missing ones.",
  ],
];

export function Welcome() {
  const [busy, setBusy] = useState("");
  return (
    <main className="grid min-h-0 flex-1 place-items-center overflow-auto bg-front p-8">
      <div className="w-full max-w-[720px]">
        <h1 className="text-[34px] leading-[1.15] font-semibold tracking-[-0.02em]">
          Open your type cabinet
        </h1>
        <p className="mt-2 max-w-[520px] text-15 text-soft">
          Choose the folder where you keep your fonts. Typechest reads them where they are and changes nothing
          unless you ask.
        </p>
        <div className="mt-5 flex flex-wrap items-center gap-2.5">
          <Button main className="h-9! px-4! text-15" onClick={() => void addFolder()}>
            Choose a font folder
          </Button>
          <Button
            className="h-9! px-4! text-15"
            busy={!!busy}
            onClick={() => {
              setBusy("job");
              set({ bench: "jobs", working: SAMPLE_FONTS });
              void addSample()
                .then(openSample)
                .finally(() => setBusy(""));
            }}
          >
            {busy === "job" ? "Opening the sample job" : "Try a sample client job"}
          </Button>
          <Button
            plain
            className="h-9! px-3! text-15"
            busy={!!busy}
            onClick={() => {
              setBusy("fonts");
              void addSample().finally(() => setBusy(""));
            }}
          >
            {busy === "fonts" ? "Filling the drawers" : "Try it with sample fonts"}
          </Button>
        </div>
        <p className="mt-2.5 text-12 text-faint">
          You can also drop a folder anywhere on this window. The samples are 15 open-licence families.
        </p>
        <div className="mt-9 border border-strong bg-well">
          {LINES.map(([name, text]) => (
            <div
              key={name}
              className="flex items-center gap-4 border-rule border-b bg-sheet px-4 py-4 last:border-0"
            >
              <span className="holder m-0! w-[104px] shrink-0">
                <span className="holder-name">{name}</span>
              </span>
              <span>{text}</span>
            </div>
          ))}
        </div>
      </div>
    </main>
  );
}
