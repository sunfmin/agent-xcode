#!/usr/bin/env bash
# The slow gate: what gate.sh lacks, run at promotion, never gate.sh itself
# (factorium.toml's [gate] slow). Five apps `agent-xcode new` makes, each green
# on its own gate (samples.sh): `--platforms ios`, `ios,macos`, `ios,macos
# --ui native`, `ios,macos --with store,l10n` and `ios,macos --ui native
# --with l10n`. gate.sh runs the sixth, `--with api`: each app's gate leases a
# simulator from the pool, so a landing runs one and a promotion the rest.
set -euo pipefail
cd "$(dirname "$0")"

# The toolchain gate.sh runs on, for the binary samples.sh builds.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)
export PATH RUSTUP_TOOLCHAIN

samples=$(mktemp -d)
trap 'rm -rf "$samples"' EXIT
./samples.sh "$samples" "ios swiftui appstore" "ios,macos swiftui" "ios,macos native" "ios,macos swiftui store,l10n" "ios,macos native l10n"
