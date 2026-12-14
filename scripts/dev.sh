#!/usr/bin/env bash
# The project's one entry point. Adapted from gizlet/skill's assets/rust-dev.sh.
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-}
if [[ $# -gt 0 ]]; then
    shift
fi

case "$mode" in
    run) exec cargo run --locked "$@" ;;
    build) exec cargo build --locked "$@" ;;
    test)
        # The rules live in forge-core, which needs no toolchain beyond Rust
        # itself, so they are tested first and on every host.
        (cd forge-core && cargo test --locked)
        exec cargo test --locked "$@"
        ;;
    package) exec bash scripts/package.sh "$@" ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package} [arguments]' >&2
        exit 2
        ;;
esac
