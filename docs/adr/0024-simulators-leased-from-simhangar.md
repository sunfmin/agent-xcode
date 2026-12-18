# Simulators leased from simhangar, not from a pool of agent-xcode's own

agent-xcode kept the host's pool of booted simulators (0003, 0019, 0020). simhangar now keeps one for the host (`simhangar --help`): the same lease, reset and idle shutdown, and each simulator trimmed of the system services no test needs, a service turned on only for the lease that names it. Two pools on one host would each boot their own devices, about 14 GB of memory each.

The owner's issue moved the pool there; of `agent-xcode simulator` it decided: "`agent-xcode simulator` stays a while as a pass-through, removed by an issue of its own", "as the four are other checkouts and must change in their own issues".

## Decision

- **Every simulator agent-xcode's gates run on is simhangar's**: `swift/test.sh`, the gate `agent-xcode new` writes (skeleton 40), and `store shots`, each by `simhangar lease` and `simhangar release`. A lease names with `--needs` each system service its tests use that a trimmed simulator lacks: an app with `purchase` names `storekit`, whose StoreKitTest purchases timed out without it (each past its 3 minutes); the runtime package's tests and the render tests need none.
- **`agent-xcode simulator` passes each action to simhangar** and answers as its own pool did: `lease` the `udid` alone, its holder its caller when not given, and with no `--needs` the `storekit` that the pool's untrimmed simulators gave imealagent's purchase tests; `release`, `status` and `reap` the fields the gates that still call it read. It is removed once no gate runs it.
- **The pool's code, its model and its simulation go**: what they held is simhangar's to keep. agent-xcode's tests stub simhangar.
- **doctor takes either lease**: a gate that leases by `simhangar lease` or by `agent-xcode simulator lease`, and releases in its `trap … EXIT`, is isolated.

## Considered Options

- **Remove `agent-xcode simulator` here**: four other repositories' gates would fail until each is changed.
- **Keep new apps' gates on `agent-xcode simulator`**: each app would then need a second change when the command goes.

## Consequences

simhangar is a gate's tool, as `xcodegen` is: a host without it fails at the lease, naming `brew install sunfmin/tap/simhangar`. factorium's `ios-simulator` still bounds how many gates lease at once; simhangar's own limit bounds its pool whoever asks.


The pass-through went once no gate ran it, and the gates hold factorium's `simhangar` in place of `ios-simulator`: [0025](0025-the-pass-through-gone-the-gates-hold-simhangar.md).
