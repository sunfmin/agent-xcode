#!/usr/bin/env bash
# The Swift runtime package's tests, as the gate runs them: macOS on this host
# (`swift test`), iOS in a test bundle an app hosts (RenderHost: UIKit answers
# accessibility only in an app) on a simulator leased from agent-xcode's pool
# and released when the run ends, which resets it to what a fresh device has
# (`agent-xcode simulator --help`), as an app's gate does. factorium.toml's
# [gate] holds the host resource ios-simulator while the gate runs.
set -euo pipefail
cd "$(dirname "$0")"

swift test --package-path .. --scratch-path .build/host

# The binary built from this tree, on the caller's toolchain: the newest iOS
# runtime and the first iPhone this Xcode has.
cargo build --quiet -p agent-xcode
agent_xcode=$PWD/../target/debug/agent-xcode
# The pictures and what each test said, for `xcrun xcresulttool`.
results=.build/ios/RenderHost.xcresult
rm -rf "$results"
# A refused release is printed and changes no verdict, as in an app's gate.
udid=
trap '[ -z "$udid" ] || released=$("$agent_xcode" simulator release "$udid") || echo "swift/test.sh: agent-xcode simulator release refused, which does not change this result: $released" >&2' EXIT
# A refused lease answers why on stdout: `|| true` lets it be printed below.
lease=$("$agent_xcode" simulator lease --holder $$) || true
udid=$(printf '%s' "$lease" | sed -n 's/^{"udid":"\([^"]*\)"}$/\1/p')
if [ -z "$udid" ]; then
	echo "swift/test.sh: agent-xcode simulator lease leased no simulator: $lease" >&2
	exit 1
fi

xcodebuild test -project RenderHost/RenderHost.xcodeproj -scheme RenderHost \
	-destination "id=$udid" -derivedDataPath .build/ios -resultBundlePath "$results"
