# An app behind the skeleton is debt to schedule, not a red gate

An app's gate runs the installed agent-xcode's `doctor` and fails on any finding. A file one skeleton behind was a finding, so each cut of agent-xcode that raised the skeleton turned every app's gate red at once, and an app's unrelated work stopped until an upgrade of its files landed. The owner's rule: "An app behind the installed skeleton is debt to schedule, not a regression to block on."

- **Debt, not a finding**: a file headed as the skeleton's whose version is from `REQUIRED_SKELETON` up to below `SKELETON` (both in `crates/agent-xcode-core/src/lib.rs`) is debt. `doctor` leaves it out of `findings` and writes it on stderr, one `{"debt": {…}}` line each, its fix `agent-xcode upgrade`; stdout stays `{"findings":[]}`, so the gate every skeleton so far wrote, which holds stdout to exactly that, passes.
- **Scheduled by `next`**: `agent-xcode next --all` answers the findings and the debt as tasks, in the form factorium's idle work files; every file of an older skeleton is one task, `drift-skeleton_version`, since one `upgrade` rewrites them all. A new app's `factorium.toml` runs it in `[idle]`.
- **A required skeleton**: a skeleton whose change must be taken at once (a security fix, a gate the older skeleton cannot pass) is marked by raising `REQUIRED_SKELETON` to it; a file below it stays a finding and fails the gate. It is raised only for such a change, never with each raise of `SKELETON`, and never past it.
- **A rule a newer skeleton brought**: each rule names the skeleton that brought it (`Rule::since`, in `crates/agent-xcode-core/src/lib.rs`); what it finds in an app whose agent-xcode.toml records an older `skeleton` is debt, written and scheduled as above, its task the rule's own fix. Once the app's record takes that skeleton the rule fails its gate, so an app's gate turns red only through a change of its own. An app whose record records no skeleton is held to every rule.
- **What still fails**: every other finding, as before.

## Considered Options

- **A `debt` key in doctor's answer on stdout**: every gate made so far compares stdout to `{"findings":[]}` whole, so any new key turns them red: the failure this decision ends.
- **Fail one skeleton behind, pass further back**: still red on every raise.

## Consequences

The skeleton is 15: a new app's `[idle]` runs `agent-xcode next --all`. An app made earlier gets its upgrade task once its own `factorium.toml`, a seed, runs it too.
