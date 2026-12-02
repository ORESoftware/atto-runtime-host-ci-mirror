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
    rustc --version
    cargo build --locked --release --bin attoc
    sha256sum target/release/attoc
    timeout 120 target/release/attoc "$guest" > "$work/guest.wasm"
    sha256sum "$work/guest.wasm"
    node --input-type=module - "$work/guest.wasm" <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const m=new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(m),[]);
const i=new WebAssembly.Instance(m,{});
assert.equal(i.exports.main(),0n);
JS
    ;;
  forge)
    cmake -S "$compiler" -B "$work/build" -DCMAKE_BUILD_TYPE=Release
    cmake --build "$work/build" --target oresforge -j 2
    sha256sum "$work/build/oresforge"
    timeout 120 "$work/build/oresforge" emit-call-asm x86_64 "$guest" > "$work/guest.s"
    test -s "$work/guest.s"
    cat > "$work/driver.cpp" <<'CPP'
#include <cstdint>
#include <iostream>
extern "C" std::int64_t oresforge_entry();
int main() { std::cout << oresforge_entry() << '\n'; }
CPP
    c++ -x assembler "$work/guest.s" -x c++ "$work/driver.cpp" -o "$work/native"
    sha256sum "$work/native"
    test "$(timeout 120 "$work/native")" = 0
    ;;
  cranelift)
    cd "$compiler"
    rustc --version
    cargo build --locked --release
    sha256sum target/release/orescranelift
    test "$(timeout 120 target/release/orescranelift run "$guest")" = 0
    # Separate native relocatable-object qualification: no full AOT claim.
    timeout 120 target/release/orescranelift emit-object "$guest" > "$work/guest.o"
    test -s "$work/guest.o"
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
    ;;
  net)
    cd "$compiler"
    dotnet --version
    bash scripts/publish-linux.sh "$guest" "artifacts/biology-acyclic"
    test -x "artifacts/biology-acyclic/linux-x64/oreslang-app"
    sha256sum "artifacts/biology-acyclic/linux-x64/oreslang-app"
    test "$(timeout 120 "artifacts/biology-acyclic/linux-x64/oreslang-app")" = 0
    ;;
  *) exit 2 ;;
esac
echo "EXECUTED_BIOLOGY backend=$backend acyclic checks=128 result=0"
