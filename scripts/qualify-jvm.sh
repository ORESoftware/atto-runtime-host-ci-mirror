#!/usr/bin/env bash
set -euo pipefail
: "${ATTO_JAVA_CP:?Set classpath to built pinned Atto Java compiler}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
run_guest() {
  timeout 900 java -cp "$ATTO_JAVA_CP" dev.oreslang.launcher.OresMain --allow-import="$1" "$2"
}
for test in ring run life acyclic; do
  source=src/ring.atto
  if [[ "$test" == life ]]; then source=src/life.atto; fi
  if [[ "$test" == acyclic ]]; then source=src/acyclic.atto; fi
  cat "$source" "tests/$test.atto" > "$work/$test.atto"
  sha256sum "$work/$test.atto"
  run_guest "$work" "$work/$test.atto"
  echo "EXECUTED_JVM $test exit=0"
done
