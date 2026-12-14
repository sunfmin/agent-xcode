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

# The workspace compiles for Linux and Windows, as the cut builds them, on
# the release's own toolchain: this Mac builds only macOS above, and a use of
# `std::os::unix` unguarded by `#[cfg(unix)]` would fail only the cut.
# release.sh is the one home of the platforms and the toolchain.
packaging/release.sh check >/dev/null

# The documents: each registered under its kind, within its budget, and what
# it points at there (`docfit check --help`).
docfit check

# Every tie truefit judges without the real system (`truefit check --help`):
# each stand-in found is declared and answers its cases, and each promise
# names a test the suite lists; a listing that fails is its fault (exit 2).
# A truefit older than 0.1.44, the first with `check`, is refused here naming
# the upgrade, as agent-cli's skeleton 23 gate refuses it.
truefit_said=$(truefit --version 2>&1) || truefit_said="no truefit: $truefit_said"
truefit_has=$(printf '%s\n' "$truefit_said" | sed -n 's/^truefit \([0-9]*\.[0-9]*\.[0-9]*\).*/\1/p')
if [ "$(printf '%s\n' 0.1.44 "$truefit_has" | sort -t. -k1,1n -k2,2n -k3,3n | sed -n 1p)" != 0.1.44 ]; then
	echo "gate: \`truefit check\` needs truefit 0.1.44 or newer, and this is: $truefit_said. Upgrade it: brew upgrade sunfmin/tap/truefit (or brew install sunfmin/tap/truefit); a CI that installs it from a pinned tap commit (TAP_REV in .github/workflows/gate.yml) moves that commit to one that has it." >&2
	exit 1
fi
truefit check

# The tests, the real binary's among them, run by slimfit in place of
# `cargo nextest run`: it holds the change to its baseline (`slimfit help
# factorium`). No test leaves a process behind: a reaper of this tree's binary
# that runs after them and did not before is one a test started without
# crates/agent-xcode/tests/scratch, which ends them. It would write its
# coverage into this tree once the tree is removed.
reapers() { pgrep -fl "^$PWD/.* simulator reap" || true; }
before=$(reapers)
slimfit check
left=$(reapers | grep -vxF -e "$before" || true)
if [ -n "$left" ]; then
	echo "gate: a test left a reaper running: give it a Scratch, named in its commands' environment (crates/agent-xcode/tests/scratch/mod.rs): $left" >&2
	exit 1
fi

# The doctests, which nextest does not run.
cargo test --quiet --doc --workspace

# The Swift runtime package's tests, macOS on this host and iOS on a simulator
# of their own (swift/test.sh).
swift/test.sh

# Two apps `agent-xcode new` makes, each green on its own gate (samples.sh):
# `--with api`, its package's tests calling a backend served on loopback
# through the client generated from its document; and one made `--in-repo` in
# a subdirectory of a repository, whose root it leaves as it was, put back at
# skeleton 2 and brought to this one by `agent-xcode upgrade` before its gate. The other
# six apps are the slow gate's (slow.sh), run at promotion. Each leases its
# simulator from the pool swift/test.sh released it to, so the gate boots one
# only when the pool has none idle.
samples=$(mktemp -d)
backend_pid=
trap '[ -z "$backend_pid" ] || kill "$backend_pid" 2>/dev/null; rm -rf "$samples"' EXIT

# Its backend: an agent-cli tool made `--with serve`, served on loopback, its
# `help openapi` the document the app's client is generated from
# (`agent-xcode help backend`).
backend="$samples/backend"
# A refused `new` answers why on stdout, kept in the file: print it.
agent-cli new backend --desc "Serves the api sample app its findings on loopback" --when "Use when the gate's api sample app needs its backend" \
	--dir "$backend" --with serve --no-release >"$samples/backend.json" || {
	echo "gate: agent-cli new backend refused: $(cat "$samples/backend.json")" >&2
	exit 1
}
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
