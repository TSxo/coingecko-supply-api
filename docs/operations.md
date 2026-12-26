# Operations

## Metrics

Prometheus metrics are served at `/metrics` on the admin port, 9090 by default,
which is separate from the public API port.

| Metric                                  | Type      | Labels                      | Meaning                                       |
| --------------------------------------- | --------- | --------------------------- | --------------------------------------------- |
| `http_requests_total`                   | counter   | `method`, `route`, `status` | Requests served.                              |
| `http_request_duration_seconds`         | histogram | `method`, `route`, `status` | Request latency.                              |
| `supply_refresh_total`                  | counter   | `outcome`, `reason`         | Refreshes, by success or failure reason.      |
| `supply_refresh_duration_seconds`       | histogram |                             | How long each refresh took.                   |
| `supply_last_success_timestamp_seconds` | gauge     |                             | Unix time of the last successful refresh.     |
| `supply_block_number`                   | gauge     |                             | The block the last refresh read.              |
| `supply_total_tokens`                   | gauge     |                             | Total supply in whole tokens, for dashboards. |
| `supply_circulating_tokens`             | gauge     |                             | Circulating supply in whole tokens.           |

`route` is the matched route, such as `/v1/total`, and every unmatched path is
counted as `unmatched`. `method` is a standard HTTP method, or `other`. So
neither label can grow without bound, whatever callers send. The supply gauges
are floats and lose precision on very large supplies; the API always serves the
exact value.

## Logs

Logs are JSON lines on stdout, one object per event, so any collector that reads
container output can ship them. Each line has `timestamp`, `level` (such as
`"INFO"` or `"ERROR"`), `target`, the event's fields, and the fields of its span
under `span`. A request is one line whose span holds its method, route, request
ID, status, and latency, and each refresh logs its block number or its error.
`RUST_LOG` sets the level.

## Observability Stack

The `observability` Compose profile runs the service with Prometheus, Loki,
Grafana Alloy, and Grafana, configured from `deploy/observability/`:

```bash
just observability
```

- Grafana at <http://localhost:3001> opens a provisioned dashboard: supply, time
  since the last refresh, request rate and p95 latency by route, refresh
  outcomes and duration, and the service's logs from Loki.
- Prometheus at <http://localhost:9091> scrapes the admin port and evaluates
  three alerts from `alerts.yml`: a stale or missing supply, failing
  refreshes, and the service being down.
- [Grafana Alloy](https://grafana.com/docs/alloy/), Grafana's telemetry
  collector, discovers the API container through the Docker socket, read-only,
  and ships its logs to Loki. It is unrelated to
  [alloy-rs](https://github.com/alloy-rs/alloy), the Ethereum library the
  service uses.

The stack is for local use: Grafana allows anonymous viewing, and its admin
password is `admin`.

## Production Considerations

The service handles stale data, upstream failures, and shutdown on its own, but
a public deployment still needs:

- **HTTPS**: CoinGecko only accepts HTTPS endpoints. Terminate TLS at a reverse
  proxy or load balancer.
- **Bot protection that lets CoinGecko through**: CoinGecko polls about every 30
  minutes, and says Cloudflare may flag its requests as automated. Allow
  requests with the `User-Agent` `Coingecko +https://coingecko.com/` and the
  header `X-Requested-With: com.coingecko`.
- **A reliable RPC**: the base configuration reads a local Anvil chain. Use an
  RPC provider with an SLA, and set `blockchain.rpc_url`.
- **Rate limiting**: the endpoints are cheap, since they read from memory, but a
  proxy-level limit still protects the service.
- **Alerting**: use the Prometheus rules in `deploy/observability/alerts.yml`.
  `SupplyStale` is the one that matters most: `/readyz` stays ready while the
  last good supply is served, however old, so staleness shows only in
  `supply_last_success_timestamp_seconds`. The alert also fires when the
  service is up but no refresh has succeeded since it started, when that
  metric does not exist yet.
