#!/usr/bin/env bash
# Made from agent-cli's skeleton 8, and the tool's own since it runs the Swift
# runtime package's tests too: `agent-cli upgrade` no longer writes it.
# The definition of "may land": the same wherever it runs.
set -euo pipefail
cd "$(dirname "$0")"

# The whole gate runs on rustup's nightly that the installed flux-toolchain
# names, the one Flux runs on, whatever the shell that started it has on its
# PATH: a Homebrew `cargo` ahead of rustup's lacks rustup's components. It
# moves when the toolchain moves; verify.sh refuses one rustup lacks, naming
# the line that installs it. Flux's attributes expand to nothing elsewhere, so
# a release still builds on stable.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)
# Every build names the commit a new app pins the runtime to, so all of them
# share one build of the skeleton and none takes it from a stale cache
# (crates/agent-xcode-skeleton/build.rs, samples.sh).
AGENT_XCODE_COMMIT=$(git rev-parse HEAD)
export PATH RUSTUP_TOOLCHAIN AGENT_XCODE_COMMIT

cargo fmt --all --check

# Flux runs first, alone, before anything else is built: run beside the tests
# it shares the cores with every one of them, and how long it took says more of
# them than of it. verify.sh stops a solver query of one function past twenty
# seconds as an error naming it, checks on past an error so one run names every
# slow function, and times each function; with --gate it fails unless every
# function of every Flux crate is checked, none trusted or ignored.
./verify.sh --gate

cargo clippy --workspace --all-targets --quiet -- -D warnings

# Every platform the cut builds besides macOS compiles, so a change that
# breaks one (a `std::os::unix` use left unguarded, which Windows lacks) is red
# here, not at the cut. The targets and the toolchain are release.sh's, read
# from it; checked, not built, so neither zig nor cargo-xwin is needed. rustup
# installs the toolchain and its targets when missing, as release.sh does.
release_toolchain=$(sed -n 's/^TOOLCHAIN=\(.*\)$/\1/p' packaging/release.sh)
release_targets=$(sed -n '/^target() {/,/^}/s/.*) echo \(.*\) ;;$/\1/p' packaging/release.sh)
if [ -z "$release_toolchain" ] || [ -z "$release_targets" ]; then
	echo "gate: packaging/release.sh names no TOOLCHAIN= or no target() targets: read how it now says them" >&2
	exit 1
fi
# shellcheck disable=SC2046 # the --target flags are words
rustup toolchain install "$release_toolchain" --no-self-update --profile minimal \
	$(for t in $release_targets; do printf ' --target %s' "$t"; done) >/dev/null
for t in $release_targets; do
	RUSTUP_TOOLCHAIN=$release_toolchain cargo check --workspace --locked --quiet --target "$t"
done

# The documents: each registered under its kind, within its budget, and what
# it points at there (`docfit check --help`).
docfit check

# Each stand-in truefit.toml declares answers its cases (`truefit --help`,
# "truefit contract"); with none declared yet, the first one declared is
# held here.
truefit contract

# The tests, the real binary's among them, run by slimfit in place of
# `cargo nextest run`: it holds the change to its baseline (`slimfit help
# factorium`).
slimfit check

# The Swift runtime package's tests, macOS on this host and iOS on a simulator
# of their own (swift/test.sh).
swift/test.sh

# Two apps `agent-xcode new` makes, each green on its own gate (samples.sh):
# `--with api`, its package's tests calling a backend served on loopback
# through the client generated from its document; and one made `--in-repo` in
# a subdirectory of a repository, whose root it leaves as it was, put back at
# skeleton 2 and brought to this one by `agent-xcode upgrade` before its gate. The other
# five apps are the slow gate's (slow.sh), run at promotion. Each leases its
# simulator from the pool swift/test.sh released it to, so the gate boots one
# only when the pool has none idle.
samples=$(mktemp -d)
backend_pid=
trap '[ -z "$backend_pid" ] || kill "$backend_pid" 2>/dev/null; rm -rf "$samples"' EXIT

# Its backend: an agent-cli tool made `--with serve`, served on loopback, its
# `help openapi` the document the app's client is generated from
# (`agent-xcode help backend`).
backend="$samples/backend"
agent-cli new backend --dir "$backend" --with serve --no-release >"$samples/backend.json"
(cd "$backend" && cargo build --quiet -p backend --features serve)
"$backend/target/debug/backend" help openapi >"$samples/openapi.json"
"$backend/target/debug/backend" serve --listen 127.0.0.1:0 >"$samples/serving.json" &
backend_pid=$!
for _ in $(seq 50); do
	grep -q serving "$samples/serving.json" && break
	sleep 0.1
done
SAMPLE_BACKEND=$(sed -n 's/^{"serving":"\(http:[^"]*\)"}$/\1/p' "$samples/serving.json")
if [ -z "$SAMPLE_BACKEND" ]; then
	echo "gate: the sample backend printed no {\"serving\": …} within 5s: $(cat "$samples/serving.json")" >&2
	exit 1
fi
export SAMPLE_BACKEND

./samples.sh "$samples" "ios swiftui api" "ios swiftui in-repo upgraded"

# The app's gate fails on what agent-xcode doctor finds, and says it: the
# api app's screen given a NavigationView, its gate must stop on that line.
# It runs while the app still builds, before the backend renames its field
# below, so a gate that skips doctor passes here rather than failing on the
# build; the screen is put back after.
screen="$samples/Sample-ios-swiftui-api/Apps/iOS/CounterScreen.swift"
cp "$screen" "$samples/CounterScreen.swift"
printf '\nprivate struct Old: View { var body: some View { NavigationView { EmptyView() } } }\n' >>"$screen"
if PATH="$PWD/target/debug:$PATH" "$samples/Sample-ios-swiftui-api/gate.sh" 2>"$samples/doctor.err"; then
	echo "gate: the sample's gate passed with a NavigationView in it: its gate.sh must run agent-xcode doctor and fail on a finding" >&2
	exit 1
fi
if ! grep -q '"rule":"current_swiftui","file":"Apps/iOS/CounterScreen.swift"' "$samples/doctor.err"; then
	echo "gate: the sample's gate failed, but not printing doctor's current_swiftui finding: $(cat "$samples/doctor.err")" >&2
	exit 1
fi
cp "$samples/CounterScreen.swift" "$screen"

# The contract has one home, the backend's types: the backend renames its
# answer's field, `agent-xcode api` fetches its document again, and the app's
# package, reading the old name, no longer builds, which its answer names.
perl -pi -e 's/\bfindings\b/notes/g' "$backend/crates/backend-core/src/lib.rs" "$backend/crates/backend-service/src/lib.rs"
(cd "$backend" && cargo build --quiet -p backend --features serve)
"$backend/target/debug/backend" help openapi >"$samples/openapi-renamed.json"
target/debug/agent-xcode api --dir "$samples/Sample-ios-swiftui-api" --openapi "$samples/openapi-renamed.json" >"$samples/api.json"
if ! grep -q "no longer builds against the backend's document: .*BackendTests.swift:[0-9]*:[0-9]*: error: .*findings" "$samples/api.json"; then
	echo "gate: after the backend renamed findings, agent-xcode api answered no failed build naming it: $(cat "$samples/api.json")" >&2
	exit 1
fi
