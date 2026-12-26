# Deployment

## Docker Image

The image is built in stages with
[cargo-chef](https://github.com/LukeMathWalker/cargo-chef), so dependencies are
compiled in their own cached layer and only rebuild when `Cargo.toml` or
`Cargo.lock` change. It runs on `gcr.io/distroless/cc-debian13:nonroot`: no
shell or package manager, and a non-root user. TLS uses rustls, so there is no
OpenSSL.

```bash
just docker-build
docker run -p 3000:3000 -e APP_ENVIRONMENT=local coingecko-supply:0.5.0
```

The image has no shell, so it has no Docker `HEALTHCHECK`. Point your
orchestrator's liveness probe at `/livez` and its readiness probe at `/readyz`,
so an instance that has no supply yet gets no traffic and is not restarted.
Readiness does not fail on a stale supply, so an RPC outage cannot take every
instance out of rotation; alert on staleness instead (see
[Operations](operations.md)).

### Published Images

Pushing a version tag publishes `ghcr.io/tsxo/coingecko-supply` for amd64 and
arm64 (see `.github/workflows/release.yaml`). Each image carries an SBOM and
build provenance, which `docker buildx imagetools inspect` can show.

## Docker Compose

`compose.yaml` runs the whole system locally: the API and an Anvil chain that
deploys the [test contracts](configuration.md#test-contracts) from the
committed fixtures when it starts, at the addresses in `base.toml` and
`local.toml`. The API starts once they are deployed. It needs no public RPC, and
its numbers are exact.

```bash
just compose         # the API and Anvil
just smoke           # checks /v1/circulating is exactly 900000.000000000000000000
just observability   # adds Prometheus, Loki, Alloy, and Grafana
just observability-check   # checks they loaded their configs
just compose-down
```

The [observability stack](operations.md#observability-stack) is configured from
`deploy/observability/`: Prometheus's scrape config and alert rules, Alloy's log
shipping, and Grafana's data sources and dashboard. Loki runs on its image's own
single-process config.

CI runs the whole stack, observability included, on every pull request, with the
image built from the commit under test, and then runs `just smoke` and `just
observability-check`.

## Running It Elsewhere

- **Shutdown**: on SIGTERM the service stops accepting connections, finishes
  in-flight requests, and stops the worker, within `shutdown_timeout` (25
  seconds by default). Keep that below your orchestrator's grace period, such as
  Kubernetes' `terminationGracePeriodSeconds`, which defaults to 30.
- **Metrics**: scrape `/metrics` on the admin port (9090), and keep that port
  off the public network.
- **Replicas**: each instance refreshes on its own, so two instances make twice
  the RPC calls.

See [Operations](operations.md#production-considerations) for what a public
deployment needs.
