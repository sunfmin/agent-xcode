#!/usr/bin/env bash
# The slow gate: what gate.sh lacks, run at promotion, never gate.sh itself
# (factorium.toml's [gate] slow). Six apps `agent-xcode new` makes, each green
# on its own gate (samples.sh): `--platforms ios`, `ios,macos`, `ios,macos
# --ui native`, `ios,macos --with store,l10n`, `ios,macos --ui native
# --with l10n` and `ios,macos --with
# l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn
# --editions global,cn`,
# each edition's render tests run, its consent and sign-in screens, its paywall,
# its feedback form and inbox and its compliance page among them, StoreKitTest buying on its iOS
# simulator, only the cn one's iOS app linking WeChat's SDK, and its tracking
# plan held to the events. gate.sh runs
# the seventh, `--with api`: each app's gate leases a simulator from the pool,
# so a landing runs one and a promotion the rest.
set -euo pipefail
cd "$(dirname "$0")"

# The toolchain gate.sh runs on, for the binary samples.sh builds.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)
export PATH RUSTUP_TOOLCHAIN

samples=$(mktemp -d)
trap 'rm -rf "$samples"' EXIT
./samples.sh "$samples" "ios swiftui appstore" "ios,macos swiftui" "ios,macos native" "ios,macos swiftui store,l10n" "ios,macos native l10n" "ios,macos swiftui l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn editions"
