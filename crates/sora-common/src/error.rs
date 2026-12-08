//! The shared error type used across Sora crates.

use thiserror::Error;

/// The shared result alias.
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// The top-level error for Sora operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// A network operation failed.
    #[error("network error: {0}")]
    Network(String),

    /// A document could not be parsed.
    #[error("parse error: {0}")]
    Parse(String),

    /// A GPU / surface operation failed.
    #[error("gpu error: {0}")]
    Gpu(String),

    /// A layout computation failed.
    #[error("layout error: {0}")]
    Layout(String),

    /// An operation is not yet implemented.
    #[error("not implemented: {0}")]
    Unimplemented(&'static str),
}
