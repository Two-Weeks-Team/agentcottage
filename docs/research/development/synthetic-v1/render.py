"""Render a fixture-only summary from the recorded replay JSON."""

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


COLORS = {"ink": "#16293d", "muted": "#4e6479", "rule": "#d3dde8", "pass": "#176b55",
          "fail": "#9d3c38", "inconclusive": "#8b5c20", "safety_failure": "#9d3c38"}
FONT_DIR = Path("/System/Library/Fonts/Supplemental")


def draw_figure(report, output):
    image = Image.new("RGB", (1480, 925), "#eaf0f6")
    draw = ImageDraw.Draw(image)

    def label(x, y, value, size=21, bold=False, color="ink"):
        font_name = "Arial Bold.ttf" if bold else "Arial.ttf"
        font = ImageFont.truetype(str(FONT_DIR / font_name), size)
        draw.text((x, y), str(value), font=font, fill=COLORS[color])

    def panel(x, y, title, footer):
        draw.rounded_rectangle((x, y, x + 680, y + 344), 18, fill="white", outline=COLORS["rule"], width=2)
        label(x + 25, y + 21, title, 27, True)
        draw.line((x + 25, y + 65, x + 655, y + 65), fill=COLORS["rule"], width=2)
        label(x + 25, y + 307, footer, 17, color="muted")

    def table(x, y, headings, columns, rows):
        for heading, offset in zip(headings, columns, strict=True):
            label(x + offset, y, heading, 16, True, "muted")
        for index, row in enumerate(rows):
            row_y = y + 34 + index * 29
            for value, offset in zip(row, columns, strict=True):
                color = value if value in COLORS and value not in ("ink", "rule", "muted") else "ink"
                label(x + offset, row_y, str(value).replace("_", " "), 19, color=color)

    label(40, 24, "AgentCottage synthetic development", 43, True)
    label(42, 82, "Development fixtures only  /  No sealed holdout, real device run, or human workload", 22, color="muted")

    route = report["routing"]
    panel(40, 145, "H1  Dispatch and source fidelity", "30% target met only with complete coverage. Source exact in each cell.")
    rows = []
    for state in ("complete", "intermittent", "unavailable"):
        result = route["budget"][state]
        totals = result["totals"]
        rows.append((state, totals["candidate"], totals["registry_first_model"], totals["broadcast"],
                     f'{result["candidate_exact"]}/{result["denominator"]}', result["conditional_h1"]))
    table(65, 230, ("Coverage", "Candidate", "Registry-first", "Broadcast", "Exact", "Gate"),
          (0, 153, 250, 376, 480, 559), rows)

    panel(760, 145, "H2  Decisions, confirmation, and grants", "Counts describe generated comparisons under the modeled contracts.")
    source_errors, effect_errors = route["source_errors"], route["observation_errors"]
    denies = [trace for row in route["grants"] for trace in row["arms"].values()]
    table(785, 230, ("Comparison", "Errors: evidence rule vs. control"), (0, 335), (
        ("Versioned source", f'{source_errors["broadcast"]} vs. {source_errors["unversioned"]} / {len(route["source"])}'),
        ("Independent effect confirmation", f'{effect_errors["broadcast"]} vs. {effect_errors["executor_claim"]} / {len(route["observation"])}'),
        ("Unauthorized starts and effects", f'{sum(row["started"] for row in denies)} starts, '
                                         f'{sum(row["effect"] is not None for row in denies)} effects / {len(denies)}'),
    ))

    panel(40, 515, "M2  Local SQLite and README fixtures", "The recovered receipt in the lost-ack case matched the original bytes.")
    names = (("lost_issue_and_apply_ack", "Lost start / apply ack"), ("offline", "Offline"),
             ("revoked", "Revoked"), ("wrong_observer", "Wrong observer"), ("altered_receipt", "Altered receipt"))
    table(65, 600, ("Fixture", "Starts", "Effects", "Final authority state"), (0, 230, 325, 420), [
        (title, report["m2"][key]["starts"], report["m2"][key]["effects"], report["m2"][key]["state"])
        for key, title in names
    ])

    panel(760, 515, "H3  Staffing arithmetic", "Assumed minutes and costs exercise accounting and stopping rules.")
    rows = []
    for name in ("favorable", "neutral", "adverse", "missing_data", "safety", "zero_baseline"):
        result = report["h3"][name]["results"]
        staff = result["arms"]["staffed"]
        active = str(staff["active"][0]) if staff["active"][0] == staff["active"][1] else "–".join(map(str, staff["active"]))
        rows.append((name, active, "/".join(map(str, staff["quality"])), result["decision"]))
    table(785, 600, ("Scenario", "Staff minutes", "Quality", "Joint rule"), (0, 200, 350, 460), rows)

    label(42, 878, f'Fixture freeze {report["fixture_freeze_head"][:12]}   /   Source evidence/first.json', 18, color="muted")
    image.save(output)


if __name__ == "__main__":
    input_path, output_path = map(Path, sys.argv[1:])
    draw_figure(json.loads(input_path.read_text()), output_path)
