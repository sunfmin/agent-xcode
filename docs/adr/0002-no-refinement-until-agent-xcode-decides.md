# No refinement where agent-xcode decides nothing

agent-cli's `refinement` rule (`agent-cli help flux`) asks each pure crate to refine what the tool decides: a limit, a count, a transition, a refusal. When this was first written agent-xcode decided nothing, and it departed from the rule (`agent-cli.toml`, `[[departure]]`) until its first decision landed.

`new` brought the first: an app's lowest versions, iOS 18 and macOS 15 (ADR 0001). agent-xcode-core refines it: a `Deployment` is made only by a constructor that holds its major version at or above its platform's lowest, an invariant Flux was seen to refuse when the constructor let one version below through.

The departure stands, because it is the whole tool's and agent-xcode-rules decides nothing: it holds the manual's Markdown, which no refinement can prove. agent-xcode-skeleton decides too (an app's name, its bundle identifier's prefix), and those checks are not refined yet: refining them is a change of its own, which also takes this departure off if the rules crate can then be exempted alone.

## Considered Options

- **Remove the departure now**: `agent-cli doctor` would then name agent-xcode-rules, which has nothing to refine, on every idle run.
- **Refine a decision invented for the rules crate**: it would be code no command reaches, written to satisfy the check rather than the tool.

## Consequences

`agent-cli doctor` answers no `refinement` finding while the departure stands, for any pure crate; this record says which ones have nothing to refine and which still owe one.
