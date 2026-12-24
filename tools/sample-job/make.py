# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Makes the sample client's files: a Word programme and a PDF proof of it.
Needs fontTools, Edge and the fonts from tools/fetch-fonts.mjs plus DM Sans (OFL 1.1).
    python tools/sample-job/make.py <DMSans variable font>
Then print proof.html with tools/sample-job/print.mjs."""
import pathlib, sys, zipfile
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

root = pathlib.Path(__file__).resolve().parents[2]
work = root / ".fixtures/sample-job"
work.mkdir(parents=True, exist_ok=True)
out = root / "src-tauri/resources/sample-job"
sample = root / "src-tauri/resources/sample"

for source, name, family, style, axes in [
    (sys.argv[1], "DMSans-Regular", "DM Sans", "Regular", {"wght": 400, "opsz": 14}),
    (sys.argv[1], "DMSans-Bold", "DM Sans", "Bold", {"wght": 700, "opsz": 14}),
    (sample / "cormorantgaramond/CormorantGaramond[wght].ttf", "CormorantGaramond-Regular", "Cormorant Garamond", "Regular", {"wght": 400}),
]:
    f = instancer.instantiateVariableFont(TTFont(source), axes)
    for i, v in [(1, family), (2, style), (4, f"{family} {style}"), (6, name)]:
        f["name"].setName(v, i, 3, 1, 0x409)
    f.save(work / f"{name}.ttf")

ACTS = [
    ("Friday, 7 pm", "Tidewater Brass", "Nine players, one harbour wall and the last ferry of the day. Bring a coat."),
    ("Saturday, 3 pm", "The Lamplighters’ Walk", "Follow the old gas lamps from Quay Street to the lighthouse. Free, about 50 minutes."),
    ("Saturday, 8 pm", "Marguerite & the Hollow Boats", "Songs from both shores, sung in Breton, French and English."),
    ("Sunday, 11 am", "Fish Market Breakfast", "Long tables, strong coffee and jazz until everything is eaten."),
]
TITLE, LEAD = "Harbour Lights", "Three days of music on the water, 18 to 20 June"

html = f"""<!doctype html><meta charset=utf-8><title>Harbour Lights programme</title><style>
@font-face{{font-family:D;src:url(DMSans-Regular.ttf)}}@font-face{{font-family:D;font-weight:700;src:url(DMSans-Bold.ttf)}}
@font-face{{font-family:C;src:url(CormorantGaramond-Regular.ttf)}}@page{{size:A5;margin:16mm}}
body{{margin:0;font:12pt/1.4 C}}h1{{font:700 34pt/1 D;letter-spacing:0;margin:0 0 4mm}}h2{{font:700 13pt/1.2 D;margin:0 0 1mm}}
.l{{font:12pt/1.4 D;margin:0 0 12mm}}.t{{font:9.5pt/1.3 D;margin:7mm 0 1mm}}p{{margin:0}}</style>
<h1>{TITLE}</h1><p class=l>{LEAD}</p>""" + "".join(
    f"<p class=t>{t}</p><h2>{n}</h2><p>{x}</p>" for t, n, x in ACTS
) + "<p class=t style='margin-top:12mm'>Tickets at the Harbour Office, Quay Street 4, or at the gate from 5 pm</p>"
(work / "proof.html").write_text(html, encoding="utf-8")

esc = lambda s: s.replace("&", "&amp;")
def p(style, text):
    return f'<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t xml:space="preserve">{esc(text)}</w:t></w:r></w:p>'
body = p("Title", TITLE) + p("Lead", LEAD) + "".join(p("Time", t) + p("Act", n) + p("Text", x) for t, n, x in ACTS)
W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
def style(i, font, size, bold=False):
    b = "<w:b/>" if bold else ""
    return f'<w:style w:type="paragraph" w:styleId="{i}"><w:name w:val="{i}"/><w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}"/>{b}<w:sz w:val="{size}"/></w:rPr></w:style>'
H = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
parts = {
    "[Content_Types].xml": H + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/></Types>',
    "_rels/.rels": H + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
    "word/_rels/document.xml.rels": H + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable" Target="fontTable.xml"/></Relationships>',
    "word/document.xml": H + f'<w:document {W}><w:body>{body}<w:sectPr><w:pgSz w:w="8391" w:h="11906"/><w:pgMar w:top="907" w:right="907" w:bottom="907" w:left="907" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr></w:body></w:document>',
    "word/styles.xml": H + f'<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Cormorant Garamond" w:hAnsi="Cormorant Garamond"/></w:rPr></w:rPrDefault></w:docDefaults>'
    + style("Title", "DM Sans", 68, True) + style("Lead", "DM Sans", 24) + style("Time", "DM Sans", 19) + style("Act", "DM Sans", 26, True) + style("Text", "Cormorant Garamond", 24) + "</w:styles>",
    "word/fontTable.xml": H + f'<w:fonts {W}><w:font w:name="DM Sans"><w:panose1 w:val="00000000000000000000"/><w:pitch w:val="variable"/></w:font><w:font w:name="Cormorant Garamond"><w:panose1 w:val="00000500000000000000"/><w:pitch w:val="variable"/></w:font></w:fonts>',
}
with zipfile.ZipFile(out / "Programme.docx", "w", zipfile.ZIP_DEFLATED) as z:
    for n, x in parts.items():
        z.writestr(zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0)), x)
