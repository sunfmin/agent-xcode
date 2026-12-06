# Support speaks agent-cli's support contract; upgrade takes a superseded seed left as written

Skeleton 24's client of support sent feedback as JSON, one screenshot in base64, and read answers no backend gave: its contract was written in agent-xcode's help, and the one backend built so far, an agent-cli tool, took several screenshots and a diagnostics file as files and answered otherwise. The owner decided (2026-12-06) that support is agent-cli's capability `support`, and its `help support` the one home of the contract.

- **The contract is agent-cli's**: `AuthClient`'s support calls send what agent-cli's `help support` says (feedback as `multipart/form-data`, each screenshot a part `screenshot`, the log the part `diagnostics`; the inbox oldest first; `read` by the message's id) and read its answers. agent-xcode's `help support` links to it and keeps no copy.
- **Not the generated client**: an app with `support` need not have `api`, and support's commands are the same in every backend, so `AuthClient` keeps sending them, as ADR 0014 decided.
- **Doctor names the older client**: `support_contract`, brought by skeleton 25, finds a source the app ships that sends `support/feedback` and never `multipart/form-data`; in an app at an older skeleton it is debt (ADR 0011).
- **Upgrade takes a superseded seed left as written**: every file of the client is a seed, which ADR 0006 has `upgrade` never write. A seed an older skeleton wrote and a newer one writes otherwise, held exactly as written (its hash, the app's name put back as `{{Name}}`, one of those the newer skeleton records), holds nothing of the app's, so `upgrade` writes the new one in its place. One the app changed stays, and doctor's finding stays with it.

## Considered Options

- **Make the client the skeleton's, headed**: an app already holding it as an unheaded seed is still left by `upgrade`, so the old seeds need recognising either way; and an app restyles its screens.
- **Keep skeleton 24's templates to recognise them**: their hashes are enough, and keep no second copy of code no app should take again.

## Consequences

The skeleton is 25. The slow gate serves a demo backend `agent-cli new --with support` made, and the support sample's package tests send it feedback through the app's `AuthClient`, have an operator's confirmed reply reach the inbox, and mark it read.
