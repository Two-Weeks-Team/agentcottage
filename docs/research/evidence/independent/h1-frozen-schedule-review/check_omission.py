"""Repeat the independent review's missing frozen child phase control."""

import importlib.util
import json
from pathlib import Path
import sys
import tarfile


ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "development/h1-crossed-frozen-schedule"
sys.path.insert(0, str(SOURCE))
spec = importlib.util.spec_from_file_location("frozen_qualification_for_review", SOURCE / "qualify.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
crossed = module.crossed


def omit_routes(data):
    process, = [row for row in data["source"]["processes"]
                if row["run"].endswith(".schedule_broadcast.public-closure-0")]
    assert process["interface"] == "frozen_r21"
    phases = process["frozen"]["invocations"]
    assert [row["phase"] for row in phases] == ["directory", "routes"]
    phases.pop()


def main():
    binary, inputs, output = (Path(arg).resolve() for arg in sys.argv[1:])
    assert crossed.digest(binary.read_bytes()) == "003baa82c0cc5c99f714d095dc4472974a93e28f717641a88fa0e6327cae03df"
    assert crossed.digest(inputs.read_bytes()) == "0773d95117cb7a18ada9239b3e461543e432e8bad5fe301bd180765f2dfbaf1d"
    with tarfile.open(inputs, "r:gz") as archive:
        command, original, reference = crossed.load_invocation(archive, "admitted")
    output.mkdir()
    assert crossed.invoke(binary, output, "original", command, original) == reference
    fixture = crossed.load_fixture()
    altered = module.signed_source(fixture, original, omit_routes)
    common = {name: altered[f"{name}.json"] for name in fixture.composed.COMMON}
    plan = json.loads(altered["joint-plan.json"])
    effects = json.loads(altered["joint.json"])
    effects.pop("attestations")
    crossed.JOINT_DOMAIN = "agentcottage.h1h2.crossed-frozen-schedule-capture-signature.v1"
    signed = crossed.effect_seal(fixture, plan, effects, fixture.composed.runtime_pins(common))
    altered.update({f"{name}.json": value for name, value in signed.items()})
    result, stdout, stderr = crossed.invoke(binary, output, "omitted-phase", command, altered)
    assert result == 1 and stdout and not stderr
    observed = json.loads(stdout)
    issue, = observed["source"]["issues"]
    assert issue["kind"] == "frozen_phase_mismatch"
    assert observed["source"]["accepted_processes"] == 47
    assert observed["coverage"]["confirmed_attempts"] == 94
    assert observed["report"] is None and observed["joint"] is None and observed["delivery"] is None
    summary = {**issue, "cli_exit": result, "confirmed_physical_attempts": 94, "accepted_processes": 47,
               "h1_graded": False, "h2_graded": False, "stdout_sha256": crossed.digest(stdout)}
    raw = fixture.encode(summary) + b"\n"
    (output / "summary.json").write_bytes(raw)
    print(raw.decode(), end="")


if __name__ == "__main__":
    main()
