# Anvil Tests

The `anvil` test binary needs Foundry's `anvil` on `PATH`, which `nix develop`
provides. Each test starts its own Anvil node through alloy, deploys
`SupplySink` and `SupplyToken`, and runs the real `BlockchainClient`, providers,
and core tracker against it, storing into a small in-test repository: what the
service does in production, minus the network. `deploy()` returns a `Deployment`
that hands out providers sharing one client.

The contracts come from `fixtures/`: their ABI and bytecode, built from
`contracts/` by `just fixtures`. CI fails if the fixtures no longer match a
fresh build (`just fixtures-check`), so the tests always deploy the current
contracts.

Run them with `cargo test --package supply-evm --test anvil`.
