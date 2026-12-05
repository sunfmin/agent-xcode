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

# Six apps `agent-xcode new` makes, each green on its own gate: the fourth and
# fifth `--with l10n` in three languages (its tests every key translated into
# each and no view writing words as a literal, its render rows one per
# language), one of them `--with store` too (its tests a round trip through a
# file and one in memory); the sixth `--with api`, its package's tests calling
# a backend served on loopback through the client generated from its document:
# their render tests take the runtime from this tree, pinned in project.yml to
# the commit
# this binary was built from, which may not be pushed yet; their
# `agent-xcode doctor`, the binary built here. Each app's gate makes and
# deletes its own simulator, under the same ios-simulator resource.
samples=$(mktemp -d)
backend_pid=
trap '[ -z "$backend_pid" ] || kill "$backend_pid" 2>/dev/null; rm -rf "$samples"' EXIT
cargo build --quiet -p agent-xcode
# Each sample takes this tree as its runtime by a path whose last part is
# agent-xcode, the identity SwiftPM gives the pinned URL, so the products the
# sample's package names by it resolve.
ln -s "$PWD" "$samples/agent-xcode"

# The sixth app's backend, `--with api`: an agent-cli tool made `--with
# serve`, served on loopback, its `help openapi` the document the app's
# client is generated from (`agent-xcode help backend`).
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

pinned='^    url: https://github.com/sunfmin/agent-xcode$'
for choice in "ios swiftui" "ios,macos swiftui" "ios,macos native" "ios,macos swiftui store,l10n" "ios,macos native l10n" "ios swiftui api"; do
	set -- $choice
	with=${3:-}
	languages=
	case $with in *l10n*) languages=en,zh-Hans,de ;; esac
	openapi=
	case $with in *api*) openapi=$samples/openapi.json ;; esac
	sample="$samples/Sample-${1/,/-}-$2${with:+-${with/,/-}}"
	target/debug/agent-xcode new Sample --dir "$sample" --platforms "$1" --ui "$2" --with "$with" --languages "$languages" --openapi "$openapi" >"$samples/new.json"
	# Each program it runs ran: a run that failed is a finding naming it. With
	# api, the package fetches the runtime at this binary's commit, which may
	# not be pushed yet, so its `slimfit init` fails here and runs again below
	# on this tree's runtime.
	undone=$(grep -o '`[^`]*` failed in' "$samples/new.json" || true)
	if [ -n "$openapi" ]; then
		undone=$(printf '%s\n' "$undone" | grep -v '^`slimfit init` failed in' || true)
	fi
	if [ -n "$undone" ]; then
		echo "gate: agent-xcode new left a program's run undone: $(cat "$samples/new.json")" >&2
		exit 1
	fi
	if ! grep -q "$pinned" "$sample/project.yml"; then
		echo "gate: the sample's project.yml pins the runtime by no line matching $pinned: say here how the sample takes this tree's runtime" >&2
		exit 1
	fi
	sed -i.pinned -e "s|$pinned|    path: $samples/agent-xcode|" -e '/^    revision: /d' "$sample/project.yml"
	if [ -n "$openapi" ]; then
		kit="$sample/Packages/SampleKit"
		sed -i.pinned 's|\.package(url: "https://github.com/sunfmin/agent-xcode", revision: "[^"]*")|.package(path: "'"$samples/agent-xcode"'")|' "$kit/Package.swift"
		if ! grep -q "package(path: \"$samples/agent-xcode\")" "$kit/Package.swift"; then
			echo "gate: the sample's Package.swift pins the runtime by no .package(url: …, revision: …) of agent-xcode: say here how its package takes this tree's runtime" >&2
			exit 1
		fi
		# The app's side: its package's tests call the served backend and
		# read its answer and a refusal (swift/ApiSample).
		cp swift/ApiSample/BackendTests.swift "$kit/Tests/SampleKitTests/"
		(cd "$sample" && slimfit init >"$samples/slimfit.json")
		git -C "$sample" add --all
	fi
	PATH="$PWD/target/debug:$PATH" "$sample/gate.sh"
	# With api, the package's tests called the served backend: its answer
	# read, and a refusal thrown as Refused with the backend's code.
	if [ -n "$openapi" ]; then
		for test in callsTheBackendAndReadsItsAnswer aRefusalIsRefusedWithTheBackendsCode; do
			if ! grep -q "Test $test() passed" "$sample/.slimfit/out/kit/test.log"; then
				echo "gate: the api sample's test $test did not pass in its gate: see $sample/.slimfit/out/kit/test.log" >&2
				exit 1
			fi
		done
	fi
	# What its render tests wrote, read back as `agent-xcode inventory`
	# answers it: the counter's screens, each with its identifiers.
	target/debug/agent-xcode inventory --dir "$sample" >"$samples/inventory.json"
	if ! grep -q '"name":"counter-smallest-light".*"identifiers":\["counter\.' "$samples/inventory.json"; then
		echo "gate: agent-xcode inventory lists no counter screen with its identifiers in $sample: $(cat "$samples/inventory.json")" >&2
		exit 1
	fi
done

# A release of the iOS and macOS app, as far as it goes without an account
# (`agent-xcode release --help`): with no credentials in its environment, a
# dry run stamps the version and archives each platform's scheme with
# signing off, each archive holding its app at that version.
release_sample="$samples/Sample-ios-macos-swiftui"
env -u ASC_KEY_ID -u ASC_ISSUER_ID -u ASC_PRIVATE_KEY_B64 -u APPLE_DEV_TEAM -u APPLE_DEV_P12_B64 -u APPLE_DEV_P12_PASSWORD \
	target/debug/agent-xcode release v0.0.1 --dry-run --dir "$release_sample" >"$samples/release.json"
for app in Sample.xcarchive/Products/Applications/Sample.app/Info.plist SampleMac.xcarchive/Products/Applications/SampleMac.app/Contents/Info.plist; do
	plist="$release_sample/.build/release/$app"
	if [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist" 2>/dev/null)" != 0.0.1 ]; then
		echo "gate: agent-xcode release --dry-run left no archive at version 0.0.1 at $plist: $(cat "$samples/release.json")" >&2
		exit 1
	fi
done
if ! grep -q '"exported":\[\],"uploaded":\[\],"findings":\[{"finding":"archived with signing off' "$samples/release.json"; then
	echo "gate: agent-xcode release --dry-run without credentials answered no finding that it archived unsigned: $(cat "$samples/release.json")" >&2
	exit 1
fi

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
