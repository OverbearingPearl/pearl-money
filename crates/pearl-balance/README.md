# pearl-balance

What a house says is left, in money or credits.

A balance belongs to a house and an account or key, not to a model or a
protocol. The table of houses is keyed by house; a house with no published
balance endpoint stays silent instead of reporting zero. Vendors' units and
values are kept as the vendor said them: no currency conversion, no summing
two houses, and `scope` says whether the number covers an account or a key.

The crate exposes the pure endpoint/parse/fetch functions as well as the
optional background state (`Fetcher`, `Signal`, `Slot`, `BalanceState`) that a
live surface uses to keep the last good reading while refreshing.

Part of the [PEARL](https://github.com/OverbearingPearl/pearl-agent) family.

## In the family

- **Built on:** nothing from PEARL.
- **Used by:** `pearl-agent`, `pearl-money`, `pearl-ui`.
