How an app reports what happens in it: one tracking plan the app's typed events and the backend's schema are both made from, a data inventory of what is collected and why, MetricKit's diagnostics, and nothing collected or sent before the user agrees. Use it before an app tracks an event, sends a crash or a hang, changes what it collects, or attaches its log to feedback.

## The plan

- `tracking-plan.yaml`, at the app's root, is the one home of every event the app may send; the backend reads the same file for the schema it checks each report against and for its reports. A mapping `events` of each event's name to it:
  - `description`, what it means;
  - `properties`, a mapping of each property's name to its `type` (`string`, `int`, `double` or `bool`), its `description`, `personal` (`true` when it holds personal information) and, when it may be left out, `optional: true`;
  - `editions`, for an event only some editions track, a list of them, each an edition of `agent-xcode.toml`.
- A name, an event's or a property's, is lowercase words of letters and digits joined by `_`, starting with a letter, at most 64 characters (`photo_logged`, `meal_kind`); Swift names it in camel case (`photoLogged(mealKind:)`), and no two may name the same.
- `agent-xcode telemetry` generates from it `Packages/<Name>Kit/Sources/<Name>Kit/Telemetry/TrackedEvents.swift`: `TrackedEvent`, made only by a function for each event, its properties its typed parameters. An event the plan lacks, or a property of the wrong type, does not compile. The file is headed as generated and never edited: doctor's `telemetry_plan` finds it drifted until it is generated again from the plan.

## The inventory

- `data-inventory.yaml`, beside the plan, is what the app collects and sends off the device, the one record its App Store privacy answers and its privacy policy are written from: a list `data`, each item with `name`, `description`, `category` (App Store Connect's kind of data, in snake case: `product_interaction`, `crash_data`, `health`, `email_address`, …), `purposes` (`analytics`, `app_functionality`, `product_personalization`, `developers_advertising`, `third_party_advertising`, `other_purposes`), `linked_to_user`, `tracking`, `retention_days`, how long the backend keeps it, and `fields`, the plan's properties it holds as `<event>.<property>`.
- Each property the plan marks `personal` is in an item's `fields`, and each field is a property of the plan: `agent-xcode telemetry` refuses, and doctor finds, either one missing.

## The client

- The package's `Telemetry` (`agent-xcode new --with telemetry` writes it, on `consent`) collects only once the user agreed to reporting, and sends only through the consent's uplink ([privacy](help:privacy)): `track(_:)` drops an event before then, and one of an edition the app is not. Each report waits in a `ReportStore`, a file kept across launches, and goes in the order it was made: the events at the head of the queue in one batch of at most `batchSize`, each diagnostic alone, a `POST` to the endpoint's path of its verb, `<endpoint>/events` or `<endpoint>/diagnostic`, where an agent-cli backend serves each command ([backend](help:backend)), its body as What the backend receives, below, says. A request the network refuses stays first, sent again at the next flush, every 30 seconds once the user agreed; the user withdrawn, what was not sent is dropped.
- `appTelemetry` names the endpoint, `<backend>/telemetry`, and the edition each report carries: in `Apps/Shared/AppTelemetry.swift`, or each edition's `Apps/Editions/<edition>/AppTelemetry.swift`, so each edition reports to its own backend ([platforms](help:platforms)).
- `URLSessionUplink` sends no credential. The backend of an app `--with auth` serves reports only to a signed-in caller ([accounts](help:accounts)): the entry gives `Telemetry` an uplink of its own whose `send` hands the request to `account.client.send(_:)`, which carries the session's access token and refreshes it, and throws on a status that is not 2xx, as `URLSessionUplink` does. Signed out, `send` throws `signedOut`: a report made before sign-in waits in the queue, and goes at the first flush once there is a session.
- `Diagnostics` subscribes to MetricKit once the user agreed, and hands each diagnostic payload, crashes, hangs and exceeded resources, to the telemetry. `LogBuffer` keeps the newest log lines on the device, each redacted as it is written (email addresses, bearer tokens, long numbers), for a report of the user's feedback to attach ([support](help:support)); it sends nothing itself.

## What the backend receives

`POST <endpoint>/events`, with `Content-Type: application/json`:

```json
{"command": "telemetry", "verb": "events", "edition": "cn", "events": [{"name": "app_opened", "time": 1796732387600, "properties": {"platform": "ios"}}]}
```

`POST <endpoint>/diagnostic`:

```json
{"command": "telemetry", "verb": "diagnostic", "edition": "cn", "time": 1796732387600, "payload": {"crashDiagnostics": []}}
```

- `edition` is left out by an app of one edition. `time` is when the report was made, in milliseconds since 1970. `name` and the keys of `properties` are the plan's names, each value the JSON string, number or boolean of its `type`; an optional property not given is left out. `payload` is MetricKit's own JSON (`MXDiagnosticPayload.jsonRepresentation()`).
- The body names no user, no device and no report: who sent it is the request's access token, where the app's uplink sends one, and a batch whose answer was lost arrives again, the same.
- Any 2xx takes the request, its body unread. Any other status, a 4xx too, keeps it first in the queue, sent again at each flush with everything behind it waiting: the backend answers 2xx to a batch holding an event its plan lacks, and drops that event, rather than refuse the batch.
- The backend may have its plan before the app reports: doctor's `telemetry_plan` reads `tracking-plan.yaml` only in an app whose `agent-xcode.toml` lists `telemetry`. A `data-inventory.yaml` is held to the privacy manifest in any app (`collected_data`, [privacy](help:privacy)).

## The checks

- The package's tests hold the client on the host against a network that is offline until put online: before the user agrees, and after they decline, nothing is kept and the network is asked nothing; what was made offline is kept across a relaunch and sent in order once the network is back; the events go in batches, each diagnostic alone, each posted to the path of its verb and naming the edition and the typed properties; withdrawn, what was not sent is dropped; the log keeps its newest lines, redacted.
- Doctor holds the plan and the inventory to their formats, and the generated events to the plan (`telemetry_plan`), so the app's gate fails on a plan changed without `agent-xcode telemetry`.
