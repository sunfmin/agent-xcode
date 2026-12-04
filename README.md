# agent-xcode

`agent-xcode` is a command-line tool whose first reader is an AI agent. Say here, in a sentence or two, what it does and for whom.

## Install

```sh
brew install sunfmin/tap/agent-xcode
```

## Use

`agent-xcode --help` is the manual, and its only copy: it lists every command, and `agent-xcode <command> --help` says what one reads, writes and answers. Every command answers one JSON object on stdout; `agent-xcode doctor` says whether this machine can run it.

An agent that works with the tool is sent to its help by [the skill](skills/agent-xcode/SKILL.md).

## Develop

`./gate.sh` is the definition of "may land": the same for a person and for factorium. How the tool is built is `agent-cli --help`.

`swift/AgentXcodeRuntime` is the Swift package apps depend on at a commit, for what each app would otherwise write for itself; its product `AgentXcodeRenderTesting` renders a screen in a test and answers what it says and where. `swift/test.sh` runs its tests, macOS on this host and iOS on a simulator, as the gate does.
