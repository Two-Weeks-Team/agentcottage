#!/bin/sh
# Gate the exact public crossed replay with the independent condition audit.
set -eu
umask 077
out=$1
scorer=$2
auditor=$3
reference=$4
runs=$5
archive=docs/research/development/h1-stream-ledger/first.tar.gz

sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
require_pin() {
  if test "$(sha "$1")" != "$2"; then
    printf '%s\n' "Crossed development provenance pin mismatch" >&2
    exit 2
  fi
}

require_pin "$auditor" 359a6ace9ddc7278cf3da2d52eb8618d0b0a76517cb21440d42bb793e767059c
require_pin "$reference/plan.json" 1f6a146c7501f3b7c838f20966ae4de73213bc139889d753bdbb7bf7ba554664
require_pin "$reference/oracle.json" 90973077d449e9e26dcb2876a3104fbcee849afe451d421313ebbe4c038a2126
require_pin "$reference/frozen.json" 6f87024ebde86204e6c446ddc4711740bce4bc59e4c72b34f6b4657bbf74213a
require_pin "$archive" b8e9c71976330654187290cf75ce21f9dbdfcc0eefa014ce1bb6ffdd12f22a64

mkdir -p "$out"
timeout 30 python3 -I -B "$auditor" --validate "$reference" "$archive" "$runs" > "$out/audit.json"
exec timeout 30 "$scorer" score-h1-crossed-development \
  "$reference/plan.json" "$(sha "$reference/plan.json")" \
  "$reference/oracle.json" "$(sha "$reference/oracle.json")" \
  "$runs" "$(sha "$runs")"
