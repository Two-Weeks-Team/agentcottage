"""Render the synthetic transport results as a table figure."""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def main(source, output):
    data = json.loads(Path(source).read_text())
    image = Image.new("RGB", (1270, 650), "#ffffff")
    draw = ImageDraw.Draw(image)
    fonts = Path("/System/Library/Fonts/Supplemental")

    def text(x, y, value, size=19, bold=False, fill="#16293d"):
        face = "Arial Bold.ttf" if bold else "Arial.ttf"
        draw.text((x, y), str(value), font=ImageFont.truetype(str(fonts / face), size), fill=fill)

    text(36, 23, "AgentCottage synthetic transport sensitivity", 35, True)
    text(36, 72, "Development fixtures only  /  Same 12 roots and 26 schedule-broadcast units", 20, fill="#546779")

    columns = (36, 330, 459, 590, 783, 1000)
    for x, label in zip(columns, ("Delivery profile", "Candidate", "Upstream", "Registry-first model", "Source exact", "30% gate"), strict=True):
        text(x, 131, label, 18, True)
    draw.line((36, 163, 1234, 163), fill="#c9d4e0", width=2)
    profiles = ("both_preexisting", "direct_only", "carrier_only", "neither", "two_extra_requests",
                "three_extra_requests", "four_extra_requests")
    for index, name in enumerate(profiles):
        result = data["profiles"][name]
        y = 173 + 40 * index
        if index % 2 == 0:
            draw.rounded_rectangle((28, y - 3, 1238, y + 30), 6, fill="#f0f4f8")
        values = (name.replace("_", " "), result["candidate_total"], result["candidate_upstream"],
                  result["registry_first"], f'{result["candidate_source_exact"]}/12', result["gate"])
        for x, value in zip(columns, values, strict=True):
            color = {"pass": "#176b55", "fail": "#9d3c38"}.get(value, "#16293d")
            text(x, y, value, fill=color)

    rows = data["dishonest_proof"]
    count = sum(row["candidate"]["source"] != row["expected_source"] for row in rows)
    text(36, 479, "Trust stress  /  Exactly bound, dishonest issuer", 25, True)
    text(36, 519, f"First peer agreed with local receipt. Candidate selected and confirmed the wrong day in {count}/{len(rows)} fixtures.", 21)
    text(36, 549, "Schedule broadcast reached the later governing receipt. Source and effect are scored separately.", 21)
    text(36, 609, "Source evidence/first.json  /  Registry availability and costs are assumed fixture inputs", 17, fill="#546779")
    image.save(output)


if __name__ == "__main__":
    main(*sys.argv[1:])
