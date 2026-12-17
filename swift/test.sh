#!/usr/bin/env bash
# The Swift runtime package's tests, as the gate runs them: macOS on this host
# (`swift test`), iOS in a test bundle an app hosts (RenderHost: UIKit answers
# accessibility only in an app) on a simulator leased from simhangar's pool,
# trimmed of the system services no test needs and needing none of them, and
# released when the run ends, which resets it to what a fresh device has
# (`simhangar --help`), as an app's gate does. factorium.toml's [gate] holds
# the host resource ios-simulator while the gate runs.
set -euo pipefail
cd "$(dirname "$0")"

swift test --package-path .. --scratch-path .build/host

# The newest iOS runtime and the first iPhone this Xcode has.
# The pictures and what each test said, for `xcrun xcresulttool`.
results=.build/ios/RenderHost.xcresult
rm -rf "$results"
# A refused release is printed and changes no verdict, as in an app's gate.
udid=
trap '[ -z "$udid" ] || released=$(simhangar release "$udid") || echo "swift/test.sh: simhangar release refused, which does not change this result: $released" >&2' EXIT
# A refused lease answers why on stdout: `|| true` lets it be printed below.
lease=$(simhangar lease --holder $$) || true
udid=$(printf '%s' "$lease" | sed -n 's/.*"udid":"\([^"]*\)".*/\1/p')
if [ -z "$udid" ]; then
	echo "swift/test.sh: simhangar lease leased no simulator: $lease" >&2
	exit 1
fi

xcodebuild test -project RenderHost/RenderHost.xcodeproj -scheme RenderHost \
	-destination "id=$udid" -derivedDataPath .build/ios -resultBundlePath "$results"
