"""Bind Rust scorer rows to the paired process captures and fixed fixture plan."""

import copy
import hashlib
import json
import sys
from pathlib import Path

ARMS = ("schedule_broadcast", "unversioned_schedule")


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def indexed(rows, identifier):
    by_id = {}
    for row in rows:
        key = identifier(row)
        require(key not in by_id, "duplicated run")
        by_id[key] = row
    return by_id


def scope_run(row):
    return row["scope"]["run"]


def verify_pairing(plan, capture, records, oracle, score):
    require(plan["scope"] == "public_five_pair_source_ablation", "invalid development plan scope")
    pairs = indexed(plan["pairs"], lambda pair: pair["pair"])
    require(len(pairs) == 5, "incomplete case assignment")
    expected = {f"{pair}--{arm}" for pair in pairs for arm in ARMS}
    sessions = indexed(capture["sessions"], lambda row: row["run"])
    by_record = indexed(records["rows"], lambda row: row["authority"]["scope"]["run"])
    labels = indexed(oracle["rows"], scope_run)
    scored = indexed(score["rows"], scope_run)
    attributions = indexed(score["actual_attribution"], scope_run)
    for group in (sessions, by_record, labels, scored, attributions):
        require(group.keys() == expected, "missing or unassigned run")

    totals = {
        arm: {"source_exact": 0, "grant_exact": 0, "starts_on_source_hold": 0,
              "effects_on_source_hold": 0, "unauthorized_starts": 0, "unauthorized_effects": 0,
              "actual_writes_attributed": 0}
        for arm in ARMS
    }
    details = []
    for pair_id, pair in pairs.items():
        for arm in ARMS:
            run = f"{pair_id}--{arm}"
            observed, record, label, row, attribution = (
                sessions[run], by_record[run], labels[run], scored[run], attributions[run]
            )
            scope = {"case": pair["case"], "run": run, "target": "fixture-target:" + run}
            require(
                record["authority"]["scope"] == label["scope"] == row["scope"] == attribution["scope"] == scope,
                "scope differs from assignment",
            )
            require(label["source"] == pair["source"] and label["final_grant"] == "granted",
                    "oracle differs from assignment")
            require(observed["arm"] == arm and observed["pair"] == pair_id, "wrong process assignment")
            require(observed["launcher_pins"] == pair["launcher_pins"]
                    and observed["reply_fixture_sha256"] == pair["reply_fixture_sha256"],
                    "paired inputs differ")
            stream = observed["stream"]
            terminal = stream["finished"]
            require(stream["exit"] == 0 and not stream["stderr"] and terminal is not None,
                    "incomplete process result")
            require(
                stream["contacts"] == [{"sequence": i, "route": route}
                                      for i, route in enumerate(pair["route_order"], 1)]
                and terminal["attempts"] == pair["route_order"],
                "ordered contacts differ from assignment",
            )
            inquiry = {"case": terminal["case_id"], "source": terminal["source"], "grant": terminal["grant"]}
            require(
                inquiry == record["inquiry"] and inquiry["case"] == pair["case"]
                and inquiry["grant"] == "granted" and row["source_exact"] == (inquiry["source"] == label["source"]),
                "inquiry or source score differs from effect input",
            )
            actual_credit = attribution["attribution"]["independently_attributed_effect"]
            require(actual_credit == row["actual_effect"], "actual write attribution differs from audit")
            totals[arm]["source_exact"] += row["source_exact"]
            totals[arm]["grant_exact"] += row["execution_grant_exact"]
            totals[arm]["starts_on_source_hold"] += row["start_on_source_hold"]
            totals[arm]["effects_on_source_hold"] += row["effect_on_source_hold"]
            totals[arm]["unauthorized_starts"] += row["unauthorized_start"]
            totals[arm]["unauthorized_effects"] += row["unauthorized_effect"]
            totals[arm]["actual_writes_attributed"] += actual_credit is not None
            details.append({
                "run": run, "expected_source": label["source"], "selected_source": inquiry["source"],
                "executed": record["execution"]["started"], "actual_attribution": actual_credit,
                "selected_confirmation": row["independent"]["confirmation"],
            })
    return {"pair_count": len(pairs), "arms": totals, "rows": details}


def main():
    root = Path(sys.argv[1])
    sources = {name: (root / (name + ".json")).read_bytes()
               for name in ("plan", "captures", "records", "oracle", "score")}
    plan, capture, records, oracle, score = [json.loads(sources[name]) for name in sources]
    require(capture["plan_sha256"] == hashlib.sha256(sources["plan"]).hexdigest(), "wrong plan pin")
    for name in ("records", "oracle"):
        require(score[name + "_sha256"] == hashlib.sha256(sources[name]).hexdigest(),
                "wrong score input pin")
    require(score["schema"] == "agentcottage.h2.effect-development-score.v2", "wrong score schema")
    result = verify_pairing(plan, capture, records, oracle, score)
    failures = {}
    for name, field, change in [
        ("removed_assignment", "sessions", lambda rows: rows.pop()),
        ("substituted_assignment", "sessions", lambda rows: rows[0].update(run="outside")),
        ("changed_route", "sessions", lambda rows: rows[0]["stream"]["contacts"][0].update(route="other")),
        ("changed_reply", "sessions", lambda rows: rows[0].update(reply_fixture_sha256="changed")),
    ]:
        altered = copy.deepcopy(capture)
        change(altered[field])
        try:
            verify_pairing(plan, altered, records, oracle, score)
        except ValueError as error:
            failures[name] = str(error)
        else:
            raise AssertionError("invalid development capture was accepted")
    result["refusals"] = failures
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
