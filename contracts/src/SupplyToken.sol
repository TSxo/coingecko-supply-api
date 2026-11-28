// SPDX-License-Identifier: MIT

pragma solidity ^0.8.24;

import { ERC20 } from "@openzeppelin/contracts/token/ERC20/ERC20.sol";

/// @title SupplyToken
///
/// @author TSxo
///
/// @notice A fixed-supply ERC-20 with a known split between circulating and
/// locked tokens, for testing the supply API.
///
/// @dev The whole supply is minted at deployment and can never change:
/// - `CIRCULATING_ALLOCATION` to the deployer.
/// - `LOCKED_ALLOCATION` to `sink`, whose balance the API excludes.
///
/// The ERC-20 logic is OpenZeppelin's, unmodified. Minting to the zero address
/// reverts with its `ERC20InvalidReceiver` error.
contract SupplyToken is ERC20 {
    /// @notice Tokens minted to the deployer, in base units.
    uint256 public constant CIRCULATING_ALLOCATION = 900_000e18;

    /// @notice Tokens minted to the sink, in base units.
    uint256 public constant LOCKED_ALLOCATION = 100_000e18;

    /// @param sink The address that receives `LOCKED_ALLOCATION`.
    constructor(address sink) ERC20("Supply", "SUPPLY") {
        _mint(msg.sender, CIRCULATING_ALLOCATION);
        _mint(sink, LOCKED_ALLOCATION);
    }
}
