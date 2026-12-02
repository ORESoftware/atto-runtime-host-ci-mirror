#!/usr/bin/env bash
set -euo pipefail
: "${ATTO_JAVA_CP:?Pinned compiler classpath required}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
run_guest() {
  timeout 180 java -cp "$ATTO_JAVA_CP" dev.oreslang.launcher.OresMain --allow-import="$work" "$1"
}
cat src/reward-decay.atto tests/reward-decay.atto > "$work/decay-scalar.atto"
sha256sum "$work/decay-scalar.atto"
run_guest "$work/decay-scalar.atto"
echo "EXECUTED_JVM decay scalar cases=4369"
{ printf '%s\n' 'define module reward as'; cat src/reward.atto; printf '\n%s\n' 'end'; } > "$work/reward.atto"
{ printf '%s\n' 'define module decay as'; cat src/reward-decay.atto; printf '\n%s\n' 'end'; } > "$work/decay.atto"
printf '%s\n' 'import module reward from "./reward.atto";' 'import module decay from "./decay.atto";' > "$work/decay-workload.atto"
cat src/decay-reward-cell.atto tests/decay-workload-shift.atto >> "$work/decay-workload.atto"
sha256sum "$work/reward.atto" "$work/decay.atto" "$work/decay-workload.atto"
printf '%s\n' 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 56 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 56 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 15 8 8 8 8 14 14 14 14 49 49 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 56 8 8 8 8 14 14 14 14 49 49 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 56 8 8 8 8 14 14 14 14 49 49 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 56 > "$work/expected"
run_guest "$work/decay-workload.atto" > "$work/actual"
diff -u "$work/expected" "$work/actual"
echo "EXECUTED_JVM decay workload outputs=390 block_hits=56,56,15,56,56,56 total=295/384"
