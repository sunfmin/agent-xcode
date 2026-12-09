# {{Name}}

{{Name}} is an app for {{platforms_words}}. Say here, in a sentence or two, what it does and for whom.

## Build and run

It needs Xcode 27 or newer and [XcodeGen](https://github.com/yonaskolb/XcodeGen), and the gate needs agent-xcode and truefit, from Homebrew's `sunfmin/tap`. It runs on {{platforms_versions}}.
{{^in_repo}}
The gate needs slimfit and docfit too, from the same tap.
{{/in_repo}}

The project is generated from `project.yml` and never committed: run `xcodegen generate`, then open `{{Name}}.xcodeproj` and run
{{*editions}}
{{#ios}}
- the `{{Name}}{{Edition}}` scheme on an iPhone or iPad simulator;
{{/ios}}
{{#macos}}
- the `{{Name}}{{Edition}}Mac` scheme on this Mac;
{{/macos}}
{{/*editions}}

## Test

- The package's tests, on this Mac: `swift test --package-path Packages/{{Name}}Kit`.
- The render tests: each screen drawn across `agent-xcode help render`'s matrix, as `./gate.sh` runs them with `xcodebuild test -only-testing:<the platform's render target>`; their pictures are in `Tests/Render/out/` on the simulator, and in the result bundle under `.build/gate/` on the Mac. When `lightbox` is on the PATH the gate adds them all to it, the Mac's exported into `Tests/Render/out/macOS`: look at them, every version of each, on lightbox's pages. A changed screen needs a `Screen-Change` trailer in its commit, or the gate fails (`agent-xcode help render`).
{{^in_repo}}
- `./gate.sh` is the definition of "may land": the same for a person and for factorium.
- A version reaches TestFlight only through factorium's cut, `factorium.toml`'s `[cut]`, which runs `agent-xcode release`; review and the App Store are a person's to click in App Store Connect.
{{/in_repo}}
{{#in_repo}}
- `./gate.sh` is this app's part of "may land": the repository's root gate runs it, and the documents' and the tests' baselines once for the whole repository.
{{/in_repo}}

How an app is built here is `agent-xcode --help`, and the words this app uses are its [GLOSSARY](GLOSSARY.md).
