#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
test "$(git hash-object src/reward-decay.atto)" = e0a8eb3b23d2a892bbcfc3771f549288f93dca0b
cat src/reward-decay.atto tests/reward-decay-boundaries.atto > "$work/decay.atto"
sha256sum "$work/decay.atto" "$ORESLANG_LLVMC" "$ORES_NO_GC_IR_AUDIT"
for opt in 0 2; do
  ORESLANG_LLVM_AOT_OPT_LEVEL="$opt" ORESLANG_LLVM_AOT_PROFILE=sealed-scalar-v1 bash "$ATTO_LLVM_ROOT/scripts/compile-aot.sh" "$work/decay.atto" "$work/decay-O$opt"
  test "$(od -An -tx1 -N4 "$work/decay-O$opt" | tr -d ' \n')" = 7f454c46
  sha256sum "$work/decay-O$opt"
  timeout 120 "$work/decay-O$opt"
  echo "EXECUTED_NATIVE reward-decay optimization=$opt checks=128"
done
