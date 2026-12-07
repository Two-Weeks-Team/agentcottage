import gzip
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
from subprocess import check_output
import sys
import tarfile


CONFIG = Path(__file__).with_name("selection.json")
AUDIT_PATH = "docs/research/evidence/independent/figure-inventory"
FIGURE_SCHEMA = "docs/research/evidence/independent/image-manifest.schema.json"


def digest(data):
    return sha256(data).hexdigest()


def encode(data):
    return (json.dumps(data, sort_keys=True, indent=2) + "\n").encode()


def read_blob(head, locator):
    path = PurePosixPath(locator)
    assert re.fullmatch(r"[0-9a-f]{40}", head)
    assert path.as_posix() == locator and not path.is_absolute() and ".." not in path.parts
    assert "\n" not in locator and "\\" not in locator
    return check_output(["git", "cat-file", "blob", f"{head}:{locator}"])


def guide(catalogue):
    markdown = [
        "# AgentCottage private review inventory",
        "",
        f"Evidence cutoff `{catalogue['evidence_head']}`. Each repository file is stored under its exact Git head and path. "
        "Use `catalogue.json` for the source pins and `shasum -a 256 -c SHA256SUMS` to verify the extracted files.",
        "",
        "Historical H1 missed the combined gate in both scored fixtures. H2 has comparative support within those fixtures. "
        "Fresh H1 and H2, field efficiency, the paired M2 effect and successor, and actual H3 feasibility and confirmation remain open. "
        "The package contains existing project-internal review and preserves the final external review requirement.",
        "",
        "Protected originals are absent. Original manifests retain the opaque references. "
        "Exact commands and Git locators remain in the source reports. Some historical links point to the authorized repository.",
    ]
    for section in catalogue["sections"]:
        markdown.extend(("", f"## {section['title']}", ""))
        markdown.extend(f"- [{item['locator']}]({item['member']})" for item in section["items"])
    markdown.extend(("", "## Figure manifests", ""))
    markdown.extend(f"- [{Path(item['locator']).name}]({item['member']})" for item in catalogue["figures"])
    return ("\n".join(markdown) + "\n").encode()


def collect():
    config = json.loads(CONFIG.read_bytes())
    files = {}
    entries = {}

    def add(head, locator, expected=None):
        member = f"repo/{head}/{locator}"
        if member not in files:
            files[member] = read_blob(head, locator)
            entries[member] = {"head": head, "locator": locator, "member": member,
                               "sha256": digest(files[member]), "bytes": len(files[member])}
        if expected is not None:
            assert entries[member]["sha256"] == expected, member
        return entries[member]

    audit_head = config["figure_audit_head"]
    audit_files = [add(audit_head, f"{AUDIT_PATH}/{name}") for name in
                   ("README.md", "first.json", "shareable-locators.txt", "SHA256SUMS")]
    audit = json.loads(files[audit_files[1]["member"]])
    allowed = set(files[audit_files[2]["member"]].decode().splitlines())
    assert audit["nonempty_issue_manifests"] == 0 and audit["protected_references_dereferenced"] == 0
    add(audit["evidence_cutoff"], FIGURE_SCHEMA, audit["schema_sha256"])

    figures = []
    figure_sources = set()
    protected = 0
    for row in audit["manifests"]:
        figure = add(audit["evidence_cutoff"], row["manifest"], row["sha256"])
        figures.append(figure)
        data = json.loads(files[figure["member"]])
        for source in data["sources"]:
            if source["locator_type"] == "protected_reference":
                protected += 1
                continue
            assert source["locator_type"] == "repository" and source["locator"] in allowed
            item = add(source["head"], source["locator"], source["sha256"])
            figure_sources.add(item["member"])
    assert len(figure_sources) == audit["distinct_checked_git_sources"]
    assert protected == sum(row["protected_references_unopened"] for row in audit["manifests"])

    sections = [{"title": "Figure evidence inventory and checks", "items": audit_files}]
    for group in config["selections"]:
        head = group.get("head", config["evidence_head"])
        sections.append({"title": group["section"], "items": [add(head, locator) for locator in group["paths"]]})
    catalogue = {
        "scope": "local private interim evidence inventory",
        "evidence_head": config["evidence_head"],
        "figure_audit_head": audit_head,
        "protected_reference_mentions": protected,
        "protected_originals_included": 0,
        "figures": figures,
        "sections": sections,
        "members": [entries[name] for name in sorted(entries)],
    }
    files["README.md"] = guide(catalogue)
    files["catalogue.json"] = encode(catalogue)
    files["SHA256SUMS"] = "".join(f"{digest(files[name])}  {name}\n" for name in sorted(files)).encode()
    return files, catalogue


def write_archive(destination, files):
    with destination.open("xb") as raw:
        with gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT) as archive:
                for name in sorted(files):
                    data = files[name]
                    member = tarfile.TarInfo(name)
                    member.size = len(data)
                    member.mode = 0o644
                    archive.addfile(member, BytesIO(data))


destination = Path(sys.argv[1])
files, catalogue = collect()
write_archive(destination, files)
print(encode({"archive_sha256": digest(destination.read_bytes()), "bytes": destination.stat().st_size,
              "members": len(files), "exact_git_members": len(catalogue["members"]),
              "figure_manifests": len(catalogue["figures"]),
              "protected_originals_included": catalogue["protected_originals_included"]}).decode(), end="")
