The deprecated SwiftUI and Swift Testing APIs agents keep writing (many give no warning), their replacements, and the scan that finds them.

A clean build proves nothing here: many of these APIs are soft-deprecated and Xcode does not warn. `agent-xcode doctor` finds them, and the gate of an app `agent-xcode new` made runs it.

## Replace on sight (in code you are writing)

| Not this | This |
|---|---|
| `NavigationView` | `NavigationStack` + `navigationDestination(for:)`, or `NavigationSplitView` |
| `.foregroundColor(` | `.foregroundStyle(` |
| `.cornerRadius(` | `.clipShape(.rect(cornerRadius:))` |
| `.tabItem {` | `Tab("…", systemImage:) { }` in `TabView` |
| `onChange(of: x) { new in` (one parameter) | `onChange(of: x) { old, new in }` or `{ }` |
| `ObservableObject`, `@Published`, `@StateObject`, `@ObservedObject` | `@Observable` with `@State` / `@Bindable` / `@Environment` |
| `PreviewProvider` | `#Preview` |
| `Task.sleep(nanoseconds:)` | `Task.sleep(for: .seconds(…))` |
| `String(format:` for display | `Text(value, format: .number…)` / `FormatStyle` |
| `UIScreen.main.bounds`, `NSScreen.main` for layout | `containerRelativeFrame`, `onGeometryChange` |
| `GeometryReader` as a first resort | `containerRelativeFrame`, `visualEffect`, `onGeometryChange` |
| `AnyView` | `@ViewBuilder`, `some View`, an enum switch |
| `.onTapGesture` for an action | `Button` (VoiceOver, the keyboard and the Mac's pointer get it for free) |
| `DispatchQueue.main.async` | `@MainActor`, `await MainActor.run` ([concurrency](help:concurrency)) |

## The scan

`agent-xcode doctor` scans the whole repository for them as its rule `current_swiftui`, skipping comments, and the gate of an app `agent-xcode new` made fails on each finding. A hit that is correct (an `#available` fallback) is declared in `agent-xcode.toml` as a `[[departure]]` with its decision record (`agent-xcode doctor --help`). In an app made with `--ui native`, `UIScreen.main` / `NSScreen.main` are its hits; the SwiftUI rows match nothing there. `DispatchQueue.main` is found by the rule `gcd` ([concurrency](help:concurrency)), and the breaks of the two lists below a line shows by `swiftui_state` and `swift_testing`.

## SwiftUI rules

- `@State` is `private` and set in one place.
- In `ForEach`, identity is stable: never `.indices`, `\.offset`, or ids made inside `body`.
- `@Entry` defaults are stable values: never `Model()`, `Date()` or `UUID()`. Don't put closures in the environment.
- `body` computes nothing heavy: no sorting, filtering, formatting of large collections, or image decoding. Do that work in the model.
- On macOS, a scene is a `WindowGroup`, `Window` or `Settings`, commands are `.commands { }`, and a window's default size is `.defaultSize`; on the iPad, a `NavigationSplitView` gives the columns Split View expects.

## Swift Testing rules

- Tests are Swift Testing, not XCTest, but for an XCUITest journey.
- `@Test` functions are not named `test…`. Use `@Suite` only when it carries traits or shared setup. Setup goes in `init`, not `setUp()`.
- Write `#expect(x == false)`, not `#expect(!x)`, so the failure shows the value.
- Use `#require` to unwrap and stop the test. Use `#expect` for the checks.
- `@Test(arguments: a, b)` makes a Cartesian product. Use `zip(a, b)` when cases pair up.
