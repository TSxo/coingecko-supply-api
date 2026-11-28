// SPDX-License-Identifier: MIT

pragma solidity ^0.8.24;

import { Script, console } from "forge-std/Script.sol";

import { SupplySink } from "../src/SupplySink.sol";
import { SupplyToken } from "../src/SupplyToken.sol";

/// @notice Deploys a SupplySink, then a SupplyToken that locks its allocation
/// in that sink.
contract DeploySupply is Script {
    /// @return sink    The deployed sink.
    /// @return token   The deployed token.
    function run() external returns (SupplySink sink, SupplyToken token) {
        vm.startBroadcast();
        sink = new SupplySink();
        token = new SupplyToken(address(sink));
        vm.stopBroadcast();

        console.log("SupplySink: ", address(sink));
        console.log("SupplyToken:", address(token));
    }
}
