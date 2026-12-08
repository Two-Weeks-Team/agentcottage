"""Prepare and verify the disclosed operator-facing startup boundary."""

from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile


HERE = Path(__file__).resolve().parent
STARTUP_SCHEMA = "agentcottage.h1.pinned-stream-development.v1"


def digest(data):
    return sha256(data).hexdigest()


def fixture():
    return json.loads((HERE / "frozen.json").read_bytes())


def frame_path(root):
    return f"startups/{root}.ndjson"


def manifest(entries):
    return "".join(f"{digest(data)}  {name}\n" for name, data in sorted(entries.items())).encode()


def verified_frame(raw, root, pins):
    start = json.loads(raw)
    if (set(start) != {"schema", "directory_json", "trust_json"} or start["schema"] != STARTUP_SCHEMA
            or any(digest(start[name + "_json"].encode()) != pins[name] for name in ("directory", "trust"))):
        raise ValueError(f"different startup bytes for {root}")
    directory = json.loads(start["directory_json"])
    if directory["id"] != root:
        raise ValueError(f"foreign directory for {root}")
    return sum(route["scope"] == "schedule" and route["granted"] for route in directory["routes"])


def build(archive_path, out):
    frozen = fixture()
    if digest(archive_path.read_bytes()) != frozen["archive_sha256"]:
        raise ValueError("disclosed archive digest differs")
    entries = {"README.md": (HERE / "OPERATOR.md").read_bytes()}
    checked = routes = 0
    with tarfile.open(archive_path) as archive:
        for root, pins in frozen["roots"].items():
            frames = set()
            for profile in frozen["profiles"]:
                for arm in frozen["arms"]:
                    stream = json.load(archive.extractfile(f"{profile}/{root}/{arm}.json"))
                    frames.add(stream["startup"].encode())
                    checked += 1
            if len(frames) != 1:
                raise ValueError(f"startup depends on arm or profile for {root}")
            raw = frames.pop()
            routes += verified_frame(raw, root, pins)
            entries[frame_path(root)] = raw + b"\n"
    if (len(frozen["roots"]), checked, routes) != (frozen["expected_roots"], frozen["expected_startups"], frozen["expected_routes"]):
        raise ValueError("fixture denominator differs")
    out.mkdir()
    (out / "startups").mkdir()
    for name, data in entries.items():
        (out / name).write_bytes(data)
    (out / "SHA256SUMS").write_bytes(manifest(entries))
    return {"scope": "disclosed_development_startup_only", "literal_startups_matched": checked,
            "released_root_frames": len(frozen["roots"]), "eligible_schedule_routes": routes,
            "policy_launches": 0, "independent_comparator_credit": 0, "empirical_primary_credit": 0}


def verify(folder):
    entries = {
        path.relative_to(folder).as_posix(): path.read_bytes()
        for path in folder.rglob("*")
        if path.is_file() and path.name != "SHA256SUMS"
    }
    if manifest(entries) != (folder / "SHA256SUMS").read_bytes():
        raise ValueError("checksum mismatch")


if __name__ == "__main__":
    action, *paths = sys.argv[1:]
    try:
        if action == "build":
            print(json.dumps(build(*map(Path, paths)), sort_keys=True))
        elif action == "verify":
            verify(Path(paths[0]))
        else:
            raise ValueError("unknown command")
    except (AttributeError, KeyError, OSError, TypeError, ValueError, tarfile.TarError) as error:
        print(error, file=sys.stderr)
        sys.exit(2)
