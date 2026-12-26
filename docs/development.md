# Development

## Toolchain

Rust is pinned in [`rust-toolchain.toml`](../rust-toolchain.toml), currently
1.100.0, and the same version is used by the Nix dev shell, CI, and the Docker
image. `nix develop` provides every tool the recipes need except Docker: Rust,
`just`, Foundry, `cargo-deny`, `cargo-llvm-cov`, and the formatters. Without
Nix, rustup reads `rust-toolchain.toml` and installs the pinned version on first
use.

`rustfmt.toml` uses unstable options, for import grouping and comment wrapping,
that only a nightly rustfmt applies, so the Nix shell and CI take rustfmt, and
nothing else, from a nightly dated in `flake.nix`. TOML is formatted by Taplo
and Markdown by rumdl. Without Nix, use `cargo +nightly fmt`.

`just anvil`, `just test`, and the contract recipes use
[Foundry](https://getfoundry.sh/) for `anvil`, `cast`, and `forge`: the tests
start their own Anvil chains. `forge` downloads the Solidity compiler that
`contracts/foundry.toml` names on the first build. Docker and Docker Compose are
optional, for the container workflow.

## Contracts

`contracts/` is a Foundry project with the test token and sink. Its
dependencies, OpenZeppelin Contracts and forge-std, are shallow git submodules
pinned to tags in `contracts/foundry.lock`, and only work on the contracts needs
them:

```bash
git submodule update --init
just contracts       # format check, build, lint, and test
just fixtures        # rebuild the artifacts the Anvil tests deploy
```

The Rust crates never read `contracts/` directly. The Anvil tests, `just
anvil`, and the Compose stack all deploy the committed ABI and bytecode in
`crates/supply-evm/tests/fixtures`, so a plain clone builds, tests, and runs
the service, and CI fails if those artifacts no longer match a fresh build of
the contracts.

## Commands

Recipes are defined in the [`justfile`](../justfile); `just` lists them all.

| Command                    | What it runs                                                    |
| -------------------------- | --------------------------------------------------------------- |
| `just run`                 | Runs the service against `just anvil`.                          |
| `just anvil`               | Runs the local Anvil chain, with the contracts deployed.        |
| `just fmt`                 | Formats the Rust code, TOML, Markdown, and the contracts.       |
| `just qc`                  | Formatting, dependency licences, Clippy, tests, and docs.       |
| `just deny`                | Dependency licences, banned crates, and sources (cargo-deny).   |
| `just advisories`          | Dependencies against the RustSec advisory database.             |
| `just test`                | Every test, including those against a real Anvil chain.         |
| `just test-doc`            | The doc tests.                                                  |
| `just openapi`             | Regenerates `docs/openapi.json` after an API change.            |
| `just coverage`            | Test coverage with `cargo-llvm-cov`.                            |
| `just contracts`           | Formats, builds, lints, and tests the Solidity contracts.       |
| `just fixtures`            | Rebuilds the ABI and bytecode the Anvil tests deploy.           |
| `just fixtures-check`      | Fails if those fixtures are out of date.                        |
| `just docker-build`        | Builds the Docker image, tagged with the crate version.         |
| `just compose`             | Runs the service and Anvil with Docker Compose.                 |
| `just observability`       | Adds Prometheus, Loki, Alloy, and Grafana to Compose.           |
| `just compose-check`       | Validates the Compose file.                                     |
| `just smoke`               | Checks the running service serves the exact circulating supply. |
| `just observability-check` | Checks the running observability stack loaded its configs.      |

The workspace denies `unsafe` code, broken doc links, `mod.rs` files, and
Clippy's `pedantic` and `nursery` groups; each exception is a focused
`#[expect]` with a reason. It warns on undocumented public items, which CI
treats as errors. Docs follow the standard rustdoc sections, `# Examples`,
`# Errors`, and `# Panics`, and the examples run as doc tests.

CI runs these same recipes inside the Nix dev shell, so a check that passes
locally under `nix develop` runs the same commands with the same tools in CI:
`qc`, and `contracts` and `fixtures-check`. A last job builds the Docker image
from the commit under test, starts the whole Compose stack with `compose-check`
first, and runs `smoke` and `observability-check`.

`advisories` runs in its own workflow: monthly, and on changes to `Cargo.lock`
or `deny.toml`. A new advisory can fail it with no change to the code, so it
does not block every pull request. An advisory that cannot affect the service
is ignored in `deny.toml`, with the reason, until the dependency moves past it.

## Project Structure

The [README](../README.md#architecture) explains the ports and adapters design
and the four-crate workspace. The layout:

```text
.
├── crates
│   ├── supply-core/src
│   │   ├── domain              # Token, TokenSupply, Source, and InvalidData.
│   │   ├── port                # SupplyError, which every port returns.
│   │   │   ├── inbound         # QuerySupply and RefreshSupply.
│   │   │   └── outbound        # Supply and metadata providers, repository, and Clock.
│   │   └── service             # TokenSupplyTracker and circulating_supply.
│   ├── supply-evm
│   │   ├── src                 # The alloy client, ERC-20 reads, and BlockchainConfig.
│   │   └── tests               # Anvil tests and the contract fixtures.
│   ├── supply-http
│   │   ├── src                 # Axum router, middleware, routes, DTOs, and ServerConfig.
│   │   └── tests               # In-process router tests.
│   └── supply-server
│       ├── src
│       │   ├── adapter
│       │   │   ├── inbound
│       │   │   │   ├── admin   # The /metrics router and AdminConfig.
│       │   │   │   ├── listener.rs # Binds a socket and serves a router until shutdown.
│       │   │   │   └── worker  # Periodic refresh, its metrics, and WorkerConfig.
│       │   │   └── outbound
│       │   │       └── persistence # In-memory repository.
│       │   ├── bootstrap       # Wiring (app.rs), config, telemetry, and shutdown.
│       │   ├── lib.rs
│       │   └── main.rs         # The coingecko-supply binary: calls bootstrap::run.
│       └── tests               # The HTTP server over a real socket.
├── configuration               # base.toml and per-environment overrides.
├── contracts                   # The test token and sink (Foundry).
├── deploy
│   ├── anvil                   # Starts Anvil and deploys the contracts to it.
│   └── observability           # Prometheus, Alloy, and Grafana configs for Compose.
├── compose.yaml                # The API, with an observability profile.
├── deny.toml                   # cargo-deny: licences, sources, and advisories.
└── Dockerfile
```
