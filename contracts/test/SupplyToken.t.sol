// SPDX-License-Identifier: MIT

pragma solidity ^0.8.24;

import { Test } from "forge-std/Test.sol";

import { IERC20Errors } from "@openzeppelin/contracts/interfaces/draft-IERC6093.sol";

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

    function test_RevertWhen_Constructor_SinkIsZeroAddress() public {
        vm.expectRevert(abi.encodeWithSelector(IERC20Errors.ERC20InvalidReceiver.selector, address(0)));
        new SupplyToken(address(0));
    }

    /// @dev Transfers move tokens between holders but never change the supply.
    function testFuzz_Transfer_PreservesTotalSupply(address to, uint256 amount) public {
        vm.assume(to != address(0));
        amount = bound(amount, 0, token.CIRCULATING_ALLOCATION());

        vm.prank(deployer);
        assertTrue(token.transfer(to, amount));

        assertEq(token.totalSupply(), TOTAL_SUPPLY);
    }

    /// @dev The sink has no functions and no fallback, so it has no code that
    /// could ever call the token: its balance can only grow.
    function test_Sink_HasNoFunctions() public {
        (bool success,) = address(sink).call(abi.encodeCall(token.transfer, (deployer, 1)));
        assertFalse(success);
    }
}
