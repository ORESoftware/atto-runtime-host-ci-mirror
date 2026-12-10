#!/usr/bin/env bash
set -euo pipefail

limit=${1:?Pass a timeout and a guest command}
shift
result=$(timeout "$limit" "$@")
test "$result" = 0
