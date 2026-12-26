set shell := ["bash", "-euo", "pipefail", "-c"]

# ==============================================================================
# Meta and Defaults
# ==============================================================================

image := "coingecko-supply"
version := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1`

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
    APP_ENVIRONMENT={{ environment }} cargo run --locked --package supply-server

# Runs a local Anvil chain and deploys the token and sink from the fixtures,
# for `just run`.
[group("dev")]
anvil:
    deploy/anvil/start.sh

# Formats the Rust code, TOML, Markdown, and the Solidity contracts.
[group("dev")]
fmt:
    cargo fmt --all
    taplo fmt
    rumdl fmt .
    cd contracts && forge fmt

# ==============================================================================
# Checks
# ==============================================================================

# Runs the local quality gate: formatting, dependency licences, Clippy, tests,
# and docs.
[group("check")]
qc: fmt-check deny clippy test test-doc doc

# Checks the Rust, TOML, and Markdown formatting without changing files.
[group("check")]
fmt-check:
    cargo fmt --all -- --check
    taplo fmt --check
    rumdl check .

# Checks dependency licences, banned crates, and sources against deny.toml.
# These change only with Cargo.lock, so they run with every check.
[group("check")]
deny:
    cargo deny --locked check bans licenses sources

# Checks dependencies against the RustSec advisory database.
[group("check")]
advisories:
    cargo deny --locked check advisories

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
    UPDATE_OPENAPI=1 cargo test --locked --package supply-http --test http openapi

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
            > "crates/supply-evm/tests/fixtures/$c.json"; \
    done

# Fails if the committed fixtures differ from a fresh build: run `just fixtures`.
[group("contracts")]
fixtures-check: fixtures
    git diff --exit-code -- crates/supply-evm/tests/fixtures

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

# Checks the running stack loaded its alerts, dashboard, and logs.
[group("deploy")]
observability-check:
    #!/usr/bin/env bash
    set -euo pipefail
    # check <what> <url> <jq filter that must hold>, retried for a minute.
    check() {
        for _ in $(seq 30); do
            if curl -fsS "$2" 2>/dev/null | jq -e "$3" >/dev/null 2>&1; then
                echo "ok: $1"
                return
            fi
            sleep 2
        done
        echo "failed: $1 ($2)" >&2
        exit 1
    }
    alerts=$(grep -c -- '- alert:' deploy/observability/alerts.yml)
    prometheus=http://localhost:9091/api/v1
    grafana=http://localhost:3001/api
    check "Prometheus scrapes the API" "$prometheus/query?query=up" \
        '.data.result | any(.metric.job == "coingecko-supply" and .value[1] == "1")'
    check "Prometheus loaded $alerts alerts" "$prometheus/rules" \
        "[.data.groups[].rules[]] | length == $alerts and all(.health == \"ok\")"
    check "Grafana loaded the dashboard" "$grafana/dashboards/uid/coingecko-supply" \
        '.dashboard.panels | length > 0'
    check "Loki has the API's logs, through Grafana" \
        "$grafana/datasources/proxy/uid/loki/loki/api/v1/label/service/values" \
        '.data | index("api") != null'
