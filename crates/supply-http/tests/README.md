# HTTP Tests

The `http` test binary builds the real application router around a **stub
service** and sends requests in-process with `tower::ServiceExt::oneshot`, so
it needs no socket or chain. `common.rs` holds the helpers:

- `router_serving(supply)` returns a router whose service always reports
  `supply`, and `router_failing(|| error)` one whose service always fails.
- `fresh_supply()` and `stale_supply()` are the same supply, 4,242 total and
  4,200 circulating tokens, fetched now or two hours ago.
- `get(router, path)` and `send(router, request)` return the status, headers,
  and body.

So a test reads as its setup, one request, and its assertions:

```rust
let response = get(router_serving(stale_supply()), "/v1/total").await;

assert_eq!(response.status, StatusCode::OK);
```

| File            | What it checks                                                                        |
| --------------- | ------------------------------------------------------------------------------------- |
| `routes.rs`     | The supply and probe endpoints, error bodies, and caching headers.                    |
| `middleware.rs` | Request IDs, panics, timeouts, and load shedding, around small routes built for them. |
| `metrics.rs`    | Request metrics, and that the public router does not serve `/metrics`.                |
| `openapi.rs`    | The served spec, and that `docs/openapi.json` matches the code (`just openapi`).      |

`metrics.rs` installs one Prometheus recorder for the whole binary, because a
process can only have one. Its assertions look for specific label sets, so tests
running in parallel do not interfere.

Run them with `cargo test --package supply-http --test http`. The tests over a
real socket, which also run the real core, are in
[`supply-server/tests/socket.rs`](../../supply-server/tests/socket.rs), since
binding and shutdown belong to the binary.
