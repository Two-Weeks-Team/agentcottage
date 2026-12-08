#!/bin/sh
# Replay the figures and supporting controls from one extracted private packet.
set -eu

packet=$1
scratch=$2
python=${PYTHON:-python3}
figure_python=${FIGURE_PYTHON:-python3}
development=$packet/supplement/docs/research/development
observer_fixture=$development/h1-transport-coverage/first.tar.gz
reference=$scratch/reference

mkdir "$scratch" "$reference"
printf 'ae74e7b453438fd6d1dbfefc54d90e2a9ebb109c3f9fcf4d13526794c7995297  %s\n' "$observer_fixture" | shasum -a 256 -c
tar -xzf "$observer_fixture" -C "$reference"
AGENTCOTTAGE_DISCLOSED_TRANSPORT=$reference
export AGENTCOTTAGE_DISCLOSED_TRANSPORT
"$python" --version
"$python" -B -c 'import cryptography; print("cryptography", cryptography.__version__)'
"$figure_python" -B -c 'import matplotlib; print("Matplotlib", matplotlib.__version__)'

(
    cd "$development/h1-field-shared-cost"
    timeout 12 "$python" -B -m unittest -v test_audit
    timeout 15 "$python" -B replay.py > "$scratch/shared.json"
    cmp "$scratch/shared.json" first.json
    timeout 45 "$figure_python" -B render.py "$scratch/shared.json" "$scratch/shared.png"
    cmp "$scratch/shared.png" shared-cost.png
)
(
    cd "$development/h1-field-charge-partition"
    timeout 12 "$python" -B -m unittest -v test_partition
    timeout 15 "$python" -B replay.py > "$scratch/partition.json"
    timeout 15 "$python" -B replay.py --inventory > "$scratch/inventory.json"
    timeout 15 "$python" -B replay.py --support > "$scratch/support.json"
    cmp "$scratch/partition.json" first.json
    cmp "$scratch/inventory.json" inventory.json
    cmp "$scratch/support.json" support.json
    timeout 45 "$figure_python" -B render.py "$scratch/partition.json" "$scratch/inventory.json" "$scratch/partition.png"
    cmp "$scratch/partition.png" charge-partition.png
)
(
    cd "$development/h1-observer-cost-join"
    timeout 12 "$python" -B -m unittest -v test_join
    timeout 15 "$python" -B replay.py "$reference" > "$scratch/observer.json"
    timeout 15 "$python" -B replay.py "$reference" --view-scope > "$scratch/views.json"
    timeout 15 "$python" -B replay.py "$reference" --malformed > "$scratch/malformed.json"
    timeout 12 "$python" -B pending_replay.py "$reference" > "$scratch/pending.json"
    timeout 10 "$python" -B inspect_closure.py "$reference" "$observer_fixture" > "$scratch/closure.json"
    cmp "$scratch/observer.json" first.json
    cmp "$scratch/views.json" views.json
    cmp "$scratch/malformed.json" malformed.json
    cmp "$scratch/pending.json" pending.json
    cmp "$scratch/closure.json" closure-comparison.json
    timeout 45 "$figure_python" -B render.py "$scratch/observer.json" "$scratch/observer.png"
    cmp "$scratch/observer.png" observer-cost-join.png
)
(
    cd "$development/h1-observation-checkpoint"
    timeout 12 "$python" -B -m unittest -v test_checkpoint
    timeout 15 "$python" -B replay.py "$reference" --receipts "$scratch/checkpoint-receipts.json" > "$scratch/checkpoint.json"
    timeout 15 "$python" -B replay.py "$reference" --audit --receipts "$scratch/audit-receipts.json" > "$scratch/checkpoint-audit.json"
    timeout 12 "$python" -B check_quiet_history.py "$reference" > "$scratch/quiet.json"
    cmp "$scratch/checkpoint.json" first.json
    cmp "$scratch/checkpoint-audit.json" audit.json
    cmp "$scratch/checkpoint-receipts.json" receipts.json
    cmp "$scratch/audit-receipts.json" audit-receipts.json
    cmp "$scratch/quiet.json" quiet-history.json
    timeout 45 "$figure_python" -B render.py "$scratch/checkpoint.json" "$scratch/checkpoint-audit.json" "$scratch/checkpoint.png"
    cmp "$scratch/checkpoint.png" checkpoint.png
)
(
    cd "$development/h1-current-history-read"
    timeout 12 "$python" -B -m unittest -v test_read_gate
    timeout 15 "$python" -B replay.py "$reference" --receipts "$scratch/read-receipts.json" > "$scratch/read.json"
    timeout 15 "$python" -B replay.py "$reference" --authorization --receipts "$scratch/read-authorization-receipts.json" > "$scratch/read-authorization.json"
    timeout 15 "$python" -B replay.py "$reference" --authority-structure --receipts "$scratch/read-structure-receipts.json" > "$scratch/read-structure.json"
    cmp "$scratch/read.json" first.json
    cmp "$scratch/read-authorization.json" authorization.json
    cmp "$scratch/read-structure.json" authority-structure.json
    cmp "$scratch/read-receipts.json" receipts.json
    cmp "$scratch/read-authorization-receipts.json" authorization-receipts.json
    cmp "$scratch/read-structure-receipts.json" authority-structure-receipts.json
    timeout 45 "$figure_python" -B render.py "$scratch/read.json" "$scratch/read.png"
    cmp "$scratch/read.png" current-history-read.png
)
shasum -a 256 "$scratch/shared.png" "$scratch/partition.png" "$scratch/observer.png" "$scratch/checkpoint.png" "$scratch/read.png"
