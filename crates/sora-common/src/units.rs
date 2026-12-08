//! Layout units and small geometric primitives.

use core::fmt;

/// A length in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Px(pub f32);

impl Px {
    /// The zero length.
    pub const ZERO: Self = Self(0.0);

    /// Returns the raw value.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl fmt::Display for Px {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}px", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Px;

    #[test]
    fn display_appends_unit() {
        assert_eq!(Px(12.0).to_string(), "12px");
        assert_eq!(Px::ZERO.get(), 0.0);
    }
}
