"""Replay the actual H1 policies under a pinned direct-registry cutoff fixture."""

import gzip
from hashlib import sha256
import importlib.util
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from types import SimpleNamespace

from deadline import arrival_disposition, timeout_mask


HERE = Path(__file__).parent


def digest(raw):
    return sha256(raw).hexdigest()


def write(path, doc):
    path.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")


def checkout_blob(repo, ref, pin, path):
    content = subprocess.check_output(["git", "-C", str(repo), "show", ref], timeout=12)
    if digest(content) != pin:
        raise ValueError(f"pinned source differs: {ref}")
    path.write_bytes(content)


def load_pins():
    manifest = dict((path, pin) for pin, path in (line.split() for line in
                    (HERE / "FIXTURE-SHA256SUMS").read_text().splitlines()))
    data = []
    for name in ("pins.json", "oracle.json"):
        raw = (HERE / name).read_bytes()
        if digest(raw) != manifest[name]:
            raise ValueError(f"changed fixture contract: {name}")
        data.append(json.loads(raw))
    return data


def contacts_and_coverage(folder, claim, elapsed, cutoff):
    routes = json.loads((folder / "contact-log.json").read_bytes())
    contacts = [hit for hit in routes["frozen_r21"] if hit["kind"] == "registry"]
    phases = json.loads((folder / "frozen-child-streams.json").read_bytes())
    child_coverages = [json.loads(row["input_json"])["rows"][0]["coverage"] for row in phases]
    assert child_coverages[0] is None
    if claim is None:
        assert not contacts and all(value is None for value in child_coverages)
        return None
    hit, = contacts
    result = arrival_disposition(elapsed, cutoff)
    assert hit["outcome"] == result
    offered = json.loads(claim)["reply"]["claim_json"]
    if result == "delivered":
        assert hit["offered_json"] == claim and child_coverages[1:] == [json.loads(offered)]
    else:
        assert "offered_json" not in hit and all(value is None for value in child_coverages)
    return {"arrival": elapsed, "deadline": cutoff, "disposition": result, "charged_registry_attempts": 1,
            "projected_claim": any(value is not None for value in child_coverages),
            "literal_offer_sha256": digest(claim.encode())}


def archive_matches(old, folder, reference):
    if reference is None:
        return None
    members = [member for member in old.getmembers() if member.isfile() and member.name.startswith(reference + "/")]
    assert members
    for member in members:
        remaining = member.name.removeprefix(reference + "/")
        assert old.extractfile(member).read() == (folder / remaining).read_bytes(), member.name
    return len(members)


def run_profile(name, case, checks, inputs):
    fixture = checks["fixture"]
    arrivals = dict(zip(checks["ordered_closure_roots"], case["arrivals"], strict=True))
    cutoff = fixture["cutoff"]
    mask = timeout_mask(case["arrivals"], cutoff)
    assert mask == case["timeout_mask"]
    profile = {"archive_profile": fixture["attachment_archive_profile"], "timeout_mask": mask,
               "first_loss_mask": fixture["first_loss_mask"]}
    roots, timing = [], {}
    profile_path = inputs.captured / name
    for root, width in inputs.widths.items():
        folder = profile_path / root
        row = inputs.shared.rehearse_case(root, width, profile, inputs.binaries, inputs.pins, inputs.inline_archive,
                                          inputs.claims, inputs.source_oracle[root], inputs.driver, inputs.projection, folder)
        inputs.grid.frozen_schedule(inputs.shared, inputs.projection, inputs.binaries.frozen, folder, row)
        roots.append(row)
        proof = contacts_and_coverage(folder, inputs.claims.get(root), arrivals.get(root), cutoff)
        if proof is not None:
            timing[root] = proof
    counts = {arm: sum(row["charges"][arm] for row in roots)
              for arm in ("candidate", "frozen_schedule_broadcast", "frozen_r21")}
    assert counts == {"candidate": checks["candidate_contacts"],
                      "frozen_schedule_broadcast": checks["frozen_schedule_contacts"],
                      "frozen_r21": case["frozen_selective_contacts"]}
    assert len(roots) == checks["verified_decisions_per_real_code_arm"]
    assert sum(row["charged_registry_attempts"] for row in timing.values()) == checks["registry_attempts_per_profile"]
    return {"charges": counts, "verified_source_and_grant_per_arm": len(roots), "registry": timing,
            "matched_prior_files": archive_matches(inputs.prior_archive, profile_path, case["reference_profile"]),
            "candidate_meets_broadcast_threshold": 10 * counts["candidate"] <= 7 * counts["frozen_schedule_broadcast"],
            "candidate_minus_frozen_selective": counts["candidate"] - counts["frozen_r21"]}


def main(repo, modern, frozen, output):
    pins, oracle = load_pins()
    if digest(modern.read_bytes()) != pins["modern_sha256"] or digest(frozen.read_bytes()) != pins["frozen_sha256"]:
        raise ValueError("unexpected Stage 1 or signed R2.1 executable bytes")
    output.mkdir()
    base = output / "broker"
    base.mkdir()
    for path, pin in pins["broker_files"].items():
        checkout_blob(repo, f"{pins['broker_head']}:{pins['broker_path']}/{path}", pin, base / path)
    checkout_blob(repo, f"{pins['grid_head']}:{pins['grid_path']}", pins["grid_sha256"], base / "grid.py")
    spec = importlib.util.spec_from_file_location("shared_broker", base / "replay.py")
    shared = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(shared)
    grid = shared.import_file("full_grid", base / "grid.py")

    fixture = oracle["fixture"]
    author_pins = json.loads((base / "pins.json").read_bytes())
    assert all(pins[key] == author_pins[key] for key in ("modern_sha256", "frozen_sha256"))
    assert author_pins["witness_omission"] == fixture["witness_omission"]
    input_dir = output / "inputs"
    shared.extract_pinned_inputs(repo, input_dir, author_pins)
    driver = shared.import_file("inline_driver", input_dir / "h1-inline-relay/replay.py")
    projection = shared.import_file("frozen_projection", input_dir / "projection.py")
    claims = shared.registry_claims(input_dir / "registry.jsonl")
    assert set(claims) == set(oracle["ordered_closure_roots"])
    with tarfile.open(input_dir / "batch.tar.gz") as batch:
        raw_oracle = batch.extractfile(author_pins["oracle_member"]).read()
    assert digest(raw_oracle) == author_pins["oracle_sha256"]
    source_truth = {row["root"]: row for row in json.loads(raw_oracle)["rows"]}
    widths = {f"public-{kind}-{index}": width for kind, group in author_pins["widths"].items()
              for index, width in enumerate(group)}
    assert widths.keys() == source_truth.keys() and len(widths) == fixture["root_count"]
    assert sum(widths.values()) == oracle["frozen_schedule_contacts"]
    attempted = output / "captured"
    attempted.mkdir()
    write(attempted / "literal-registry-offers.json", claims)
    (attempted / "source-oracle.json").write_bytes(raw_oracle)
    with tarfile.open(fileobj=BytesIO(gzip.decompress((input_dir / "inline.tar.gz").read_bytes())), mode="r:") as archive, \
         tarfile.open(base / "first.tar.gz") as old:
        inputs = SimpleNamespace(shared=shared, grid=grid, binaries=SimpleNamespace(modern=modern, frozen=frozen),
                                 pins=author_pins, claims=claims, source_oracle=source_truth, widths=widths, driver=driver,
                                 projection=projection, inline_archive=archive, prior_archive=old, captured=attempted)
        cases = {name: run_profile(name, case, oracle, inputs)
                 for name, case in oracle["cases"].items()}
    result = {"scope": "disclosed_synthetic_h1_direct_registry_deadline_sensitivity", "fixture": fixture,
              "cases": cases, "candidate_cap": oracle["candidate_cap"], "charged_preparation_in_fixture": 0,
              "independently_operated_comparator_observed": False, "empirical_primary_credit": 0}
    write(attempted / "first.json", result)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(*(Path(raw).resolve() for raw in sys.argv[1:]))
