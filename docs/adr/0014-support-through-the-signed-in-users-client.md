# Support through the signed-in user's client

The owner decided it (2026-12-04, for iMealAgent's production release): support is the app's own; the user sends feedback from inside the app, a screenshot and the diagnostic log attached when they choose; the operators read the tickets in the backend's CLI and answer in the app's inbox, with a push; the China edition also links WeChat's customer service. App Review asks that an app offer a way to reach support.

- **`support`, on `auth`**: the feedback and the inbox are the signed-in user's, sent by `AuthClient` with the access token. Without `auth` it is refused `bad_support`; it is the whole app's.
- **An attachment only when ticked**: `FeedbackForm.feedback` is what is sent, each attachment in it only while its box is ticked; picking a screenshot ticks its box, the log's never is until the user ticks it, and each box says what it attaches.
- **The backend holds what was read**: the inbox's unread count follows the backend's record, marked only once recorded, so each device shows the same.
- **Each edition its own way**: `AppSupport.swift` holds `appWeChatService` per edition, nil until an edition gives its link.

## Considered Options

- **The generated OpenAPI client for the support commands**, as the issue asked: the skeleton could then call only a command the backend's document holds, and neither sample's backend has one; the commands are the same in every backend, as the sessions' and the purchases' are, so the client writes them once ([ADR 0009](0009-accounts-through-the-backends-sessions.md)).
- **Feedback without an account**: the inbox needs a user to answer, and a ticket without one cannot be answered in the app.
- **The WeChat link only in an edition with `auth-cn`**: `add support` fills a file from the capability alone, so it would write it differently from `new`; every edition has the value, nil until given.

## Consequences

The skeleton is 19: `--with support` writes the package's `SupportServer`, `FeedbackForm` and `Inbox` with host tests, the feedback and inbox screens the account reaches, `AppSupport.swift`, render tests of both screens, and each entry keeping the inbox while signed in. Push registration is not written yet. The slow gate's editions sample takes `support`.
