#!/usr/bin/env bash
# The Swift runtime package's tests, as the gate runs them: macOS on this host
# (`swift test`), iOS in a test bundle an app hosts (RenderHost: UIKit answers
# accessibility only in an app) on a simulator this run makes and deletes, so
# no run shares a device or its state with another. factorium.toml's [gate]
# holds the host resource ios-simulator while the gate runs.
set -euo pipefail
cd "$(dirname "$0")"

swift test --package-path .. --scratch-path .build/host

# The newest iOS runtime and the first iPhone this Xcode has.
runtime=$(xcrun simctl list runtimes available | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9-]*\)$/\1/p' | tail -1)
device=$(xcrun simctl list devicetypes | sed -n 's/^iPhone.*(\(com\.apple\.CoreSimulator\.SimDeviceType\.[^)]*\))$/\1/p' | head -1)
if [ -z "$runtime" ] || [ -z "$device" ]; then
	echo "swift/test.sh: no iOS simulator runtime or iPhone device type in this Xcode (\`xcrun simctl list\`); install one: \`xcodebuild -downloadPlatform iOS\`" >&2
	exit 1
fi
# The pictures and what each test said, for `xcrun xcresulttool`.
results=.build/ios/RenderHost.xcresult
rm -rf "$results"
udid=$(xcrun simctl create "agent-xcode gate $$" "$device" "$runtime")
trap 'xcrun simctl shutdown "$udid" >/dev/null 2>&1 || true; xcrun simctl delete "$udid" || true' EXIT

xcodebuild test -project RenderHost/RenderHost.xcodeproj -scheme RenderHost \
	-destination "id=$udid" -derivedDataPath .build/ios -resultBundlePath "$results"
