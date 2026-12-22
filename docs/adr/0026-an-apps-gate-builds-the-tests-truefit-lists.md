# An app's gate builds the tests before truefit lists them

An app's gate ([0023](0023-an-apps-gate-runs-truefit-check.md)) went red at load 139 to 312: `truefit check` ran first in a fresh tree, so its `swift test list` compiled the whole package inside `tests_limit`, and how long that takes follows the host's load.

## Decision

- **The gate builds the package's tests before `truefit check`** (skeleton 42), so `tests_limit` judges the listing alone; the `[idle]` tasks build them before `truefit next --all`.
- **Built as the next step runs them**: SwiftPM compiles the package again when `--enable-code-coverage` changes. In an app of its own the build and `[promises] tests` have it, as `slimfit check` does; an `--in-repo` app, whose gate runs `swift test`, builds and lists without it. The gate reads which from truefit.toml, so an app that keeps an older listing is built for that one.
- **Upgrade takes skeleton 41's truefit.toml left as written**, as it takes 35's.

## Considered Options

- **Build plain, whatever follows**: `slimfit check` then compiles a second time, in an app with no promise too, which compiled once.
- **Raise `tests_limit`**: still times a compile, and reaches no app made before.

## Consequences

`tests_limit` stays 300, for a run by hand in a fresh tree: one app's cold listing took 97 s at load 163 to 186.

Measured (2026-12-23, load 17 to 19), an app made with every capability, no `.build`: listing first 12.6 s, then slimfit's build 3.8 s, two compiles; the gate's build 10.1 s, then the listing 2.1 s, one compile.
