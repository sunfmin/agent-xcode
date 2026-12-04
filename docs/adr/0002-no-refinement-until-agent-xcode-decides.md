# No refinement of the tool's own decisions until agent-xcode makes one

agent-cli's `refinement` rule (`agent-cli help flux`) asks each pure crate to refine what the tool decides: a limit, a count, a transition, a refusal. agent-xcode decides nothing yet. Its one command, `doctor`, answers no finding; its core crate holds only the skeleton's `Request`, `Answer`, `Refusal` and `ExitCode`, and its rules crate holds the manual's Markdown. A refinement now would prove a decision invented for it, which no command calls and no test can break.

So agent-xcode departs from `refinement` (`agent-cli.toml`, `[[departure]]`) until its first decision lands: `new`'s lowest versions (iOS 18, macOS 15, ADR 0001), `--platforms`, or a finding of `doctor`. The change that adds that decision refines it in agent-xcode-core, seen to refuse a broken body, and removes this departure in the same commit.

## Considered Options

- **Refine a decision now**, such as a lowest iOS version: it would be code no command reaches, written to satisfy the check rather than the tool.
- **Leave the drift open**: idle work files it again each run, and no change can close it until the tool decides something.

## Consequences

`agent-cli doctor` answers no `refinement` finding while the departure stands, for either pure crate, so the change that brings the first decision must remember to remove it; this record and the departure's `adr` are where it is written down.
