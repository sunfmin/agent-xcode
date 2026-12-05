#!/usr/bin/env bash
# The definition of "may land" for {{Name}}: the same for a person and for
# factorium (`agent-xcode help hand-in`). It signs nothing and needs no
# account (`agent-xcode help build-and-test`).
{{#in_repo}}
# It runs alone in its directory of the repository, whose root's gate runs it
# and runs `docfit check` and `slimfit check` once for the whole repository
# (`agent-xcode new --help`, "--in-repo").
{{/in_repo}}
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

{{^in_repo}}
# The documents, each under its kind and within its budget
# (`docfit check --help`).
docfit check
{{/in_repo}}

# Each promise of the decisions in docs/adr, tied to the test that keeps it
# (`truefit --help`).
truefit contract

{{^in_repo}}
# The package's tests on the host, `swift test` run by slimfit in its place:
# it holds the change to its baseline (`slimfit help factorium`).
slimfit check
{{/in_repo}}
{{#in_repo}}
# The package's tests on the host; the root's `slimfit check` holds them to
# its baseline.
swift test --quiet --package-path Packages/{{Name}}Kit
{{/in_repo}}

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

# The iOS build and its render tests, on a simulator leased from agent-xcode's
# pool: booted once for this user's gates, the newest iOS runtime and the
# first iPhone this Xcode has, and released when the run ends, which resets
# it to what a fresh device has, so no run sees another's apps, keychain or
# privacy grants (`agent-xcode simulator --help`). The lease answers only
# once the device has finished booting, so xcodebuild never launches the app
# on one still booting; a boot past `--boot-within` (5 minutes) fails the
# gate here, saying it was waiting for the boot.
udid=
trap '[ -z "$udid" ] || agent-xcode simulator release "$udid" >/dev/null' EXIT
lease=$(agent-xcode simulator lease --holder $$)
udid=$(printf '%s' "$lease" | sed -n 's/^{"udid":"\([^"]*\)"}$/\1/p')
if [ -z "$udid" ]; then
	echo "gate: agent-xcode simulator lease leased no simulator: $lease" >&2
	exit 1
fi
rm -rf "$build/ios.xcresult"
xcodebuild test -quiet -project {{Name}}.xcodeproj -scheme {{Name}} \
	-destination "id=$udid" -only-testing:{{Name}}RenderTests \
{{#api}}
	-skipPackagePluginValidation \
{{/api}}
	-derivedDataPath "$build/ios" -clonedSourcePackagesDirPath "$build/packages" \
	-resultBundlePath "$build/ios.xcresult" CODE_SIGNING_ALLOWED=NO
{{/ios}}
