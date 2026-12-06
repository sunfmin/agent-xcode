# The App Store listing through App Store Connect's API

The owner decided it (2026-12-04, for iMealAgent's production release): store automation goes into agent-xcode and calls App Store Connect's API directly, without fastlane. The listing, the screenshots, TestFlight and the review state may be automated; the age rating, the final privacy labels, China's compliance filings, the submission for review and the release need the owner. The screenshots come from XCUITest, by scene × language × size. The key is the optokens profile `apple-dev-signing`, never in a repository.

- **The listing's home**: the app's `store/`, a directory per edition (one App Store Connect app record) holding a `<locale>.toml` per language. `agent-xcode store push` makes App Store Connect hold what differs, a field the files leave out stays App Store Connect's, and `--dry-run` only answers the differences.
- **The screenshots**: the app's own UI test, run by `store shots` on the newest simulator of each display App Store Connect files them under (the 6.9" iPhone, the 13" iPad), each scene in each language; agent-xcode removes the alpha and checks the size. `push` replaces a set only when its files' MD5s, in order, differ from what App Store Connect holds.
- **App Review's details**: `store/<edition>/review.toml` holds the contact, the notes and the review account, the account as the names of two environment variables, never their values: it lives in optokens, `push` reads it from the environment and refuses `no_credentials` naming a variable unset, and no answer shows the password.
- **Readiness is read, never pushed**: `store status` answers whether App Store Connect holds each material App Review needs (each listing field, the screenshots of each display, the review details, the age rating), each one lacking a finding whose fix names a person's step as such.
- **Submit and publish are the owner's**: `store submit` and `store publish` refuse without `--owner`, and refuse under a factorium worker (`FACTORIUM_WORKER` set) even with it, so no agent submits or releases.
- **Not automated**: the age rating, the privacy labels, the compliance filings and the app record itself stay a person's, in App Store Connect.

## Considered Options

- **fastlane (deliver, snapshot)**: a Ruby toolchain beside the Rust one, and a second home for what an app's listing is.
- **A version created when none is editable**: `push` instead answers a finding, since a new App Store version is the owner's choice of what ships next.

## Consequences

The tests drive `store` through a stand-in of `curl` answering as App Store Connect does (`crates/agent-xcode/tests/fake/curl`), its contract in `truefit.toml`; its real run needs the key and an app record shaped as its cases. The Mac's screenshots are not taken: macOS UI tests need Automation Mode, which this host enables only with a person's authentication, so a Mac app puts its own under `.build/store/shots/<locale>/APP_DESKTOP/`.
