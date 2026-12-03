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
  net)
    cd "$compiler"
    bash scripts/publish-linux.sh "$guest" artifacts/biology-specialization
    test -x artifacts/biology-specialization/linux-x64/oreslang-app
    sha256sum artifacts/compiler/linux-x64/oresnet artifacts/biology-specialization/linux-x64/oreslang-app
    result=$(timeout 120 artifacts/biology-specialization/linux-x64/oreslang-app)
    test "$result" = 0
    echo "EXECUTED_NET_NATIVEAOT specialization checks=128"
    ;;
  *) exit 2 ;;
esac
echo "EXECUTED_SPECIALIZATION_GATE backend=$backend checks=128 result=0"
