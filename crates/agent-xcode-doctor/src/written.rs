//! The rules of how the Swift is written that a line shows: `gcd`,
//! `swiftui_state`, `swift_testing`, `ui_test_query` and `support_contract`,
//! each read from the code of a line, never from a comment.

use agent_xcode_core::{Drift, Rule};
use regex::Regex;

use crate::{Repo, code, found, lines, swift_lines};

/// One way a line breaks a rule: the pattern its code matches, what the
/// finding says after the line, and the fix.
type Check = (&'static str, &'static str, &'static str);

/// Each drift of `rule` at a line of `files` whose code one of `checks`
/// matches.
fn checked(rule: Rule, files: &[(&str, &str)], checks: &[Check]) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for (pattern, said, fix) in checks {
        if let Ok(pattern) = Regex::new(pattern) {
            drifts.extend(lines(rule, files, |line| pattern.is_match(line), said, fix));
        }
    }
    drifts
}

/// `gcd`: each `DispatchQueue`, `DispatchSemaphore` or `DispatchGroup`.
pub(crate) fn gcd(repo: &Repo) -> Vec<Drift> {
    checked(
        Rule::Gcd,
        &repo.swift(),
        &[(
            r"\bDispatch(Queue|Semaphore|Group)\b",
            ": GCD in code that has Swift concurrency",
            "use `@MainActor`, an actor, `@concurrent` or a `TaskGroup` as `agent-xcode help concurrency` says; old interop code that keeps GCD behind one function is declared in `agent-xcode.toml` as a `[[departure]]` from `gcd`",
        )],
    )
}

/// `swiftui_state`: each `@State var` that is not private, `ForEach` over
/// positions, and `@Entry` default made by an initializer.
pub(crate) fn swiftui_state(repo: &Repo) -> Vec<Drift> {
    // Any attribute or modifier but `private` and `fileprivate`, on either side.
    let checks: [Check; 3] = [
        (
            r"^\s*(?:(?:@\w+(?:\([^)]*\))?|public|internal|package|open|static|nonisolated)\s+)*@State\s+(?:(?:@\w+(?:\([^)]*\))?|public|internal|package|open|static|nonisolated)\s+)*var\b",
            ": `@State` is not `private`",
            "make it `@State private var`, set in this view; state passed in is a `let`, a `@Binding` or `@Bindable`",
        ),
        (
            r"ForEach\(.*(\.indices\b|\\\.offset\b)",
            ": `ForEach` takes its identity from positions",
            "iterate the elements, `Identifiable` or with `id: \\.<stable key>`, so an insertion keeps each row's state",
        ),
        (
            r"@Entry\s+var\s+\w+[^=]*=\s*(?:[A-Z][\w.]*\s*\(|\.init\b)",
            ": the `@Entry` default is made anew each time it is read",
            "give it a stable value (a literal, a constant, `nil`), and set the real one with `.environment` where the view tree starts",
        ),
    ];
    checked(Rule::SwiftuiState, &repo.swift(), &checks)
}

/// `ui_test_query`: each element found by position, or through a tab bar.
pub(crate) fn ui_test_query(repo: &Repo) -> Vec<Drift> {
    const FIX: &str = "find the element by its accessibility identifier (`app.buttons[\"<id>\"]`), as `agent-xcode help build-and-test` says";
    checked(
        Rule::UiTestQuery,
        &repo.swift(),
        &[
            (
                r"\.tabBars\b",
                ": the iPad and the Mac show no tab bar",
                FIX,
            ),
            (
                r"\belement\(boundBy:",
                ": finds an element by its position",
                FIX,
            ),
            (
                r"\bcoordinate\(withNormalizedOffset:",
                ": taps at a position on screen",
                FIX,
            ),
        ],
    )
}

/// `swift_testing`: each `@Test` function named `test…`, `#expect(!…)`, and
/// `func setUp(` in a file that imports Testing.
pub(crate) fn swift_testing(repo: &Repo) -> Vec<Drift> {
    let (Ok(attribute), Ok(function), Ok(negated), Ok(import)) = (
        Regex::new(r"@Test\b"),
        Regex::new(r"\bfunc\s+(\w+)"),
        Regex::new(r"#expect\(\s*!"),
        Regex::new(r"^\s*(?:@\w+\s+)*import\s+Testing\b"),
    ) else {
        return Vec::new();
    };
    let mut drifts = Vec::new();
    for (path, text) in repo.swift() {
        let testing = text.lines().any(|line| import.is_match(code(line)));
        // `@Test` attaches to the next function declared, on its line or below.
        let mut attributed = false;
        for (number, line) in swift_lines(text) {
            let mut drift = |said: &str, fix: &str| {
                drifts.push(found(Rule::SwiftTesting, path, number, line, said, fix));
            };
            let code = code(line);
            attributed |= attribute.is_match(code);
            if let Some(name) = function.captures(code).and_then(|name| name.get(1)) {
                let name = name.as_str();
                if attributed && name.starts_with("test") {
                    drift(
                        ": a `@Test` function named `test…`",
                        "name it for what it checks, without `test`: `@Test` marks it",
                    );
                } else if testing && name == "setUp" {
                    drift(
                        ": setup in `setUp()` beside Swift Testing",
                        "do the setup in the suite's `init`",
                    );
                }
                attributed = false;
            }
            if negated.is_match(code) {
                drift(
                    ": `#expect(!…)` shows no value when it fails",
                    "write `#expect(<x> == false)`",
                );
            }
        }
    }
    drifts
}

/// `support_contract`: each line of a Swift source the app ships (none under
/// a `Tests` directory) that sends `support feedback` in a file that never
/// sends it as `multipart/form-data`, as agent-cli's `help support` takes
/// it: the client skeleton 24 and older wrote, which no backend of
/// agent-cli's `support` answers.
pub(crate) fn support_contract(repo: &Repo) -> Vec<Drift> {
    let older: Vec<(&str, &str)> = repo
        .swift()
        .into_iter()
        .filter(|(path, text)| {
            !path.split('/').any(|part| part == "Tests") && !text.contains("multipart/form-data")
        })
        .collect();
    lines(
        Rule::SupportContract,
        &older,
        |code| code.contains("\"support/feedback\""),
        ": sends support's feedback as JSON, not as agent-cli's `help support` takes it, `multipart/form-data` with each file a part, so no backend of agent-cli's `support` answers it",
        "run `agent-xcode upgrade`, which rewrites each support file an older skeleton wrote that the app left as it was; for one the app changed, follow the finding upgrade answers, or move it to `agent-xcode help support`'s client (agent-cli's `help support` is the contract)",
    )
}
