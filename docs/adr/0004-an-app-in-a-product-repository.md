# An app in a product repository keeps the root's files at the root

The owner decided it (2026-12-04): a product is "one product repository (monorepo)", its backend in `server/` made by `agent-cli new`, its app in `apps/` made by `agent-xcode new`, with one root `gate.sh` that runs each subdirectory's gate, and one `factorium.toml` and one `rolesmith.toml`. `new` as it stood ran `git init` and wrote its own `factorium.toml` and `rolesmith.toml`, a repository inside a repository.

- **`new --in-repo`**: `--dir` is a subdirectory of an existing git repository, refused (`not_in_repo`) when it is in none. It writes what is the app's (project.yml, `Packages/`, `Apps/`, `Tests/`, its documents, `truefit.toml`, its `gate.sh`) and nothing a repository has one of: no `factorium.toml`, `slimfit.toml` or `rolesmith.toml`, and no `git init`, `rolesmith use`, `docfit init` or `slimfit init`. What the root needs is answered as findings.
- **The app's gate runs alone** in its directory: `swift test` in place of `slimfit check`, and no `docfit check`. slimfit and docfit keep their configuration and baselines only at a repository's root, so the root's gate runs them once for the whole repository.
- **No release**: no `[cut]`, since the root's `factorium.toml` is the one factorium reads.
- **The same option as agent-cli's**: `agent-cli new --in-repo` answers the same shape for the backend, so one root takes both.

## Considered Options

- **A repository per app, a product repository of submodules**: the owner chose one repository, so a change across backend and app lands as one.

## Consequences

The app's agent-xcode.toml records `in_repo = true`. `doctor` reads such an app from `--dir` its subdirectory, as git lists the files there. The gate makes an `--in-repo` app in a scratch repository and runs its gate, and fails when anything outside `apps/` changed.
