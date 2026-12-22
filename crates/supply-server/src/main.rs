//! The `coingecko-supply` binary. Everything happens in
//! [`supply_server::bootstrap::run`].

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    supply_server::bootstrap::run().await
}
