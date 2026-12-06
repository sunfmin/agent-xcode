How an app gives its users support: a feedback form whose attachments go only when the user ticks them, an inbox of the operators' replies and the system's messages with its unread count, and each edition's own way to reach support. Use it before an app takes feedback, shows messages from its operators, or adds a way to reach support.

## The client

- Support is the signed-in user's: each feedback comes from them and the inbox holds their messages, so `support` builds on `auth` ([accounts](help:accounts)), and a user signed out reaches none of it. Its commands are the same in every backend, so `AuthClient` sends them with the access token, as it sends the sessions' and the purchases' ([purchases](help:purchases)); the app's own commands stay the generated client's ([backend](help:backend)).
- The package's `SupportServer` (`agent-xcode new --with support` writes it) is the backend as support sees it: `submit(_:)`, answering the ticket, `inbox()` and `markRead(_:)`. `AuthClient` is the device's; a test's is a fake.
- `FeedbackForm`, `@Observable`, is what the feedback screen reads: the user's `text`, the `screenshot` they picked, which ticks `attachesScreenshot`, and `log`, the app's redacted log (with `telemetry`, `LogBuffer`'s lines, [telemetry](help:telemetry)), attached only once the user ticks `attachesLog`. `feedback` is exactly what `send(to:)` would send, each attachment there only while its box is ticked; refused, the form stays, to be sent again.
- `Inbox`, `@Observable`, holds the user's messages, newest first, and `unread`. `start(for: account)` keeps them while its task runs (the entry's `.task` on the signed-in screen, so signing out forgets them), asked again every five minutes. The backend holds whether each was read: `read(_:)` marks it only once the backend recorded it, so the count is the same on each device.
- A push of a new message is the backend's to send, its `route` `inbox` ([push](help:push)); the inbox shows it at its next refresh.

## The screens

- `FeedbackScreen` (`Apps/Shared`): the message, a screenshot picked with `PhotosPicker`, a box for each attachment saying what it attaches (the log's box its number of lines), and sending; sent, it thanks the user and says the answer comes in their messages.
- `InboxScreen`: each message's date and words, an unread one marked; opening it reads it. Empty, it says so.
- `SupportSection`, in the account screen: contacting support, the messages with how many are new, and the edition's own way, `appWeChatService`, the China edition's WeChat customer service link, in `Apps/Shared/AppSupport.swift` or each edition's `Apps/Editions/<edition>/AppSupport.swift`; nil, none is shown. App Review asks that an app offer a way to reach support.
- Their words are the catalog's, so `support` needs `l10n` and SwiftUI through `auth`; a native app writes its own on the same `FeedbackForm` and `Inbox`.
- What the feedback holds is the user's: with `telemetry`, list it in `data-inventory.yaml` as `customer_support`.

## The backend's commands

The backend is a tool agent-cli made `--with support`, and `agent-cli help support` is the one home of their paths, bodies and answers; the app sends a user's three, each with the access token. `submit(_:)` is `POST /support/feedback`, multipart: the command's JSON in the part `request`, the screenshot a part `screenshot` of its image type, the log the part `diagnostics`, `diagnostics.log`, each only when attached; it answers the ticket, `submitted`. `inbox()` is `/support/inbox`, its `messages` (`id`, `kind` `reply` or `system`, `ticket`, `text`, `at` in milliseconds since the epoch, `read`) turned newest first. `markRead(_:)` is `/support/read` with `"message"`, then the inbox again. The operators read, answer and close the tickets through the backend's own CLI, and its push carries a reply.

## The checks

- The package's tests hold the form and the inbox on the host against a fake backend: a picked screenshot and the log go only while their boxes are ticked, nothing empty is sent, a refused feedback can be sent again, the unread count is the backend's, a read it refused stays unread, signing out forgets the messages, and `AuthClient` sends agent-cli's support requests, each attachment a part only when the feedback holds it.
- The feedback form, its boxes ticked and unticked through accessibility, and the inbox, empty and holding a read and an unread message, are drawn by render tests across the matrix on each platform ([render](help:render)).
