# Integration Tests

The service's integration tests are two separate test binaries. Unit tests live
next to the code they test, in each `src` file.

| Binary   | What it tests                                                       | Needs           |
| -------- | ------------------------------------------------------------------- | --------------- |
| `http/`  | The HTTP adapter: routes, middleware, metrics, OpenAPI, and sockets | Nothing         |
| `anvil/` | The blockchain adapters and a full refresh, against a real chain    | Foundry's Anvil |

```bash
just test                       # everything, including these
cargo test --test http          # one binary
cargo test --test anvil
```

## HTTP Tests

Most HTTP tests build the real application router around a **stub service** and
send requests in-process with `tower::ServiceExt::oneshot`, so they need no
socket or chain. `common.rs` holds the helpers:

- `router_serving(supply)` returns a router whose service always reports
  `supply`, and `router_failing(|| error)` one whose service always fails.
- `fresh_supply()` and `stale_supply()` are the same supply, 4,242 total and
  4,200 circulating tokens, fetched now or two hours ago.
- `get(router, path)` and `send(router, request)` return the status, headers,
  and body.

So a test reads as its setup, one request, and its assertions:

```rust
let response = get(router_serving(stale_supply()), "/readyz").await;

assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
```

| File            | What it checks                                                                        |
| --------------- | ------------------------------------------------------------------------------------- |
| `routes.rs`     | The supply and probe endpoints, error bodies, and caching headers.                    |
| `middleware.rs` | Request IDs, panics, timeouts, and load shedding, around small routes built for them. |
| `metrics.rs`    | Request metrics, and that `/metrics` is only on the admin listener.                   |
| `openapi.rs`    | The served spec, and that `docs/openapi.json` matches the code (`just openapi`).      |
| `socket.rs`     | The real server on a free port, over TCP, through to graceful shutdown.               |

`socket.rs` is the one place that runs the real core: a `TestServer` wires the
real `TokenSupplyTracker` and in-memory repository to `MockSupply`, a provider
that reports a fixed snapshot instead of reading a chain.

`metrics.rs` installs one Prometheus recorder for the whole binary, because a
process can only have one. Its assertions look for specific label sets, so tests
running in parallel do not interfere.

## Anvil Tests

Each test starts its own Anvil node through alloy, deploys `SupplySink` and
`SupplyToken`, and runs the real `BlockchainClient`, providers, and core tracker
against it: what the service does in production, minus the network. `deploy()`
returns a `Deployment` that hands out providers sharing one client.

The contracts come from `fixtures/`: their ABI and bytecode, built from
`contracts/` by `just fixtures`. CI fails if the fixtures no longer match a
fresh build (`just fixtures-check`), so the tests always deploy the current
contracts.

