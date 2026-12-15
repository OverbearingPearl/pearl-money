# pearl-money

The shared money workspace for the PEARL family: model prices and discounts,
account balances and credits, and a CLI over both.

This workspace contains:

- `pearl-price` — rate cards, conditional discounts, token bill estimates, and
  the local price snapshot.
- `pearl-balance` — published account/key balances and credits, per house.
- `pearl-money` — the CLI with `price` and `balance` subcommands.

## CLI

```sh
pearl-money price deepseek-chat --house deepseek
pearl-money price deepseek-chat --house deepseek --input-tokens 1000 --output-tokens 200
pearl-money balance --house deepseek
```

`price` reads the local snapshot managed by `pearl-agent price --allow-network`
(or `--prices <file>`); it never fetches a snapshot by itself. `balance`
resolves the house's key from the environment or `~/.authinfo` and asks the
house's published balance endpoint. Both accept `--json`.

Part of the [PEARL](https://github.com/OverbearingPearl/pearl-agent) family.
