#!/usr/bin/env bash
set -euo pipefail
: "${ATTO_LLVM_ROOT:?Set pinned LLVM source checkout}"
: "${ORESLANG_LLVMC:?Set built compiler}"
: "${ORES_NO_GC_IR_AUDIT:?Set built auditor}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
sha256sum "$ORESLANG_LLVMC" "$ORES_NO_GC_IR_AUDIT"
clang --version
for test in ring run life acyclic; do
  source=src/ring.atto
  if [[ "$test" == life ]]; then source=src/life.atto; fi
  if [[ "$test" == acyclic ]]; then source=src/acyclic.atto; fi
  cat "$source" "tests/$test.atto" > "$work/$test.atto"
  sha256sum "$work/$test.atto"
  for opt in 0 2; do
    output="$work/$test-O$opt"
    ORESLANG_LLVM_AOT_OPT_LEVEL="$opt" ORESLANG_LLVM_AOT_PROFILE=sealed-scalar-v1 bash "$ATTO_LLVM_ROOT/scripts/compile-aot.sh" "$work/$test.atto" "$output"
    test "$(od -An -tx1 -N4 "$output" | tr -d ' \n')" = 7f454c46
    sha256sum "$output"
    timeout 180 "$output"
    echo "EXECUTED_NATIVE $test optimization=$opt exit=0"
  done
done
