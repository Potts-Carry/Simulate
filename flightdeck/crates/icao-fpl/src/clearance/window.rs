//! When a departure clearance may be requested, relative to the proposed departure time.

use serde::{Deserialize, Serialize};

/// Request window limits. The defaults are the ones the FAA announced for Mobile Clearance; they are
/// data, not constants, because the service is not yet in national operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestWindowPolicy {
    /// Seconds before the proposed departure at which requests open.
    pub opens_before_departure_secs: i64,
    /// Seconds after the proposed departure at which requests close.
    pub closes_after_departure_secs: i64,
}

impl Default for RequestWindowPolicy {
    fn default() -> Self {
        Self {
            opens_before_departure_secs: 30 * 60,
            closes_after_departure_secs: 105 * 60,
        }
    }
}

impl RequestWindowPolicy {
    /// The window around a proposed departure time.
    #[must_use]
    pub const fn around(&self, proposed_departure_unix: i64) -> RequestWindow {
        RequestWindow {
            opens_at_unix: proposed_departure_unix.saturating_sub(self.opens_before_departure_secs),
            closes_at_unix: proposed_departure_unix
                .saturating_add(self.closes_after_departure_secs),
        }
    }
}

/// A request window. Both limits belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestWindow {
    /// First second at which a request is accepted (UTC UNIX seconds).
    pub opens_at_unix: i64,
    /// Last second at which a request is accepted (UTC UNIX seconds).
    pub closes_at_unix: i64,
}

/// Where a moment falls relative to a [`RequestWindow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowPosition {
    /// Before the window opens.
    Before,
    /// Inside the window, limits included.
    Open,
    /// After the window has closed.
    Closed,
}

impl RequestWindow {
    /// Classifies `now_unix` against this window.
    #[must_use]
    pub const fn position(&self, now_unix: i64) -> WindowPosition {
        if now_unix < self.opens_at_unix {
            WindowPosition::Before
        } else if now_unix <= self.closes_at_unix {
            WindowPosition::Open
        } else {
            WindowPosition::Closed
        }
    }
}
