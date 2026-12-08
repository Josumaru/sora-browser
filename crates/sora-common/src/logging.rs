//! One-call tracing setup for Sora binaries and tests.

use tracing_subscriber::{EnvFilter, fmt};

/// Initializes the global tracing subscriber.
///
/// The filter is read from `RUST_LOG` and defaults to `info`. Calling this more
/// than once is safe: later calls are ignored because the global subscriber is
/// already installed.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).try_init();
}
