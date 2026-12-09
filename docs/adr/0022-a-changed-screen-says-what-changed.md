# A changed screen no commit describes fails the gate

The owner, over a changed picture in lightbox (2026-12-09): 「我们能强制 AI 在这个上面给一些人能懂的描述性文字。来描述这次和上次的改动 吗」 (can we force the AI to say here, in words a person understands, what changed since last time). lightbox takes the text from a commit's trailer, `Screen-Change: <screen>/<state>: <text>`, and `lightbox add` names under `undescribed` each state that changed visibly and has none. It refuses nothing, so that the pictures are kept: a gate has to force the text.

## Decision

- **The skeleton's gate fails on a state `lightbox add` names under `undescribed`**, as its last step, once the pictures are kept, and prints the trailer each state needs.
- **lightbox itself stays optional**: none on the PATH, a refusal, an answer that cannot be read, or one without the field, and the gate goes on.
- **`render` draws only a screen that has stopped moving**: `Settle` holds the words' frames still, not the words alone. A picture that differs on each run would ask every landing to describe a change nobody made.

## Considered Options

- **Print a line and go on**: nobody is made to act on it, which is what the owner asked to end. A red landing goes back to the agent that made the change.

## Consequences

The skeleton is 32. An app takes the check by `agent-xcode upgrade`, which also moves its runtime to the `render` that waits. A clock or a random value on a screen is the app's own to still in its test (`agent-xcode help render`).
