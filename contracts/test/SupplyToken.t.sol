// SPDX-License-Identifier: MIT

pragma solidity ^0.8.24;

import { Test } from "forge-std/Test.sol";

import { SupplySink } from "../src/SupplySink.sol";
import { SupplyToken } from "../src/SupplyToken.sol";

contract SupplyTokenTest is Test {
    uint256 internal constant TOTAL_SUPPLY = 1_000_000e18;

    address internal deployer;
    SupplySink internal sink;
    SupplyToken internal token;

    function setUp() public {
        deployer = makeAddr("deployer");

        vm.startPrank(deployer);
        sink = new SupplySink();
        token = new SupplyToken(address(sink));
        vm.stopPrank();
    }

    function test_Constructor_AllocatesTheWholeSupply() public view {
        assertEq(token.totalSupply(), TOTAL_SUPPLY);
        assertEq(token.balanceOf(deployer), token.CIRCULATING_ALLOCATION());
        assertEq(token.balanceOf(address(sink)), token.LOCKED_ALLOCATION());
        assertEq(token.CIRCULATING_ALLOCATION() + token.LOCKED_ALLOCATION(), TOTAL_SUPPLY);
    }

    function test_Metadata() public view {
        assertEq(token.name(), "Supply");
        assertEq(token.symbol(), "SUPPLY");
        assertEq(token.decimals(), 18);
    }

    /// @dev The sink has no functions and no fallback, so it has no code that
    /// could ever call the token: its balance can only grow.
    function test_Sink_HasNoFunctions() public {
        (bool success,) = address(sink).call(abi.encodeCall(token.transfer, (deployer, 1)));
        assertFalse(success);
    }
}
