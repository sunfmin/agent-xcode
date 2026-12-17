Where tests go, the narrowest test to run, xcodebuild for an unattended worktree, the simulator, and reading failures: use it on every change, and first when something is reported broken.

## Where tests go

- Tests are Swift Testing (`@Test`, `#expect`, `#require`) on the package's public types. A test that reaches a private part, or breaks on a refactor that kept behaviour, tests past the interface: move it to the public seam.
- The only fakes are an in-memory store, a temporary directory, the clock and seed passed in, and a stand-in behind a protocol for an edge one platform alone has (PhotoKit, `BGTaskScheduler`, `NSWorkspace`). The package itself runs as it is, never mocked. Swift Testing runs tests in parallel and in any order, so each test makes its own store and directory and shares no state with another.
- A program the app's tests or tools drive in place of the real one (a backend, a command) is a stand-in: it goes in `tests/standins/` (on a Mac's disk the same directory as `Tests/standins/`), and its contract, a `[[standin]]` in `truefit.toml`, holds it to the real program's answers; one kept elsewhere has its directory declared in `[contract] standins`. The gate's `truefit check` fails on a stand-in without a contract and on a promise of `docs/adr` without the test that keeps it; the real program's runs are `truefit next --all`'s, in factorium's idle work, never the gate's (`truefit check --help`, `truefit next --help`).
- Test data is made by the test: rendered text, generated images, hand-made vectors. A small committed fixture (small enough to review in a diff, openly licensed, its source named in the test) is the exception. A test that needs a model file reads it from the cache directory the repo names, and is skipped with a stated reason (`.enabled(if:)`) when the file is absent. Model tests use `.cpuOnly` compute units, so results do not depend on the machine.
- A stored type has a round-trip test, and a changed one has a test that opens a store written by the version before.
- A screen is tested by rendering it ([render](help:render)). A UI test (XCUITest) is for a flow neither a unit test nor a render test reaches:
  - It launches with launch arguments that open an in-memory store with known data, and sets the colour scheme inside the app (`.preferredColorScheme`, or `overrideUserInterfaceStyle` / `NSApp.appearance` in a native app).
  - It finds elements by accessibility identifier, never by position or translatable text. An identifier set on a container covers its `.overlay`.
  - It holds on every device size: find a tab among `app.buttons`, never through `app.tabBars`.

## Running them

- See a test fail before writing the code that makes it pass. It must fail on its own `#expect`, not on a build error. A bug starts from a test that fails the way it was reported.
- Run the cheapest test that covers the change:
  - package code: `swift test --filter <Suite>/<test>` in the package's directory on the host, with no simulator;
  - iOS app code, a render test or a UI test: `xcodebuild test -scheme <Name> -only-testing:<target>/<suite>/<test>` on the simulator;
  - macOS app code: the same with the macOS scheme and `-destination 'platform=macOS'`, on the host;
  - then run what [hand-in](help:hand-in) checks before you hand in.
- In a worktree, give every xcodebuild run its own `-derivedDataPath`, `-clonedSourcePackagesDirPath` and `-resultBundlePath` inside the worktree, and a simulator destination by `id=`. Worktrees that share DerivedData, the package cache or a simulator overwrite each other's builds and app sandboxes.
- Keep the log short and the failure exact. Pipe xcodebuild through `xcbeautify --quieter` when the repo has it, else `grep -E 'error:|warning:|failed|passed'`, and keep the full log in a file. Read a failure from the result bundle (`xcrun xcresulttool get test-results summary` / `test-details --test-id <id>`), never from the tail of the log.
- A failure that comes and goes: pin the clock, the seed and the order of async work, then run it repeatedly (`swift test --filter …` in a loop, or `-test-iterations 50 -run-tests-until-failure`) until it fails often enough to chase.

## The simulator

- The gate leases its simulator from simhangar's pool, `simhangar lease --holder $$`, runs on it by `-destination id=<udid>`, and releases it in its `trap … EXIT` (`simhangar --help`). A refused release is printed and fails nothing (`|| echo` in the trap): under `set -e` a trap whose last command fails turns a green gate red, and simhangar has already deleted the device it could not reset. A device is booted once for every gate of the host, and its release resets it to what a fresh one has: the apps the lease installed uninstalled, every privacy grant revoked, the keychain emptied. Never the `booted` simulator nor one by name: every run on the host shares those, and their state. A gate that still leases by `agent-xcode simulator lease` gets simhangar's device the same way (`agent-xcode simulator --help`).
- simhangar's simulators run trimmed, without the system services no test needs: a test that needs one (push, photos, contacts, Siri…) fails until its lease names it, `simhangar lease --holder $$ --needs push` (`simhangar help needs`). Name each the app's tests need, and no other: each turns on more services for the run. Of what `agent-xcode new` writes, StoreKitTest needs `storekit`, which the gate of an app with `purchase` names; the render tests need none.
- A lease answers only once its device has finished booting, so `xcodebuild` never launches the app on a device still booting: on a loaded host that fails as `Simulator device failed to launch <bundle id>. No such process`, with no test run. The wait is bounded (`simhangar lease --help`, `--boot-within`); past it the lease fails. Never run `xcodebuild test` on a device you created and booted yourself before its `xcrun simctl bootstatus <udid> -b` has returned.
- A run by hand leases the same way, and releases what it leased. An iPad test leases an iPad, `simhangar lease --device iPad`; an app that runs on the iPad tests on an iPad simulator too. Delete only devices you created: simhangar shuts its own down once they sit idle.
- Simulator builds, and macOS builds for tests, need no signing identity. When one asks for one, the project or the gate is wrong: the fix is `CODE_SIGNING_ALLOWED=NO` (or ad-hoc signing, `CODE_SIGN_IDENTITY=-`, for a macOS test host), never a certificate.
- A missing runtime, a device that will not boot, or a broken Xcode is the host's problem, not yours. Escalate it with what you ran and what it printed. Do not change the gate to get around it.
