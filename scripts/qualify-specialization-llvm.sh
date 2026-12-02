#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
test "$(git hash-object src/specialization-gate.atto)" = dc6a57462086761a7767f53fb93c9342f1f70bf3
cat src/specialization-gate.atto tests/specialization-gate-boundaries.atto > "$work/specialization.atto"
sha256sum "$work/specialization.atto" "$ORESLANG_LLVMC" "$ORES_NO_GC_IR_AUDIT"
for opt in 0 2; do
  ORESLANG_LLVM_AOT_OPT_LEVEL="$opt" ORESLANG_LLVM_AOT_PROFILE=sealed-scalar-v1 bash "$ATTO_LLVM_ROOT/scripts/compile-aot.sh" "$work/specialization.atto" "$work/specialization-O$opt"
  test "$(od -An -tx1 -N4 "$work/specialization-O$opt" | tr -d ' \n')" = 7f454c46
  sha256sum "$work/specialization-O$opt"
  timeout 120 "$work/specialization-O$opt"
  echo "EXECUTED_NATIVE specialization-gate optimization=$opt checks=128"
done
