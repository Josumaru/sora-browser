#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

pub mod error;
pub mod logging;
pub mod units;

/// Convenient re-exports for Sora crates.
pub mod prelude {
    pub use crate::error::{Error, Result};
    pub use crate::units::Px;
}
