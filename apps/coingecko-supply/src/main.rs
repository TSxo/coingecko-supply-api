//! The `coingecko-supply` binary. Everything happens in
//! [`coingecko_supply::bootstrap::run`].

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    coingecko_supply::bootstrap::run().await
}
