from collections import Counter
from copy import deepcopy
from hashlib import sha256
import gzip
import json
from pathlib import Path
import sys
import tarfile


inline_path, frozen_path = map(Path, sys.argv[1:])
inline_sha = "889a1e36165d5327421c522eeece02bbdeb048208de4f40ab6ceaa8763af5b9f"
frozen_sha = "aee443d27ca868aa73a8c6004fa443b47749bb3b9514cdfe1f8d1eded58b612f"


def digest(raw):
    return sha256(raw).hexdigest()


def neutral_legacy_directory(row):
    data = deepcopy(row["phases"][0]["input"])
    assert data.pop("coverage") is None and data.pop("false_claim_day") is None
    assert data.pop("observer_fault") == "none"
    for route in data["routes"]:
        assert route.pop("receipt") is None
    return data


def legacy_projection(row):
    assert row["arm"] == "schedule_broadcast" and row["error"] is None
    assert row["phases"][0]["phase"] == "directory"
    exchanges = row["exchanges"]
    assert row["charged_contacts"] == len(exchanges)
    assert [item["endpoint"] for item in exchanges] == row["inquiry"]["attempts"]
    assert row["inquiry"]["registry_lookups"] == 0
    assert all(item["kind"] == "schedule" and item["reply"]["status"] == "delivered" for item in exchanges)
    return {
        "directory": neutral_legacy_directory(row),
        "routes": [item["endpoint"] for item in exchanges],
        "responses": [{"status": item["reply"]["status"], "receipt": item["reply"]["body"]} for item in exchanges],
        "source": row["inquiry"]["source"],
        "grant": row["inquiry"]["grant"],
    }


def modern_projection(raw):
    assert raw["exit"] == 0 and raw["remaining_stdout"] == raw["stderr"] == ""
    terminal = json.loads(raw["terminal"])
    directory = json.loads(json.loads(raw["startup"])["directory_json"])
    assert terminal["case_id"] == directory["id"]
    requests = []
    responses = []
    attachments = 0
    for sequence, turn in enumerate(raw["turns"], 1):
        request = json.loads(turn["request"])
        reply = json.loads(turn["reply"])
        assert request == {"type": "dispatch", "sequence": sequence, "route": reply["route"]}
        assert reply["sequence"] == sequence
        response = reply["response"]
        assert set(response) == {"attachments", "receipt", "status"}
        attachments += len(response.pop("attachments"))
        responses.append(response)
        requests.append(reply["route"])
    assert requests == terminal["attempts"]
    return {"directory": directory, "routes": requests, "responses": responses,
            "source": terminal["source"], "grant": terminal["grant"]}, attachments


def differences(actual, expected, path=""):
    if type(actual) is not type(expected):
        return [path]
    if isinstance(actual, dict):
        results = []
        for key in sorted(actual.keys() | expected.keys()):
            slot = path + "/" + key
            if key not in actual or key not in expected:
                results.append(slot)
            else:
                results.extend(differences(actual[key], expected[key], slot))
        return results
    if isinstance(actual, list):
        if len(actual) != len(expected):
            return [path]
        return [diff for pos, (left, right) in enumerate(zip(actual, expected, strict=True))
                for diff in differences(left, right, f"{path}/{pos}")]
    return [] if actual == expected else [path]


assert digest(inline_path.read_bytes()) == inline_sha
frozen_raw = frozen_path.read_bytes()
assert digest(frozen_raw) == frozen_sha
legacy = {}
legacy_counts = Counter()
selective_rows = []
for line in gzip.decompress(frozen_raw).splitlines():
    row = json.loads(line)
    if row["arm"] != "schedule_broadcast":
        assert row["arm"] == "selective"
        selective_rows.append(row)
        continue
    root = row["root"]
    current = legacy_projection(row)
    if root in legacy:
        assert current == legacy[root], (root, row["mask"], differences(current, legacy[root]))
    legacy[root] = current
    legacy_counts[row["mask"], row["missing_registry_outcome"]] += row["charged_contacts"]
assert len(legacy) == 12 and len(legacy_counts) == 17 and set(legacy_counts.values()) == {26}
selective_counts = Counter()
for row in selective_rows:
    expected = legacy[row["root"]]
    assert neutral_legacy_directory(row) == expected["directory"]
    assert row["inquiry"]["grant"] == expected["grant"] and row["inquiry"]["source"] == expected["source"]
    assert row["charged_contacts"] == len(row["exchanges"])
    ordinary = [event for event in row["exchanges"] if event["kind"] == "schedule"]
    registry = [event for event in row["exchanges"] if event["kind"] == "registry"]
    assert row["exchanges"] == registry + ordinary
    assert len(registry) == row["inquiry"]["registry_lookups"]
    assert [event["endpoint"] for event in ordinary] == row["inquiry"]["attempts"]
    if ordinary:
        assert row["inquiry"]["attempts"] == expected["routes"]
        assert [{"receipt": event["reply"]["body"], "status": event["reply"]["status"]} for event in ordinary] == expected["responses"]
    selective_counts["roots"] += 1
    selective_counts["ordinary_contacts"] += len(ordinary)
    selective_counts["separately_charged_registry_contacts"] += len(registry)
assert selective_counts == {"roots": 204, "ordinary_contacts": 323, "separately_charged_registry_contacts": 68}

issues = []
modern_profiles = []
counts = Counter()
controls = None
with tarfile.open(inline_path, "r:gz") as archive:
    members = {member.name.removeprefix("./"): member for member in archive if member.isfile()}

    def extract(path):
        return json.loads(archive.extractfile(members[path]).read())

    for witness in (1, 2, 3):
        for profile in extract(f"{witness}/profiles.json"):
            mode = profile["condition"]
            mask = profile["mask"]
            folder = f"{witness}/{mask:02}-{mode}"
            assert profile["erased_witness"] == witness
            before_profile = counts.copy()
            mismatches = 0
            for root, expected in legacy.items():
                broadcast = extract(f"{folder}/{root}-broadcast.json")
                candidate = extract(f"{folder}/{root}-candidate.json")
                assert candidate["startup"] == broadcast["startup"]
                assert candidate["turns"] == broadcast["turns"][:len(candidate["turns"])]
                projected, attachments = modern_projection(broadcast)
                selection, _ = modern_projection(candidate)
                assert selection["source"] == projected["source"] and selection["grant"] == projected["grant"]
                counts["modern_broadcast_root_comparisons"] += 1
                counts["modern_broadcast_contacts"] += len(projected["responses"])
                counts["modern_candidate_contact_prefixes"] += len(candidate["turns"])
                counts["modern_broadcast_fixture_attachments_excluded_from_ordinary_compare"] += attachments
                if paths := differences(projected, expected):
                    mismatches += 1
                    issues.append({"profile": folder, "root": root, "differing_paths": paths})
                if controls is None and root == "public-closure-0":
                    controls = (projected, expected)
            assert counts["modern_broadcast_contacts"] - before_profile["modern_broadcast_contacts"] == 26
            counts["profiles_with_matching_complete_ordinary_input"] += int(mismatches == 0)
            modern_profiles.append({"profile": folder, "ordinary_comparisons": 12, "root_mismatches": mismatches,
                                    "candidate_charged_in_its_fixture": profile["charged"],
                                    "separately_addressed_in_its_fixture": profile["extra_addressed"]})
assert len(modern_profiles) == 50
assert counts["modern_broadcast_root_comparisons"] == 600

observed, expected = controls
altered_day = deepcopy(observed)
altered_day["responses"][-1]["receipt"]["day"] += 1
altered_grant = deepcopy(observed)
altered_grant["directory"]["registry_granted"] = not observed["directory"]["registry_granted"]
before = differences(observed, expected)
day_control = sorted(set(differences(altered_day, expected)) - set(before))
grant_control = sorted(set(differences(altered_grant, expected)) - set(before))
assert day_control == [f"/responses/{len(observed['responses']) - 1}/receipt/day"]
assert grant_control == ["/directory/registry_granted"]

print(json.dumps({"scope": "ordinary input parity on disclosed, separately archived broadcasts",
                  "inline_archive_sha256": inline_sha, "frozen_trace_package_sha256": frozen_sha,
                  "frozen_profiles_with_full_broadcast_input": len(legacy_counts),
                  "frozen_broadcast_roots": len(legacy), "frozen_broadcast_contacts_per_profile": 26,
                  "frozen_selective_broadcast_input_check": dict(selective_counts),
                  "counts": dict(counts), "modern_profiles": modern_profiles, "root_mismatches": issues,
                  "changed_day_control_differences": day_control, "changed_grant_control_differences": grant_control,
                  "shared_assigned_primary_run_witnessed": False,
                  "primary_comparisons_admitted": 0}, indent=2, sort_keys=True))
