#!/bin/sh
# Starts a local Anvil chain and deploys SupplySink and SupplyToken to it, from
# the bytecode in crates/supply-evm/tests/fixtures. CI checks those fixtures
# against a fresh build of contracts/, so this chain always runs the current
# contracts. `just anvil` and the anvil service in compose.yaml both use it.
#
# Both contracts are deployed from Anvil's first default account, so the sink
# takes its first nonce and the token its second. That puts them at the
# addresses in configuration/base.toml and configuration/local.toml.
#
#   FIXTURES    The fixtures directory. Default: crates/supply-evm/tests/fixtures
#   ANVIL_HOST  The address Anvil listens on. Default: 127.0.0.1
set -eu

fixtures="${FIXTURES:-crates/supply-evm/tests/fixtures}"
deployer=0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
sink=0x5FbDB2315678afecb367f032d93F642f64180aa3
token=0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512

# Prints a contract's bytecode from its fixture, in the layout `just fixtures`
# writes. Plain sed, so the script needs nothing the Foundry image lacks.
bytecode() {
    code=$(sed -n 's/^ *"bytecode": "\(0x[0-9a-fA-F]*\)".*$/\1/p' "$fixtures/$1.json")
    if [ -z "$code" ]; then
        echo "No bytecode in $fixtures/$1.json" >&2
        exit 1
    fi
    echo "$code"
}

sink_code=$(bytecode SupplySink)
token_code=$(bytecode SupplyToken)

anvil --host "${ANVIL_HOST:-127.0.0.1}" --chain-id 31337 &
anvil_pid=$!

# Stop Anvil whenever this script stops: on Ctrl+C, `docker stop`, or a failed
# deploy.
trap 'kill "$anvil_pid" 2>/dev/null || true' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

tries=0
until cast block-number >/dev/null 2>&1; do
    tries=$((tries + 1))
    if [ "$tries" -gt 50 ]; then
        echo "Anvil did not start within 10 seconds" >&2
        exit 1
    fi
    sleep 0.2
done

cast send --unlocked --from "$deployer" --create "$sink_code" >/dev/null
cast send --unlocked --from "$deployer" --create "$token_code" \
    "constructor(address)" "$sink" >/dev/null

for address in "$sink" "$token"; do
    if [ "$(cast code "$address")" = "0x" ]; then
        echo "No contract at $address: the deployer's nonces were already used" >&2
        exit 1
    fi
done
echo "Deployed SupplySink at $sink and SupplyToken at $token"

wait "$anvil_pid"
