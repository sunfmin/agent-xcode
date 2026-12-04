The deprecated SwiftUI and Swift Testing APIs agents keep writing (many give no warning), their replacements, and the scan that finds them.

A clean build proves nothing here: many of these APIs are soft-deprecated and Xcode does not warn. Before you hand in, run the scan below over the files you changed, and fix what it prints. It is a grep, so a hit in a comment or in an `#available` fallback may be correct: say why in your hand-in when you keep one.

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

`agent-xcode doctor` runs it over the whole repository as its rule `current_swiftui`, skipping comments. By hand, run it from the repo's root over the directories or files you changed; it prints each hit as `file:line: text`, and its status is 1 when there is one:

```sh
! grep -rnE --include='*.swift' \
  -e '\bNavigationView\b' -e '\.foregroundColor\(' -e '\.cornerRadius\(' -e '\.tabItem *\{' \
  -e '\bObservableObject\b' -e '@Published\b' -e '@StateObject\b' -e '@ObservedObject\b' \
  -e '\bPreviewProvider\b' -e 'Task\.sleep\(nanoseconds:' -e '\bUIScreen\.main' -e '\bNSScreen\.main' \
  -e '\bAnyView\b' -e 'DispatchQueue\.main' -e 'onChange\(of:[^)]*\) *\{ *[A-Za-z_]+ +in' \
  <dir or file>...
```

In an app made with `--ui native`, `DispatchQueue.main` and `UIScreen.main` / `NSScreen.main` are its hits; the SwiftUI rows match nothing there.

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
