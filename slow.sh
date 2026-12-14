#!/usr/bin/env bash
# The slow gate: what gate.sh lacks, run at promotion, never gate.sh itself
# (factorium.toml's [gate] slow). The simulator pool's simulation and model
# (truefit.toml), then six apps `agent-xcode new` makes, each green
# on its own gate (samples.sh): `--platforms ios`, `ios,macos`, `ios,macos
# --ui native`, `ios,macos --with store,l10n`, `ios,macos --ui native
# --with l10n` and `ios,macos --with
# l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn
# --editions global,cn`,
# each edition's render tests run, its consent and sign-in screens, its paywall,
# its feedback form and inbox and its compliance page among them, StoreKitTest buying on its iOS
# simulator, only the cn one's iOS app linking WeChat's SDK, its tracking
# plan held to the events, and its package's tests sending feedback to a
# backend `agent-cli new --with support` made, served on loopback, and
# reading its operator's reply in the inbox. gate.sh runs
# the seventh, `--with api`: each app's gate leases a simulator from the pool,
# so a landing runs one and a promotion the rest. Each app's gate runs once,
# in its release dry run, but the `--ui native --with l10n` one's, run on its
# own too to draw the default languages (`gated`, samples.sh).
set -euo pipefail
cd "$(dirname "$0")"

# The toolchain gate.sh runs on, for the binary samples.sh builds.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)
export PATH RUSTUP_TOOLCHAIN

# The simulator pool in every order of its gates, and seeded runs of its code
# (truefit.toml, `truefit --help`): about a minute.
truefit sim
truefit model

samples=$(mktemp -d)
backend_pid=
trap '[ -z "$backend_pid" ] || kill "$backend_pid" 2>/dev/null; rm -rf "$samples"' EXIT

# The support sample's backend: an agent-cli tool made `--with support`,
# served on loopback against a store of its own, with an operator's
# credential of the role `admin`, which the sample's package tests use to
# sign their user in through its `login`, a session of each test process's
# own (a refresh token is traded once), and to reply (swift/SupportSample,
# `agent-xcode help support`).
backend="$samples/support-backend"
# A refused `new` answers why on stdout, kept in the file: print it.
agent-cli new demo --desc "Takes the support sample app's feedback on loopback" --when "Use when the slow gate's support sample app needs its backend" \
	--dir "$backend" --with support --no-release >"$samples/support-backend.json" || {
	echo "slow: agent-cli new demo refused: $(cat "$samples/support-backend.json")" >&2
	exit 1
}
(cd "$backend" && cargo build --quiet -p demo --features serve)
DEMO_DB="$samples/support.db"
DEMO_SESSION_KEYS="k1=$(openssl rand -base64 32)"
export DEMO_DB DEMO_SESSION_KEYS
SUPPORT_OPERATOR=$("$backend/target/debug/demo" operator issue --operator gate --role admin | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
"$backend/target/debug/demo" serve --listen 127.0.0.1:0 >"$samples/support-serving.json" &
backend_pid=$!
for _ in $(seq 50); do
	grep -q serving "$samples/support-serving.json" && break
	sleep 0.1
done
SUPPORT_BACKEND=$(sed -n 's/^{"serving":"\(http:[^"]*\)"}$/\1/p' "$samples/support-serving.json")
if [ -z "$SUPPORT_BACKEND" ] || [ -z "$SUPPORT_OPERATOR" ]; then
	echo "slow: the support backend printed no {\"serving\": …} within 5s, or issued no operator's credential: $(cat "$samples/support-serving.json")" >&2
	exit 1
fi
export SUPPORT_BACKEND SUPPORT_OPERATOR

# The appstore sample runs last: its `store shots` leases a Pro Max and then
# an iPad, and a lease that creates a device deletes the idle one of another
# kind, so run before the others it would have the next one boot the default
# iPhone again. Every other sample leases that iPhone, booted once.
./samples.sh "$samples" "ios,macos swiftui" "ios,macos native" "ios,macos swiftui store,l10n" "ios,macos native l10n gated" "ios,macos swiftui l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn editions" "ios swiftui appstore"
