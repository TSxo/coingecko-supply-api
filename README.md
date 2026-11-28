# CoinGecko Supply API

[![CI](https://github.com/TSxo/coingecko-supply-api/actions/workflows/ci.yaml/badge.svg)](https://github.com/TSxo/coingecko-supply-api/actions/workflows/ci.yaml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](https://opensource.org/licenses/MIT)
[![Version](https://img.shields.io/github/v/tag/TSxo/coingecko-supply-api?label=version)](https://github.com/TSxo/coingecko-supply-api/tags)

A Rust service that reports an ERC-20 token's total and circulating supply in
the format
[CoinGecko asks for](https://support.coingecko.com/articles/7109559507-total-supply-circulating-supply-api-endpoint-requirement).
It reads the supply from any EVM chain, subtracts the balances of configured
addresses such as a treasury, and serves the result over a small JSON API.

## Features

- **CoinGecko format**: JSON endpoints for total and circulating supply, with
  every decimal place included.
- **Consistent reads**: the total supply and every excluded balance are read at
  one block, and subtracted with checked arithmetic.
- **Fails safe**: a refresh that fails or returns inconsistent data keeps the
  last good value, and no supply is reported before the first one succeeds.
- **Probes**: `/livez` for liveness and `/readyz` for fresh data.
- **Observable**: Prometheus metrics on a separate admin port, and structured
  JSON logs with a request ID on every request. A Compose stack with Prometheus,
  Loki, and Grafana shows both.
- **Deployable**: a multi-arch distroless image.
- **Runs end to end locally**: Docker Compose starts the API, a local Anvil
  chain, and the monitoring stack, and CI runs the same stack on every pull
  request.
- **Documented API**: an OpenAPI 3.1 spec, served at `/openapi.json` and checked
  against the code in CI.
- **Ports and adapters**: the supply rule lives in its own crate with no
  framework dependencies, tested on its own.
- **Load-aware**: successful responses are cacheable for a minute, and excess
  load is shed with `503` rather than queued.

## Quick Start

```bash
git clone https://github.com/TSxo/coingecko-supply-api.git
cd coingecko-supply-api

# With the Nix dev shell (provides Rust and just) and Foundry's Anvil:
nix develop
just anvil   # in one terminal
just run     # in another

# Or with Docker Compose, which starts Anvil too:
just compose
just observability   # with Prometheus, Loki, and Grafana
```

Every local run reads the [test contracts](docs/configuration.md#test-contracts)
from a local Anvil chain, so it needs no public RPC and reports exact numbers.

## API Endpoints

Once running, the service exposes the following endpoints:

| Endpoint              | Description                               | Example Response                          |
| --------------------- | ----------------------------------------- | ----------------------------------------- |
| `GET /v1/total`       | The total supply as JSON                  | `{"result":"1000000.000000000000000000"}` |
| `GET /v1/circulating` | The circulating supply as JSON            | `{"result":"900000.000000000000000000"}`  |
| `GET /openapi.json`   | The OpenAPI 3.1 description of this API   | JSON, also in `docs/openapi.json`         |
| `GET /livez`          | Liveness: the process is serving requests | `200 OK`                                  |
| `GET /readyz`         | Readiness: a fresh supply is available    | `200 OK` or `503 Service Unavailable`     |

Amounts are formatted from base units with every one of the token's decimal
places, so no precision is lost. CoinGecko asks for decimals to be included.

Until the first refresh succeeds, the supply endpoints and `/readyz` return
`503 Service Unavailable` rather than a supply of zero. After that, the supply
endpoints keep serving the last good value if a refresh fails, and `/readyz`
returns `503` once that value is older than `server.stale_after` seconds. Errors
have a JSON body, `{"error": "<message>"}`, that never includes internal details
such as RPC errors.

Successful supply responses carry `Cache-Control: public, max-age=60`; errors
are never cached. Once `server.max_concurrent_requests` are in flight, further
requests are answered at once with `503`.

Every response carries an `x-request-id` header. A caller's own ID is kept;
otherwise a UUID is generated. Each request is logged as one JSON line with its
method, route, request ID, status, and latency.

## Service Flow

1. At startup, the service checks that the RPC is on the configured chain,
   rejects an excluded address listed twice, and reads the token's metadata.
2. On each tick, the worker asks the core to refresh. The blockchain adapter
   reads the total supply and every excluded balance at one pinned block.
3. The core subtracts the excluded balances with checked arithmetic. If they
   overflow, exceed the total supply, or do not match the configured addresses,
   the refresh fails and the previous supply is kept.
4. The result is stored in memory, and the HTTP endpoints serve it.
5. On SIGTERM or Ctrl+C, one shared shutdown signal stops the HTTP server
   accepting connections, lets in-flight requests finish, and stops the worker
   after any refresh in progress. If that takes longer than `shutdown_timeout`
   (25 seconds by default), the process exits anyway.

## Architecture

The project follows the ports and adapters (hexagonal) pattern, as a Cargo
workspace of two crates, alongside the Solidity contracts it reads:

- `crates/supply-core`: the domain types, the ports, and the service. Its only
  dependencies are `alloy-primitives`, for `Address` and `U256`, and
  `thiserror`, so the compiler itself keeps HTTP, the blockchain client,
  storage, and configuration out of the core.
- `apps/coingecko-supply`: the adapters and `bootstrap`, the composition root
  that wires them to the core, plus the binary.
- `contracts`: the Solidity test token and sink the service reads on Anvil,
  locally, in Compose, and in the integration tests.

Errors cross the ports as `SupplyError`, which is `#[non_exhaustive]`, and the
HTTP adapter maps each variant to a status code. A domain newtype for addresses
and amounts would add conversions at every boundary without removing a real
dependency, since every adapter already uses alloy.

See [Development](docs/development.md#project-structure) for the full layout.

## Documentation

- [Configuration](docs/configuration.md): the TOML layers, every setting, and
  the test contracts.
- [Operations](docs/operations.md): metrics, logs, the observability stack, and
  production considerations.
- [Deployment](docs/deployment.md): the Docker image, Docker Compose, and
  running the service elsewhere.
- [Development](docs/development.md): the toolchain, commands, and project
  structure.

## License

MIT. See [LICENSE](LICENSE).

