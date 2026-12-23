//! The metrics the worker records after each refresh, for alerting on a stuck
//! or failing refresh loop.

use std::time::{Duration, UNIX_EPOCH};

use alloy_primitives::U256;
use alloy_primitives::utils::format_units;
use supply_core::domain::TokenSupply;
use supply_core::port::SupplyError;

/// Refreshes, labelled `outcome` (`success` or `failure`) and, for failures,
/// `reason`.
pub const SUPPLY_REFRESH_TOTAL: &str = "supply_refresh_total";

/// How long each refresh took, in seconds.
pub const SUPPLY_REFRESH_DURATION_SECONDS: &str = "supply_refresh_duration_seconds";

/// The bucket bounds of [`SUPPLY_REFRESH_DURATION_SECONDS`], in seconds: a few
/// RPC round trips, up to a minute of retries.
pub const SUPPLY_REFRESH_DURATION_BUCKETS: &[f64] =
    &[0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0];

/// Unix time of the last successful refresh's fetch. Alert when
/// `time() - supply_last_success_timestamp_seconds` grows too large.
pub const SUPPLY_LAST_SUCCESS_TIMESTAMP_SECONDS: &str = "supply_last_success_timestamp_seconds";

/// The block the last successful refresh read.
pub const SUPPLY_BLOCK_NUMBER: &str = "supply_block_number";

/// The total supply in whole tokens. A float, so for dashboards only; the API
/// serves the exact value.
pub const SUPPLY_TOTAL_TOKENS: &str = "supply_total_tokens";

/// The circulating supply in whole tokens. A float, so for dashboards only.
pub const SUPPLY_CIRCULATING_TOKENS: &str = "supply_circulating_tokens";

/// Records the outcome of one refresh that took `elapsed`.
pub fn record_refresh(result: &Result<TokenSupply, SupplyError>, elapsed: Duration) {
    metrics::histogram!(SUPPLY_REFRESH_DURATION_SECONDS).record(elapsed.as_secs_f64());

    match result {
        Ok(supply) => {
            metrics::counter!(SUPPLY_REFRESH_TOTAL, "outcome" => "success").increment(1);

            let fetched_at = supply
                .fetched_at()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();

            metrics::gauge!(SUPPLY_LAST_SUCCESS_TIMESTAMP_SECONDS).set(fetched_at);

            #[expect(
                clippy::cast_precision_loss,
                reason = "block numbers stay far below 2^53, so the conversion is exact"
            )]
            let block = supply.block_number() as f64;
            metrics::gauge!(SUPPLY_BLOCK_NUMBER).set(block);
            metrics::gauge!(SUPPLY_TOTAL_TOKENS).set(whole_tokens(supply, supply.total()));
            metrics::gauge!(SUPPLY_CIRCULATING_TOKENS)
                .set(whole_tokens(supply, supply.circulating()));
        }
        Err(error) => {
            metrics::counter!(
                SUPPLY_REFRESH_TOTAL,
                "outcome" => "failure",
                "reason" => reason(error),
            )
            .increment(1);
        }
    }
}

/// A short, fixed label for each error, so the `reason` label stays bounded.
const fn reason(error: &SupplyError) -> &'static str {
    match error {
        SupplyError::Upstream(_) => "upstream",
        SupplyError::NotReady => "not_ready",
        SupplyError::InvalidData(_) => "invalid_data",
        SupplyError::Storage(_) => "storage",
        SupplyError::BlockBehind { .. } => "block_behind",
        _ => "other",
    }
}

/// `amount` in whole tokens, as a float. Precision is lost beyond about 15
/// significant digits, which is fine for a dashboard.
fn whole_tokens(supply: &TokenSupply, amount: U256) -> f64 {
    format_units(amount, supply.decimals())
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use metrics_exporter_prometheus::PrometheusBuilder;
    use supply_core::domain::InvalidData;

    use super::*;

    /// Whole tokens, in base units, for an 18-decimal token.
    fn tokens(n: u64) -> U256 {
        U256::from(n) * U256::from(10u64).pow(U256::from(18u64))
    }

    /// Runs `f` against a fresh recorder and returns what it recorded.
    fn render(f: impl FnOnce()) -> String {
        let recorder = PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        metrics::with_local_recorder(&recorder, f);
        handle.render()
    }

    /// Fails, showing the whole output, unless `output` contains `expected`.
    #[track_caller]
    fn assert_contains(output: &str, expected: &str) {
        assert!(
            output.contains(expected),
            "missing {expected} in:\n{output}"
        );
    }

    #[test]
    fn records_a_successful_refresh() {
        let fetched_at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let supply = TokenSupply::new(tokens(4_242), tokens(4_200), 18, 123, fetched_at).unwrap();

        let output = render(|| record_refresh(&Ok(supply), Duration::from_millis(250)));

        assert_contains(&output, r#"supply_refresh_total{outcome="success"} 1"#);
        assert_contains(&output, "supply_last_success_timestamp_seconds 1700000000");
        assert_contains(&output, "supply_block_number 123");
        assert_contains(&output, "supply_total_tokens 4242");
        assert_contains(&output, "supply_circulating_tokens 4200");
    }

    #[test]
    fn records_a_failed_refresh_with_its_reason() {
        let error = InvalidData::ExcludedOverflow.into();

        let output = render(|| record_refresh(&Err(error), Duration::from_millis(250)));

        assert_contains(
            &output,
            r#"supply_refresh_total{outcome="failure",reason="invalid_data"} 1"#,
        );
        assert!(
            !output.contains("supply_last_success_timestamp_seconds"),
            "{output}"
        );
    }
}
