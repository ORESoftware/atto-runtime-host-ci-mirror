#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
test "$(git hash-object src/genome-learning.atto)" = 51739951f9925dc529d5a03f1f987190d4212bb0
test "$(git hash-object src/specialization-gate.atto)" = dc6a57462086761a7767f53fb93c9342f1f70bf3
test "$(git hash-object src/inherited-specialization.atto)" = 724856800f868ca4ff58cdcc39995174d1fe6255
cat src/genome-learning.atto src/specialization-gate.atto src/inherited-specialization.atto tests/inherited-specialization-boundaries.atto > "$work/inherited-specialization.atto"
sha256sum "$work/inherited-specialization.atto" "$ORESLANG_LLVMC" "$ORES_NO_GC_IR_AUDIT"
for opt in 0 2; do
  ORESLANG_LLVM_AOT_OPT_LEVEL="$opt" ORESLANG_LLVM_AOT_PROFILE=sealed-scalar-v1 bash "$ATTO_LLVM_ROOT/scripts/compile-aot.sh" "$work/inherited-specialization.atto" "$work/inherited-specialization-O$opt"
  test "$(od -An -tx1 -N4 "$work/inherited-specialization-O$opt" | tr -d ' \n')" = 7f454c46
  sha256sum "$work/inherited-specialization-O$opt"
  timeout 120 "$work/inherited-specialization-O$opt"
  echo "EXECUTED_NATIVE inherited-specialization optimization=$opt checks=128"
done
