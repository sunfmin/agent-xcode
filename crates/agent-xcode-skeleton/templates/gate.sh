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

# Every tie truefit judges without the real system, in one run (`truefit
# check --help`): each stand-in of a program the app drives answers the cases
# of its contract, and each promise of the decisions in docs/adr is tied to
# the test that keeps it (truefit.toml says where a stand-in goes). Real
# runs, models and seeds are `truefit next --all`'s, in factorium.toml's
# [idle], never the gate's. A truefit older than `truefit_needed` has no
# `check`: the gate stops, naming the upgrade, rather than check less.
truefit_needed=0.1.44
truefit_version=$(truefit --version 2>/dev/null | sed -n 's/^truefit \([0-9]*\.[0-9]*\.[0-9]*\).*/\1/p') || true
oldest=$(printf '%s\n%s\n' "$truefit_needed" "${truefit_version:-0.0.0}" | sort -t. -k1,1n -k2,2n -k3,3n | sed -n 1p)
if [ -z "$truefit_version" ] || [ "$oldest" != "$truefit_needed" ]; then
	echo "gate: the gate runs \`truefit check\`, which needs truefit $truefit_needed or newer, and this PATH has ${truefit_version:+truefit }${truefit_version:-no truefit}: \`brew upgrade sunfmin/tap/truefit\` (\`brew install sunfmin/tap/truefit\` where it is missing), then run the gate again" >&2
	exit 1
fi
# The package's tests are built first, so truefit.toml's `tests_limit` judges
# the listing of them, not a compile as long as the host is loaded. They are
# built as that listing builds them, with coverage or without: SwiftPM compiles
# the package again when the two differ.
coverage=
if grep -q '^tests = .*--enable-code-coverage' truefit.toml; then
	coverage=--enable-code-coverage
fi
swift build --quiet --build-tests $coverage --package-path Packages/{{Name}}Kit
truefit check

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
# A test that hangs (a sheet nobody answers, a wait that never ends) fails at
# its time limit instead of holding the simulator and every gate queued
# behind it.
limits="-test-timeouts-enabled YES -default-test-execution-time-allowance 300 -maximum-test-execution-time-allowance 300"
# A run that fails prints what each failing test recorded, from its result
# bundle: `-quiet` names the tests alone, and the bundle may be gone by the
# time anyone reads the log. A run that failed with no failed test (a build
# error, a test host that never launched) prints what else the bundle holds,
# or why it could not be read.
failed() { # <result bundle>
	local tests part held
	tests=$(xcrun xcresulttool get test-results tests --path "$1" 2>/dev/null |
		jq -r '.. | objects | select(.nodeType? == "Test Case" and .result? == "Failed") | .name as $test |
			.. | objects | select(.nodeType? == "Failure Message") | "gate: \($test) failed: \(.name)"') || true
	if [ -n "$tests" ]; then
		printf '%s\n' "$tests" >&2
		exit 1
	fi
	echo "gate: xcodebuild failed, and no failed test was read from $1; what else it holds:" >&2
	for part in "test-results summary" build-results; do
		# $part unquoted: a subcommand of one word or two.
		if held=$(xcrun xcresulttool get $part --path "$1" 2>&1); then
			held=$(printf '%s' "$held" | jq -r '
				(if .result? then "tests: \(.result), \(.totalTestCount) run" else "build: \(.status)" end),
				(.testFailures[]? | "\(.testName) failed: \(.failureText)"),
				(.topInsights[]? | .text),
				(.errors[]? | "\(.issueType): \(.message)\(if .sourceURL then " (\(.sourceURL))" else "" end)")' 2>&1) || true
		else
			held="could not be read: $held"
		fi
		printf '%s\n' "$held" | sed "s/^/gate: $part: /" >&2
	done
	exit 1
}
{{#l10n}}
# The languages the render tests draw: English and Simplified Chinese unless
# RENDER_LANGUAGES says `all` or names them, comma-separated; xcodebuild hands
# each TEST_RUNNER_ variable to the tests without the prefix. A release runs
# this gate with RENDER_LANGUAGES=all (`agent-xcode help l10n`).
export TEST_RUNNER_RENDER_LANGUAGES="${RENDER_LANGUAGES:-}"
{{/l10n}}
{{#macos}}

# The Mac's render tests, in the app on this host (`agent-xcode help render`).
{{#editions}}
# Each edition's, in its own app, all of them on every run.
{{/editions}}
{{*editions}}
rm -rf "$build/macos{{Edition}}.xcresult"
xcodebuild test -quiet -project {{Name}}.xcodeproj -scheme {{Name}}{{Edition}}Mac \
	-destination platform=macOS -only-testing:{{Name}}{{Edition}}MacRenderTests \
	$limits \
{{#api}}
	-skipPackagePluginValidation \
{{/api}}
	-derivedDataPath "$build/macos" -clonedSourcePackagesDirPath "$build/packages" \
	-resultBundlePath "$build/macos{{Edition}}.xcresult" CODE_SIGNING_ALLOWED=NO ||
	failed "$build/macos{{Edition}}.xcresult"
{{/*editions}}
{{/macos}}
{{#ios}}

# The iOS build and its render tests, on a simulator leased from simhangar's
# pool (`simhangar lease --help`): booted once for this host's gates, the
# newest iOS runtime and the first iPhone this Xcode has, trimmed of the
# system services no test needs, and released when the run ends, which resets
# it to what a fresh device has, so no run sees another's apps, keychain or
# privacy grants. The lease answers once the device has finished booting.
# A refused one answers why on stdout: `|| true` lets the gate print it below.
# A refused release is printed and changes no verdict: simhangar has deleted
# the device it could not reset, and the next lease makes another.
{{#purchase}}
# StoreKitTest buys through the simulator's StoreKit services, which a trimmed
# simulator runs only for a lease that names them (`simhangar help needs`).
needs="--needs storekit"
{{/purchase}}
{{^purchase}}
# Its render tests need no system service a trimmed simulator lacks; a test
# that does names it here (`simhangar help needs`).
needs=
{{/purchase}}
udid=
trap '[ -z "$udid" ] || released=$(simhangar release "$udid") || echo "gate: simhangar release refused, which does not change this result: $released" >&2' EXIT
lease=$(simhangar lease --holder $$ $needs) || true
udid=$(printf '%s' "$lease" | sed -n 's/.*"udid":"\([^"]*\)".*/\1/p')
if [ -z "$udid" ]; then
	echo "gate: simhangar lease leased no simulator: $lease" >&2
	exit 1
fi
{{#editions}}
# Each edition's, in its own app, on the one simulator leased.
{{/editions}}
{{*editions}}
rm -rf "$build/ios{{Edition}}.xcresult"
xcodebuild test -quiet -project {{Name}}.xcodeproj -scheme {{Name}}{{Edition}} \
	-destination "id=$udid" -only-testing:{{Name}}{{Edition}}RenderTests \
	$limits \
{{#api}}
	-skipPackagePluginValidation \
{{/api}}
	-derivedDataPath "$build/ios" -clonedSourcePackagesDirPath "$build/packages" \
	-resultBundlePath "$build/ios{{Edition}}.xcresult" CODE_SIGNING_ALLOWED=NO ||
	failed "$build/ios{{Edition}}.xcresult"
{{/*editions}}
{{/ios}}

# The render tests' pictures, kept in lightbox for a person to look at, when
# it is on the PATH: each version of each, a new one only when its bytes
# change (`lightbox add --help`). Neither its absence nor its refusal fails
# the gate: each is one line, and the gate goes on. A screen that changed and
# that no commit describes does, once its picture is kept (`agent-xcode help
# render`, "Saying what changed").
if command -v lightbox >/dev/null 2>&1; then
{{#macos}}
	# On the Mac they leave the app's sandbox only through the result bundle:
	# exported beside the simulator's, into `Tests/Render/out/macOS<edition>`,
	# each named as the test named it (xcresulttool suffixes `_<n>_<UUID>`), so
	# a run that draws the same screen gives the same path. lightbox's manifest
	# is recorded whole each time it changes, each naming the pictures of the
	# one before and more: the one naming the most is kept, whatever the order
	# xcresulttool lists them in.
	exported=$build/attachments
	export_pictures() { # <result bundle> <directory>
		rm -rf "$exported" "$2" && mkdir -p "$2" &&
			xcrun xcresulttool export attachments --path "$1" --output-path "$exported" >/dev/null &&
			awk -F'"' '/"exportedFileName"/ { file = $4 } /"suggestedHumanReadableName"/ { name = $4 }
				/}/ { if (file != "" && name != "") { sub(/_[0-9]+_[0-9A-F-]+\./, ".", name); print file "\t" name } file = ""; name = "" }' \
				"$exported/manifest.json" >"$exported.tsv" &&
			while IFS="$(printf '\t')" read -r file name; do
				if [ "$name" = lightbox.json ] && [ -f "$2/$name" ] &&
					[ "$(grep -c '"screen"' "$exported/$file")" -le "$(grep -c '"screen"' "$2/$name")" ]; then
					continue
				fi
				cp "$exported/$file" "$2/$name" || return 1
			done <"$exported.tsv"
	}
{{*editions}}
	if ! export_pictures "$build/macos{{Edition}}.xcresult" Tests/Render/out/macOS{{Edition}}; then
		echo "gate: the Mac's render pictures could not be exported from $build/macos{{Edition}}.xcresult, so lightbox lacks them; the gate goes on" >&2
	fi
{{/*editions}}
{{/macos}}
	if ! lightbox add --submitter "agent-xcode gate" Tests/Render/out >"$build/lightbox.json" 2>"$build/lightbox.err"; then
		echo "gate: lightbox add refused the render tests' pictures, so lightbox lacks them; the gate goes on: $(cat "$build/lightbox.json" "$build/lightbox.err" | tr -d '\n')" >&2
	elif ! undescribed=$(jq -r '.undescribed // [] | .[]' "$build/lightbox.json" 2>&1); then
		echo "gate: lightbox add's answer in $build/lightbox.json could not be read, so no screen is held to its text; the gate goes on: $(printf '%s' "$undescribed" | tr -d '\n')" >&2
	elif [ -n "$undescribed" ]; then
		echo "gate: these screens changed and no commit says what changed; their pictures are in lightbox. Commit a trailer for each, with \`git commit --allow-empty\` when the change is committed already, and run the gate again (\`lightbox add --help\` says how a text is written; \`agent-xcode help render\` what to do when you changed none):" >&2
		printf '%s\n' "$undescribed" | sed 's/.*/Screen-Change: &: <what a person sees differ, and why>/' >&2
		# A lightbox too old to answer `misplaced` leaves it out: nothing more.
		misplaced=$(jq -r '.misplaced // [] | .[] | "commit \(.commit): Screen-Change: \(.of): \(.text)"' "$build/lightbox.json" 2>/dev/null || true)
		if [ -n "$misplaced" ]; then
			echo "gate: these commits hold a Screen-Change line git does not read as a trailer: it must be in the message's last paragraph, with no blank line before the other trailers (Co-Authored-By). Move each into the last paragraph of a commit of its own (\`git commit --allow-empty\`):" >&2
			printf '%s\n' "$misplaced" >&2
		fi
		exit 1
	fi
else
	echo "gate: lightbox is not on the PATH, so the render tests' pictures are only in Tests/Render/out; the gate goes on" >&2
fi
