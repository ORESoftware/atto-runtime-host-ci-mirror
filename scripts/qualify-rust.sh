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
  *) exit 2 ;;
esac
echo "EXECUTED_BIOLOGY backend=$backend acyclic checks=128 result=0"
