"""Replay the adjusted screen with a pinned horizon and count discrepancies."""

import copy
import hashlib
import json
import subprocess
import sys
import tarfile
from pathlib import Path


def write(path, value):
    payload = (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()
    path.write_bytes(payload)
    return hashlib.sha256(payload).hexdigest()


def main():
    binary, prior, output = map(Path, sys.argv[1:])
    binary = binary.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tarfile.open(prior) as archive:
        def load(name):
            with archive.extractfile(name) as stream:
                return json.load(stream)

        design = load("design.json")
        runs = {profile: load(profile + "-runs.json")
                for profile in ("power-boundary", "null-boundary", "incomplete")}
        old = {profile: load(profile + "-report.json")["audit"] for profile in runs}

    def execute(name, data, expected_count):
        selected_design = dict(design)
        if expected_count is not None:
            selected_design["fixed_replicates_per_cell"] = expected_count
        design_path = output / (name + "-design.json")
        design_pin = write(design_path, selected_design)
        runs_path = output / (name + "-runs.json")
        runs_pin = write(runs_path, {**data, "design_sha256": design_pin})
        return subprocess.run([str(binary), "audit-size-selection", str(design_path), design_pin,
                               str(runs_path), runs_pin], capture_output=True, text=True,
                              timeout=12, check=False)

    def accepted(name, data, expected_count=10_000):
        result = execute(name, data, expected_count)
        assert result.returncode == 0 and not result.stderr, (result.returncode, result.stderr)
        (output / (name + "-report.json")).write_text(result.stdout)
        report = json.loads(result.stdout)
        assert report["schema"] == "agentcottage.h3.simulation-size-selection.v2", report["schema"]
        assert report["scope"] == "private_monte_carlo_size_selection_only"
        audit = report["audit"]
        assert audit.pop("fixed_replicates_per_cell") == expected_count
        return audit

    for profile, data in runs.items():
        assert accepted(profile, data) == old[profile], profile

    overrun = copy.deepcopy(runs["power-boundary"])
    overrun["cells"][-1]["histogram"][0] += 1
    controls = {}
    for name, data, expected_count, discrepancies in [
        ("overrun", overrun, 10_000, [{"scenario": "joint-alternative", "trials": 10001}]),
        ("short-of-pinned-horizon", runs["power-boundary"], 12_000,
         [{"scenario": "boundary-six", "trials": 10000},
          {"scenario": "joint-alternative", "trials": 10000}]),
    ]:
        observed = accepted(name, data, expected_count)
        assert len(observed["blocks"]) == 49 and not observed["grid_complete"]
        assert observed["nominal_first_size"] is None and observed["adjusted_first_size"] is None
        last = observed["blocks"][-1]
        assert last["eligible"] is None and last["incomplete_scenarios"] == discrepancies
        if expected_count == 12_000:
            assert all(row["incomplete_scenarios"] == discrepancies for row in observed["blocks"])
        controls[name] = {"assigned_sizes": 49, "fixed_replicates_per_cell": expected_count,
                          "last_size_discrepancies": discrepancies, "selection_withheld": True}

    rejections = {}
    for name, count in [("unplanned-horizon", None), ("horizon-below-floor", 9999)]:
        refusal = execute(name, runs["power-boundary"], count)
        assert refusal.returncode == 2 and not refusal.stdout
        assert refusal.stderr.strip() == "H3 size selection requires a frozen count of at least 10000 replicates per cell"
        rejections[name] = {"exit": refusal.returncode, "stdout_bytes": 0,
                            "stderr": refusal.stderr.strip()}
    summary = {"scope": "public_development_histograms", "archived_audits_matched": sorted(old),
               "controls": controls, "rejections": rejections}
    write(output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()
