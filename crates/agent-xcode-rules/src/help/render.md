Render tests: draw the app's real screens in a test, hold them to what they say, their layout and the pixels words cannot describe, across sizes, appearances and text sizes; look at the pictures; run them in the gate.

A **render test** draws a real screen of the app, the way the app draws it, inside an app-hosted test bundle. It writes the picture as a PNG for a person or agent to look at, and asserts on:

- **what the screen says:** its accessibility tree, which is also what VoiceOver reads;
- **its layout:** the frames of those elements;
- **pixels:** only where words cannot say it, such as which end of a bar is white, or whether a board fills the width.

It keeps no reference image: one breaks on every simulator or Xcode update and differs by architecture; the assertions above do not. Every screen a change adds or changes gets them, SwiftUI or native.

## The harness

The harness is agent-xcode's Swift runtime: the library `AgentXcodeRenderTesting` of the Swift package `AgentXcodeRuntime`. An app depends on it in `project.yml`, pinned to a commit, as `agent-xcode new` writes it, rather than keep a copy. Its API is the next section, whole, as of this agent-xcode's commit: a render test needs nothing else, and an app whose pin is older moves it first, with `agent-xcode upgrade` ([shape](help:shape)).

- The render tests are a unit-test target hosted by the app (on iOS, UIKit's own views answer accessibility only in a test bundle an app hosts), using `@testable import` of the app, plus the package's test fakes for the edges (scripted engine, in-memory store, fixed clock).
- `render` puts the subject in a window of the stated size: on iOS a new `UIWindow` on the app's scene (its safe area: Safe areas, below) holding a `UIHostingController` or the view controller, made key and visible; on macOS a borderless `NSWindow` holding an `NSHostingController` or the `NSViewController`, never ordered front. It turns animations off, waits until the screen has settled (Settling, below), lets the test interact, settles again, draws the window, writes `<name>.png` and `<name>.json` and hides or closes the window.
- SwiftUI builds no accessibility tree unless something is listening. The harness switches it on through a private symbol (`_AXSSetAutomationEnabled` through `dlsym` on iOS, `AXEnhancedUserInterface` on macOS), which can vanish in any OS release. When the switch is not found it fails the test, never returning an empty word list that silently passes `#expect(!rendered.says(…))`.
- Give each element a script or a test finds an `accessibilityIdentifier` (`.accessibilityIdentifier("counter.add")` in SwiftUI, the property on a native view), named `<screen>.<element>`: a script finds elements by it, so it outlives a change of words or language.
- Interact through accessibility (`Screen.activate`, `type`, `perform`, `increment`, `decrement`), never by setting state behind the view's back.
- Suites are `@MainActor` and `.serialized`: one key window at a time.

## The harness's API

Everything below is `@MainActor` where it touches a window, and reports a failure as a Swift Testing issue at the line of the test that called it (`Issue.record`), then goes on: it throws nothing, so a test reads on to its other expectations. Each failure's message is quoted.

### render

```swift
@MainActor
func render(
    _ name: String,
    size: CGSize,
    style: Appearance = .light,
    text: DynamicTypeSize? = nil,
    language: String? = nil,
    into directory: URL,
    shows: Shows? = nil,
    settle: Settle = Settle(),
    interact: ((Screen) async -> Void)? = nil,
    sourceLocation: SourceLocation = #_sourceLocation,
    of subject: () -> some View
) async -> Rendered

@MainActor
func render(
    _ name: String,
    size: CGSize,
    style: Appearance = .light,
    into directory: URL,
    shows: Shows? = nil,
    settle: Settle = Settle(),
    interact: ((Screen) async -> Void)? = nil,
    sourceLocation: SourceLocation = #_sourceLocation,
    of controller: () -> PlatformViewController
) async -> Rendered
```

Draws one screen: a SwiftUI view (the first) or a native view controller (the second), in a window of `size` points in light or dark (`style`). It waits for the screen to settle as `settle` says, then, when `interact` is given, hands it the `Screen` and waits again with `Settle()`, and only then draws. It writes `<directory>/<name>.png`, and beside it `<name>.json` (the name, the test's file and each element's identifier and label, which `agent-xcode inventory` reads), creating `directory`; both are also recorded as attachments of the test, which is how they leave a simulator or the app's sandbox (Off the simulator, below). It answers what was on screen at the picture.

- `name` is the picture's file name, without `.png`, unique per test row: `"counter-\(row.name)"`.
- `text` and `language`, given to a SwiftUI subject, are set on it (its environment's `dynamicTypeSize` and `locale`) and named in the manifest: `text: row.text, language: row.language`. A native controller sets its own (`traitOverrides.preferredContentSizeCategory` on a `UIViewController`) and names them in `shows.variants`; any other environment is the subject's to set.
- `shows` names what the picture shows, for lightbox's manifest (Shows, below); without it the picture is rendered and the manifest does not name it.
- A SwiftUI subject is rendered with animations disabled in its transaction; a native one with `UIView` animations (iOS) or the `NSAnimationContext`'s (macOS) off for the render.
- `sourceLocation` is left to its default: a failure then points at the test's line.

Fails the test with:

- `<symbol> is not in <library>: nothing builds the accessibility tree, so no screen can say anything` (iOS), or `AXEnhancedUserInterface did not take: SwiftUI builds no accessibility tree, so no screen can say anything` (macOS): the OS took the switch away.
- `<name> said nothing: no accessibility element on screen, so nothing about it can be checked`: the screen is blank, or none of it is accessible.
- `<name>.png could not be written to <path>: <error>` (or `.json`).
- the failures of `Screen.settle`, below.

```swift
let rendered = await render("list-empty", size: CGSize(width: 375, height: 667), style: .dark, into: pictures) {
    ListScreen(model: ListModel(items: [])).dynamicTypeSize(.accessibility3)
}
#expect(rendered.says("No items yet"))
```

### Shows

```swift
struct Shows: Sendable, Equatable {
    var screen: String
    var state: String
    var variants: [String: String]
    init(screen: String, state: String, variants: [String: String] = [:])
}
```

What a picture shows, so lightbox's batch page groups the pictures by screen, then state, and folds each state's variants into one tile. Given it, `render` puts the picture in lightbox's manifest, `<directory>/lightbox.json`, in the shape and the place `lightbox add --help` gives, and keeps the manifest's other pictures; given none, it takes the picture out of it, so an app moves its tests over one at a time and a renamed test leaves nothing stale.

- `screen`: the screen, the `<screen>` of its `<screen>.<element>` accessibility identifiers: `"signin"`.
- `state`: that screen's state: `"empty"`, `"failed-move-out"`.
- `variants`: the dimensions only the test knows, such as `["edition": "global"]`, and a native controller's text size and language. The harness names the others: `size` (`"375x667"`, points), `appearance` (`"light"`, `"dark"`), and, when `render` was given them, `text` (`"l"` the default, `"ax3"` for `.accessibility3`; `xs`, `s`, `m`, `xl`, `xxl`, `xxxl`, `ax1`…`ax5`) and `language`.

Fails the test, leaving the picture out of the manifest, with `<name>.png is left out of lightbox's manifest: <why>`: a screen, a state or a variant empty, which lightbox refuses; a variant the harness names (`its variant 「size」 is the harness's to name`); a screen none of whose identifiers it names while others are scoped (`it shows screen 「x」, but none of its identifiers is x.<element>: …`); and a `lightbox.json` there that is not lightbox's manifest.

Off the simulator the manifest is also recorded as an attachment, `lightbox.json`, the whole of it each time it changes.

```swift
let rendered = await render(
    "signin-\(row.name)", size: row.size, style: row.style, text: row.text, language: row.language,
    into: pictures, shows: Shows(screen: "signin", state: "empty", variants: ["edition": "global"])
) { SignInScreen(model: SignInModel()) }
```

### PlatformViewController

```swift
typealias PlatformViewController = UIViewController   // iOS
typealias PlatformViewController = NSViewController   // macOS
```

What a native screen is on the platform the test is built for: the type the second `render` takes.

### Appearance

```swift
enum Appearance: Sendable {
    case light, dark
}
```

The window's appearance: `overrideUserInterfaceStyle` on the window and the controller on iOS, the window's `appearance` (`aqua` or `darkAqua`) on macOS.

### Rendered

```swift
struct Rendered: Sendable {
    let png: URL
    let elements: [Element]
    let identified: [Identified]
    var identifiers: [String]
    var words: [String]
    func says(_ text: String) -> Bool
    func frames(of text: String) -> [CGRect]
}
```

What `render` answers: the screen as VoiceOver reads it when the picture was drawn, walked through views and accessibility elements together. An element VoiceOver reads whole (a button) is one element, not the label and image inside it. A view VoiceOver skips is skipped: a hidden one (a `List` keeps a deleted row's cell, hidden, for reuse) and one whose elements are hidden.

- `png`: where the picture was written, `<directory>/<name>.png`.
- `elements`: each thing the screen says, an element's label and its value each one, with its frame.
- `identified`: each element with an accessibility identifier or a label, in the order walked, as written to `<name>.json`.
- `identifiers`: every accessibility identifier on screen, in that order. `#expect(Set(rendered.identifiers) == ["list.add", "list.empty"])`.
- `words`: the text of each of `elements`.
- `says(_:)`: whether any word contains `text` (a substring match: `says("Count")` holds of "Count: 1"). `#expect(rendered.says("Count: 1"))`, `#expect(!rendered.says("Error"))`.
- `frames(of:)`: the frame of each element whose word contains `text`; empty when none does. `#expect(rendered.frames(of: "Save").allSatisfy { $0.height >= 44 })`.

### Element

```swift
struct Element: Equatable, Sendable {
    let text: String
    let frame: CGRect
}
```

One thing the screen says: `text`, a label or a value, and `frame`, where it was drawn, in the window's points from its top left on every platform.

### Identified

```swift
struct Identified: Codable, Equatable, Sendable {
    let identifier: String?
    let label: String?
}
```

One accessibility element as the screen's inventory lists it: `identifier`, the `accessibilityIdentifier` a script finds it by, and `label`, what VoiceOver reads. An empty one is nil; an element with neither is not listed. On macOS a static `Text`'s words are its accessibility value, not its label, so it is listed with its identifier and no label (on iOS its words are its label): hold an element's words with `says` and `frames(of:)`, its presence with `identifiers`. A test makes none (its initializer is the package's): it reads them, `#expect(rendered.identified.contains { $0.identifier == "list.add" && $0.label == "Add item" })`.

### Settle

```swift
struct Settle: Sendable {
    var limit: Duration
    var until: @MainActor @Sendable ([String]) -> Bool
    init(limit: Duration = .seconds(5), until: @escaping @MainActor @Sendable ([String]) -> Bool = { _ in true })
}
```

When a screen counts as settled: its words, and where each is drawn, stay the same for 100 ms (read every 25 ms), and `until` holds of them, within `limit`. `Settle()` waits only for the words to stop changing and moving; give `until` the condition the test is waiting for, so it never counts sleeps: `Settle { $0.contains("Count: 1") }`, `Settle(limit: .seconds(10)) { !$0.contains("Loading…") }`. The default limit of 5 s is what SwiftUI's tree takes to follow a change (about 2 s) on a simulator's first run; raise it only for a wait the test's own fake makes longer.

### Screen

```swift
@MainActor
final class Screen {
    var words: [String]
    func activate(_ label: String) -> Bool
    func type(_ text: String, into element: String) -> Bool
    func perform(_ action: String, on element: String) -> Bool
    func increment(_ element: String) -> Bool
    func decrement(_ element: String) -> Bool
    func settle(_ settle: Settle = Settle()) async
}
```

The screen while it is being rendered, handed to `render`'s `interact`: what a finger, or VoiceOver, can do to it.

- `words`: the words on screen now.
- `activate(_:)` (`@discardableResult`): activates the element whose label is exactly `label` (no substring match, unlike `says`) through its accessibility action, the way VoiceOver does: `accessibilityActivate()` on iOS (a control that declines gets its `touchUpInside` actions, as VoiceOver's tap sends), `accessibilityPerformPress()` on macOS. Answers whether one took it. Fails the test with `nothing labelled 「<label>」 could be activated; the screen says: <word> | <word> | …`.
- `type(_:into:)` (`@discardableResult`): types `text` into the text input (a `TextField`, a `UITextField`, an `NSTextField`) named `element`, as a keyboard does: the field becomes first responder and the text is inserted at its end (`insertText`), so its binding hears it from the field. Answers whether one took it. Fails the test with `nothing labelled or identified 「<element>」 takes text; the screen has: 「<label>」 #<identifier> | …; it says: <word> | …`.
- `perform(_:on:)` (`@discardableResult`): performs the custom accessibility action named `action` of the element named `element`, as VoiceOver's actions rotor does: an action of `accessibilityCustomActions`, which `.accessibilityAction(named:)` and a row's swipe actions make (a row's 「Delete」, 「Edit」). Answers whether one had it. Fails the test with `no custom action 「<action>」 on 「<element>」 could be performed; 「<element>」 has the actions: <action> | … (or nothing is labelled or identified 「<element>」); the screen has: …; it says: …`.
- `increment(_:)`, `decrement(_:)` (`@discardableResult`): adjust the adjustable element named `element` (a `Stepper`, a `Slider`) one step up or down, as VoiceOver's swipe up and down do: a stepper takes its own step (its value by its increment within its bounds, then its action), as its arrow does, on both platforms (iOS reads a `UIStepper` as two buttons, not one adjustable element); any other takes `accessibilityIncrement()` on iOS, `accessibilityPerformIncrement()` on macOS. Answers whether one took it. Fails the test with `nothing labelled or identified 「<element>」 could be incremented; the screen has: …; it says: …` (`decremented`).
- `element`, for these three, is matched exactly against an element's accessibility identifier, label, or words (on macOS a static text's words are its value, and a control's identifier is on its cell): give the control an `accessibilityIdentifier` and name it by that, as a script does.
- `settle(_:)`: waits until the screen has settled again, as `Settle` says. Call it after each `activate` with the condition the action brings about. Fails the test with `the screen did not settle in <limit>; it last said: <word> | <word> | …`, then `; still moving: <word> | …` when words stay and their places do not, and returns.

```swift
let rendered = await render("counter-tapped", size: size, into: pictures, interact: { screen in
    screen.activate("Add one")
    await screen.settle(Settle { $0.contains("Count: 1") })
}) { CounterScreen() }
```

```swift
let rendered = await render("list-added", size: size, into: pictures, interact: { screen in
    screen.type("Buy milk", into: "list.title")
    screen.activate("Add")
    await screen.settle(Settle { $0.contains("Buy milk") })
    screen.perform("Delete", on: "Buy milk")
    await screen.settle(Settle { !$0.contains("Buy milk") })
    screen.increment("list.priority")
    await screen.settle(Settle { $0.contains("Priority: 2") })
}) { ListScreen(model: ListModel()) }
```

### The app's own helpers

`agent-xcode new` writes these into the render test target, `Tests/Render/Layout/`, beside the tests; they are the app's code, kept as the skeleton writes them, and `agent-xcode upgrade` rewrites them when the skeleton changes.

```swift
func expectLaidOut(
    _ rendered: Rendered,
    in size: CGSize,
    controls: [String],
    minimumControl: CGFloat?,
    scrolls: Bool = false,
    sourceLocation: SourceLocation = #_sourceLocation
)
```

`Layout.swift`: what What to assert, below, holds of every screen's layout, from the frames of what it says. Every element is inside the `size` window (to within a point), no two elements overlap by a point or more both ways, and each word in `controls` is on screen and, when `minimumControl` is given, at least that many points both ways: 44 on iOS, nil on macOS, whose controls keep the system's sizes. A screen whose content scrolls vertically (`scrolls: true`), such as one of long text at an accessibility size, may hold elements above or below the window, never beside it; hide its scroll indicators (`.scrollIndicators(.hidden)`), whose bar and percentage are elements that overlap the content. Each failure is its own expectation: `「<text>」 at <frame> is outside the window <window>`, `「<one>」 <frame> overlaps 「<other>」 <frame>`, `no 「<control>」 on screen`, `「<control>」 is <size>, under <n>×<n> pt`.

```swift
expectLaidOut(rendered, in: row.size, controls: [add, remove], minimumControl: 44)
```

`Languages.swift`, written by `--with l10n` and `add l10n` ([l10n](help:l10n)): the languages of the matrix, read from the catalog as the app ships it.

```swift
let development
let shipped
let asked
let languages: [String]
let longest
let longestDrawn
func length(of language: String) -> Int
func word(_ key: LocalizedStringResource, in language: String) -> String
```

- `let development`: the language the app is developed in (`Bundle.main.developmentLocalization`, else `"en"`); a row that names no language is drawn in it.
- `let shipped`: each language the app ships, sorted, without `Base`.
- `let asked`: the run's `RENDER_LANGUAGES` (`all`, a comma list, or empty), which the gate passes to the tests as `TEST_RUNNER_RENDER_LANGUAGES`.
- `let languages`: the languages the matrix draws, one row each: by default those of `en` and `zh-Hans` the app ships; with `all`, every one it ships; with a comma list (`RENDER_LANGUAGES=ja,ko`), those of it the app ships. The development language when that leaves none, so an app shipping only `ja` draws `ja`.
- `let longest`: the language the app ships whose words, every key's together, are longest, the likeliest to break a layout.
- `let longestDrawn`: `[longest]` when the run draws every language (`RENDER_LANGUAGES=all`), empty otherwise: the row at the accessibility text size, `longestDrawn.map { Case(…, language: $0) }`.
- `length(of:)`: how many characters the catalog's words in `language` hold, every key's together; 0 for a language it lacks.
- `word(_:in:)`: the catalog's words for `key` in `language`, as a screen drawn in it shows them: what a test expects and activates, never a literal. `screen.activate(word(.addOne, in: row.language))`.

### A new screen's test

A screen `ListScreen` with its model, in an iOS app `Todo` made with SwiftUI. `Case` (the matrix's rows) and `pictures` (where the PNGs go) are file-level declarations of the counter's render test that `agent-xcode new` wrote, `Tests/Render/iOS/CounterScreenRenderTests.swift` (`Tests/Render/macOS/` on the Mac): the test target shares them, so keep them when that test goes, moving them to a file of their own. `@testable import` names the app target's module as `project.yml` names it: `<Name>` on iOS, `<Name>Mac` on macOS. On the Mac, `Case` has no `text` (the rows differ in size and appearance) and controls keep the system's sizes, so drop `text: row.text` and pass `minimumControl: nil`. A state before an interaction and the state after are two `render` calls in one test, each with its own name: the first without `interact`.

```swift
import AgentXcodeRenderTesting
import SwiftUI
import Testing

@testable import Todo

@MainActor
@Suite(.serialized)
struct ListScreenRenderTests {
    @Test(arguments: Case.all)
    func anEmptyListSaysSoThenListsAnAddedItem(_ row: Case) async {
        let empty = await render(
            "list-empty-\(row.name)", size: row.size, style: row.style, text: row.text, into: pictures,
            shows: Shows(screen: "list", state: "empty"),
            of: { ListScreen(model: ListModel()) })
        #expect(empty.says("No items yet"))

        let rendered = await render(
            "list-added-\(row.name)", size: row.size, style: row.style, text: row.text, into: pictures,
            shows: Shows(screen: "list", state: "added"),
            interact: { screen in
                screen.activate("Add item")
                await screen.settle(Settle { $0.contains("Item 1") })
            },
            of: { ListScreen(model: ListModel()) })

        #expect(rendered.says("Item 1"))
        #expect(!rendered.says("No items yet"))
        #expect(Set(rendered.identifiers).isSuperset(of: ["list.add", "list.item"]))
        expectLaidOut(rendered, in: row.size, controls: ["Add item"], minimumControl: 44)
    }
}
```

## Safe areas

On iOS the window sits at the top left of the simulator's screen and has that device's safe area where it meets the screen's edges, not the safe area of the phone its `size` stands for. On an iPhone of 402×874 pt with a home indicator, every size has the top inset, 62 pt, and only one that reaches the screen's bottom has the bottom inset, 34 pt: 402×874 and 440×956 have it, 375×667 has 0.

- What sits at the bottom (a tab bar, a button over the home indicator) is drawn with the indicator's inset only in the matrix's largest row. To draw it in a smaller one, add the inset to the subject: `.safeAreaPadding(.bottom, 34)` on a SwiftUI view, `additionalSafeAreaInsets.bottom = 34` on a view controller.
- `expectLaidOut` holds words to the window, not to the safe area, and a background has no words: hold where a bar's background starts by a pixel (What to assert, below), in a row that has the inset.

## Settling

Wait for a condition, never a count of sleeps. For example: the model's state says the async answer has arrived, the expected word is present, or the words stay the same, and in the same place. Bound the wait and fail with what was last seen. `render` turns animations off itself, and `Settle` is how a test says what it waits for.

## The matrix

Each screen the change touches gets one render test per row it can differ in, written as `@Test(arguments:)`:

- appearance: light and dark (`overrideUserInterfaceStyle` on window and controller; `appearance` on the `NSWindow`);
- text size: the default and one accessibility size (`.dynamicTypeSize(.accessibility3)` on a SwiftUI subject, the trait collection's `preferredContentSizeCategory` on a native one); on macOS, the default and the largest text size the app offers;
- width: on iPhone, the smallest the deployment target supports (375×667 pt) and the largest (440×956 pt); on iPad, full screen in both orientations and the Split View and Slide Over widths the app supports (down to 320 pt wide); on macOS, the window's minimum content size and a large one;
- language: English and Simplified Chinese, those of them the app ships (its development language when it ships neither); every one it ships, plus the longest at the hardest row, with `RENDER_LANGUAGES=all ./gate.sh`, which `agent-xcode release` runs before it builds ([l10n](help:l10n));
- state: empty, loading, error, long content, as the screen has them.

Do not multiply every row by every other. Cover each row once, and add combinations only where a bug was found.

## What to assert

- **Words:** the screen says what the acceptance criteria say it shows, and not what it must hide.
- **Layout, from word frames:**
  - every labelled element is inside the window and its safe area;
  - no two labelled elements' frames overlap;
  - every control is at least 44×44 pt on iOS and iPadOS (on macOS, the system control sizes hold);
  - at the accessibility text size, nothing is pushed out of the window or overlapped.
- **Pixels,** read from the PNG at stated points: only for a fact that words and frames cannot carry.

## Looking at the pictures

After the run, open each PNG of the screens your change touched. In the hand-in, write one plain line per picture saying what it shows. A picture that contradicts its assertions (blank, clipped, the wrong screen) is a failure to fix, even when the test passed. A model's opinion of a picture is never the gate.

The gate keeps them in lightbox when `lightbox` is on its PATH: after the render tests it runs `lightbox add --submitter "agent-xcode gate" Tests/Render/out`, the simulator's pictures there and the Mac's exported from each result bundle into `Tests/Render/out/macOS<edition>` (Off the simulator, below). Each picture is known by the repo's origin and its path, so every worktree shares one history, and a run that draws the same bytes adds no version (`unchanged`); one a test named with `shows` is grouped by its screen and state, its variants folded, by the manifest `render` wrote beside it (Shows, above). Look at them, every version and the change between two, on lightbox's browse pages, where a person reviews them; `lightbox feedback` prints what they said (`lightbox --help`). Without lightbox, or when it refuses, the gate prints one line saying so and goes on: the pictures are then only in `Tests/Render/out` and the result bundles under `.build/gate/`. That `lightbox add` is the gate's one lightbox command: it never runs `lightbox review`, which waits on a person, and of `add`'s answer, kept in `.build/gate/lightbox.json`, it reads only `undescribed` and `misplaced` (Saying what changed, below).

### The app's flows

Declare the app's flows as `lightbox help flows` says. A new app's `[idle]` runs `lightbox next --all`, which answers what is missing of its pictures and flows as nightly tasks (`lightbox next --help`).

### Saying what changed

A screen your change altered needs a text a person reads over its picture: a trailer in the commit's last paragraph, `Screen-Change: <screen>/<state>: <what a person sees differ, and why>` (`lightbox add --help` says how it is written). The gate fails, as its last step, when a screen changed visibly and no commit describes it (each `<screen>/<state>` `lightbox add` names under `undescribed`), printing the trailer each state needs to stderr, one `Screen-Change: <screen>/<state>: <what a person sees differ, and why>` line each; the pictures are in lightbox by then. A `Screen-Change:` line a commit already holds but git does not read, one outside the message's last paragraph (a blank line before `Co-Authored-By`), is printed after them, with its commit, from what `add` names under `misplaced`: move it into the last paragraph, with no blank line before the other trailers, in a commit of its own. Commit the trailers, with `git commit --allow-empty` when the change is committed already, and run the gate again. Nothing is asked of a new picture, or when lightbox is not there, refuses, or is too old to name such states.

A screen named that you did not mean to change is a side effect to undo, or a picture that is not the same on every run: run the gate twice on one commit, and what the second run names is the latter. Make it still; do not describe it.

### The same picture every run

What makes a picture differ with no change to the screen, and what stills it:

- **A clock** (a countdown, today's date, 「2 minutes ago」): the view or its model takes its time as a value, `now: @escaping @Sendable () -> Date = { Date() }`, and the test gives one that stands still. A `TimelineView` still ticks: read that clock in it, not its `context.date`.
- **A scroll still under way**: typing into a field of a form longer than its window scrolls to the field, which UIKit animates though animations are off. `render` waits until nothing on screen moves (Settle, above); a runtime from before skeleton 32 waited only for the words, and drew such a form a few points off on each run. `agent-xcode upgrade` moves the runtime.
- **An endless animation** (a spinner, a shimmer): the test draws the state before or after it, or the view takes a still form for tests.
- **What the run makes up** (a random value, a UUID, an unordered `Set` or `Dictionary` drawn in its order) or fetches (a remote image): the test gives fixed values, and the view sorts.

## Off the simulator

On the Mac and on a device the test bundle runs in the app's sandbox, so it cannot write into the repo. When the test runs off the simulator (`#if !targetEnvironment(simulator)`, which a macOS test is too), the harness:

- writes each PNG under `URL.temporaryDirectory`, so its own file checks still hold, in a directory of the run's own (the skeleton's tests use `render/<ProcessInfo.processInfo.globallyUniqueString>`), so lightbox's manifest there names no picture of an earlier run or another edition;
- records each PNG as a Swift Testing attachment: `Attachment.record(pngData, named: "<name>.png")`, with `pngData` as `Data` and `import Foundation` in the file. Attaching the `UIImage` compiles, but off the simulator the bundle then fails to load (`Symbol not found … AttachableAsImage … _Testing_UIKit`).

The pictures then leave through the result bundle. The gate takes the Mac's out of it; after a run outside the gate (on a device, or on the Mac as "Designed for iPad"), do as it does:

1. Export: `xcrun xcresulttool export attachments --path <bundle> --output-path <exported>`. The files it writes are named by UUID; `<exported>/manifest.json` maps each, its `exportedFileName`, to its `suggestedHumanReadableName`: the name it was recorded under with `_<n>_<UUID>` put before the extension, `signin-empty_0_<UUID>.png` for `signin-empty.png`.
2. Copy each picture under its `suggestedHumanReadableName` with that `_<n>_<UUID>` taken off, the name `render` gave it, into a directory of the repo that only this suite's runs write, emptied first and the same every run: lightbox knows a picture by its path. Put it outside `Tests/Render/out`, which the gate adds as a whole run, so lightbox would take a picture missing there for deleted.
3. Of the attachments whose name is then `lightbox.json`, copy only the one naming the most pictures (the most `"screen"` keys), whatever order they are listed in: the manifest is recorded whole each time it changes, so that one is the last. A suite that gives no `shows` records none.
4. Add them: `lightbox add --submitter "<who ran it>" <that directory>`, with `--partial` when the run drew only part of the suite.

`xcrun xcresulttool get test-results summary --path <bundle>` answers what passed and failed, which a `-quiet` xcodebuild does not print.

## In the gate

- Render tests that no gate runs rot. The gate runs `xcodebuild test -only-testing:<RenderTarget>` for each platform as [build-and-test](help:build-and-test) runs xcodebuild.
- If the render tests make the fast gate too slow, they go in the slow gate, and the fast gate keeps the package's tests and, where it is quick, the macOS render pass.
- A few XCUITest journeys belong in the slow gate too, each calling `try app.performAccessibilityAudit()` on the screens it reaches. The audit finds clipped text, Dynamic Type breakage, poor contrast and small hit regions with no reference image.

## Reference-image snapshots (only when the repo opts in)

swift-snapshot-testing is a third-party package: use it only where the spec or the issue names it. When it is named:

- the gate runs with `SNAPSHOT_TESTING_RECORD=never`, so a run never records its way to green;
- keep `precision` at 1 and absorb rendering noise with `perceptualPrecision: 0.98`, never by lowering `precision`;
- the device and runtime are pinned and checked by the gate;
- references are re-recorded only in a change of their own, when Xcode moves.
