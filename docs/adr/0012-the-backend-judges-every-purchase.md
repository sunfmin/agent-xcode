# The backend judges every purchase

The owner decided it (2026-12-04, for iMealAgent's production release): subscriptions are its own, the backend the one source of what a user is entitled to; the paywall is the system's `SubscriptionStoreView` first; a subscription follows the Apple ID. App Review (Guideline 3.1.2) asks the paywall to offer restoring purchases, to link the terms and the privacy policy, and to state the renewal price and the trial clearly.

- **`purchase`, on `auth`**: each purchase carries the signed-in user's id as its `appAccountToken`, and `AuthClient`, with its access token, is the one client that reports it. Without `auth` it is refused `bad_purchase`; it is the whole app's, each edition naming its own subscription group.
- **StoreKit behind one protocol**: `PurchaseClient`, StoreKit 2's or a test's fake; the screens read only `EntitlementStore`.
- **Reported, then finished**: every transaction (a purchase, a renewal, a refund) goes to the backend's `purchase report` as its JWS, and is finished only once the backend answered; unreachable, it stays unfinished and StoreKit hands it again. The device's verified `currentEntitlements` are shown only until the backend answers.
- **The entitlements kept while signed in**: the entry runs `start(for: account)` in a `.task` of the signed-in screen, so signing out cancels it and forgets them.
- **The paywall's own footer**: `SubscriptionStoreView` draws the plans, prices and trials; beneath it the paywall draws restoring (through the backend), managing, closing, the terms and the privacy policy, whether the App Store answered or not, so its render tests see them.
- **StoreKitTest in the iOS render-test target**: `SKTestSession` needs a host app and a simulator, both of which that target has, and the gate runs it; the session buys (`buyProduct`) and the app gets each transaction through `Transaction.updates`: `Product.purchase` never returned the first time a test process called it on the leased simulator, holding it until it was ended. Each test has a time limit, and the app's gate gives each `xcodebuild test` one.

## Considered Options

- **Purchases without an account**: the backend would have no user to entitle; a subscription following the Apple ID is still restored onto whichever account signs in.
- **The device's entitlements as the answer**: a refund or a revocation the backend learns of from Apple would not reach the app, and a jailbroken device could claim any.
- **The store view's own restore and policy buttons**: its restore never reaches the backend, and before the App Store answers it draws neither, so no render test could hold them.

## Consequences

The skeleton is 15: `AuthClient.expectOK` is internal, for the entitlements' answers. The slow gate's editions sample takes `purchase`: both editions draw the paywall, and each runs StoreKitTest on the simulator with no account.
