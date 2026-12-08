"""Connect the frozen synthetic draws to the unchanged H3 numerical screen."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from audit import audit_cell
from deck import deck, DRAW, HEADER, limit, observed_histogram, SCENARIOS


def encode(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


def digest(value):
    return sha256(value).hexdigest()


def write(folder, name, value):
    path = folder / name
    path.write_bytes(value)
    return path


def keys(contract):
    first, last = contract["searched_sizes"]
    return [(blocks, scenario) for blocks in range(first, last + 1) for scenario in range(len(SCENARIOS))]


def histograms(contract, assigned, inputs, *, ordered):
    assert inputs.keys() <= set(assigned)
    cells = []
    for blocks, scenario in assigned:
        raw = inputs.get((blocks, scenario))
        if raw is None:
            continue
        try:
            counts = audit_cell(contract, blocks, scenario, raw) if ordered else observed_histogram(raw)
        except ValueError as issue:
            raise ValueError(f"{blocks} {SCENARIOS[scenario]}: {issue}") from issue
        cells.append({"matched_blocks": blocks, "scenario": SCENARIOS[scenario], "histogram": counts})
    return cells


def score(binary, folder, design, cells):
    folder.mkdir()
    design_path = write(folder, "design.json", encode(design))
    design_pin = digest(design_path.read_bytes())
    runs = {"schema": "agentcottage.h3.simulation-mask-histograms.v1", "design_sha256": design_pin, "cells": cells}
    runs_path = write(folder, "runs.json", encode(runs))
    pins = design_pin, digest(runs_path.read_bytes())
    argv = ["audit-size-selection", "design.json", pins[0], "runs.json", pins[1]]
    run = subprocess.run([str(binary), *argv], cwd=folder, capture_output=True, timeout=12, check=False)
    write(folder, "invocation.json", encode({"argv": ["$BINARY", *argv], "exit": run.returncode}))
    write(folder, "stdout.json", run.stdout)
    write(folder, "stderr.log", run.stderr)
    assert run.returncode == 0 and not run.stderr, run.stderr
    return json.loads(run.stdout)["audit"], {"output_sha256": digest(run.stdout), "runs_sha256": pins[1],
                                              "scorer_exit": run.returncode}


def check_incomplete(audit, contract):
    assert not audit["grid_complete"] and audit["searched_sizes"] == 49
    assert audit["nominal_first_size"] is None and audit["adjusted_first_size"] is None
    slots = {f"{row['scenario']}_at_{block['matched_blocks']}": row["trials"]
             for block in audit["blocks"] for row in block["incomplete_scenarios"]}
    assert slots == contract["prefix_expected"]
    return slots


def swapped_record(raw):
    draws = list(DRAW.iter_unpack(memoryview(raw)[HEADER.size:]))
    success = next(ordinal for ordinal, mask in draws if mask == 63)
    failure = next(ordinal for ordinal, mask in draws if mask == 0)
    draws[success] = success, 0
    draws[failure] = failure, 63
    return raw[:HEADER.size] + b"".join(DRAW.pack(*draw) for draw in draws)


def main(binary, contract_path, output):
    contract = json.loads(contract_path.read_bytes())
    assigned = keys(contract)
    horizon = contract["assigned_trials_per_cell"]
    expected = contract["oracle"]
    design = {"schema": "agentcottage.h3.simulation-audit-design.v1", "fixed_replicates_per_cell": horizon,
              "scenarios": [{"id": "boundary", "purpose": "boundary_null", "true_null_mask": 63,
                             "model_ref": "deterministic public ordered deck"},
                            {"id": "alternative", "purpose": "joint_power_alternative", "true_null_mask": 0,
                             "model_ref": "deterministic public ordered deck"}]}
    output.mkdir()
    captures = output / "captures"
    captures.mkdir()
    raw = {key: b"".join(deck(contract, *key)) for key in assigned}
    for (blocks, scenario), data in raw.items():
        write(captures, f"{blocks}-{SCENARIOS[scenario]}.bin", data)
    cells = histograms(contract, assigned, raw, ordered=True)
    assert len(cells) == len(assigned) == expected["cells_in_complete_grid"]
    assert sum(sum(cell["histogram"]) for cell in cells) == expected["records_in_complete_grid"]
    assert all(cell["histogram"][63] == limit(contract, *key) for cell, key in zip(cells, assigned, strict=True))
    complete, good = score(binary, output / "complete", design, cells)
    assert complete["grid_complete"] and complete["searched_sizes"] == 49
    assert [complete["nominal_first_size"], complete["adjusted_first_size"]] == [
        expected["nominal_selector"], expected["adjusted_selector"]]
    partial = dict(raw)
    del partial[13, 1]
    boundary = raw[12, 0]
    partial[12, 0] = boundary[:-DRAW.size]
    write(captures, "12-boundary-short.bin", partial[12, 0])
    incomplete, short = score(binary, output / "incomplete", design, histograms(contract, assigned, partial, ordered=True))
    short["observed_incomplete"] = check_incomplete(incomplete, contract)

    first = HEADER.size
    duplicate = boundary[:first + DRAW.size] + boundary[first:first + DRAW.size] + boundary[first + 2 * DRAW.size:]
    adverse = {"same-mask-clone": duplicate, "swapped-masks": swapped_record(boundary)}
    controls = {}
    for label, data in adverse.items():
        write(captures, f"12-boundary-{label}.bin", data)
        changed = {**raw, (12, 0): data}
        unchecked = histograms(contract, assigned, changed, ordered=False)
        assert unchecked == cells
        _, legacy = score(binary, output / f"aggregate-{label}", design, unchecked)
        assert legacy == good
        try:
            histograms(contract, assigned, changed, ordered=True)
        except ValueError as issue:
            controls[label] = {"aggregate": legacy, "ordered_admission": "refused", "refusal": str(issue),
                               "scorer_invoked_after_refusal": False, "capture_sha256": digest(data)}
        else:
            raise AssertionError("corrupted ordered capture was admitted")
    summary = {"scope": contract["scope"], "empirical_credit": expected["official_inference_credit"],
               "complete": {**good, "observed_records": expected["records_in_complete_grid"],
                            "observed_cells": len(cells), "assigned_sizes": 49,
                            "numerical_only_nominal": complete["nominal_first_size"],
                            "numerical_only_adjusted": complete["adjusted_first_size"]},
               "incomplete": {**short, "assigned_sizes": 49, "selected": None}, "adverse": controls}
    payload = encode(summary)
    write(output, "summary.json", payload)
    print(payload.decode(), end="")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
