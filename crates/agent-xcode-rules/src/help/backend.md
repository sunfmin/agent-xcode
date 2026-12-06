How an app talks to its backend: an agent-cli tool's `serve`, through a client generated from that tool's `help openapi`, never written by hand. Use it before an app calls a server, and before a backend's command changes.

## The contract

- The backend is an agent-cli tool with `serve` (`agent-cli help serve`): each command one `POST /<command>`, its body that command's own part of the tool's `Request`, its answer the tool's `Answer`, a refusal its `{"error", "faults"}` with a status from 400 up. Its `help openapi` derives an OpenAPI 3.1 document from those types each time it is asked. The backend's types are the contract's one home; the app keeps no second copy of them.
- The app holds the document it fetched, `Packages/<Name>Kit/Sources/<Name>Kit/openapi.json`, and `agent-xcode.toml` records it under `[api]`: `openapi`, where it came from (a URL as given, an absolute path made canonical, a relative path from the app's directory, so a document a backend in the same repository writes is found in every checkout), `version`, its `info.version`, and `fnv`, the hash of what was fetched. `agent-xcode new --with api --openapi <path-or-url>` and `agent-xcode add api --openapi <path-or-url>` write both.
- swift-openapi-generator parses no boolean schema, `true` or `false`, which OpenAPI 3.1 allows: `new`, `add api` and `api` refuse a document holding one, naming its place, and the backend writes `{}` there instead.
- swift-openapi-generator's plugin makes the client from that document at each build of the package (`openapi-generator-config.yaml` beside it: types and client, public); the generated Swift is never committed and never edited. Each command is a method of `Client` named by its path, `_sol_doctor` for `POST /doctor`, taking that command's own schema (`Components.Schemas.Doctor` for `doctor`) and answering `Operations.<command>.Output`, whose `.ok.body.json` is the `Answer`.
- `agent-xcode api` fetches the document again from where `[api]` records it (or from `--openapi`, which it then records), rewrites `openapi.json` and the record, and builds the package with its tests, `swift build --build-tests`: the client is generated again, and a field the backend renamed or removed fails that build wherever the app reads it, which the answer names. Fix the app's code, never the document.

## The transport

- The client calls through agent-xcode's runtime, its product `AgentXcodeHTTP`, pinned by the package to the commit `project.yml` pins: `Backend.client(server:token:)` in the package builds a `Client` on its `Transport`. No app writes its own `URLSession` code for its backend.
- `Transport` sends `Authorization: Bearer <token>` when the app's token closure answers one, asked again for each request; names each request by an `X-Request-ID` of its own, the same on its retries; gives up on a request its server leaves waiting past its `timeout` (30 s unless given); and sends an idempotent request (GET, HEAD, OPTIONS, PUT, DELETE, TRACE) again, up to `retries` more times (2 unless given), when the network failed or the server answered 502, 503 or 504. A `POST`, which every agent-cli command is, is sent once: it may have been done.
- A refusal is a Swift error: `Transport` throws `Refused`, its `status`, `error`, `requestID`, and `faults`, each with the backend's `code`, `message` and `fix`. The generated client wraps it in its `ClientError`; `Refused(error)` finds it there, and is nil for any other failure. The app decides what a refusal shows by its code, never by its message.

## Tests

- The package's tests may call the backend for real, on loopback, the way the app's gate starts it: its server's URL from the environment, never a host on the network. A test of what a screen does with an answer builds the `Answer` value itself, as the generated types allow.
- `gate.sh` passes `-skipPackagePluginValidation` to each `xcodebuild`, so the generator's plugin runs unattended.
