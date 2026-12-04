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
export PATH RUSTUP_TOOLCHAIN

cargo fmt --all --check

# Flux runs first, alone, before anything else is built: run beside the tests
# it shares the cores with every one of them, and how long it took says more of
# them than of it. verify.sh stops a solver query of one function past twenty
# seconds as an error naming it, checks on past an error so one run names every
# slow function, and times each function; with --gate it fails unless every
# function of every Flux crate is checked, none trusted or ignored.
./verify.sh --gate

cargo clippy --workspace --all-targets --quiet -- -D warnings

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

# Five apps `agent-xcode new` makes, each green on its own gate: the last two
# `--with l10n` in three languages (its tests every key translated into each
# and no view writing words as a literal, its render rows one per language),
# one of them `--with store` too (its tests a round trip through a file and
# one in memory):
# their render tests take the runtime from this tree, pinned in project.yml to
# the commit
# this binary was built from, which may not be pushed yet; their
# `agent-xcode doctor`, the binary built here. Each app's gate makes and
# deletes its own simulator, under the same ios-simulator resource.
samples=$(mktemp -d)
trap 'rm -rf "$samples"' EXIT
cargo build --quiet -p agent-xcode
pinned='^    url: https://github.com/sunfmin/agent-xcode$'
for choice in "ios swiftui" "ios,macos swiftui" "ios,macos native" "ios,macos swiftui store,l10n" "ios,macos native l10n"; do
	set -- $choice
	with=${3:-}
	languages=
	case $with in *l10n*) languages=en,zh-Hans,de ;; esac
	sample="$samples/Sample-${1/,/-}-$2${with:+-${with/,/-}}"
	target/debug/agent-xcode new Sample --dir "$sample" --platforms "$1" --ui "$2" --with "$with" --languages "$languages" >"$samples/new.json"
	# Each program it runs ran: a run that failed is a finding naming it.
	if grep -q 'failed in' "$samples/new.json"; then
		echo "gate: agent-xcode new left a program's run undone: $(cat "$samples/new.json")" >&2
		exit 1
	fi
	if ! grep -q "$pinned" "$sample/project.yml"; then
		echo "gate: the sample's project.yml pins the runtime by no line matching $pinned: say here how the sample takes this tree's runtime" >&2
		exit 1
	fi
	sed -i.pinned -e "s|$pinned|    path: $PWD|" -e '/^    revision: /d' "$sample/project.yml"
	PATH="$PWD/target/debug:$PATH" "$sample/gate.sh"
	# What its render tests wrote, read back as `agent-xcode inventory`
	# answers it: the counter's screens, each with its identifiers.
	target/debug/agent-xcode inventory --dir "$sample" >"$samples/inventory.json"
	if ! grep -q '"name":"counter-smallest-light".*"identifiers":\["counter\.' "$samples/inventory.json"; then
		echo "gate: agent-xcode inventory lists no counter screen with its identifiers in $sample: $(cat "$samples/inventory.json")" >&2
		exit 1
	fi
done

# The app's gate fails on what agent-xcode doctor finds, and says it: the
# first app's screen given a NavigationView, its gate must stop on that line.
screen="$samples/Sample-ios-swiftui/Apps/iOS/CounterScreen.swift"
printf '\nprivate struct Old: View { var body: some View { NavigationView { EmptyView() } } }\n' >>"$screen"
if PATH="$PWD/target/debug:$PATH" "$samples/Sample-ios-swiftui/gate.sh" 2>"$samples/doctor.err"; then
	echo "gate: the sample's gate passed with a NavigationView in it: its gate.sh must run agent-xcode doctor and fail on a finding" >&2
	exit 1
fi
if ! grep -q '"rule":"current_swiftui","file":"Apps/iOS/CounterScreen.swift"' "$samples/doctor.err"; then
	echo "gate: the sample's gate failed, but not printing doctor's current_swiftui finding: $(cat "$samples/doctor.err")" >&2
	exit 1
fi
