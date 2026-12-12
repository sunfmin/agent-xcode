# An app's gate runs `truefit check`

Skeleton 35's gate ran `truefit contract`, which judges only the stand-ins `truefit.toml` already declares: a stand-in nobody declared, and a promise of `docs/adr` with no test tied to it, passed every gate. Gates built that way let nine undeclared stand-ins through elsewhere. The owner, asking why truefit's defaults had not reached every repo (2026-12-12), took each of these recommendations: 「都按照你的推荐开票吧」 (file them all as you recommend), among them one `truefit check` that refuses a stand-in or a promise left unregistered, and the generators wiring it in by default. truefit's side is its `truefit check` ([sunfmin/truefit](https://github.com/sunfmin/truefit), `truefit check --help`).

## Decision

- **The skeleton's gate runs `truefit check`** in place of `truefit contract`: every stand-in under truefit's default places or `[contract] standins` held to its contract, and every promise of `docs/adr` to its test, in one run. It runs no real program, no model and no seed; those stay `truefit next --all`'s, in `[idle]`. It lists the tests, never runs them: the gate's `slimfit check` does.
- **An older truefit stops the gate, naming the upgrade**: the gate reads `truefit --version` and fails below the first version with `check`, never falling back to `contract`.
- **The test listing is run alone**: `[promises] tests` is `swift test list`, nothing piped after it, so a package that does not build is truefit's fault (exit 2), not tests missing. A promise names its test as listed, `test <test>()`.
- **Doctor's `truefit_check`, brought by skeleton 36**, finds a gate none of whose command lines runs `truefit check` (a comment or an `echo` does not count) and a `[promises] tests` that pipes its listing; in an app at an older skeleton it is debt ([0011](0011-an-older-skeleton-is-debt-not-a-red-gate.md)).
- **Upgrade takes skeleton 35's truefit.toml left as written** ([0018](0018-support-speaks-agent-clis-support-contract.md)); one the app changed stays, and doctor's finding names its fix. The gate is the skeleton's, rewritten whole ([0006](0006-upgrade-brings-an-app-to-the-current-skeleton.md)). An app made `--in-repo` runs `truefit check` once, in its own directory, from its own gate, which the root's gate runs.

## Considered Options

- **A script of the app's own beside the gate**: each app would keep its copy of what truefit decides, and drift from it.
- **Keep `truefit contract` and add `truefit promise`**: two runs of what `check` does in one, still blind to an undeclared stand-in.

## Consequences

The skeleton is 36. An app made new passes `truefit check` with no stand-in and no promise; an undeclared stand-in or an unregistered promise turns its gate red until it is registered. CI installs the fits from the tap at a commit that has truefit 0.1.44.

Measured on this host (2026-12-12, load 10): `truefit check` in a new app with no promise, under 1 s; `swift test list` of an app made with every capability, cold, 37 s, so `tests_limit` is 300. Re-run: `agent-xcode new Tally --dir <d> --platforms ios,macos --with l10n,store,appstore,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn --editions global,cn`, `rm -rf <d>/Packages/TallyKit/.build`, `time swift test list --package-path <d>/Packages/TallyKit`.
