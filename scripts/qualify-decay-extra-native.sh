#!/usr/bin/env bash
set -euo pipefail
backend=$1
compiler=$2
guest=$3
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
case "$backend" in
  forge)
    cmake -S "$compiler" -B "$work/build" -DCMAKE_BUILD_TYPE=Release
    cmake --build "$work/build" --target forge_scalar -j2
    sha256sum "$work/build/forge_scalar"
    timeout 120 "$work/build/forge_scalar" "$guest" -o "$work/guest.cpp"
    test -s "$work/guest.cpp"
    for opt in 0 2; do
      c++ -std=c++20 -Wall -Wextra -Werror "-O$opt" "-I$compiler/include" "$work/guest.cpp" -o "$work/guest"
      sha256sum "$work/guest"
      result=$(timeout 120 "$work/guest")
      test "$result" = 0
      echo "EXECUTED_FORGE_NATIVE decay optimization=$opt checks=128"
    done
    ;;
  cranelift)
    cd "$compiler"
    cargo build --locked --release
    sha256sum target/release/orescranelift
    result=$(timeout 120 target/release/orescranelift run "$guest")
    test "$result" = 0
    echo "EXECUTED_CRANELIFT_JIT decay checks=128"
    timeout 120 target/release/orescranelift emit-object "$guest" > "$work/guest.o"
    cat > "$work/driver.c" <<'C'
#include <stdint.h>
extern int32_t oreslang_scalar_entry(int64_t,int64_t,int64_t,int64_t,int64_t*);
int main(void) {
    int64_t result = -1;
    return oreslang_scalar_entry(0,0,0,0,&result) != 0 || result != 0;
}
C
    cc "$work/driver.c" "$work/guest.o" -o "$work/native"
    sha256sum "$work/guest.o" "$work/native"
    timeout 120 "$work/native"
    echo "EXECUTED_CRANELIFT_LINKED_OBJECT decay checks=128"
    ;;
  *) exit 2 ;;
esac
echo "EXECUTED_REWARD_DECAY backend=$backend checks=128 result=0"
