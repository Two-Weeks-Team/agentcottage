#!/usr/bin/env bash
set -euo pipefail

repo=$1
head=$2
scratch=$3
plot_python=$4
lane=docs/research/development/h2-execution-authority
red=d8370e172636dee809dc0cd1e3aad9f83202d254
worker=53b760f3e5d7f51d81c54115fe381cb285f4baa3
inquiry=70f1ec0143bb76f6ec9a511ac2e6a284391cad79
mkdir -m 700 "$scratch"
export AGENTCOTTAGE_H2_WORKER="$scratch/worker.py"
export AGENTCOTTAGE_H2_DISCLOSED="$scratch/inquiry.tar.xz"
export MPLCONFIGDIR="$scratch/matplotlib"
mkdir "$MPLCONFIGDIR"

record() {
    local expected=$1 actual=0
    shift
    printf 'cwd=%s\ncommand=' "$PWD"
    printf ' %q' "$@"
    printf '\n'
    "$@" || actual=$?
    printf 'exit=%d\n' "$actual"
    [[ "$actual" == "$expected" ]]
}

extract() {
    mkdir "$3"
    git -C "$1" archive "$2" -- "$lane" | tar -xf - -C "$3"
}

if [[ -n "${AGENTCOTTAGE_MPL_SEED:-}" ]]; then
    record 0 cp "${AGENTCOTTAGE_MPL_SEED}"/fontlist-v*.json "$MPLCONFIGDIR"
fi

git -C "$repo" show "$worker:docs/research/development/h2-effects/target-fixture.py" > "$AGENTCOTTAGE_H2_WORKER"
git -C "$repo" show "$inquiry:docs/research/development/h2-frozen-ablation/first.tar.xz" > "$AGENTCOTTAGE_H2_DISCLOSED"
record 0 shasum -a 256 "$AGENTCOTTAGE_H2_WORKER" "$AGENTCOTTAGE_H2_DISCLOSED"
record 0 python3 -B -c 'import platform, sqlite3; print(platform.platform(), platform.python_version(), sqlite3.sqlite_version)'
record 0 "$plot_python" -B -c 'import matplotlib, PIL; print(matplotlib.__version__, PIL.__version__)'

record 0 extract "$repo" "$red" "$scratch/red"
(
    cd "$scratch/red/$lane"
    record 1 timeout 15 python3 -B -m unittest -v test_guard > "$scratch/red.log" 2>&1
)
record 0 rg -F 'FAILED (failures=3)' "$scratch/red.log"
for name in a b; do
    record 0 extract "$repo" "$head" "$scratch/$name"
    (
        cd "$scratch/$name/$lane"
        record 0 timeout 15 python3 -B -m unittest -v test_guard > "$scratch/green-$name.log" 2>&1
        record 0 timeout 30 python3 -B replay.py "$scratch/result-$name" > "$scratch/replay-$name.log" 2>&1
        record 0 timeout 45 "$plot_python" -B render.py "$scratch/result-$name/first.json" "$scratch/$name.png"
    )
done
record 0 cmp "$scratch/result-a/first.json" "$scratch/result-b/first.json"
record 0 cmp "$scratch/a.png" "$scratch/b.png"
record 0 shasum -a 256 "$scratch/result-a/first.json" "$scratch/a.png"
