# Development

## Toolchain

Rust is pinned in [`rust-toolchain.toml`](../rust-toolchain.toml), currently
1.100.0, and the same version is used by the Nix dev shell, CI, and the Docker
image. `nix develop` provides it together with `just` and `cargo-llvm-cov`.
Without Nix, rustup reads `rust-toolchain.toml` and installs the pinned version
on first use.

`rustfmt.toml` uses unstable options, for import grouping and comment wrapping,
that only a nightly rustfmt applies, so the Nix shell and CI take rustfmt from a
nightly pinned in `flake.lock`. Without Nix, use `cargo +nightly fmt`.

`just run`, `just test`, and the contract recipes need
[Foundry](https://getfoundry.sh/) for `anvil`, `cast`, and `forge`: the tests
start their own Anvil chains. Docker and Docker Compose are optional, for the
container workflow.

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

The Rust crates never read `contracts/` directly. The Anvil tests deploy the
committed ABI and bytecode in `apps/coingecko-supply/tests/fixtures`, so a plain
clone builds and tests the service, and CI fails if those artifacts no longer
match a fresh build of the contracts.

## Commands

Recipes are defined in the [`justfile`](../justfile); `just` lists them all.

| Command               | What it runs                                                    |
| --------------------- | --------------------------------------------------------------- |
| `just run`            | Runs the service against `just anvil`.                          |
| `just anvil`          | Runs the local Anvil chain, with the contracts deployed.        |
| `just fmt`            | Formats the Rust code and the contracts.                        |
| `just qc`             | The local gate: formatting, Clippy, tests, and docs.            |
| `just test`           | Every test, including those against a real Anvil chain.         |
| `just test-doc`       | The doc tests.                                                  |
| `just openapi`        | Regenerates `docs/openapi.json` after an API change.            |
| `just coverage`       | Test coverage with `cargo-llvm-cov`.                            |
| `just contracts`      | Formats, builds, lints, and tests the Solidity contracts.       |
| `just fixtures`       | Rebuilds the ABI and bytecode the Anvil tests deploy.           |
| `just fixtures-check` | Fails if those fixtures are out of date.                        |
| `just docker-build`   | Builds the Docker image, tagged with the crate version.         |
| `just compose`        | Runs the service and Anvil with Docker Compose.                 |
| `just observability`  | Adds Prometheus, Loki, Alloy, and Grafana to Compose.           |
| `just compose-check`  | Validates the Compose file.                                     |
| `just smoke`          | Checks the running service serves the exact circulating supply. |

The workspace denies `unsafe` code, broken doc links, `mod.rs` files, and
Clippy's `pedantic` and `nursery` groups; each exception is a focused
`#[expect]` with a reason. It warns on undocumented public items, which CI
treats as errors. Docs follow the standard rustdoc sections, `# Examples`,
`# Errors`, and `# Panics`, and the examples run as doc tests.

CI runs these same recipes inside the Nix dev shell, so a check that passes
locally under `nix develop` runs the same commands with the same tools in CI:
`qc`, and `contracts` and `fixtures-check`. A last job builds the Docker image
from the commit under test, starts the whole Compose stack with `compose-check`
first, and runs `smoke`.

## Project Structure

The [README](../README.md#architecture) explains the ports and adapters design
and the two-crate workspace. The layout:

```text
.
├── apps/coingecko-supply
│   ├── src
│   │   ├── adapter
│   │   │   ├── inbound
│   │   │   │   ├── admin       # The /metrics listener and AdminConfig.
│   │   │   │   ├── http        # Axum router, middleware, routes, and DTOs.
│   │   │   │   └── worker      # Periodic refresh, its metrics, and WorkerConfig.
│   │   │   └── outbound
│   │   │       ├── blockchain  # The alloy client, ERC-20 reads, and BlockchainConfig.
│   │   │       └── persistence # In-memory repository.
│   │   ├── bootstrap           # Wiring (app.rs), config, telemetry, and shutdown.
│   │   ├── lib.rs
│   │   └── main.rs             # Calls bootstrap::run.
│   └── tests                   # HTTP and Anvil integration tests (see its README).
├── crates/supply-core/src
│   ├── domain                  # Token, TokenSupply, Source, and SupplyError.
│   ├── port
│   │   ├── inbound             # TokenSupplyService: refresh and current.
│   │   └── outbound            # Supply provider, metadata provider, repository.
│   └── service                 # TokenSupplyTracker and circulating_supply.
├── configuration               # base.toml and per-environment overrides.
├── contracts                   # The test token and sink (Foundry).
├── deploy
│   ├── anvil                   # The local chain's state, with the contracts deployed.
│   └── observability           # Prometheus, Alloy, and Grafana configs for Compose.
├── compose.yaml                # The API, with an observability profile.
└── Dockerfile
```

