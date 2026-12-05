#!/usr/bin/env bash
# The definition of "may land" for {{Name}}: the same for a person and for
# factorium (`agent-xcode help hand-in`). It signs nothing and needs no
# account (`agent-xcode help build-and-test`).
set -euo pipefail
cd "$(dirname "$0")"

# The project is generated from project.yml, never committed
# (`agent-xcode help shape`).
xcodegen generate --quiet

# The repository kept to agent-xcode's rules: each finding of `agent-xcode
# doctor` fails the gate, and a deliberate departure is declared in
# agent-xcode.toml as a [[departure]] with its decision record
# (`agent-xcode doctor --help`).
doctor=$(agent-xcode doctor)
if [ "$doctor" != '{"findings":[]}' ]; then
	echo "gate: agent-xcode doctor found drift from the rules; fix each finding, or declare a deliberate one as a [[departure]] in agent-xcode.toml: $doctor" >&2
	exit 1
fi

# The documents, each under its kind and within its budget
# (`docfit check --help`).
docfit check

# Each promise of the decisions in docs/adr, tied to the test that keeps it
# (`truefit --help`).
truefit contract

# The package's tests on the host, `swift test` run by slimfit in its place:
# it holds the change to its baseline (`slimfit help factorium`).
slimfit check

# Each xcodebuild run builds into a directory of its own inside this tree, so
# worktrees never share a build, a package cache or a result bundle
# (`agent-xcode help build-and-test`).
{{#api}}
# Each runs the package's OpenAPI generator plugin, which Xcode would stop to
# ask about (`agent-xcode help backend`).
{{/api}}
build=.build/gate
{{#macos}}

# The Mac's render tests, in the app on this host (`agent-xcode help render`).
rm -rf "$build/macos.xcresult"
xcodebuild test -quiet -project {{Name}}.xcodeproj -scheme {{Name}}Mac \
	-destination platform=macOS -only-testing:{{Name}}MacRenderTests \
{{#api}}
	-skipPackagePluginValidation \
{{/api}}
	-derivedDataPath "$build/macos" -clonedSourcePackagesDirPath "$build/packages" \
	-resultBundlePath "$build/macos.xcresult" CODE_SIGNING_ALLOWED=NO
{{/macos}}
{{#ios}}

# The iOS build and its render tests, on a simulator this run makes and
# deletes, so no run shares a device or its state with another: the newest
# iOS runtime and the first iPhone this Xcode has
# (`agent-xcode help build-and-test`).
runtime=$(xcrun simctl list runtimes available | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9-]*\)$/\1/p' | tail -1)
device=$(xcrun simctl list devicetypes | sed -n 's/^iPhone.*(\(com\.apple\.CoreSimulator\.SimDeviceType\.[^)]*\))$/\1/p' | head -1)
if [ -z "$runtime" ] || [ -z "$device" ]; then
	echo "gate: no iOS simulator runtime or iPhone device type in this Xcode (\`xcrun simctl list\`); install one: \`xcodebuild -downloadPlatform iOS\`" >&2
	exit 1
fi
udid=$(xcrun simctl create "{{Name}} gate $$" "$device" "$runtime")
trap 'xcrun simctl shutdown "$udid" >/dev/null 2>&1 || true; xcrun simctl delete "$udid" || true' EXIT
rm -rf "$build/ios.xcresult"
xcodebuild test -quiet -project {{Name}}.xcodeproj -scheme {{Name}} \
	-destination "id=$udid" -only-testing:{{Name}}RenderTests \
{{#api}}
	-skipPackagePluginValidation \
{{/api}}
	-derivedDataPath "$build/ios" -clonedSourcePackagesDirPath "$build/packages" \
	-resultBundlePath "$build/ios.xcresult" CODE_SIGNING_ALLOWED=NO
{{/ios}}
