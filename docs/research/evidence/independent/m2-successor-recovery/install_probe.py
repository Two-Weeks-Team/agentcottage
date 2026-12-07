"""Extend the existing origin-only test in a clean disposable source archive."""

from hashlib import sha256
from pathlib import Path
import sys


ANCHOR_TEST_DIGEST = "e3254ab3184169ac5710c79d3ac02b477350d8a9f68490b18c6b4cf508a01443"


def main():
    test = Path(sys.argv[1])
    original = test.read_bytes()
    assert sha256(original).hexdigest() == ANCHOR_TEST_DIGEST
    source = original.decode()
    setup, after = Path(__file__).with_name("probe.rs").read_text().split("// --- AFTER REVOCATION ---\n")
    replacements = {
        "fn origin_cli_persists_one_start_and_emits_a_verifiable_refusal_on_stderr() {":
            "fn review_successor_recovery_cli() {",
        '    manifest["journals"] = json!({"origin": database, "receiver": receiver});\n':
            '    let excerpt = "disposable M2 successor test excerpt";\n'
            '    manifest["handoff_excerpt_sha256"] = json!(pin_for(excerpt.as_bytes()));\n'
            '    manifest["journals"] = json!({"origin": database, "receiver": receiver});\n',
        '    let revoke = wire_stdout(&root, &pin, "revoke", &[&database, &prepared]);':
            setup.rstrip() + '\n\n    let revoke = wire_stdout(&root, &pin, "revoke", &[&database, &prepared]);',
        '    assert_eq!(recovered, original_start);\n':
            '    assert_eq!(recovered, original_start);\n' + after,
    }
    for old, new in replacements.items():
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    test.write_text(source)


if __name__ == "__main__":
    main()
