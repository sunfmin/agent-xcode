How an app gives its users support: a feedback form whose attachments go only when the user ticks them, an inbox of support's replies and the backend's own messages with its unread count, and each edition's own way to reach support. Use it before an app takes feedback, shows messages from its operators, or adds a way to reach support.

## The client

- The backend is an agent-cli tool with the capability `support`, and agent-cli's `help support` is the contract, its one home: each verb's path, its body, its files and its answer, and the limits. The app keeps no copy of it; this topic says only how the app speaks it.
- Support is the signed-in user's: each feedback comes from them and the inbox holds their messages, so `support` builds on `auth` ([accounts](help:accounts)), and a user signed out reaches none of it. Its commands are the same in every backend, so `AuthClient` sends them with the access token, as it sends the sessions' and the purchases' ([purchases](help:purchases)), never through the client generated from the backend's document ([backend](help:backend)), which an app with `support` need not have.
- The package's `SupportServer` (`agent-xcode new --with support` writes it) is the backend as support sees it: `submit(_:)`, answering the ticket it opened; `inbox()`, the user's messages; and `markRead(_:)`. `AuthClient` is the device's; a test's is a fake.
- `FeedbackForm`, `@Observable`, is what the feedback screen reads: the user's `text`, the `screenshots` they picked (at most `screenshotsAtMost`, agent-cli's limit), which ticks `attachesScreenshots`, and `log`, the app's redacted log (with `telemetry`, `LogBuffer`'s lines, [telemetry](help:telemetry)), attached only once the user ticks `attachesLog`. `feedback` is exactly what `send(to:)` would send, each attachment there only while its box is ticked: each screenshot a file of its own, the log one text file, the diagnostics. Refused, the form stays, to be sent again.
- `Inbox`, `@Observable`, holds the user's messages, newest first, and `unread`. `start(for: account)` keeps them while its task runs (the entry's `.task` on the signed-in screen, so signing out forgets them), asked again every five minutes. The backend holds whether each was read: `read(_:)` marks it, then takes the messages as the backend holds them, so the count is the same on each device.
- Deleting the account ([accounts](help:accounts)) deletes the user's support with it, their tickets, files and inbox: the backend's `account delete` does it in its own transaction, by the call agent-cli's `help support` names, so the app sends nothing more.
- A push of a new message is the backend's to send, its `route` `inbox` ([push](help:push)); the inbox shows it at its next refresh.
- An app made from skeleton 24 or older sends feedback as JSON, which no backend of agent-cli's `support` takes: doctor's `support_contract` finds it, and `agent-xcode upgrade` rewrites each of its support files the app left as that skeleton wrote it.

## The screens

- `FeedbackScreen` (`Apps/Shared`): the message, screenshots picked with `PhotosPicker`, a box for each attachment saying what it attaches (the log's box its number of lines), and sending; sent, it thanks the user and says the answer comes in their messages.
- `InboxScreen`: each message's date and words, an unread one marked; opening it reads it. Empty, it says so.
- `SupportSection`, in the account screen: contacting support, the messages with how many are new, and the edition's own way, `appWeChatService`, the China edition's WeChat customer service link, in `Apps/Shared/AppSupport.swift` or each edition's `Apps/Editions/<edition>/AppSupport.swift`; nil, none is shown. App Review asks that an app offer a way to reach support.
- Their words are the catalog's, so `support` needs `l10n` and SwiftUI through `auth`; a native app writes its own on the same `FeedbackForm` and `Inbox`.
- What the feedback holds is the user's: with `telemetry`, list it in `data-inventory.yaml` as `customer_support`.

## The checks

- The package's tests hold the form and the inbox on the host against a fake backend that answers in agent-cli's shapes: the picked screenshots and the log go only while their boxes are ticked, each a file part of the feedback, nothing empty is sent, a refused feedback can be sent again, the unread count is the backend's, a read it refused stays unread, and signing out forgets the messages.
- The feedback form, its boxes ticked and unticked through accessibility, and the inbox, empty and holding a read and an unread message, are drawn by render tests across the matrix on each platform ([render](help:render)).
