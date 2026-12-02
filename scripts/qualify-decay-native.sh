#!/usr/bin/env bash
set -euo pipefail
backend=$1
compiler=$2
guest=$3
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
case "$backend" in
  rust)
    cd "$compiler"
    cargo build --locked --release --bin attoc
    sha256sum target/release/attoc
    timeout 120 target/release/attoc "$guest" > "$work/guest.wasm"
    sha256sum "$work/guest.wasm"
    node --input-type=module - "$work/guest.wasm" <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const module=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module),[]);
assert.equal(new WebAssembly.Instance(module,{}).exports.main(),0n);
JS
    ;;
  forge)
    cmake -S "$compiler" -B "$work/build" -DCMAKE_BUILD_TYPE=Release
    cmake --build "$work/build" --target forge_scalar -j2
    sha256sum "$work/build/forge_scalar"
    timeout 120 "$work/build/forge_scalar" "$guest" -o "$work/guest.cpp"
    test -s "$work/guest.cpp"
    for opt in 0 2; do
      c++ -std=c++20 -Wall -Wextra -Werror "-O$opt" "-I$compiler/include" "$work/guest.cpp" -o "$work/guest"
      sha256sum "$work/guest"
      test "$(timeout 120 "$work/guest")" = 0
      echo "EXECUTED_FORGE_NATIVE decay optimization=$opt checks=128"
    done
    ;;
  cranelift)
    cd "$compiler"
    cargo build --locked --release
    sha256sum target/release/orescranelift
    test "$(timeout 120 target/release/orescranelift run "$guest")" = 0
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
  net)
    cd "$compiler"
    bash scripts/publish-linux.sh "$guest" artifacts/biology-decay
    test -x artifacts/biology-decay/linux-x64/oreslang-app
    sha256sum artifacts/compiler/linux-x64/oresnet artifacts/biology-decay/linux-x64/oreslang-app
    test "$(timeout 120 artifacts/biology-decay/linux-x64/oreslang-app)" = 0
    echo "EXECUTED_NET_NATIVEAOT decay checks=128"
    ;;
  *) exit 2 ;;
esac
echo "EXECUTED_REWARD_DECAY backend=$backend checks=128 result=0"
