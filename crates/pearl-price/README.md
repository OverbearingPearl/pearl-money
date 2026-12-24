# pearl-price

What a model's tokens cost, before and after discounts.

A rate card is one snapshot of a vendor's prices with the conditions under
which each rate applied. No currency is converted and no two houses are summed.
An estimate carries `≈` tight against the amount; a number the endpoint
reported as money is bare. Currencies with a sign are written with one glyph
(`¥`, `$`); credits, which have no currency, are written without one. Amounts
take two significant figures, so `0.006962` reads `0.0070` and a small bill is
never rounded to zero. `rate_at` reads a bill's own stamp, so a peak-hour
charge keeps its peak rate when the window is drawn later.

## A card belongs to a house

A `Card` names the house whose money it prices. Matching a card to a row
requires both the house and the model: a DeepSeek row can never borrow
OpenRouter's USD list price for a similarly named model. Each house is read
from its own source:

- `deepseek` — its own `pricing.md`, in CNY, with Beijing-time peak hours
  (Mon-Fri 09:00-12:00 and 14:00-18:00, UTC+8) and separate cache-hit,
  cache-miss and output rates. Chinese public holidays cannot be evaluated at
  request time and are stated as a limitation.
- `openrouter` — the public `/api/v1/models`, in USD, used only for a row that
  speaks to OpenRouter.

The snapshot stores each parsed card with its provenance and checked-at
instant. A house with no card stays silent rather than guessing. A snapshot
without house attribution is refused, so an old OpenRouter-only file never
prices a DeepSeek row (ADR 99, ADR 101).

There is no refresh timer. `pearl price --allow-network` rewrites the snapshot
when a vendor changes its published rates; a launch only reads it. Peak and
night discounts need no refresh: they are rules inside the card and are
evaluated against the clock of each draw (ADR 99).

`pearl-price` also provides the shared `Usage` input and the formatting
helpers used by the CLI and the agent's spend lines.

Part of the [PEARL](https://github.com/OverbearingPearl/pearl-agent) family.

## In the family

- **Built on:** nothing from PEARL.
- **Used by:** `pearl-agent`, `pearl-chat`, `pearl-money`, `pearl-ui`.
