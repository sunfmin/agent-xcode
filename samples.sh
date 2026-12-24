#!/usr/bin/env bash
# Apps `agent-xcode new` makes, each green on its own gate:
# `./samples.sh <dir> <choice>...`, a choice "<platforms> <ui> [<with>]
# [editions] [in-repo] [upgraded] [gated]" as `agent-xcode new` takes them,
# each app made in <dir>; with `editions`, made `--editions global,cn`, each
# edition's render tests run by its gate and each archived by its release;
# with `in-repo`, made `--in-repo` in `apps/` of a git repository of its
# own, whose root nothing but the app's directory may change; with `upgraded`,
# put back at skeleton 2 and brought to this one by `agent-xcode upgrade`,
# which must write back what `new` wrote. gate.sh runs one app
# with it, slow.sh the others: the one copy of how a sample is run.
#
# Each app's gate runs once: an app outside a repository is released dry
# (below), whose first step runs its gate drawing every language, and what
# that run leaves (its result bundles, its package's test log, the pictures
# lightbox's stand-in was given) is what the checks read. An app made
# `--in-repo` is not released, so its gate is run on its own, and must fail at
# its last step, on a screen no commit describes (below); with `gated`,
# an app's own gate runs too, before its release, for the one check that
# needs the gate's default languages: an l10n app's gate draws en and
# zh-Hans alone.
#
# Each app takes the runtime from this tree, pinned in project.yml to the
# commit this binary was built from, which may not be pushed yet, and its
# `agent-xcode doctor` is the binary built here. Each app's gate leases its
# simulator from simhangar's pool and releases it reset, under the caller's
# simhangar resource. An app
# `--with l10n` is made in three languages (its tests every key translated
# into each and no view writing words as a literal, its render rows one per
# language); `--with store`, its tests a round trip through a file and one in
# memory; `--with api` reads `<dir>/openapi.json` and its package's tests call
# the backend at SAMPLE_BACKEND, both made by the caller (gate.sh). An app
# `--with support`: its package's tests send feedback to the backend at
# SUPPORT_BACKEND, as a user SUPPORT_OPERATOR signs in, and answer it as
# SUPPORT_OPERATOR, both made by the caller (slow.sh).
#
# It runs on the caller's toolchain (RUSTUP_TOOLCHAIN, as gate.sh sets it).
set -euo pipefail
cd "$(dirname "$0")"
samples=$1
shift
# The commit factorium merged this landing onto is this repository's: each
# sample is one of its own, where slimfit refuses a commit it does not have.
unset FACTORIUM_MERGED_ONTO
# The binary is built at this tree's commit (the caller's AGENT_XCODE_COMMIT,
# as gate.sh exports it for every build, else HEAD), named rather than left to
# what its build script last found, so each sample pins the runtime to it.
commit=${AGENT_XCODE_COMMIT:-$(git rev-parse HEAD)}
AGENT_XCODE_COMMIT=$commit cargo build --quiet -p agent-xcode
# Each sample takes this tree as its runtime by a path whose last part is
# agent-xcode, the identity SwiftPM gives the pinned URL, so the products the
# sample's package names by it resolve.
[ -e "$samples/agent-xcode" ] || ln -s "$PWD" "$samples/agent-xcode"

pinned='^    url: https://github.com/sunfmin/agent-xcode$'
# What the package's tests said when slimfit last ran them red (its log is in
# the sample, which the caller removes when it ends): each failing test with
# its message, then the end of the run, so the gate's own log names them.
kit_failed() {
	log="$sample/.slimfit/out/kit/test.log"
	if [ -f "$log" ] && grep -q '✘\|: error:\| failed' "$log"; then
		echo "gate: the package's tests failed as slimfit ran them ($log):" >&2
		grep '✘\|: error:\| failed' "$log" | head -n 40 >&2
		echo "gate: the end of $log:" >&2
		tail -n 20 "$log" >&2
	fi
}
# What agent-xcode answered as it refused, then each log that answer's `fix`
# says to read, whole: the caller removes the sample, its logs with it, when
# it ends.
refused() { # <what was run> <its answer>
	echo "gate: $1 refused: $(cat "$2")" >&2
	for log in $(grep -o '"fix":"read [^ ]* for the whole run' "$2" | sed 's/^"fix":"read //; s/ for the whole run$//'); do
		echo "gate: $log, removed when this run ends, from here to its end:" >&2
		cat "$log" >&2 || true
		echo "gate: the end of $log" >&2
	done
	kit_failed
	exit 1
}
# Each of the package's tests named passed in the sample's gate, as slimfit's
# log of them says; else the log is printed, since it goes with the sample.
kit_passed() { # <the sample's name> <test>...
	log="$sample/.slimfit/out/kit/test.log"
	of=$1
	shift
	for test in "$@"; do
		if ! grep -q "Test $test() passed" "$log"; then
			echo "gate: the $of sample's test $test did not pass in its gate, which said ($log):" >&2
			cat "$log" >&2 || true
			exit 1
		fi
	done
}
# `slimfit init` in the sample, which measures the package's tests into its
# baseline: red, it names what failed.
slimfit_init() {
	if ! (cd "$sample" && slimfit init >"$samples/slimfit.json"); then
		kit_failed
		echo "gate: slimfit init in $sample failed: $(cat "$samples/slimfit.json")" >&2
		exit 1
	fi
}
for choice in "$@"; do
	gated=
	case " $choice " in *" gated "*) gated=gated choice=${choice% gated} ;; esac
	upgraded=
	case " $choice " in *" upgraded "*) upgraded=upgraded choice=${choice% upgraded} ;; esac
	in_repo=
	case " $choice " in *" in-repo "*) in_repo=in-repo choice=${choice% in-repo} ;; esac
	editions=
	case " $choice " in *" editions "*) editions=global,cn choice=${choice% editions} ;; esac
	set -- $choice
	with=${3:-}
	languages=
	case $with in *l10n*) languages=en,zh-Hans,de ;; esac
	openapi=
	case $with in *api*) openapi=$samples/openapi.json ;; esac
	sample="$samples/Sample-${1//,/-}-$2${with:+-${with//,/-}}${editions:+-editions}"
	repo=
	if [ -n "$in_repo" ]; then
		repo="$sample-in-repo"
		sample="$repo/apps"
		mkdir -p "$repo"
		git -C "$repo" init --quiet
		echo "# Product" >"$repo/README.md"
		git -C "$repo" add README.md
		git -C "$repo" -c user.name=gate -c user.email=gate@localhost commit --quiet -m root
	fi
	target/debug/agent-xcode new Sample --dir "$sample" --platforms "$1" --ui "$2" --with "$with" --languages "$languages" --openapi "$openapi" --editions "$editions" ${in_repo:+--in-repo} >"$samples/new.json"
	# Each program it runs ran: a run that failed is a finding naming it. With
	# api, the package fetches the runtime at this binary's commit, which may
	# not be pushed yet, so its `slimfit init` fails here and runs again below
	# on this tree's runtime.
	undone=$(grep -o '`[^`]*` failed in' "$samples/new.json" || true)
	if [ -n "$openapi" ]; then
		undone=$(printf '%s\n' "$undone" | grep -v '^`slimfit init` failed in' || true)
	fi
	if grep -q 'built outside git' "$samples/new.json"; then
		echo "gate: agent-xcode new pinned the runtime to no commit, though built at $commit: $(cat "$samples/new.json")" >&2
		exit 1
	fi
	if [ -n "$undone" ]; then
		echo "gate: agent-xcode new left a program's run undone: $(cat "$samples/new.json")" >&2
		exit 1
	fi
	# An app made from skeleton 2, as far as upgrade reads it: its record and
	# its headers at 2, in the words headers had before skeleton 38, its
	# runtime pinned to another commit, and a headed file gone. The header's
	# hash covers only what it heads, so each stays the skeleton's. upgrade
	# must write back what new wrote, and no finding.
	if [ -n "$upgraded" ]; then
		cp -R "$sample" "$samples/made"
		skeleton=$(sed -n 's/^skeleton = //p' "$sample/agent-xcode.toml")
		grep -rl --exclude-dir=.git "agent-xcode skeleton $skeleton, " "$sample" |
			xargs perl -pi -e "s/agent-xcode skeleton $skeleton, ([0-9a-f]{16}): .*/generated by agent-xcode, do not edit: skeleton 2, \$1/"
		perl -pi -e "s/^skeleton = $skeleton\$/skeleton = 2/" "$sample/agent-xcode.toml"
		perl -pi -e 's/^    revision: .*/    revision: 0000000/' "$sample/project.yml"
		rm "$sample/Tests/Render/Layout/Layout.swift"
		target/debug/agent-xcode upgrade --dir "$sample" >"$samples/upgrade.json"
		if ! grep -q '"findings":\[\]' "$samples/upgrade.json" || ! diff -r -x .git "$samples/made" "$sample" >"$samples/upgrade.diff"; then
			echo "gate: agent-xcode upgrade of an app put back at skeleton 2 answered findings or wrote other than new: $(cat "$samples/upgrade.json") $(cat "$samples/upgrade.diff")" >&2
			exit 1
		fi
		rm -rf "$samples/made"
	fi
	if ! grep -q "$pinned" "$sample/project.yml"; then
		echo "gate: the sample's project.yml pins the runtime by no line matching $pinned: say here how the sample takes this tree's runtime" >&2
		exit 1
	fi
	sed -i.pinned -e "s|$pinned|    path: $samples/agent-xcode|" -e '/^    revision: /d' "$sample/project.yml"
	# With compliance (`agent-xcode help compliance`), the page is what the
	# declarations hold: an SDK added to sdk-inventory.yaml is doctor's
	# finding until `agent-xcode telemetry` generates the declarations again,
	# after which the gate's render tests find it on the page.
	case $with in *compliance*)
		printf '  - name: SampleMapsSDK\n    developer: Sample Maps Ltd.\n    version: 3.1.0\n    purpose: Shows where a meal was eaten.\n    collects: [coarse_location]\n    privacy_policy: https://maps.example.com/privacy\n' >>"$sample/sdk-inventory.yaml"
		target/debug/agent-xcode doctor --dir "$sample" >"$samples/declared.json" 2>/dev/null
		if ! grep -q '"rule":"compliance_declarations","file":"Packages/SampleKit/Sources/SampleKit/Compliance/Declared.swift"' "$samples/declared.json"; then
			echo "gate: an SDK added to sdk-inventory.yaml without agent-xcode telemetry is no compliance_declarations finding of doctor: $(cat "$samples/declared.json")" >&2
			exit 1
		fi
		target/debug/agent-xcode telemetry --dir "$sample" >"$samples/telemetry.json"
		if ! grep -q 'name: "SampleMapsSDK"' "$sample/Packages/SampleKit/Sources/SampleKit/Compliance/Declared.swift"; then
			echo "gate: agent-xcode telemetry did not generate the SDK added to sdk-inventory.yaml into the declarations: $(cat "$samples/telemetry.json")" >&2
			exit 1
		fi
		;;
	esac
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
		slimfit_init
		git -C "$sample" add --all
	fi
	# With support, its package's tests send the support backend at
	# SUPPORT_BACKEND feedback through the app's client, and read its
	# operator's reply (swift/SupportSample).
	case $with in *support*)
		cp swift/SupportSample/SupportBackendTests.swift "$sample/Packages/SampleKit/Tests/SampleKitTests/"
		slimfit_init
		git -C "$sample" add --all
		;;
	esac
	# Its gate adds the render tests' pictures to lightbox (`agent-xcode help
	# render`), here a stand-in ahead of any installed one: it records what it
	# was given and the pictures there, and answers as lightbox does: for an
	# app in a repository, that a screen changed and no commit describes it,
	# which must fail its gate at the end, once all else has run.
	standin="$samples/lightbox"
	rm -rf "$standin" && mkdir -p "$standin/bin"
	cat >"$standin/bin/lightbox" <<'STANDIN'
#!/bin/sh
printf '%s\n' "$@" >"$LIGHTBOX_STANDIN/args"
find Tests/Render/out -name '*.png' | sort >"$LIGHTBOX_STANDIN/pictures"
[ -z "$LIGHTBOX_STANDIN_UNDESCRIBED" ] || { echo '{"batch":1,"project":"stand-in","images":[],"undescribed":["counter/one"]}'; exit 0; }
echo '{"batch":1,"project":"stand-in","images":[]}'
STANDIN
	chmod +x "$standin/bin/lightbox"
	# A release, as far as it goes without an account (`agent-xcode release
	# --help`): with no credentials in its environment, a dry run runs the
	# app's gate drawing every language, lightbox's stand-in on the PATH as
	# above, then stamps the version and archives each platform's scheme
	# with signing off, each archive holding its app at that version and its
	# icon. What it stamps and resolves it puts back when it ends.
	release() {
		if ! env -u ASC_KEY_ID -u ASC_ISSUER_ID -u ASC_PRIVATE_KEY_B64 -u APPLE_DEV_TEAM -u APPLE_DEV_P12_B64 -u APPLE_DEV_P12_PASSWORD \
			PATH="$standin/bin:$PATH" LIGHTBOX_STANDIN="$standin" \
			target/debug/agent-xcode release v0.0.1 --dry-run --dir "$sample" >"$samples/release.json"; then
			refused "agent-xcode release --dry-run" "$samples/release.json"
		fi
		if ! grep -q '"ran":\["render-all","generate","archive-' "$samples/release.json"; then
			echo "gate: agent-xcode release --dry-run ran no gate drawing every language before it built: $(cat "$samples/release.json")" >&2
			exit 1
		fi
	}
	if [ -n "$in_repo" ] || [ -n "$gated" ]; then
		passed=yes
		PATH="$standin/bin:$PWD/target/debug:$PATH" LIGHTBOX_STANDIN="$standin" LIGHTBOX_STANDIN_UNDESCRIBED="$in_repo" \
			"$sample/gate.sh" 2>"$samples/gate.err" || passed=
		if [ -z "$in_repo" ] && [ -z "$passed" ]; then
			cat "$samples/gate.err" >&2
			kit_failed
			exit 1
		fi
		# The last line the gate says itself: its EXIT trap may add one after
		# it, a refused release, which it says changes no result.
		if [ -n "$in_repo" ] && { [ -n "$passed" ] || ! sed '${/^gate: simhangar release refused, which does not change this result: /d;}' "$samples/gate.err" | tail -n 1 | grep -q '^Screen-Change: counter/one: <'; }; then
			echo "gate: lightbox named counter/one under undescribed, and the sample's gate passed, or failed on something else: $(cat "$samples/gate.err")" >&2
			exit 1
		fi
	else
		release
	fi
	if [ "$(cat "$standin/args" 2>/dev/null)" != "$(printf 'add\n--submitter\nagent-xcode gate\nTests/Render/out')" ]; then
		echo "gate: the sample's gate did not run \`lightbox add --submitter \"agent-xcode gate\" Tests/Render/out\`: it ran lightbox with: $(cat "$standin/args" 2>/dev/null)" >&2
		exit 1
	fi
	for platform in $(printf '%s' "$1" | tr , ' '); do
		case $platform in ios) out=iOS ;; macos) out=macOS ;; esac
		[ -z "$editions" ] || [ "$out" = iOS ] || out=${out}Global
		if ! grep -qx "Tests/Render/out/$out/counter-[a-z0-9-]*\.png" "$standin/pictures"; then
			echo "gate: lightbox was given no counter picture named as the test named it in Tests/Render/out/$out: $(tr '\n' ' ' <"$standin/pictures")" >&2
			exit 1
		fi
	done
	# Each counter picture is named in lightbox's manifest beside it, as the
	# counter's screen (`agent-xcode help render`, "Shows"): on the Mac, the
	# manifest the export kept names every picture of the run, each in its
	# directory's edition.
	grep '/counter-[a-z0-9-]*\.png$' "$standin/pictures" | while read -r picture; do
		manifest="$sample/$(dirname "$picture")/lightbox.json"
		entry=$(grep -A8 "\"$(basename "$picture")\" : {" "$manifest" 2>/dev/null | sed '/^    },*$/q' || true)
		edition=$(basename "$(dirname "$picture")" | sed -n 's/^macOS\(..*\)$/\1/p' | tr '[:upper:]' '[:lower:]')
		if ! printf '%s' "$entry" | grep -q '"screen" : "counter"' ||
			{ [ -n "$edition" ] && ! printf '%s' "$entry" | grep -q "\"edition\" : \"$edition\""; }; then
			echo "gate: $manifest names no $(basename "$picture") as screen counter${edition:+ in edition $edition}: $(tr -d '\n' <"$manifest" 2>/dev/null)" >&2
			exit 1
		fi
	done
	# With l10n, made in en, zh-Hans and de, the gate run on its own drew
	# English and Simplified Chinese alone, and no row of the longest: every
	# language is the release's, below (`agent-xcode help l10n`).
	case $gated:$with in gated:*l10n*)
		if ! grep -q -- '-zh-Hans\.png$' "$standin/pictures" || grep -q -- '-de\.png$\|-longest-' "$standin/pictures"; then
			echo "gate: the l10n sample's gate drew other languages than en and zh-Hans, or the longest: $(tr '\n' ' ' <"$standin/pictures")" >&2
			exit 1
		fi
		;;
	esac
	# With editions, the gate ran each edition's render tests, each platform's
	# in a result bundle of its own.
	titles=
	if [ -n "$editions" ]; then
		titles="Global Cn"
		for title in $titles; do
			for platform in $(printf '%s' "$1" | tr , ' '); do
				if [ ! -d "$sample/.build/gate/$platform$title.xcresult" ]; then
					echo "gate: the editions sample's gate ran no render tests of the edition $title on $platform: no $sample/.build/gate/$platform$title.xcresult" >&2
					exit 1
				fi
			done
		done
	fi
	# With purchase, each iOS gate ran StoreKitTest on its simulator, with no
	# account: each of the StoreKit tests passed in its result bundle.
	case $with:$1 in *purchase*:*ios*)
		for title in ${titles:-unnamed}; do
			[ "$title" != unnamed ] || title=
			bundle="$sample/.build/gate/ios$title.xcresult"
			tests=$(xcrun xcresulttool get test-results tests --compact --path "$bundle") || true
			for test in aPurchaseTiedToTheUserIsReportedToTheBackend aPurchaseReportedSlowerThanTwentySecondsStillEntitles restoringHandsABackendThatNeverSawThePurchaseWhatTheDeviceHolds aRefundTakesTheEntitlementAway; do
				if ! grep -q "\"name\":\"$test()\",[^}]*\"result\":\"Passed\"" <<<"$tests"; then
					echo "gate: the purchase sample's iOS gate did not pass the StoreKit test $test; $bundle holds: $tests" >&2
					exit 1
				fi
			done
		done
		;;
	esac
	# With telemetry (`agent-xcode help telemetry`), the package's host tests
	# held it to the consent and to the network coming back; an event the
	# tracking plan lacks does not compile; and a plan changed without
	# `agent-xcode telemetry` is doctor's finding until it runs, after which
	# the new event compiles.
	case $with in *telemetry*)
		kit="$sample/Packages/SampleKit"
		kit_passed telemetry beforeTheUserAgreesNothingIsCollectedOrSent whatWasMadeOfflineIsKeptAcrossLaunchesAndSentInOrderOnceTheNetworkIsBack
		printf 'let unplanned = TrackedEvent.notInThePlan()\n' >"$kit/Sources/SampleKit/Unplanned.swift"
		if swift build --package-path "$kit" >"$samples/unplanned.log" 2>&1; then
			echo "gate: the telemetry sample's package built with an event its tracking plan lacks: TrackedEvent must be made only by the functions generated from the plan" >&2
			exit 1
		fi
		if ! grep -q "has no member 'notInThePlan'" "$samples/unplanned.log"; then
			echo "gate: the telemetry sample's package failed with an unplanned event, but not naming it: $(cat "$samples/unplanned.log")" >&2
			exit 1
		fi
		rm "$kit/Sources/SampleKit/Unplanned.swift"
		printf '  photo_logged:\n    description: The user logged a photo.\n' >>"$sample/tracking-plan.yaml"
		target/debug/agent-xcode doctor --dir "$sample" >"$samples/drifted.json" 2>/dev/null
		if ! grep -q '"rule":"telemetry_plan","file":"Packages/SampleKit/Sources/SampleKit/Telemetry/TrackedEvents.swift"' "$samples/drifted.json"; then
			echo "gate: a tracking plan changed without agent-xcode telemetry is no telemetry_plan finding of doctor: $(cat "$samples/drifted.json")" >&2
			exit 1
		fi
		target/debug/agent-xcode telemetry --dir "$sample" >"$samples/telemetry.json"
		target/debug/agent-xcode doctor --dir "$sample" >"$samples/regenerated.json" 2>/dev/null
		if [ "$(cat "$samples/regenerated.json")" != '{"findings":[]}' ]; then
			echo "gate: after agent-xcode telemetry, doctor still finds: $(cat "$samples/telemetry.json") $(cat "$samples/regenerated.json")" >&2
			exit 1
		fi
		printf 'let planned = TrackedEvent.photoLogged()\n' >"$kit/Sources/SampleKit/Planned.swift"
		if ! swift build --package-path "$kit" >"$samples/planned.log" 2>&1; then
			echo "gate: the event agent-xcode telemetry generated from the plan does not compile: $(cat "$samples/planned.log")" >&2
			exit 1
		fi
		rm "$kit/Sources/SampleKit/Planned.swift"
		;;
	esac
	# With compliance, the package's host tests held the page's lists and an
	# exported image's labels, and each edition's render tests drew its page
	# with every SDK the declarations hold, the one added above among them.
	case $with in *compliance*)
		kit_passed compliance anEditionListsTheSDKsItLinksAndSharesWithThoseThatCollect thePageListsWhatTheGeneratedDeclarationsHold anExportedImageCarriesTheBadgeInItsCornerAndTheLabelInItsMetadata
		for title in ${titles:-unnamed}; do
			[ "$title" != unnamed ] || title=
			for platform in $(printf '%s' "$1" | tr , ' '); do
				bundle="$sample/.build/gate/$platform$title.xcresult"
				tests=$(xcrun xcresulttool get test-results tests --compact --path "$bundle") || true
				if ! grep -q '"name":"theCompliancePageListsWhatTheDeclarationsHold(_:)"' <<<"$tests"; then
					echo "gate: the compliance sample's gate drew no compliance page on $platform$title; $bundle holds: $tests" >&2
					exit 1
				fi
			done
		done
		;;
	esac
	# With support, the package's tests reached the served backend: the
	# feedback opened a ticket, the operator's confirmed reply reached the
	# inbox, and the mark read held.
	case $with in *support*)
		kit_passed support feedbackOpensATicketItsConfirmedReplyReachesTheInboxAndAReadHolds
		;;
	esac
	# With push (`agent-xcode help push`), the package's host tests held the
	# token to the consent, to one registration per change, and to sign-out.
	case $with in *push*)
		kit_passed push beforeTheUserAgreesNothingIsAskedOrRegistered aTokenIsRegisteredOnceAndAChangedOneOnceMoreAcrossLaunches signingOutUnregistersTheTokenWhileTheSessionStillHoldsIt
		;;
	esac
	# In a repository, the app wrote nothing outside its directory (what the
	# root keeps, the binary's tests hold): release and inventory read the app's directory
	# as they read a repository of its own, so they are not run again here.
	if [ -n "$repo" ]; then
		outside=$(git -C "$repo" status --porcelain --untracked-files=all | grep -v '^.. apps/' || true)
		if [ -n "$outside" ]; then
			echo "gate: agent-xcode new --in-repo or the app's gate changed the repository outside apps/: $outside" >&2
			exit 1
		fi
		continue
	fi
	# With api, the package's tests called the served backend: its answer
	# read, and a refusal thrown as Refused with the backend's code.
	if [ -n "$openapi" ]; then
		kit_passed api callsTheBackendAndReadsItsAnswer aRefusalIsRefusedWithTheBackendsCode
	fi
	# What its render tests wrote, read back as `agent-xcode inventory`
	# answers it: the counter's screens, each with its identifiers.
	target/debug/agent-xcode inventory --dir "$sample" >"$samples/inventory.json"
	if ! grep -q '"name":"counter-smallest-light".*"identifiers":\["counter\.' "$samples/inventory.json"; then
		echo "gate: agent-xcode inventory lists no counter screen with its identifiers in $sample: $(cat "$samples/inventory.json")" >&2
		exit 1
	fi
	# With appstore, its screenshots (`agent-xcode store shots --help`): its
	# screenshot test run on the 6.9" iPhone and the 13" iPad, each scene of
	# store/screenshots.toml in each language of store/, each PNG a size App
	# Store Connect takes for its display and without alpha, as sips reads it.
	case $with in *appstore*)
		if ! PATH="$PWD/target/debug:$PATH" target/debug/agent-xcode store shots --dir "$sample" >"$samples/shots.json"; then
			refused "agent-xcode store shots" "$samples/shots.json"
		fi
		pngs=$(grep -o '"png":"[^"]*"' "$samples/shots.json" | sed 's/"png":"\(.*\)"/\1/')
		if [ "$(printf '%s\n' "$pngs" | grep -c png)" != 4 ]; then
			echo "gate: agent-xcode store shots answered no 4 screenshots (2 scenes, 2 displays, 1 language): $(cat "$samples/shots.json")" >&2
			exit 1
		fi
		for png in $pngs; do
			size=$(sips -g pixelWidth -g pixelHeight -g hasAlpha "$sample/$png" | awk '/pixelWidth/{w=$2} /pixelHeight/{h=$2} /hasAlpha/{a=$2} END{print w "x" h " " a}')
			case $png:$size in
			*/APP_IPHONE_67/*:1320x2868\ no | */APP_IPHONE_67/*:1290x2796\ no) ;;
			*/APP_IPAD_PRO_3GEN_129/*:2064x2752\ no | */APP_IPAD_PRO_3GEN_129/*:2048x2732\ no) ;;
			*)
				echo "gate: $sample/$png is $size (size, alpha), no size App Store Connect takes for its display without alpha" >&2
				exit 1
				;;
			esac
		done
		;;
	esac
	# An app gated on its own is released here, after the checks above read
	# its gate's run; every other app was released in its gate's place.
	[ -z "$gated" ] || release
	case $with in *l10n*)
		if ! grep -q -- '-de\.png$' "$standin/pictures" || ! grep -q -- '-longest-' "$standin/pictures"; then
			echo "gate: the l10n sample's release drew not every language and the longest: $(tr '\n' ' ' <"$standin/pictures")" >&2
			exit 1
		fi
		;;
	esac
	plists=
	# An app of one edition, unnamed: its targets named for the app alone.
	for title in ${titles:-unnamed}; do
		[ "$title" != unnamed ] || title=
		case $1 in *ios*) plists="$plists Sample$title.xcarchive/Products/Applications/Sample$title.app/Info.plist" ;; esac
		case $1 in *macos*) plists="$plists Sample${title}Mac.xcarchive/Products/Applications/Sample${title}Mac.app/Contents/Info.plist" ;; esac
	done
	for app in $plists; do
		plist="$sample/.build/release/$app"
		if [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist" 2>/dev/null)" != 0.0.1 ]; then
			echo "gate: agent-xcode release --dry-run left no archive at version 0.0.1 at $plist: $(cat "$samples/release.json")" >&2
			exit 1
		fi
		# Its icon, which App Store Connect refuses a build without: named
		# at the top of a macOS app's Info.plist, under the primary icon of
		# CFBundleIcons in an iOS app's.
		case $app in
		*/Contents/Info.plist) icon=:CFBundleIconName ;;
		*) icon=:CFBundleIcons:CFBundlePrimaryIcon:CFBundleIconName ;;
		esac
		if [ "$(/usr/libexec/PlistBuddy -c "Print $icon" "$plist" 2>/dev/null)" != AppIcon ]; then
			echo "gate: the archive's app at $plist names no icon AppIcon at $icon, which App Store Connect refuses: see Apps/Icon in project.yml" >&2
			exit 1
		fi
	done
	# With `auth-cn@cn`, only the cn edition's iOS app links WeChat's SDK:
	# its classes are in that archive's binary alone.
	case $with in *auth-cn@cn*)
		for app in $plists; do
			binary="$sample/.build/release/${app%/Info.plist}"
			binary="${binary%/Contents}"
			case $app in */Contents/Info.plist) binary="$binary/Contents/MacOS" ;; esac
			binary="$binary/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$sample/.build/release/$app")"
			case $app in SampleCn.xcarchive/*) want=yes ;; *) want=no ;; esac
			links=no
			if grep -q WXApi "$binary"; then links=yes; fi
			if [ "$links" != "$want" ]; then
				echo "gate: $binary links WeChat's SDK: $links, but only the cn edition's iOS app may and must (--with auth-cn@cn)" >&2
				exit 1
			fi
		done
		;;
	esac
	if ! grep -q '"exported":\[\],"uploaded":\[\],"findings":\[{"finding":"archived with signing off' "$samples/release.json"; then
		echo "gate: agent-xcode release --dry-run without credentials answered no finding that it archived unsigned: $(cat "$samples/release.json")" >&2
		exit 1
	fi
done
