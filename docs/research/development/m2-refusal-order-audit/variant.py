"""Apply the frozen clock-gap control only to a scratch copy of the existing probe."""

from hashlib import sha256
from pathlib import Path
import sys


ORIGINAL_SHA256 = "fa33ec04b4cfee0c5691fb749dc8956e640cedf40a228bbfb7d0f79398e69d0d"

ORIGINAL = '''    let mut attempts = Vec::new();
    for attempt in ["stale-a", "stale-b"] {
        let request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
        let request_bytes = serde_json::to_vec(&request).unwrap();
        let actual_input = serde_json::from_slice(&request_bytes).unwrap();'''

VARIANT = '''    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let planned = ["stale-a", "stale-b"].map(|attempt| {
        let request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
        (attempt, serde_json::to_vec(&request).unwrap())
    });
    let mut attempts = Vec::new();
    let mut previous_denial = None;
    for (attempt, request_bytes) in planned {
        if let Some(previous) = previous_denial {
            let wait = Instant::now();
            while SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() <= previous {
                assert!(wait.elapsed() < Duration::from_secs(3), "fixture clock did not advance");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let actual_input = serde_json::from_slice(&request_bytes).unwrap();'''

ORIGINAL_ASSERTION = '''        assert_eq!(
            wire::verify_revocation_denial(&anchor, &prepared, refusal)
                .unwrap()
                .current_epoch,
            epoch
        );'''

VARIANT_ASSERTION = '''        let denial = wire::verify_revocation_denial(&anchor, &prepared, refusal).unwrap();
        assert_eq!(denial.current_epoch, epoch);
        if let Some(previous) = previous_denial {
            assert!(denial.denied_at > previous);
        }
        previous_denial = Some(denial.denied_at);'''


def render(path):
    literal = path.read_bytes()
    if sha256(literal).hexdigest() != ORIGINAL_SHA256:
        raise ValueError("unexpected original public probe")
    code = literal.decode()
    for old, new in ((ORIGINAL, VARIANT), (ORIGINAL_ASSERTION, VARIANT_ASSERTION),
                     ("    assert_ne!(attempts[0].1, attempts[1].1);",
                      "    assert_ne!(attempts[0].1, attempts[1].1);\n    assert_ne!(attempts[0].2, attempts[1].2);")):
        if code.count(old) != 1:
            raise ValueError("fixture variation must replace exactly one verified block")
        code = code.replace(old, new)
    return code


if __name__ == "__main__":
    sys.stdout.write(render(Path(sys.argv[1])))
