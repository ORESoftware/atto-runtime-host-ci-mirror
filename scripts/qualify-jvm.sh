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

cp tests/settlement-isolation.atto "$work/settlement-isolation-guest.atto"
sha256sum "$work/settlement_table.atto" "$work/spawn_lifecycle.atto" "$work/settlement-isolation-guest.atto"
run_guest "$work" "$work/settlement-isolation-guest.atto"
echo "EXECUTED_JVM settlement isolation positions=64 wrong-slot-pairs=4032 malformed-positions=64"

cat src/reward.atto tests/reward.atto > "$work/reward-test.atto"
sha256sum "$work/reward-test.atto"
run_guest "$work" "$work/reward-test.atto"
echo "EXECUTED_JVM reward updates=8481 selections=2000"

printf '%s\n' 'import module childslot from "./childslot.atto";' 'import module signal from "./signal.atto";' > "$work/signal-relay-test.atto"
cat src/autonomous.atto tests/signal-relay.atto >> "$work/signal-relay-test.atto"
sha256sum "$work/signal-relay-test.atto" "$work/signal.atto" "$work/childslot.atto"
printf '%s\n' 0 0 0 0 0 0 0 1 1 0 2 0 3 0 4 0 5 0 6 0 7 0 8 1 -6 -6 -7 1 -2 1 > "$work/expected-relay"
run_guest "$work" "$work/signal-relay-test.atto" > "$work/actual-relay"
diff -u "$work/expected-relay" "$work/actual-relay"
echo "EXECUTED_JVM signal relay outputs=30"

{ printf '%s\n' 'define module reward as'; cat src/reward.atto; printf '\n%s\n' 'end'; } > "$work/reward.atto"
printf '%s\n' 'import module slot_table from "./slot_table.atto";' 'import module reward from "./reward.atto";' > "$work/organism-test.atto"
cat src/reward-cell.atto tests/four-cell-organism.atto >> "$work/organism-test.atto"
sha256sum "$work/reward.atto" "$work/organism-test.atto" "$work/slot_table.atto" "$work/childslot.atto"
printf '%s\n' 5 5 5 5 6 6 6 6 4 -1 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 14 14 14 14 56 48 7 7 7 7 4 > "$work/expected-organism"
run_guest "$work" "$work/organism-test.atto" > "$work/actual-organism"
diff -u "$work/expected-organism" "$work/actual-organism"
echo "EXECUTED_JVM four-cell organism outputs=85 adaptive=56/64 static=48/64"

printf '%s\n' 'import module reward from "./reward.atto";' > "$work/workload-shift-test.atto"
cat src/reward-cell.atto tests/workload-shift.atto >> "$work/workload-shift-test.atto"
sha256sum "$work/workload-shift-test.atto" "$work/reward.atto"
printf '%s\n' 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 56 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 56 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 4 8 8 8 8 14 14 14 14 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 8 14 49 49 8 14 10 8 8 8 8 14 14 14 14 49 49 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 56 8 8 8 8 14 14 14 14 49 49 49 49 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 49 49 8 14 56 > "$work/expected-workload-shift"
run_guest "$work" "$work/workload-shift-test.atto" > "$work/actual-workload-shift"
diff -u "$work/expected-workload-shift" "$work/actual-workload-shift"
echo "EXECUTED_JVM workload shift outputs=390 block_hits=56,56,4,10,56,56"

# Structured child owner with private handle, cancellation before publication,
# normal retirement and no physical release based on logical completion.
printf '%s\n' 'import module spawn_lifecycle from "./spawn_lifecycle.atto";' 'import module settlement_table from "./settlement_table.atto";' > "$work/settlement-owner-test.atto"
cat src/autonomous.atto src/settlement_owner.atto tests/settlement-owner.atto >> "$work/settlement-owner-test.atto"
sha256sum "$work/settlement-owner-test.atto" "$work/spawn_lifecycle.atto" "$work/settlement_table.atto" "$work/morph.atto" "$work/policy.atto"
printf '%s\n' 0 10 1 10 13 11 13 11 -3 0 12 13 13 -6 -6 2 2 > "$work/expected-settlement-owner"
run_guest "$work" "$work/settlement-owner-test.atto" > "$work/actual-settlement-owner"
diff -u "$work/expected-settlement-owner" "$work/actual-settlement-owner"
echo "EXECUTED_JVM private child owners=2 outputs=17"

# Same compiler, same lifecycle shape: a positive control and a real failed
# initialization. A timeout, parse/type error, or generic nonzero exit is NOT pass.
cp tests/startup-healthy.atto tests/startup-failure.atto "$work/"
sha256sum "$work/startup-healthy.atto" "$work/startup-failure.atto"
run_guest "$work" "$work/startup-healthy.atto" > "$work/healthy-startup-out"
printf '%s' 42 > "$work/expected-startup-healthy"
diff -u "$work/expected-startup-healthy" "$work/healthy-startup-out"
set +e
run_guest "$work" "$work/startup-failure.atto" > "$work/failed-startup-out" 2> "$work/failed-startup-err"
startup_status=$?
set -e
printf 'startup negative exit=%s\n' "$startup_status"
cat "$work/failed-startup-out" "$work/failed-startup-err"
test "$startup_status" = 1
grep -Fq 'STARTUP_OBSERVER_ENTERED' "$work/failed-startup-out"
if grep -Fq 'UNEXPECTED_READY' "$work/failed-startup-out"; then exit 1; fi
grep -F 'terminated: FAILURE' "$work/failed-startup-err"
echo "EXECUTED_JVM startup-failure readiness rejected; healthy control=42"

# All 64 controllers each own an actual child. Half cancel before publication,
# half publish and retire. Logical completion is not physical settlement.
printf '%s\n' 'import module spawn_lifecycle from "./spawn_lifecycle.atto";' 'import module settlement_table from "./settlement_table.atto";' > "$work/structured-capacity-test.atto"
cat src/autonomous.atto src/settlement_owner.atto tests/structured-capacity.atto >> "$work/structured-capacity-test.atto"
sha256sum "$work/structured-capacity-test.atto" "$work/spawn_lifecycle.atto" "$work/settlement_table.atto" "$work/morph.atto" "$work/policy.atto"
printf '%s\n' 0 10 1 10 2 10 3 10 4 10 5 10 6 10 7 10 8 10 9 10 10 10 11 10 12 10 13 10 14 10 15 10 16 10 17 10 18 10 19 10 20 10 21 10 22 10 23 10 24 10 25 10 26 10 27 10 28 10 29 10 30 10 31 10 32 10 33 10 34 10 35 10 36 10 37 10 38 10 39 10 40 10 41 10 42 10 43 10 44 10 45 10 46 10 47 10 48 10 49 10 50 10 51 10 52 10 53 10 54 10 55 10 56 10 57 10 58 10 59 10 60 10 61 10 62 10 63 10 64 -8 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 13 13 11 11 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 -3 0 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 12 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 13 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 -6 64 -8 > "$work/expected-structured-capacity"
run_guest "$work" "$work/structured-capacity-test.atto" > "$work/actual-structured-capacity"
diff -u "$work/expected-structured-capacity" "$work/actual-structured-capacity"
echo "EXECUTED_JVM structured capacity owners=64 children=64 outputs=484"

cp src/genome.atto "$work/"
cp tests/genome.atto "$work/genome-guest.atto"
sha256sum "$work/genome.atto" "$work/genome-guest.atto"
run_guest "$work" "$work/genome-guest.atto"
echo "EXECUTED_JVM bounded genome matrix cases=15876"

cp src/reproduction.atto "$work/"
cp tests/reproduction.atto "$work/reproduction-guest.atto"
sha256sum "$work/reproduction.atto" "$work/genome.atto" "$work/reproduction-guest.atto"
run_guest "$work" "$work/reproduction-guest.atto"
echo "EXECUTED_JVM reproduction credit matrix=4489 sequential=64"

cp src/reproductive_ledger.atto "$work/"
cp tests/reproductive-ledger.atto "$work/reproductive-ledger-guest.atto"
sha256sum "$work/reproductive_ledger.atto" "$work/reproductive-ledger-guest.atto"
run_guest "$work" "$work/reproductive-ledger-guest.atto"
echo "EXECUTED_JVM reproductive ledger capacity=64 repeated_reservations=64 lifetime_budget=64"

cp src/reproduction_budget.atto "$work/"
cp tests/reproduction-budget.atto "$work/reproduction-budget-guest.atto"
sha256sum "$work/reproduction_budget.atto" "$work/reproduction-budget-guest.atto"
run_guest "$work" "$work/reproduction-budget-guest.atto"
echo "EXECUTED_JVM reproduction budget matrix=16384 stale-controls=16384 root-spends=63"

# Trusted supervisor exercises bounded delegated reproduction against actual handles.
printf '%s\n' 'import module genome from "./genome.atto";' 'import module reproduction_budget from "./reproduction_budget.atto";' 'import module reproductive_ledger from "./reproductive_ledger.atto";' > "$work/delegated-lineage-test.atto"
cat src/autonomous.atto tests/delegated-child-lineage.atto >> "$work/delegated-lineage-test.atto"
sha256sum "$work/delegated-lineage-test.atto" "$work/genome.atto" "$work/reproductive_ledger.atto" "$work/reproduction_budget.atto"
printf '%s\n' 64 1 0 15806 10 11 64 0 1 23997 10 11 -3 -3 -3 -2 258 12 13 0 12 13 -6 -6 258 > "$work/expected-delegated-lineage"
run_guest "$work" "$work/delegated-lineage-test.atto" > "$work/actual-delegated-lineage"
diff -u "$work/expected-delegated-lineage" "$work/actual-delegated-lineage"
echo "EXECUTED_JVM delegated lineage children=2 outputs=25"

cat src/genome-learning.atto tests/genome-learning.atto > "$work/genome-learning-test.atto"
sha256sum "$work/genome-learning-test.atto"
run_guest "$work" "$work/genome-learning-test.atto"
echo "EXECUTED_JVM genome constrained learning cases=3024"

printf '%s\n' 'import module genome from "./genome.atto";' > "$work/inherited-repertoire-test.atto"
cat src/genome-learning.atto tests/inherited-repertoire.atto >> "$work/inherited-repertoire-test.atto"
sha256sum "$work/inherited-repertoire-test.atto" "$work/genome.atto"
run_guest "$work" "$work/inherited-repertoire-test.atto"
echo "EXECUTED_JVM inherited repertoire chains=37 choices=15984 rejected=126"

{ printf '%s\n' 'define module reward as'; cat src/reward.atto; printf '\n%s\n' 'end'; } > "$work/reward.atto"
{ printf '%s\n' 'define module learning as'; cat src/genome-learning.atto; printf '\n%s\n' 'end'; } > "$work/learning.atto"
printf '%s\n' 'import module genome from "./genome.atto";' 'import module reward from "./reward.atto";' 'import module learning from "./learning.atto";' > "$work/genome-reward-actors-test.atto"
cat src/genome-reward-cell.atto tests/genome-reward-actors.atto >> "$work/genome-reward-actors-test.atto"
sha256sum "$work/genome-reward-actors-test.atto" "$work/genome.atto" "$work/reward.atto" "$work/learning.atto"
printf '%s\n' -1 0 0 -1 -1 3 2 5 6 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 > "$work/expected-genome-reward-actors"
run_guest "$work" "$work/genome-reward-actors-test.atto" > "$work/actual-genome-reward-actors"
diff -u "$work/expected-genome-reward-actors" "$work/actual-genome-reward-actors"
echo "EXECUTED_JVM genome reward actors=2 tasks=64 outputs=73"

{ printf '%s\n' 'define module selection as'; cat src/genome-learning.atto; printf '\n%s\n' 'end'; } > "$work/selection.atto"
printf '%s\n' 'import module genome from "./genome.atto";' 'import module selection from "./selection.atto";' 'import module reward from "./reward.atto";' > "$work/inherited-reward-actors.atto"
cat src/inherited-reward-cell.atto tests/inherited-reward-actors.atto >> "$work/inherited-reward-actors.atto"
sha256sum "$work/inherited-reward-actors.atto" "$work/genome.atto" "$work/selection.atto" "$work/reward.atto"
printf '%s\n' 11697 11697 11697 8 8 14 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 8 14 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 8 8 8 14 14 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 8 -1 -1 11697 11697 0 0 0 0 0 0 0 0 > "$work/expected-inherited-reward-actors"
run_guest "$work" "$work/inherited-reward-actors.atto" > "$work/actual-inherited-reward-actors"
diff -u "$work/expected-inherited-reward-actors" "$work/actual-inherited-reward-actors"
echo "EXECUTED_JVM inherited reward actors=2 tasks=96 outputs=111"

cat src/specialization-gate.atto tests/specialization-gate.atto > "$work/specialization-gate-test.atto"
sha256sum "$work/specialization-gate-test.atto"
run_guest "$work" "$work/specialization-gate-test.atto"
echo "EXECUTED_JVM specialization gate comparisons=8480 negative=8"

printf '%s\n' 'import module genome from "./genome.atto";' 'import module reward from "./reward.atto";' 'import module learning from "./learning.atto";' > "$work/private-genome-owner.atto"
cat src/genome-reward-cell.atto src/private-genome-owner.atto tests/private-genome-owner.atto >> "$work/private-genome-owner.atto"
sha256sum "$work/private-genome-owner.atto" "$work/genome.atto" "$work/reward.atto" "$work/learning.atto"
printf '%s\n' -3 -3 0 -3 -1 3 5 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 3 5 0 > "$work/expected-private-genome-owner"
run_guest "$work" "$work/private-genome-owner.atto" > "$work/actual-private-genome-owner"
diff -u "$work/expected-private-genome-owner" "$work/actual-private-genome-owner"
echo "EXECUTED_JVM private genome owner children=1 tasks=32 outputs=42"

cat src/genome-learning.atto src/specialization-gate.atto src/inherited-specialization.atto tests/inherited-specialization.atto > "$work/inherited-specialization-test.atto"
sha256sum "$work/inherited-specialization-test.atto"
run_guest "$work" "$work/inherited-specialization-test.atto"
echo "EXECUTED_JVM inherited specialization matrix=96768 adjacent=408 negative=8"

{ printf '%s\n' 'define module learning as'; cat src/genome-learning.atto src/specialization-gate.atto src/inherited-specialization.atto; printf '\n%s\n' 'end'; } > "$work/margin-learning.atto"
printf '%s\n' 'import module genome from "./genome.atto";' 'import module reward from "./reward.atto";' 'import module learning from "./margin-learning.atto";' > "$work/margin-reward-actors.atto"
cat src/margin-reward-cell.atto tests/margin-reward-actors.atto >> "$work/margin-reward-actors.atto"
sha256sum "$work/margin-reward-actors.atto" "$work/genome.atto" "$work/reward.atto" "$work/margin-learning.atto"
printf '%s\n' 0 0 1 8 8 8 14 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 8 14 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 8 14 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 8 14 -1 -1 1 8 0 1 > "$work/expected-margin-reward-actors"
run_guest "$work" "$work/margin-reward-actors.atto" > "$work/actual-margin-reward-actors"
diff -u "$work/expected-margin-reward-actors" "$work/actual-margin-reward-actors"
echo "EXECUTED_JVM margin reward actors=2 tasks=96 outputs=106"

{ printf '%s\n' 'define module decay as'; cat src/reward-decay.atto; printf '\n%s\n' 'end'; } > "$work/decay.atto"
printf '%s\n' 'import module genome from "./genome.atto";' 'import module reward from "./reward.atto";' 'import module learning from "./margin-learning.atto";' 'import module decay from "./decay.atto";' > "$work/margin-decay-workload.atto"
cat src/margin-reward-cell.atto src/margin-decay-reward-cell.atto tests/margin-decay-workload.atto >> "$work/margin-decay-workload.atto"
sha256sum "$work/margin-decay-workload.atto" "$work/genome.atto" "$work/reward.atto" "$work/margin-learning.atto" "$work/decay.atto"
printf '%s\n' 0 0 0 0 8 8 8 8 14 14 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 14 14 8 8 8 8 14 14 14 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 8 14 14 14 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 14 8 8 8 8 14 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 8 14 14 14 14 14 14 14 8 8 8 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 8 8 8 8 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 14 1 1 1 1 > "$work/expected-margin-decay-workload"
run_guest "$work" "$work/margin-decay-workload.atto" > "$work/actual-margin-decay-workload"
diff -u "$work/expected-margin-decay-workload" "$work/actual-margin-decay-workload"
echo "EXECUTED_JVM margin decay actors=4 tasks=384 outputs=392"
