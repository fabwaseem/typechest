// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Test documents, made from scratch: a Word file, a presentation, an SVG and a broken PDF.
import { writeFileSync } from "node:fs";
import { crc32 } from "node:zlib";

function zip(files) {
  const parts = [];
  const index = [];
  let at = 0;
  for (const [name, text] of Object.entries(files)) {
    const [n, d] = [Buffer.from(name), Buffer.from(text)];
    const h = Buffer.alloc(30);
    h.writeUInt32LE(0x04034b50, 0);
    h.writeUInt16LE(20, 4);
    h.writeUInt32LE(crc32(d), 14);
    h.writeUInt32LE(d.length, 18);
    h.writeUInt32LE(d.length, 22);
    h.writeUInt16LE(n.length, 26);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0);
    c.writeUInt16LE(20, 4);
    c.writeUInt16LE(20, 6);
    h.copy(c, 16, 14, 28);
    c.writeUInt32LE(at, 42);
    parts.push(h, n, d);
    index.push(c, n);
    at += 30 + n.length + d.length;
  }
  const dir = Buffer.concat(index);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(index.length / 2, 8);
  end.writeUInt16LE(index.length / 2, 10);
  end.writeUInt32LE(dir.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, dir, end]);
}
const W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"';
const A = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"';
const run = (font, text) =>
  `<w:p><w:r><w:rPr><w:rFonts w:ascii="${font}" w:hAnsi="${font}"/></w:rPr><w:t>${text}</w:t></w:r></w:p>`;

export function makeDocuments(dir) {
  const out = (n) => `${dir}/${n}`;
  writeFileSync(
    out("Spring brochure.docx"),
    zip({
      "[Content_Types].xml": '<?xml version="1.0"?><Types/>',
      "word/document.xml": `<?xml version="1.0"?><w:document ${W}><w:body>${run("Work Sans", "Body")}${run("Abril Fatface", "Title")}${run("Arial", "Notes")}${run("Halcyon Grotesque", "Missing")}</w:body></w:document>`,
    }),
  );
  writeFileSync(
    out("Pitch.pptx"),
    zip({
      "[Content_Types].xml": '<?xml version="1.0"?><Types/>',
      "ppt/presentation.xml": '<?xml version="1.0"?><p:presentation xmlns:p="p"/>',
      "ppt/slides/slide1.xml": `<?xml version="1.0"?><p:sld ${A} xmlns:p="p"><a:r><a:rPr><a:latin typeface="Poppins"/></a:rPr><a:t>Hello</a:t></a:r></p:sld>`,
    }),
  );
  writeFileSync(
    out("Logo.svg"),
    '<svg xmlns="http://www.w3.org/2000/svg"><text font-family="Pacifico, cursive">Hi</text></svg>',
  );
  writeFileSync(out("Broken.pdf"), "%PDF-1.7\nthis is not a real PDF");
  return ["Spring brochure.docx", "Pitch.pptx", "Logo.svg", "Broken.pdf"].map(out);
}
