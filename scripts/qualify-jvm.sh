#!/usr/bin/env bash
set -euo pipefail
: "${ATTO_JAVA_CP:?Set classpath to built pinned Atto Java compiler}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
run_guest() {
  timeout 180 java -cp "$ATTO_JAVA_CP" dev.oreslang.launcher.OresMain --allow-import="$1" "$2"
}
for test in morph roundtrip packed; do
  git hash-object src/morph.atto "tests/$test.atto"
  run_guest "$PWD" "$PWD/tests/$test.atto"
  echo "EXECUTED_JVM $test exit=0"
done
cp src/morph.atto "$work/"
cat src/actor.atto tests/actor.atto > "$work/actor-test.atto"
sha256sum "$work/actor-test.atto"
printf '%s\n' 7 10254 -4 10254 -10 10254 16391 16391 > "$work/expected"
run_guest "$work" "$work/actor-test.atto" > "$work/actual"
diff -u "$work/expected" "$work/actual"
echo "EXECUTED_JVM morph_actor outputs=8"
