# The privacy declarations held to what the app does

The owner decided it (2026-12-04, for iMealAgent's production release): the privacy manifest declares each required-reason API the app calls, or the upload is refused (Apple, since 2024-05-01); China's edition lists the SDKs it really links, and links none whose data leaves the country. These are mechanical, so doctor holds them, each a rule of its own.

- **One manifest, `Apps/Shared/PrivacyInfo.xcprivacy`**, in every app target, written by `consent` and `auth`, whose code keeps its state in `UserDefaults`. It is the app's own (a seed): its reasons and its collected data are edited with the code that changes them, and doctor's `required_reason` and `collected_data` hold it to the Swift the app ships and to `data-inventory.yaml`. A test's code ships in no app, so it is not read.
- **What the manifest says it collects is derived from the inventory, as App Store Connect's privacy answers are**: one dictionary per kind of data, its items together. The manifest's names of the kinds and purposes have one home, beside the inventory's own (`CATEGORIES`, `PURPOSES`).
- **An SDK names the package it comes in, `package`**, the identity `Package.resolved` pins it by, so `sdk_inventory` matches the two without guessing from names; one whose name is its identity needs none, and an SDK no package of its own brings (WeChat's, inside the runtime) has none. A repository with no committed `Package.resolved` has nothing to hold the inventory to.
- **`[residency]` in `agent-xcode.toml`**: the editions kept in the country and the SDKs that send data abroad are the app's choices, and the record is where it keeps them; which edition links an SDK is the inventory's `editions`.
- **The purpose strings' languages are the String Catalog's**, the languages the app ships; their translations are in `InfoPlist.xcstrings` or a language's `InfoPlist.strings`.

## Considered Options

- **The manifest in the package's resources**: the package would carry a resource bundle for one file, and the data collected is the app's, not its logic's.
- **`overseas: true` on an SDK of the inventory**: the inventory is what the compliance page shows; which data may leave is a choice per edition, and both halves of it belong together.
- **Which targets of `project.yml` link a package**: doctor reads no target's dependencies yet, and the inventory already says each edition's SDKs, which `sdk_inventory` holds to what is pinned.

## Consequences

The skeleton is 23: `--with consent` and `--with auth` write the privacy manifest; `sdk-inventory.yaml` gives GoogleSignIn its `package`. An app made before carries none, and doctor names each call that needs it.
