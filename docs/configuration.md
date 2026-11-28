# Configuration

Configuration is TOML, in `configuration/`, and is merged in layers, each
overriding the ones before:

1. `base.toml`: every setting, shared by all environments. The code has no
   defaults of its own, so this file is the one place a value is set.
2. `local.toml`, `staging.toml`, or `production.toml`: only what differs. The
   environment comes from `APP_ENVIRONMENT`, and defaults to `local`.
3. `APP_` environment variables, for single settings.

Startup fails with a clear error if a setting is missing or invalid, the refresh
interval, staleness limit, or shutdown timeout is zero, an excluded address is
listed twice, or the RPC is on a different chain from `blockchain.chain_id`.

## Sample Configuration

From `configuration/base.toml`:

```toml
token = "0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"   # the ERC-20 to report
shutdown_timeout = 25          # seconds to stop after a signal before exiting

[server]
host = "0.0.0.0"
port = 3000
stale_after = 3600             # seconds before /readyz reports stale data
request_timeout = 10           # seconds before a request gets 503
max_concurrent_requests = 256  # requests in flight before new ones get 503

[admin]                        # the /metrics listener, off the public port
host = "0.0.0.0"
port = 9090

[worker]
update_interval = 1200         # seconds between refreshes

[blockchain]
chain_id = 31337               # checked against the RPC at startup
rpc_url = "http://127.0.0.1:8545"
rpc_timeout = 30               # seconds per read, retries included
max_retries = 5                # for rate-limited and transient RPC errors
initial_backoff_ms = 500
compute_units_per_second = 330 # the RPC plan's budget, for the retry backoff

[[excluded_sources]]           # balances excluded from circulating supply
name = "Sink"
address = "0x5FbDB2315678afecb367f032d93F642f64180aa3"
```

## Environment Variables

You can override configuration values using environment variables with an `APP_`
prefix and a double underscore `__` separator for nested values. For example:

- `APP_ENVIRONMENT`: Environment to use (`local`, `staging`, or `production`).
- `APP_SERVER__PORT`: HTTP server port.
- `APP_SERVER__STALE_AFTER`: Seconds after which `/readyz` reports stale data.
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

`excluded_sources` is a list, so it can only be set in the TOML files: an
environment file that sets it replaces the whole list from `base.toml`.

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

The addresses are deterministic: both are deployed with
`contracts/script/DeploySupply.s.sol` from Anvil's first default account, so the
sink takes its first nonce and the token its second.

The state only needs rebuilding when the contracts change. From the repository
root, start a fresh chain that writes its state on exit:

```bash
anvil --dump-state deploy/anvil/state.json
```

Then, in another terminal, deploy the contracts, and stop Anvil with Ctrl+C:

```bash
forge script contracts/script/DeploySupply.s.sol --root contracts \
  --rpc-url http://127.0.0.1:8545 --broadcast \
  --unlocked --sender 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
```

To report a real token, set `token`, `blockchain.chain_id`,
`blockchain.rpc_url`, and `excluded_sources` in an environment file.
