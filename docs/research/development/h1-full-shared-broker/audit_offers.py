"""Read the first archive and reconcile all profiles against one ordinary offer."""

from collections import Counter
import gzip
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile


def ordinary_frame(contact):
    raw = contact["offered_json"].encode()
    assert sha256(raw).hexdigest() == contact["offered_sha256"]
    frame = json.loads(raw)
    del frame["response"]["attachments"]
    assert frame["route"] == contact["endpoint"] and frame["response"]["status"] == contact["outcome"]
    return frame


def audit(path):
    data = gzip.decompress(path.read_bytes())
    with tarfile.open(fileobj=BytesIO(data), mode="r:") as archive:
        def member(name):
            return archive.extractfile(name).read()

        def parse(name):
            return json.loads(member(name))

        shards = [parse(f"{witness}/shard.json") for witness in (1, 2, 3)]
        roots = [row["root"] for row in shards[0]["profiles"][0]["roots"]]
        references = {}
        for root in roots:
            folder = f"1/complete-00/{root}"
            broadcast = parse(f"{folder}/contact-log.json")["schedule_broadcast"]
            references[root] = (member(f"{folder}/directory.json"), member(f"{folder}/trust.json"),
                                [ordinary_frame(contact) for contact in broadcast])

        totals = Counter()
        registry_results = Counter()
        compared = 0
        for shard in shards:
            for result in shard["profiles"]:
                observed = Counter()
                for row in result["roots"]:
                    root = row["root"]
                    folder = f"{shard['witness']}/{result['profile']['id']}/{root}"
                    directory, trust, expected = references[root]
                    assert member(f"{folder}/directory.json") == directory
                    assert member(f"{folder}/trust.json") == trust
                    contacts = parse(f"{folder}/contact-log.json")
                    actual = parse(f"{folder}/frozen-schedule-contacts.json")
                    assert actual == contacts["schedule_broadcast"]
                    assert [ordinary_frame(hit) for hit in actual] == expected
                    contacts["frozen_schedule_broadcast"] = actual
                    assert {arm: len(hits) for arm, hits in contacts.items()} == row["charges"]
                    for arm, hits in contacts.items():
                        observed[arm] += len(hits)
                        registry_results.update(hit["outcome"] for hit in hits if arm == "frozen_r21" and hit["kind"] == "registry")
                    compared += 1
                assert observed == result["charges"]
                totals.update(observed)
    assert compared == 1740
    assert totals == {"candidate": 2618, "schedule_broadcast": 3770, "frozen_schedule_broadcast": 3770, "frozen_r21": 3342}
    assert registry_results == {"delivered": 288, "timeout": 292}
    return {"scope": "disclosed_synthetic_offer_and_accounting_audit", "neutral_directory_trust_and_ordinary_offers_exact": compared,
            "local_contact_totals": dict(totals), "frozen_r21_registry_results": dict(registry_results)}


if __name__ == "__main__":
    print(json.dumps(audit(Path(sys.argv[1])), indent=2, sort_keys=True))
