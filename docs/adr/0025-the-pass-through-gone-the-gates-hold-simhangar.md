# The pass-through gone, the gates hold `simhangar`

[0024](0024-simulators-leased-from-simhangar.md) kept `agent-xcode simulator` as a pass-through to simhangar until no gate ran it. On 2026-12-18 `git grep -n "agent-xcode simulator"` at the proving branch of every checkout on the host's list found none outside agent-xcode, the four gates that ran it having moved to `simhangar lease`. The owner then asked, besides, that agent-xcode's gates hold factorium's resource `simhangar` in place of `ios-simulator`, with as many slots as simhangar's limit, after which `ios-simulator` leaves the host.

## Decision

- **`agent-xcode simulator` is gone**: its request, its answers and its tests. `store shots` still leases through simhangar. simhangar's `not_leased` answers as `simulator_failed`: nothing of agent-xcode's releases a lease it could miss.
- **doctor takes a lease only by `simhangar lease`**, and a `trap` that runs `simhangar release` as its release.
- **The gates hold `simhangar`**: agent-xcode's own and the one `agent-xcode new` writes for an iOS app (skeleton 41). doctor's fix for an undeclared `simhangar` gives it as many slots as `simhangar limit` answers, which `simhangar doctor` checks, so one number bounds the pool and the gates.
- **The old pool's devices are deleted by hand**: `agent-xcode pool <pid>`, found and deleted as `agent-xcode help build-and-test` says.

## Considered Options

- **Keep the pass-through**: a command no gate runs, its tests kept green for nobody.
- **Have doctor find the old pool's devices**: doctor reads a repository; the devices are the host's, left once.

## Consequences

An app at skeleton 40 keeps its `factorium.toml`, a seed `upgrade` never rewrites: one still holding `ios-simulator` is refused by factorium once that resource is removed, and its fix is the one line.
