#!/usr/bin/env bash
set -euo pipefail
: "${ATTO_JAVA_CP:?Set classpath to built pinned Atto Java compiler}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
run_guest() {
  timeout 180 java -cp "$ATTO_JAVA_CP" dev.oreslang.launcher.OresMain --allow-import="$1" "$2"
}
test "$(git hash-object vendor/morph.atto)" = c852af5f41b26d350d90cfcc70a33cdbdd855d5f
cp vendor/morph.atto "$work/morph.atto"
cp src/policy.atto "$work/"
for test in policy autonomous-policy; do
  cp "tests/$test.atto" "$work/$test-guest.atto"
  sha256sum "$work/$test-guest.atto" "$work/policy.atto" "$work/morph.atto"
  run_guest "$work" "$work/$test-guest.atto"
  echo "EXECUTED_JVM $test exit=0"
done
cat src/cell.atto tests/cell.atto > "$work/cell-test.atto"
cat src/autonomous.atto tests/autonomous-actor.atto > "$work/auto-test.atto"
printf '%s\n' 0 1 1 0 2 -8 2 1 0 1 1 2 3 1 0 2 3 > "$work/expected-cell"
printf '%s\n' 0 0 0 0 0 0 0 1 1 1 1 1 1 1 1 1 0 0 0 0 0 0 0 0 2 3 > "$work/expected-auto"
for test in cell auto; do
  sha256sum "$work/$test-test.atto"
  run_guest "$work" "$work/$test-test.atto" > "$work/actual"
  diff -u "$work/expected-$test" "$work/actual"
  echo "EXECUTED_JVM $test actor trace"
done
cp src/population.atto "$work/"
cp tests/population.atto "$work/population-guest.atto"
sha256sum "$work/population.atto" "$work/population-guest.atto"
run_guest "$work" "$work/population-guest.atto"
echo "EXECUTED_JVM population exit=0"
cat src/population-actor.atto tests/population-actor.atto > "$work/population-actor-test.atto"
sha256sum "$work/population-actor-test.atto"
printf '%s\n' 0 257 -2 -4 257 514 -2 768 768 1025 -2 1280 -1 -1 1280 > "$work/expected-population-actor"
run_guest "$work" "$work/population-actor-test.atto" > "$work/actual-population-actor"
diff -u "$work/expected-population-actor" "$work/actual-population-actor"
echo "EXECUTED_JVM population actor outputs=15"
cp src/childslot.atto "$work/"
cp tests/childslot.atto "$work/childslot-guest.atto"
sha256sum "$work/childslot.atto" "$work/childslot-guest.atto"
run_guest "$work" "$work/childslot-guest.atto"
echo "EXECUTED_JVM childslot exit=0"

# Real child handles: reserve, spawn, await readiness, differentiate, retire,
# await completion, reuse the slot, and reject the old generation.
printf '%s\n' 'import module childslot from "./childslot.atto";' > "$work/child-lifecycle-test.atto"
cat src/autonomous.atto tests/child-lifecycle.atto >> "$work/child-lifecycle-test.atto"
sha256sum "$work/child-lifecycle-test.atto" "$work/childslot.atto" "$work/policy.atto" "$work/morph.atto"
printf '%s\n' 5 5 6 6 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 2 7 -5 -3 4 9 -2 10 0 2 8 4 > "$work/expected-child-lifecycle"
run_guest "$work" "$work/child-lifecycle-test.atto" > "$work/actual-child-lifecycle"
diff -u "$work/expected-child-lifecycle" "$work/actual-child-lifecycle"
echo "EXECUTED_JVM child lifecycle outputs=31"
printf '%s\n' 'import module childslot from "./childslot.atto";' > "$work/child-handle-test.atto"
cat src/autonomous.atto tests/child-handle-lifecycle.atto >> "$work/child-handle-test.atto"
sha256sum "$work/child-handle-test.atto"
printf '%s\n' 5 5 6 6 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 2 7 7 2 -5 -3 > "$work/expected-child-handle"
run_guest "$work" "$work/child-handle-test.atto" > "$work/actual-child-handle"
diff -u "$work/expected-child-handle" "$work/actual-child-handle"
echo "EXECUTED_JVM child handles outputs=25"

cp src/signal.atto "$work/"
cp tests/signal.atto "$work/signal-guest.atto"
sha256sum "$work/signal.atto" "$work/childslot.atto" "$work/signal-guest.atto"
run_guest "$work" "$work/signal-guest.atto"
echo "EXECUTED_JVM signal matrix=1728"

cp tests/childslot-matrix.atto "$work/childslot-matrix-guest.atto"
sha256sum "$work/childslot.atto" "$work/childslot-matrix-guest.atto"
run_guest "$work" "$work/childslot-matrix-guest.atto"
echo "EXECUTED_JVM childslot matrix cases=840"
cp src/childpair.atto "$work/"
cp tests/childpair.atto "$work/childpair-guest.atto"
sha256sum "$work/childpair.atto" "$work/childslot.atto" "$work/childpair-guest.atto"
run_guest "$work" "$work/childpair-guest.atto"
echo "EXECUTED_JVM childpair exit=0"

cp src/slot_table.atto "$work/"
cp tests/slot-table.atto "$work/slot-table-guest.atto"
sha256sum "$work/slot_table.atto" "$work/slot-table-guest.atto" "$work/childslot.atto"
run_guest "$work" "$work/slot-table-guest.atto"
echo "EXECUTED_JVM fixed 64-slot table lifecycle exit=0"

# Full-capacity real actors; logical completion does not authorize reclamation.
printf '%s\n' 'import module slot_table from "./slot_table.atto";' > "$work/child-capacity-test.atto"
cat src/autonomous.atto tests/child-capacity.atto >> "$work/child-capacity-test.atto"
sha256sum "$work/child-capacity-test.atto" "$work/slot_table.atto" "$work/childslot.atto" "$work/policy.atto" "$work/morph.atto"
printf '%s\n' 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 5 6 64 -7 -3 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 7 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 -5 64 -2 -3 > "$work/expected-child-capacity"
run_guest "$work" "$work/child-capacity-test.atto" > "$work/actual-child-capacity"
diff -u "$work/expected-child-capacity" "$work/actual-child-capacity"
echo "EXECUTED_JVM actual child capacity handles=64 outputs=326"

cp src/spawn_lifecycle.atto "$work/"
cp tests/spawn-lifecycle.atto "$work/spawn-lifecycle-guest.atto"
sha256sum "$work/spawn_lifecycle.atto" "$work/spawn-lifecycle-guest.atto"
run_guest "$work" "$work/spawn-lifecycle-guest.atto"
echo "EXECUTED_JVM spawn settlement matrix cases=4224"

cp src/settlement_table.atto "$work/"
cp tests/settlement-table.atto "$work/settlement-table-guest.atto"
sha256sum "$work/settlement_table.atto" "$work/spawn_lifecycle.atto" "$work/settlement-table-guest.atto"
run_guest "$work" "$work/settlement-table-guest.atto"
echo "EXECUTED_JVM settlement-aware capacity=64 exit=0"

# Structured child owner with private handle, cancellation before publication,
# normal retirement and no physical release based on logical completion.
printf '%s\n' 'import module spawn_lifecycle from "./spawn_lifecycle.atto";' 'import module settlement_table from "./settlement_table.atto";' > "$work/settlement-owner-test.atto"
cat src/autonomous.atto src/settlement_owner.atto tests/settlement-owner.atto >> "$work/settlement-owner-test.atto"
sha256sum "$work/settlement-owner-test.atto" "$work/spawn_lifecycle.atto" "$work/settlement_table.atto" "$work/morph.atto" "$work/policy.atto"
printf '%s\n' 0 10 1 10 13 11 13 11 -3 0 12 13 13 -6 -6 2 2 > "$work/expected-settlement-owner"
run_guest "$work" "$work/settlement-owner-test.atto" > "$work/actual-settlement-owner"
diff -u "$work/expected-settlement-owner" "$work/actual-settlement-owner"
echo "EXECUTED_JVM private child owners=2 outputs=17"
