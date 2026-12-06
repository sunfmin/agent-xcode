# agent-xcode

`agent-xcode` is a command-line tool whose first reader is an AI agent: the rules for building apps for Apple's platforms (iOS, iPadOS, macOS) with SwiftUI or with UIKit and AppKit, and, as it grows, the skeleton of a new app and the check of an app's drift from those rules.

## Install

```sh
brew install sunfmin/tap/agent-xcode
```

## Use

`agent-xcode --help` is the manual, and its only copy: it lists every command, and `agent-xcode <command> --help` says what one reads, writes and answers. Every command answers one JSON object on stdout; `agent-xcode doctor --dir <app>` answers how an app's repository has drifted from the rules.

The rules are the help: `agent-xcode --help` lists them, `agent-xcode help all` prints them whole, each topic's Markdown in `crates/agent-xcode-rules/src/help/`. [The skill](skills/agent-xcode/SKILL.md) is generated from it; after changing the help, rewrite it:

```sh
AGENT_XCODE_SKILL=write cargo test -p agent-xcode --test binary
```

## Develop

`./gate.sh` is the definition of "may land": the same for a person and for factorium. `./slow.sh` is what it lacks, run at promotion. How the tool is built is `agent-cli --help`.

The Swift package apps depend on at a commit, for what each app would otherwise write for itself, has its manifest at the root (`Package.swift`, so SwiftPM can fetch it by URL) and its code in `swift/AgentXcodeRuntime`; its product `AgentXcodeRenderTesting` renders a screen in a test and answers what it says and where, and `AgentXcodeHTTP` is the transport of the backend client an app `--with api` generates. `swift/test.sh` runs its tests, macOS on this host and iOS on a leased simulator, as the gate does.

`agent-xcode new` writes an app from the templates in `crates/agent-xcode-skeleton/templates/`. Seven apps are made with it, each taking the runtime and `agent-xcode doctor` from this tree, each one's `./gate.sh` run (`samples.sh`).

`gate.sh` runs one, `--platforms ios --with api`; `slow.sh` six, `--platforms ios --with appstore`, `--platforms ios,macos`, `--platforms ios,macos --ui native`, `--platforms ios,macos --with store,l10n`, `--platforms ios,macos --ui native --with l10n` and `--platforms ios,macos --with l10n,consent,auth,auth-cn@cn,purchase,telemetry,support,push,compliance@cn --editions global,cn` (with l10n, `--languages en,zh-Hans,de`), both editions rendered ([ADR 0007](docs/adr/0007-editions-an-app-target-each-sharing-the-package.md)).

`agent-xcode upgrade` brings an app `new` made to the current skeleton, which is why a change to what `new` writes raises the skeleton's version ([ADR 0006](docs/adr/0006-upgrade-brings-an-app-to-the-current-skeleton.md)).

Each app's gate, and `swift/test.sh`, lease their simulator from `agent-xcode simulator`'s pool and release it reset, so a gate boots one only when the pool has none idle ([ADR 0003](docs/adr/0003-a-pool-of-booted-simulators.md)).

The api app's backend is an agent-cli tool `agent-cli new --with serve` makes, which the gate serves on loopback, and its package's tests are those of `swift/ApiSample`. The support app's is one `agent-cli new --with support` makes, which the slow gate serves, and its package's tests send it feedback through the app's own client (`swift/SupportSample`). Then the gate renames a field of the backend's answer, runs `agent-xcode api`, and sees the app's package no longer build; and it puts a `NavigationView` in that app and sees its gate fail on doctor's finding.

Each app is also released by `agent-xcode release v0.0.1 --dry-run` with no credentials set (`samples.sh`), and each platform's archive is at that version. The signed archive, the export and the upload to TestFlight need the App Store Connect key and the team's identity, and run only in an app's factorium cut (`agent-xcode release --help`).

`agent-xcode store` keeps an app's App Store listing in its `store/` and App Store Connect holding it, through App Store Connect's API ([ADR 0005](docs/adr/0005-the-app-store-listing-through-app-store-connects-api.md)). Its tests drive it through `crates/agent-xcode/tests/fake/curl`, a stand-in of App Store Connect whose contract is in `truefit.toml`; `slow.sh`'s `--with appstore` sample takes its screenshots on the iPhone and iPad simulators.
