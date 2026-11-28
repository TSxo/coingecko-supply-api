// SPDX-License-Identifier: MIT

pragma solidity ^0.8.24;

/// @title SupplySink
///
/// @author TSxo
///
/// @notice Holds tokens that are out of circulation.
///
/// @dev Deliberately empty: with no functions, nothing can move a token out
/// once it arrives, so its balance models a locked allocation, such as a
/// treasury or vesting reserve. The supply API excludes its balance from the
/// circulating supply. For testing the API only.
contract SupplySink { }
