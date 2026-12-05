# One tracking plan the events are generated from

The owner decided it (2026-12-04, for iMealAgent's production release): telemetry is the app's own, one `tracking-plan.yaml` its only source, which the backend reads too for its schema and its reports; crashes and hangs go through MetricKit to the app's own backend; and all of it only once the user agreed ([ADR 0008](0008-consent-gates-whatever-leaves-the-device.md)).

- **`telemetry`, on `consent`**: the telemetry starts collecting, and MetricKit's subscription starts, through `whenAllowed(.reporting)`, and every request goes through `uplink(.reporting, through:)`. Without `consent` it is refused `bad_telemetry`; it is the whole app's, each edition naming its own endpoint in `AppTelemetry.swift`.
- **The events generated, never written**: `agent-xcode telemetry` generates `TrackedEvent` from the plan, a function for each event with its properties typed and its initializer `fileprivate`, so an app's code names only an event of the plan; doctor's `telemetry_plan` holds the generated file to the plan, so a plan changed without the command fails the app's gate.
- **An inventory beside the plan**: `data-inventory.yaml` names what the app collects in App Store Connect's own kinds and purposes; every property the plan marks personal must be in its `fields`, so the privacy answers cannot miss one.
- **A queue kept across launches**: reports wait in a file and go in order, events in batches, so what was made offline is sent once the network is back; withdrawn, what was not sent is dropped rather than sent later.
- **The log stays on the device**: `LogBuffer` redacts each line as it is written and sends nothing; the user's feedback attaches it.

## Considered Options

- **A third-party analytics or crash SDK**: it starts from the app's entry, outside the consent's gate, and sends to someone else's backend; one in China needs its own disclosures.
- **Event names as strings**: a typo or an event the backend has no schema for would compile and be dropped there, unseen.
- **The endpoints in the plan**: the editions' backends are configuration of each edition's target, as their terms and their subscription groups are.

## Consequences

The skeleton is 18: `--with telemetry` writes the plan, the inventory, the package's `Telemetry` and `Diagnostics`, and each entry makes them from its consent, which with telemetry is made in the entry's `init()`. The slow gate's editions sample takes `telemetry`: its gate runs the host tests, and samples.sh sees an unplanned event fail to compile and a changed plan fail doctor until `agent-xcode telemetry` runs.
