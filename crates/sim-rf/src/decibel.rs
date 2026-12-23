//! Ratios and their decibels.

/// Decibels of a power `ratio`; a ratio of zero or less reads -3000 dB.
#[must_use]
pub fn to_db(ratio: f64) -> f64 {
    10.0 * libm::log10(ratio.max(1.0e-300))
}

/// The power ratio of `db` decibels.
#[must_use]
pub fn from_db(db: f64) -> f64 {
    libm::pow(10.0, db * 0.1)
}
