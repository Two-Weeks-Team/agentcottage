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
            or any(digest(start[name + "_json"].encode()) != pins[name] for name in ("directory", "trust"))
            or json.dumps(start, sort_keys=True, separators=(",", ":")).encode() + b"\n" != raw):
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
            entries[frame_path(root)] = raw
    if (len(frozen["roots"]), checked, routes) != (frozen["expected_roots"], frozen["expected_startups"], frozen["expected_routes"]):
        raise ValueError("fixture denominator differs")
    out.mkdir()
    (out / "startups").mkdir()
    for name, data in entries.items():
        (out / name).write_bytes(data)
    (out / "SHA256SUMS").write_bytes(manifest(entries))
    verify(out)
    return {"scope": "disclosed_development_startup_only", "literal_startups_matched": checked,
            "released_root_frames": len(frozen["roots"]), "eligible_schedule_routes": routes,
            "policy_launches": 0, "independent_comparator_credit": 0, "empirical_primary_credit": 0}


def verify(folder):
    frozen = fixture()
    start_path = folder / "startups"
    if (folder.is_symlink() or start_path.is_symlink()
            or {path.name for path in folder.iterdir()} != {"startups", "README.md", "SHA256SUMS"}
            or not start_path.is_dir()
            or {path.name for path in start_path.iterdir()} != {f"{root}.ndjson" for root in frozen["roots"]}):
        raise ValueError("operator kit members differ from allowlist")

    names = ["README.md", "SHA256SUMS", *(frame_path(root) for root in frozen["roots"])]
    entries = {}
    for name in names:
        path = folder / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"operator kit entry is not a regular file: {name}")
        entries[name] = path.read_bytes()
    checksum = entries.pop("SHA256SUMS")
    if entries["README.md"] != (HERE / "OPERATOR.md").read_bytes():
        raise ValueError("protocol note differs")
    for root, pins in frozen["roots"].items():
        verified_frame(entries[frame_path(root)], root, pins)
    if manifest(entries) != checksum:
        raise ValueError("checksum mismatch")


if __name__ == "__main__":
    try:
        action, *paths = sys.argv[1:]
        if action == "build" and len(paths) == 2:
            print(json.dumps(build(*map(Path, paths)), sort_keys=True))
        elif action == "verify" and len(paths) == 1:
            verify(Path(paths[0]))
        else:
            raise ValueError("unknown command")
    except (AttributeError, KeyError, OSError, TypeError, ValueError, tarfile.TarError) as error:
        print(error, file=sys.stderr)
        sys.exit(2)
