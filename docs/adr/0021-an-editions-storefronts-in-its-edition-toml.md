# An edition's storefronts in its edition.toml

iMealAgent ships two editions and promises: "The overseas app is offered in every storefront but China mainland; the China app in China mainland alone." Set by hand in App Store Connect, a storefront that breaks it is seen by nobody. `store/<edition>/edition.toml`, already the home of the edition's app record, says them.

- **Two forms**: `storefronts`, these alone, or `storefronts_except`, every one but these, those Apple adds later included. An edition that gives neither keeps App Store Connect's availability, never read or changed.
- **Held and checked**: `push` makes the app's availability the storefronts the file says, and `status` answers them ready only when App Store Connect holds exactly that.
- **The storefronts Apple adds later, once the availability is set, are a person's**: Apple's API sets `availableInNewTerritories` when it creates an availability and has no request that changes it after (its specification 4.6.1, 2026-11). `push` changes the storefronts there are, and a finding names the person's step.
- **A storefront App Store Connect does not list is refused**: a misspelt exception would otherwise offer the edition where it must not be.

## Considered Options

- **A second `POST /v2/appAvailabilities` over a set availability**: undocumented, and it could only be tried on a live app's sale.
- **A script in the app that calls App Store Connect**: a second client of the API, and a second home for what an edition is.
