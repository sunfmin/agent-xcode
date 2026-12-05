#!/usr/bin/env bash
# Apps `agent-xcode new` makes, each green on its own gate:
# `./samples.sh <dir> <choice>...`, a choice "<platforms> <ui> [<with>]" as
# `agent-xcode new` takes them, each app made in <dir>. gate.sh runs one app
# with it, slow.sh the others: the one copy of how a sample is run.
#
# Each app takes the runtime from this tree, pinned in project.yml to the
# commit this binary was built from, which may not be pushed yet, and its
# `agent-xcode doctor` and `agent-xcode simulator` are the binary built here.
# Each app's gate leases its simulator from the pool and releases it reset,
# under the caller's ios-simulator resource. An app
# `--with l10n` is made in three languages (its tests every key translated
# into each and no view writing words as a literal, its render rows one per
# language); `--with store`, its tests a round trip through a file and one in
# memory; `--with api` reads `<dir>/openapi.json` and its package's tests call
# the backend at SAMPLE_BACKEND, both made by the caller (gate.sh).
#
# It runs on the caller's toolchain (RUSTUP_TOOLCHAIN, as gate.sh sets it).
set -euo pipefail
cd "$(dirname "$0")"
samples=$1
shift
cargo build --quiet -p agent-xcode
# Each sample takes this tree as its runtime by a path whose last part is
# agent-xcode, the identity SwiftPM gives the pinned URL, so the products the
# sample's package names by it resolve.
[ -e "$samples/agent-xcode" ] || ln -s "$PWD" "$samples/agent-xcode"

pinned='^    url: https://github.com/sunfmin/agent-xcode$'
for choice in "$@"; do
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
