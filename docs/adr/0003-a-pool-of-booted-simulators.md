# A pool of booted simulators, reset between leases

The owner decided it (2026-12-05): "keep booted simulators in a pool that gates lease; shut one down after it sits idle", because "the boot is the cost; the run's isolation is kept by resetting the device between leases". Gates had made and deleted a simulator per run. On this host one reading had 232 simulator processes, 22 s old, on 14 of 18 cores, load average 86 to 106.

- **The pool**: `agent-xcode simulator` is its home. `lease` takes an idle device, else one whose holder died, else deletes the idle ones of other kinds, creates and boots one, and hands over none that fails its check. Its state is one file under the user's cache directory, changed under a file lock: two leases at once get two devices.
- **One boot at a time** (2026-12-07): two first boots close together took this host past load 200, so a lease that must create a device waits for another's boot to end.
- **What a release resets**: the apps the lease installed are uninstalled, privacy grants revoked (`simctl privacy reset all`), the keychain emptied (`simctl keychain reset`). What a render test can read and a fresh device sets goes back too: light appearance, text size `large`, no increased contrast, no status bar override, no simulated location, an empty pasteboard. Photos from `simctl addmedia` stay: no command removes them, and no grant to read them survives.
- **The idle time**: 10 minutes (`release --idle`). No daemon: `release` starts a detached `simulator reap`, which deletes the device if it is still idle when its time is up, and a device idle past its time is deleted with no command run after its release.
- **Its size**: the devices leased, which factorium's `ios-simulator` slots bound, and at most one idle: of the kind a lease asks for by default, else the last one freed. Three types left idle had held 14, 15 and 14 GB of a 64 GB host (2026-12-07), and other compiles were killed. `store shots`' devices are kept shut down (0019).

## Why isolation still holds

A run holds its device alone until its release. It never sees what an earlier run left either, because a release resets the device before any other lease takes it, and a dead holder's device is reset before it is leased again. A device is leased to the `lease` or `release` at work on it, so no gate's death frees it.

## Considered Options

- **A fresh device per run**: isolation without a reset, a cold boot per run.
- **`simctl erase` at release**: an erase needs the device shut down, so the next lease boots again.

## Consequences

The template's `gate.sh`, and so each new app's, and `swift/test.sh` lease and release in their `trap … EXIT`; `agent-xcode doctor` flags a gate on the `booted` simulator or one named by `name=`, and a lease no trap releases.

One booted device stays up to the idle time after the last gate. Of gates that ran at once, one leaves its device: the others boot again. Measured with `cargo test -p agent-xcode --test simulator_device` under `factorium worker exclusive --resource ios-simulator`: 26.7 s with the pool empty, 4.9 s again on the device it left idle.
