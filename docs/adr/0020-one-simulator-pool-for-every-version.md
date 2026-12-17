# One simulator pool, read by every version of agent-xcode

Superseded by [0024](0024-simulators-leased-from-simhangar.md): the pool moved to simhangar.

This repo's gates run an agent-xcode not yet released on the pool the installed one leases from (0003). When the newer one first wrote the state `off` (0019), the installed one could not parse the pool's file, and every iOS gate of the user failed at its lease until the next release was installed (2026-12-08).

## Decision

Every version shares the one pool, and each reads past what a newer one wrote: a device in a state a version does not know is left as it is, never leased or deleted, and the lease goes on. The newer version, which knows the state, takes or deletes it.

So the file only grows: a new state is a new word, a new field has a default, and no field is removed or changes its meaning. A version drops a field it does not know when it writes the file back, so no state may depend on a new field being there.

A file that still does not parse is refused and left as it is, the fix naming the upgrade first and the file to delete second.

## Considered Options

- **A pool of its own for an unreleased agent-xcode**: it guards against any change of the file, but keeps a second idle device of about 14 GB, each pool deletes the other's devices as lost unless they are named apart, and two unreleased versions still share one file.

## Consequences

Releases before this one do not read past an unknown state: a new state is written only once a release holding this decision is installed.
