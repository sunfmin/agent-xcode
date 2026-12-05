/// Which of {{Name}}'s editions a build is: each edition is an app target of its own sharing this
/// package, and its entry passes its case in. What differs between editions is their configuration
/// and the files of their own targets; code asks this value, never `#if`
/// (`agent-xcode help platforms`).
public enum Edition: String, CaseIterable, Sendable {
{{edition_cases}}}
