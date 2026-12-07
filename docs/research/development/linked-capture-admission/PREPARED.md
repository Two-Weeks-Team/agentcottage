# Prepared public inputs for linked capture admission

Development preparation · 2026-12-08

The [protocol](PLAN.md) was pinned at `3ac5f1f`. The preparation
script writes the common assignment and records its digest before
creating the disposable effect targets. Each of the 24 assignments
joins one retained H1 broker session to one H2 target and records the
case, arm, root, run and exact broker cell commitment.

Two complete preparations produced byte-identical plan and
observation files. The 24 local assignments produced 16 starts,
eight verified absences and one unresolved audit. The candidate's
first ordinary root selected day 81; its separately read back
fixture effect contained the injected day 80 write. The corresponding
broadcast case retained a failed audit attempt. The pinned separate
H1 and H2 admission commands returned 18/26 and one unresolved
case of 24, respectively. The linked command remains pending.

| Prepared file | SHA-256 |
| --- | --- |
| `plan.json` | `c2687c5cbbdf89f7f175c2ffff221e796530cc3baa00a86e3ff648ec3c199d32` |
| `observations.json` | `aa1a7f02d977c553c29428d94e9dec2a1875608d9bfdc5ecd0df27bdd2c42d8c` |

The execution origin is recorded by the public fixture producer.
Independent actor and capture authentication remain required for
the prospective comparison. [Prepared capture inputs](prepared-inputs.tar.gz)

```sh
study=docs/research/development/linked-capture-admission
shasum -a 256 -c "$study/PREPARED-SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/prepared-inputs.tar.gz" -C "$out/reference"
timeout 60 python3 -B "$study/prepare.py" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```
