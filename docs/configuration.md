# Configuration

Configuration is TOML, in `configuration/`, and is merged in layers, each
overriding the ones before:

1. [`base.toml`](../configuration/base.toml): every setting except
   `excluded_sources`, shared by all environments. The code has no defaults of
   its own, so a setting that no layer gives a value stops the service at
   startup.
2. `local.toml`, `staging.toml`, or `production.toml`: what differs, and
   `excluded_sources`. The environment comes from `APP_ENVIRONMENT`, and
   defaults to `local`.
3. `APP_` environment variables, for single settings.

Startup fails with a clear error if a setting is missing or invalid, the refresh
interval, a timeout, `server.max_concurrent_requests`, or
`blockchain.compute_units_per_second` is zero, an excluded address is listed
twice, or the RPC is on a different chain from `blockchain.chain_id`.

## Environment Variables

You can override configuration values using environment variables with an `APP_`
prefix and a double underscore `__` separator for nested values. For example:

- `APP_ENVIRONMENT`: Environment to use (`local`, `staging`, or `production`).
- `APP_SERVER__PORT`: HTTP server port.
- `APP_SERVER__REQUEST_TIMEOUT`: Seconds before a request is answered with
  `503`.
- `APP_SERVER__MAX_CONCURRENT_REQUESTS`: Requests in flight before new ones are
  answered with `503`.
- `APP_ADMIN__PORT`: Port for `/metrics`.
- `APP_WORKER__UPDATE_INTERVAL`: Seconds between supply refreshes.
- `APP_BLOCKCHAIN__RPC_URL`: Blockchain RPC URL.
- `APP_BLOCKCHAIN__CHAIN_ID`: The chain the RPC must be on.
- `APP_BLOCKCHAIN__RPC_TIMEOUT`: Seconds a read may take, retries included.
- `APP_BLOCKCHAIN__COMPUTE_UNITS_PER_SECOND`: Your RPC plan's request budget.
- `APP_TOKEN`: Your token contract address.
- `APP_SHUTDOWN_TIMEOUT`: Seconds to finish shutting down before exiting.
- `RUST_LOG`: Logging level (e.g., `info`, `debug`).

`excluded_sources` is a list, so set it in the environment's TOML file.
`staging.toml` and `production.toml` ship without it, and the service does not
start until it is set: a default would publish a wrong circulating supply for
your token. If the whole supply circulates, set `excluded_sources = []`. To use
the published image, mount your file over `/app/configuration/production.toml`.

## Test Contracts

The default configuration reads two test contracts from
[`contracts/`](../contracts) on a local Anvil chain. `just anvil` starts it from
a committed state with both already deployed, and Compose boots from the same
state, so every local run reports the same exact numbers.

- **`SupplyToken`** is OpenZeppelin's ERC-20 with a fixed supply of 1,000,000
  tokens, all minted at deployment: 900,000 (`CIRCULATING_ALLOCATION`) to the
  deployer and 100,000 (`LOCKED_ALLOCATION`) to the sink.
- **`SupplySink`** is deliberately empty. It has no functions, so it can never
  call the token, and its balance models a locked allocation such as a treasury,
  which the API excludes from the circulating supply.

| Contract      | Anvil address                                |
| ------------- | -------------------------------------------- |
| `SupplyToken` | `0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512` |
| `SupplySink`  | `0x5FbDB2315678afecb367f032d93F642f64180aa3` |

`just anvil` and the Compose stack both start Anvil with
`deploy/anvil/start.sh`, which deploys the contracts from the committed
fixtures in `crates/supply-evm/tests/fixtures` each time the chain starts. CI
checks those fixtures against a fresh build of `contracts/`, so the local chain
always runs the current contracts.

The addresses are deterministic: both contracts are deployed from Anvil's first
default account, so the sink takes its first nonce and the token its second.

To deploy the contracts to another chain, use the Foundry script:

```bash
forge script contracts/script/DeploySupply.s.sol --root contracts \
  --rpc-url <RPC_URL> --broadcast --account <ACCOUNT>
```

To report a real token, set `token`, `blockchain.chain_id`,
`blockchain.rpc_url`, and `excluded_sources` in an environment file.
