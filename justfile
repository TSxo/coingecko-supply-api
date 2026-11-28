set shell := ["bash", "-euo", "pipefail", "-c"]

# ==============================================================================
# Meta and Defaults
# ==============================================================================

image := "coingecko-supply"
version := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1`
anvil_state := "deploy/anvil/state.json"

# Display available recipes.
[group("meta")]
default:
    @just --list

# ==============================================================================
# Development
# ==============================================================================

# Runs the service with a configuration environment (local, staging, or production).
[group("dev")]
run environment="local":
    APP_ENVIRONMENT={{ environment }} cargo run --locked --package coingecko-supply

# Runs a local Anvil chain with the token and sink deployed, for `just run`.
[group("dev")]
anvil:
    anvil --chain-id 31337 --load-state "{{ anvil_state }}"

# Formats the Rust code and the Solidity contracts.
[group("dev")]
fmt:
    cargo fmt --all
    cd contracts && forge fmt

# ==============================================================================
# Checks
# ==============================================================================

# Runs the local quality gate: formatting, Clippy, tests, and docs.
[group("check")]
qc: fmt-check clippy test test-doc doc

# Checks the Rust formatting without changing files.
[group("check")]
fmt-check:
    cargo fmt --all -- --check

# Runs Clippy with warnings treated as errors.
[group("check")]
clippy:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Runs every test, including those against a real Anvil chain.
[group("check")]
test:
    cargo test --locked --workspace --all-targets --all-features

# Runs the doc tests.
[group("check")]
test-doc:
    cargo test --locked --workspace --doc --all-features

# Builds the docs and fails on rustdoc warnings.
[group("check")]
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --all-features --no-deps

# Regenerates docs/openapi.json from the code.
[group("check")]
openapi:
    UPDATE_OPENAPI=1 cargo test --locked --package coingecko-supply --test http openapi

# Reports test coverage.
[group("check")]
coverage:
    cargo llvm-cov --locked --workspace --all-features

# Generates and opens an HTML coverage report.
[group("check")]
coverage-html:
    cargo llvm-cov --locked --workspace --all-features --html --open

# ==============================================================================
# Contracts
# ==============================================================================

# Formats, builds, lints, and tests the Solidity contracts.
[group("contracts")]
contracts:
    cd contracts && forge fmt --check && forge build --sizes && forge lint && forge test

# Writes the ABI and bytecode the Anvil tests deploy, from a fresh build.
[group("contracts")]
fixtures:
    forge build --root contracts
    for c in SupplySink SupplyToken; do \
        jq '{abi: .abi, bytecode: .bytecode.object}' "contracts/out/$c.sol/$c.json" \
            > "apps/coingecko-supply/tests/fixtures/$c.json"; \
    done

# Fails if the committed fixtures differ from a fresh build: run `just fixtures`.
[group("contracts")]
fixtures-check: fixtures
    git diff --exit-code -- apps/coingecko-supply/tests/fixtures

# ==============================================================================
# Docker and Compose
# ==============================================================================

# Builds the Docker image, tagged with the crate version.
[group("deploy")]
docker-build:
    docker build --build-arg VERSION={{ version }} -t {{ image }}:{{ version }} .

# Runs the service and a local Anvil chain with Docker Compose.
[group("deploy")]
compose environment="local":
    APP_ENVIRONMENT={{ environment }} docker compose up --build

# Runs the Compose stack with Prometheus, Loki, Alloy, and Grafana.
[group("deploy")]
observability:
    docker compose --profile observability up --build

# Stops every Compose service, including the observability stack.
[group("deploy")]
compose-down:
    docker compose --profile observability down

# Validates the Compose file, including the observability profile.
[group("deploy")]
compose-check:
    docker compose --profile observability config --quiet

# Checks the running service serves the Anvil token's exact circulating supply.
[group("deploy")]
smoke:
    curl -fsS --retry 30 --retry-max-time 60 --retry-all-errors localhost:3000/v1/circulating | grep -x '{"result":"900000.000000000000000000"}'
