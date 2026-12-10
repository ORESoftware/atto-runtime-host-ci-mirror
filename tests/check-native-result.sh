#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)

expect_status() {
    local expected=$1 actual=0
    shift
    bash "$root/scripts/check-native-result.sh" "$@" || actual=$?
    if [[ $actual != "$expected" ]]; then
        printf 'Expected status %s, got %s for %s\n' "$expected" "$actual" "$*" >&2
        exit 1
    fi
}

expect_status 0 5 bash -c 'printf "%s\n" 0'
expect_status 23 5 bash -c 'printf "%s\n" 0; exit 23'
expect_status 124 0.1 bash -c 'printf "%s\n" 0; sleep 10'
expect_status 1 5 bash -c 'printf "%s\n" 7'
expect_status 1 5 bash -c 'exit 0'
printf '%s\n' 'NATIVE_EXIT_STATUS_REGRESSION_PASSED cases=5'
