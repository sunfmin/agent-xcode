How an app sells subscriptions: StoreKit 2 behind one client in the package, the backend the one judge of what the user may use, each transaction reported before it is finished, the App Store's own subscription store as the paywall, and StoreKitTest buying with no account. Use it before an app sells anything, shows a paywall, restores purchases or reads an entitlement.

## The judge

- The backend decides what the user may use: it verifies each transaction's JWS with Apple and answers every entitlement the user has. The device's `Transaction.currentEntitlements` is only a guess, shown until the backend answers, and only what StoreKit verified on the device.
- A subscription follows the user's Apple Account: restoring on another device, or after reinstalling, brings it back. Each purchase carries the signed-in user's id as its `appAccountToken`, a UUID (the id itself, or one made of its SHA-256), so the backend knows which account bought it.
- `purchase` builds on `auth` ([accounts](help:accounts)): the account is the user each purchase is tied to, and `AuthClient` (with its access token) the one client that reports.

## The client

- The package's `PurchaseClient` (`agent-xcode new --with purchase` writes it) is the App Store as the package sees it: `updates()` (`Transaction.updates`: renewals, refunds, Ask to Buy, a purchase on another device, one left unfinished), `purchase(_:appAccountToken:)`, `restore()` (`AppStore.sync`) and `currentEntitlements()`. `StoreKitPurchaseClient` is StoreKit 2's; a test's is a fake. Nothing else in the app calls StoreKit's purchase API.
- `EntitlementStore`, `@Observable`, is what the screens read: `products`, `isEntitled`, and `confirmed`, whether that is the backend's answer. `start(for: account)` keeps the signed-in user's entitlements while its task runs (the entry's `.task` on the signed-in screen, so signing out cancels it and forgets them): the device's guess at once, then the backend's answer, then each transaction as it comes.
- Each transaction is handed to the backend, then finished: never finished before. The backend unreachable, it stays unfinished, so StoreKit hands it again at the next launch, and the device's guess is shown meanwhile. A refund or a revocation comes as a transaction too, and the backend's answer takes the entitlement away.

## The paywall

- `Paywall` (`Apps/Shared`) wraps the App Store's own `SubscriptionStoreView` for the subscription group: it draws each plan's price, its period and its free trial as App Review asks (Guideline 3.1.2). The app hands it only the group's ID and its words: `appSubscriptionGroup`, in `Apps/Shared/AppPurchase.swift` or, with editions, each edition's `Apps/Editions/<edition>/AppPurchase.swift`, and the title and the message, keys of the String Catalog ([l10n](help:l10n)).
- Its footer, `PaywallFooter`, always shows restoring purchases (through the backend: `EntitlementStore.restore`, which reports each transaction the device holds), managing the subscription (the system's sheet on iOS, the App Store's subscriptions page on the Mac), closing the paywall, the terms of use and the privacy policy (`appPolicies`; with `consent`, the ones the user agreed to). A purchase made in it carries the user's `appAccountToken` and is reported like any other.
- The account screen reaches it ([accounts](help:accounts)). Its words are the catalog's, so `purchase` needs `l10n` and SwiftUI, as `auth` does; a native app writes its own on the same `EntitlementStore`.

## The backend's commands

Each `POST` with the access token, as agent-cli's request: `/purchase/report` (`{"command": "purchase", "verb": "report", "jws": <the transaction's JWS>}`) and `/purchase/entitlements` (`{"command": "purchase", "verb": "entitlements"}`), each answering `{"entitlements": [{"product", "expires"}]}`, `expires` in milliseconds since the epoch, `null` for good.

## The checks

- The package's tests hold the entitlements on the host against a fake App Store and a fake backend: the backend's answer wins over the device's, a purchase carries the user's token and is finished only once the backend has it, one the backend did not take stays unfinished, a refund takes the entitlement away, restoring reports what the device holds, and signing out forgets it all.
- On the iOS simulator, with no account and no dialog, StoreKitTest (`SKTestSession`) buys from `Tests/StoreKit/<Name>.storekit`, the StoreKit configuration that also runs the app's scheme: a purchase tied to the user and reported, restored to a backend that never saw it, and refunded. The session buys (`buyProduct`), as a store view, Ask to Buy or another device does, and the app gets it through `Transaction.updates`: StoreKit's in-app purchase waits, the first time a test process calls it, on a sheet no test answers, so the package's tests hold that call on a fake. Each test waits on the store's own change, not on a clock, and one whose backend answers after 21 s still passes; the first listener of a test process misses a purchase made soon after it starts, so the suite buys once per process until a listener gets one. The suite fails a test past three minutes, and the gate's `xcodebuild test` a test past five, rather than hold the simulator; the gate prints each failing test's messages from its result bundle. They are in the iOS render-test target, so the gate runs them.
- The paywall's footer, `PaywallFooter`, is drawn by render tests across the matrix on each platform, restoring through accessibility, its restore, manage, close, terms and privacy controls on screen ([render](help:render)); the store above it is the App Store's, drawn from an answer no render waits for, and a render that touched StoreKit before the StoreKit tests would leave them no test session.
