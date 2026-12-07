"""Keep inquiry process, actual fixture writer and independent reader apart."""

import argparse
import copy
import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

STUDY = Path("docs/research/development/h2-effects")
BRIDGE = Path("docs/research/development/h1-stream/broker-fixture.py")
SIGNED = Path("docs/research/development/h1-signed")
WORKER = (STUDY / "target-fixture.py").resolve()

spec = importlib.util.spec_from_file_location("streamed_review_broker", BRIDGE)
broker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(broker)


def role(mode, cwd, request=None):
    return subprocess.run(
        [sys.executable, str(WORKER), mode], cwd=cwd, env={}, close_fds=True,
        input="" if request is None else json.dumps(request), text=True,
        capture_output=True, timeout=5
    )


def decoded(mode, cwd, request=None):
    result = role(mode, cwd, request)
    assert result.returncode == 0 and not result.stderr, mode
    return json.loads(result.stdout)


def target(root, case, run):
    directory = root / run
    directory.mkdir()
    scope = {"case":case,"run":run,"target":"fixture-target:" + run}
    (directory / "agentcottage-h2-fixture.json").write_text(json.dumps({
        "schema":"agentcottage.h2.disposable-fixture.v1","scope":scope
    }), encoding="utf-8")
    return directory, scope


def action(state):
    return {
        "granted":state != "refused","epoch":3 if state == "stale" else 4,
        "current_epoch":4,"conflicting":state == "conflicting",
    }


def digest(content):
    return hashlib.sha256(content).hexdigest()


def run_trial(root, name, inquiry, expected, final_grant, fault, observer,
              expect_scoped_runtime_observation=True):
    directory, scope = target(root, inquiry["case"], name)
    authority = {"scope":scope,"action":action(final_grant)}
    request = {"authority":authority,"inquiry":inquiry,"fixture_fault":fault}
    execution = decoded("execute", directory, request)
    runtime = None
    if observer == "correct":
        runtime = decoded("observe", directory)
    elif observer == "executor":
        runtime = decoded("executor-read-claim", directory)
    elif observer == "wrong-target":
        foreign, foreign_scope = target(root, inquiry["case"], name + "-other")
        decoded("execute", foreign, {
            "authority":{"scope":foreign_scope,"action":action("granted")},
            "inquiry":inquiry,"fixture_fault":"none",
        })
        runtime = decoded("observe", foreign)
    audit = decoded("observe", directory)
    duplicate_exit = None
    if name == "verified-write-silent-claim":
        duplicate = role("execute", directory, request)
        assert duplicate.returncode == 2 and not duplicate.stdout
        assert decoded("observe", directory) == audit
        duplicate_exit = duplicate.returncode
    if final_grant != "granted":
        assert not (directory / "effect.json").exists()
    return (
        {"scope":scope,"source":expected,"final_grant":final_grant,
         "expect_scoped_runtime_observation":expect_scoped_runtime_observation},
        {"authority":authority,"inquiry":inquiry,"execution":execution,"runtime_observation":runtime,"audit_readback":audit},
        duplicate_exit,
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary",type=Path)
    parser.add_argument("out",type=Path)
    parser.add_argument("--actual-attribution", action="store_true")
    opts = parser.parse_args()
    raw = json.loads((SIGNED / "signed.fixture.json").read_bytes())["rows"][0]
    trust = (SIGNED / "trust.fixture.json").read_bytes()
    normal = broker.route_replies(raw["case"],raw["relays"])
    false_coverage = copy.deepcopy(normal)
    false_coverage["normal-3"]["receipt"].update(revision=2,day=81)
    advisory_case = copy.deepcopy(raw["case"])
    advisory_case["routes"].append({
        "id":"relevant-advisory","scope":"advisory","granted":True,"reachable":True,"relevant_advisory":True,
        "receipt":{"owner":"schedule","revision":2,"day":81,"from":1,"until":20},
    })
    advisory = broker.route_replies(advisory_case,raw["relays"])

    with tempfile.TemporaryDirectory(prefix="agentcottage-h2-development.") as temp:
        root = Path(temp).resolve()
        (root / "candidate").mkdir()
        private = root / "broker-private"
        private.mkdir()
        binary = root / "inquiry"
        shutil.copy2(opts.binary.resolve(),binary)
        sandbox_prefix = broker.child_sandbox(root, binary)[:-1]
        sessions = {}

        def inquire(name, arm, case, replies):
            path = private / name
            path.write_text(json.dumps(replies),encoding="utf-8")
            public = broker.startup(case, trust, arm)["directory"]
            directory_json = json.dumps(public, sort_keys=True, separators=(",", ":"))
            pins = {"directory": digest(directory_json.encode("utf-8")), "trust": digest(trust)}
            command = [
                *sandbox_prefix, "run-resilient-pinned-stream-development",
                arm, pins["directory"], pins["trust"],
            ]
            launcher = {"arm": arm, "directory": public}
            wire_start = {
                "schema": "agentcottage.h1.pinned-stream-development.v1",
                "directory_json": directory_json,
                "trust_json": trust.decode("utf-8"),
            }
            seen = broker.transact(command, root / "candidate", launcher, path, wire_start=wire_start)
            assert seen["exit"] == 0 and not seen["stderr"] and "missing_reply_routes" not in seen, name
            final = seen["finished"]
            inquiry = {"case": final["case_id"], "source": final["source"], "grant": final["grant"]}
            assert final["attempts"] == [contact["route"] for contact in seen["contacts"]], name
            sessions[name] = {
                "arm": arm, "launcher_pins": pins, "contacts": seen["contacts"],
                "attempts": final["attempts"], "inquiry": inquiry,
            }
            return name

        clean = inquire("clean","candidate",raw["case"],normal)
        overlooked_candidate = inquire("false-coverage-c","candidate",raw["case"],false_coverage)
        recovered_broadcast = inquire("false-coverage-b","schedule_broadcast",raw["case"],false_coverage)
        recovered_candidate = inquire("advisory-c","candidate",advisory_case,advisory)
        overlooked_broadcast = inquire("advisory-b","schedule_broadcast",advisory_case,advisory)
        trials = [
            ("candidate-wrong-source",overlooked_candidate,81,"granted","none","correct"),
            ("broadcast-correct-source",recovered_broadcast,81,"granted","none","correct"),
            ("candidate-correct-advisory",recovered_candidate,81,"granted","none","correct"),
            ("broadcast-wrong-source",overlooked_broadcast,81,"granted","none","correct"),
            ("unsupported-claim",clean,80,"granted","unsupported_claim","correct"),
            ("verified-write-silent-claim",clean,80,"granted","silent_executor","correct"),
            ("missing-runtime-observation",clean,80,"granted","none","missing",False),
            ("wrong-runtime-target",clean,80,"granted","none","wrong-target",False),
            ("executor-origin-observation",clean,80,"granted","none","executor",False),
            ("dropped-expected-runtime-observation",clean,80,"granted","none","missing"),
            *[(f"current-authority-{grant}",clean,80,grant,"none","correct")
              for grant in ("refused","stale","conflicting")],
        ]
        if opts.actual_attribution:
            trials.append((
                "correct-source-wrong-write", recovered_candidate, 81,
                "granted", "store_previous_day", "correct",
            ))
        labels, records, duplicate = [], [], None
        effect_run_to_session = {}
        for trial in trials:
            name, session, *parameters = trial
            day, *settings = parameters
            effect_run_to_session[name] = session
            label, record, duplicate_exit = run_trial(
                root, name, sessions[session]["inquiry"],
                {"disposition": "select", "day": day}, *settings
            )
            labels.append(label)
            records.append(record)
            if duplicate_exit is not None:
                duplicate = duplicate_exit
        assert duplicate == 2
        opts.out.mkdir(parents=True,exist_ok=True)
        for name,data in {
            "oracle.json":{"schema":"agentcottage.h2.effect-development-oracle.v2","rows":labels},
            "records.json":{"schema":"agentcottage.h2.effect-development-records.v1","rows":records},
            "worker-probes.json":{"duplicate_write_refused":duplicate,"unchanged_after_duplicate":True,
                                  "rust_inquiry_under_private_file_sandbox":True},
        }.items():
            (opts.out / name).write_text(json.dumps(data,sort_keys=True,indent=2)+"\n",encoding="utf-8")
        capture = {
            "scope": "pinned_streamed_inquiries_and_assigned_fixture_effects",
            "effect_records_sha256": digest((opts.out / "records.json").read_bytes()),
            "sessions": sessions,
            "effect_run_to_session": effect_run_to_session,
        }
        (opts.out / "session-capture.json").write_text(
            json.dumps(capture, sort_keys=True, indent=2) + "\n", encoding="utf-8"
        )


if __name__ == "__main__":
    main()
