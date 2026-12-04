Handing a change in: the gate and the checks of what changed, the README, and the checklist of evidence for each acceptance criterion.

## Green gate

The repo's `gate.sh` defines "may land". Where you run it, run it whole, as it is. Where the process that runs you runs it on the landing, run the checks of what the change touched: the build of each platform touched, with no warnings; `swift test` of the package when it changed; the tests of each target touched (`xcodebuild test -only-testing:<target>`, as [build-and-test](help:build-and-test) runs it); the formatter and linter the repo configures; and its document check.

Its scripts are committed executable (`100755`). Records the gate asks the change to write (a baseline, a ratchet, a stated reason) are part of the change. When it fails for something outside your scope (a missing Xcode or runtime, a test another change broke), escalate with what you ran and what it printed. Do not work around it.

## The README

It says the Xcode the app needs, the platforms it targets, and how to run the tests, the gate and the app in the simulator (and on the Mac); when any of these changes, the README changes in the same change. What is built is told by the code's doc comments and the decisions, not by a list in the README: a list every change appends to is the line parallel changes conflict on.

## Before you hand in

- [ ] The package imports no SwiftUI, UIKit or AppKit, builds for macOS, and every behaviour the issue adds has a test on it that you saw fail before it passed.
- [ ] A changed stored type has a migration, and a test that opens the version before.
- [ ] Every screen the change adds or changes has render tests across [render](help:render)'s matrix, on each platform it shows on. The gate runs them, and each PNG was opened and described in the hand-in.
- [ ] `agent-xcode doctor` finds nothing, the gate's run of it among the checks above, or each finding kept is a `[[departure]]` its decision record decides ([current-swiftui](help:current-swiftui)).
- [ ] Each UIKit or AppKit view in a SwiftUI app is named in the hand-in with why SwiftUI did not fit ([uikit-appkit](help:uikit-appkit)).
- [ ] No name, icon, text, art or data of another app or of a real person is in the repo. No weights, compiled models or datasets are in git ([prohibitions](help:prohibitions)).
- [ ] The build has no warnings, and neither do the formatter and linter the repo configures (`swift format lint` with its `.swift-format`, SwiftLint with its `.swiftlint.yml`). The checks of the green gate above are green.
- [ ] Each third-party package the change adds has its `[[dependency]]` in `agent-xcode.toml`, with `name`, `why` and `license` ([beliefs](help:beliefs)), and `agent-xcode doctor --dir .` finds nothing the change brought.
- [ ] No `.xcodeproj` is committed where the repo has `project.yml`, and `xcodegen generate` then the build of each platform pass from a clean checkout.
- [ ] Nothing changed outside the paths the issue scopes. Old code you saw that should be modernized is named in the hand-in, not changed.
- [ ] Each acceptance criterion's evidence is a command and what it printed. A measured number states its machine (a device: its name and OS version) and command. A screen the issue asks to see is a simulator screenshot (`xcrun simctl io <device id> screenshot`), or on macOS the render test's PNG.

## Never shipped by you

You do not export, upload, tag or release. A change ready to ship says so and stops. A release goes to TestFlight only through the release process; submitting for review and putting it on the App Store are the owner's.
