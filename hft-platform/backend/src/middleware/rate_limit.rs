//! Rate limiting middleware using Tower Governor

use std::time::Duration;
use tower_governor::{
    governor::GovernorConfigBuilder,
    GovernorLayer,
};

/// Create rate limiting middleware layer
/// Limits requests to prevent abuse
pub fn middleware() -> GovernorLayer<'static> {
    // Configure rate limiter: 100 requests per 60 seconds per IP
    let config = Box::new(
        GovernorConfigBuilder::default()
            .per_second(10)
            .burst_size(100)
            .key_extractor(
                tower_governor::key_extractor::SmartIpKeyExtractor::default()
            )
            .finish()
            .unwrap()
    );

    GovernorLayer { config }
}
