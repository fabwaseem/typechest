// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Print registration: the client's own letters in grey, the stand-in printed over them in
// blue.
import { useId } from "react";
import { cssAxes } from "@/lib/actions";
import { faceName, useFace } from "@/lib/fonts";
import type { Letter } from "@/lib/ipc";

/** The words that show a font best: known letters, few figures, starting like a title. */
export function lineOf(words: string, letters: Letter[], max = 24): string {
  const have = new Set(letters.filter((l) => l.path).map((l) => l.c));
  const list = words.split(" ").filter(Boolean);
  let best = "";
  let top = 0;
  for (let i = 0; i < list.length; i++) {
    let run = "";
    for (const w of list.slice(i)) {
      if (![...w].every((c) => have.has(c))) break;
      const next = run ? `${run} ${w}` : w;
      if (next.length > max) break;
      run = next;
      const kinds = new Set(run.match(/\p{L}/gu)).size;
      const other = run.replace(/[\p{L} ]/gu, "").length;
      const score = kinds - other * 2 + (/^\p{Lu}/u.test(run) ? 4 : 0) - run.length * 0.15;
      if (score > top) [best, top] = [run, score];
    }
  }
  return best || [...have].slice(0, 16).join("");
}

export function Register({
  text,
  letters,
  face,
  wght,
  name,
}: {
  text: string;
  letters: Letter[];
  face: number | null;
  wght: number | null;
  name: string;
}) {
  const state = useFace(face);
  const title = useId();
  const by = new Map(letters.map((l) => [l.c, l]));
  const space = 0.26;
  let x = 0;
  const own = [...text].map((c, i) => {
    const at = x;
    x += (by.get(c)?.adv ?? space) * 1000;
    return { key: `${i}${c}`, at, path: by.get(c)?.path };
  });
  const wide = Math.max(x * 1.06, 5200);
  // Each word starts where the client's does, so the shapes inside it can be compared.
  const starts = own.filter((_, i) => i === 0 || text[i - 1] === " ").map((g) => g.at);
  return (
    <svg
      viewBox={`-40 -860 ${wide} 1160`}
      className="block h-auto max-h-[104px] w-full"
      preserveAspectRatio="xMinYMid meet"
      role="img"
      aria-labelledby={title}
    >
      <title id={title}>
        {face ? `“${text}” in ${name}, printed over the client’s letters` : `“${text}” as the client drew it`}
      </title>
      <path d={`M-40 0H${wide}`} className="reg-line" />
      <g className="reg-own">
        {own.map((g) => g.path && <path key={g.key} d={g.path} transform={`translate(${g.at} 0)`} />)}
      </g>
      {face !== null && state === "ready" && (
        <text
          className="reg-new"
          fontSize={1000}
          style={{
            fontFamily: faceName(face),
            fontVariationSettings: cssAxes(wght ? [["wght", wght]] : []),
            fontKerning: "none",
            fontVariantLigatures: "none",
          }}
        >
          {text.split(" ").map((w, i) => (
            <tspan key={starts[i]} x={starts[i]}>
              {w}
            </tspan>
          ))}
        </text>
      )}
    </svg>
  );
}
