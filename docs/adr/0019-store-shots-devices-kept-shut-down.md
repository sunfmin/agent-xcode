# The devices `store shots` leases are kept shut down, not deleted

Superseded by [0024](0024-simulators-leased-from-simhangar.md): the pool moved to simhangar.

The owner asked (2026-12-08) that the pool "shut down the types `store shots` uses and keep them, instead of deleting them", if a boot after a shutdown is much cheaper than a first boot, saying "what was measured and what it costs in disk". Those types, the newest Pro Max iPhone and 13-inch iPad Pro, are leased by no gate, so the pool deleted each at its release and every `store shots` made both anew: two first boots per promotion, each about 230 processes at once (0003).

## What was measured

One iPhone 18 Pro Max on iOS 27.2, created, booted, shut down and booted again, under `factorium worker exclusive --resource host --resource ios-simulator`. A script summed every process under the device's `launchd_sim` over the 120 s after `simctl boot`, counting each process's CPU time as the most it showed, and read the 1-minute load every 0.5 s. The host's load was 22 before each boot.

| boot | booted in | processes | CPU seconds | peak load |
|---|---|---|---|---|
| first | 19 s | 354 | 586 | 72.8 |
| after a shutdown | 2 s | 251 | 320 | 53.6 |

A kept device holds 2.5 GB of disk (`du` of its directory, shut down).

## Decision

`simulator release --off` resets the device, shuts it down and keeps it for `--idle` seconds. The next lease of its kind boots it again in place of making one. `store shots` releases each display's device so, kept a week (`OFF_SECONDS`): about 5 GB of disk for the two, and no memory. A kept device is not the one idle device the pool keeps booted, so leasing one deletes no idle device of another kind. A second boot still starts about 250 processes, so it waits for the pool's turn to boot as a first boot does. Any later lease or release deletes a kept device once its time has passed.

## Considered Options

- **Delete them, as before**: no disk held, and a first boot each time.
- **Keep every type shut down**: the iPhone that gates lease already stays booted, and each further device kept would be disk spent on a type no lease asks for.
