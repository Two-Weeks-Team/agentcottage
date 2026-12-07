"""Render the manuscript with Python-Markdown and ReportLab on macOS.

Usage: python3 docs/research/manuscript/render.py output/pdf/AgentCottage-Manuscript.pdf
"""

import argparse
import os
from html import escape
from pathlib import Path
from xml.etree import ElementTree

import markdown
from reportlab.lib import colors
from reportlab.lib.enums import TA_LEFT
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas
from reportlab.platypus import Image, PageBreak, Paragraph, Preformatted, SimpleDocTemplate, Table, TableStyle


TITLE = "Selective Inquiry and Independent Effect Verification in AgentCottage"
SOURCE = Path(__file__).with_name("AGENTCOTTAGE.md")
INK = colors.HexColor("#202832")
MUTED = colors.HexColor("#475569")
RULE = colors.HexColor("#BAC8D5")


def register_fonts(directory):
    for name, filename in {
        "Paper": "Georgia.ttf",
        "PaperBold": "Georgia Bold.ttf",
        "PaperItalic": "Georgia Italic.ttf",
        "PaperBoldItalic": "Georgia Bold Italic.ttf",
        "Label": "Arial.ttf",
    }.items():
        pdfmetrics.registerFont(TTFont(name, str(directory / filename)))
    pdfmetrics.registerFontFamily(
        "Paper", normal="Paper", bold="PaperBold", italic="PaperItalic", boldItalic="PaperBoldItalic"
    )


def inline(element):
    text = escape(element.text or "")
    for child in element:
        content = inline(child)
        if child.tag == "a":
            href = escape(child.attrib["href"], quote=True)
            content = f'<link href="{href}" color="#24517A">{content}</link>'
        elif child.tag == "strong":
            content = f"<b>{content}</b>"
        elif child.tag == "em":
            content = f"<i>{content}</i>"
        elif child.tag == "code":
            content = f'<font name="Courier" size="8">{content}</font>'
        else:
            raise ValueError(f"Unsupported inline tag: {child.tag}")
        text += content + escape(child.tail or "")
    return text


def manuscript_flow(width, source, break_before_appendix):
    body = ParagraphStyle(
        "Body", fontName="Paper", fontSize=10.3, leading=14.65, textColor=INK,
        alignment=TA_LEFT, spaceAfter=8, allowWidows=0, allowOrphans=0,
    )
    styles = {
        "h1": ParagraphStyle("Title", parent=body, fontName="PaperBold", fontSize=25,
                             leading=30, spaceAfter=12, keepWithNext=True),
        "h2": ParagraphStyle("Section", parent=body, fontName="PaperBold", fontSize=14,
                             leading=18, spaceBefore=12, spaceAfter=6, keepWithNext=True),
        "h3": ParagraphStyle("Subsection", parent=body, fontName="PaperBold", fontSize=11,
                             leading=14, spaceBefore=7, spaceAfter=4, keepWithNext=True),
        "p": body,
    }
    byline = ParagraphStyle("Byline", parent=body, textColor=MUTED, spaceAfter=12,
                            keepWithNext=True)
    caption = ParagraphStyle("Caption", parent=body, fontSize=9.2, leading=12.3,
                             textColor=MUTED, spaceBefore=4, spaceAfter=5, keepWithNext=True)
    figure_caption = ParagraphStyle("Figure caption", parent=caption, keepWithNext=False)
    cell = ParagraphStyle("Cell", parent=body, fontSize=8.75, leading=11.6, spaceAfter=0)
    header = ParagraphStyle("Cell header", parent=cell, fontName="PaperBold")
    references = ParagraphStyle("Reference", parent=body, fontSize=9.45, leading=13, spaceAfter=6)
    code = ParagraphStyle("Code", parent=body, fontName="Courier", fontSize=8.6, leading=12)
    data = markdown.markdown(source.read_text(encoding="utf-8"), extensions=["tables", "fenced_code"])
    root = ElementTree.fromstring(f"<paper>{data}</paper>")
    table_widths = ([.17, .39, .24, .20], [.20, .22, .14, .17, .11, .16],
                    [.44, .28, .28], [.11, .445, .445])
    table_index = 0
    in_references = False
    for block_number, block in enumerate(root):
        if block.tag == "p" and len(block) == 1 and block[0].tag == "img":
            figure = Image(
                str(source.parent / block[0].attrib["src"]),
                width=width, height=width, kind="proportional",
            )
            figure.hAlign = "CENTER"
            figure.keepWithNext = True
            yield figure
            continue
        if block.tag == "pre":
            yield Preformatted("".join(block.itertext()).rstrip(), code)
            continue
        if block.tag == "table":
            rows = [
                [Paragraph(inline(col), header if col.tag == "th" else cell) for col in row]
                for row in block.findall(".//tr")
            ]
            table = Table(rows, colWidths=[width * ratio for ratio in table_widths[table_index]],
                          hAlign="LEFT", repeatRows=1, spaceAfter=10)
            table.setStyle(TableStyle([
                ("VALIGN", (0, 0), (-1, -1), "TOP"),
                ("TOPPADDING", (0, 0), (-1, -1), 5),
                ("BOTTOMPADDING", (0, 0), (-1, -1), 5),
                ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#EDF2F7")),
                ("LINEBELOW", (0, 0), (-1, 0), .5, RULE),
                ("LINEBELOW", (0, -1), (-1, -1), .5, RULE),
            ]))
            table_index += 1
            yield table
            continue
        text = inline(block)
        if break_before_appendix and block.tag == "h2" and text.startswith("Appendix A."):
            yield PageBreak()
        if block.tag == "h2" and text == "References":
            in_references = True
        style = styles[block.tag]
        if block_number == 1:
            style = byline
        elif block.tag == "p" and text.startswith("<b>Table "):
            style = caption
        elif block.tag == "p" and text.startswith("<b>Figure "):
            style = figure_caption
        elif block.tag == "p" and in_references:
            style = references
        yield Paragraph(text, style)


def page_frame(canvas, _doc):
    width, height = A4
    canvas.setFont("Label", 8)
    canvas.setFillColor(MUTED)
    if canvas.getPageNumber() > 1:
        canvas.drawString(58, height - 34, "AGENTCOTTAGE  /  RESEARCH MANUSCRIPT")
        canvas.setStrokeColor(RULE)
        canvas.setLineWidth(.45)
        canvas.line(58, height - 42, width - 58, height - 42)
    canvas.drawRightString(width - 58, 32, str(canvas.getPageNumber()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--source", type=Path, default=SOURCE)
    parser.add_argument("--flow-appendix", action="store_true")
    parser.add_argument("--font-dir", type=Path, default=Path("/System/Library/Fonts/Supplemental"))
    args = parser.parse_args()
    os.environ.setdefault("SOURCE_DATE_EPOCH", "1796601600")
    register_fonts(args.font_dir)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    doc = SimpleDocTemplate(
        str(args.output), pagesize=A4, leftMargin=58, rightMargin=58, topMargin=57,
        bottomMargin=57, title=TITLE, author="AgentCottage research project", invariant=True,
    )
    doc.build(list(manuscript_flow(doc.width - 12, args.source, not args.flow_appendix)), onFirstPage=page_frame,
              onLaterPages=page_frame, canvasmaker=Canvas)


if __name__ == "__main__":
    main()
