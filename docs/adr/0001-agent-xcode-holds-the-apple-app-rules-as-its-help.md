# agent-xcode holds the Apple app rules as its help

The owner asked for it (Felix, 2026-12-04, control-center session): "类似 Agent CLI 这样给 iOS 开发定规则的工具". As agent-cli is for a CLI, agent-xcode is for an Apple app: its rules, its skeleton, and the check of an app's drift from them.

- **Platforms**: iOS, iPadOS and macOS ("Q1 B"). The iPad is a device family of the iOS target, never a target of its own.
- **Name**: `agent-xcode`, not bound to SwiftUI ("这个名字将来有可能不用 SwiftUI，有可能用原来的那些做界面").
- **Verbs**: `help`, `new --with`, `doctor` / `next --all`, `upgrade` / `add`; the first release has `help`, `new` and `doctor`.
- **Rules**: their one home is this binary's help, a topic each; `skills/agent-xcode/SKILL.md` is `help all` under a front matter, generated and held by a test, as agent-cli's is. Devices, signing, offline and on-device ML stay in roles of their own and are not moved here.
- **Skeleton**: an XcodeGen project.yml, `--platforms ios,macos`, `--ui swiftui|native` ("Q13 加上 --ui 的选项"; native is UIKit on iOS, AppKit on macOS), logic in `Packages/<Name>Kit` importing no UI framework and tested with `swift test` on the host, lowest versions iOS 18 and macOS 15, changed by `--min-ios` / `--min-macos`.
- **Runtime**: Swift packages in this repo, which an app pins by commit; first the render harness and the HTTP layer to a backend.
- **`--with`**: first `store`, `l10n`, `api`, the client generated from the backend agent-cli tool's `help openapi` ("后端要用 agent CLI 里面的 server 来跑"); `auth`, `purchases`, `analytics` when an app needs them.
- **`doctor`**: first read-only over existing apps, filing no issues.
- **Release**: `agent-xcode release`, through factorium's `[cut]`, uploads to TestFlight; review and the App Store are the owner's to click.

## Considered Options

- **Keep the rules in a role's skills**: an agent without that role gets none, and `doctor` would check rules it does not hold.
- **A skill of a few lines sending the agent to `--help`**: an agent without the binary would get no rules.

## Consequences

The skill is the whole manual, like agent-cli's: the topics' Markdown and the skill are code to docfit, held by the binary's tests. iPad and Mac each get render rows and rules of their own in the help, and `--ui native` is held to the same separation of logic and views as SwiftUI.
