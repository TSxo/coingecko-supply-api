//! The ERC-20 functions the service calls, as an inline `sol!` interface.
//!
//! `#[sol(rpc)]` generates a typed contract binding for each one.

use alloy::sol;

sol! {
    #[sol(rpc)]
    interface IERC20 {
        function name() external view returns (string);
        function symbol() external view returns (string);
        function decimals() external view returns (uint8);
        function totalSupply() external view returns (uint256);
        function balanceOf(address account) external view returns (uint256);
    }
}
