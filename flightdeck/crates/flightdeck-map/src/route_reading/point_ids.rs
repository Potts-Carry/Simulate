//! Ids for the points that a reading brings into a route.

use crate::flight_plan::FlightPlanWaypoint;
use serde::{Deserialize, Serialize};

/// Hands out UUIDs that follow one another, starting from a random one that the caller gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PointIds(u128);

impl PointIds {
    /// Ids for the points of a caller that numbers them, starting at `first`.
    #[must_use]
    pub const fn numbered_from(first: u32) -> Self {
        Self(first as u128)
    }

    /// Reads the UUID to start from, or returns `None` when the text is not one.
    #[must_use]
    pub fn starting_at(uuid: &str) -> Option<Self> {
        let digits: String = uuid.chars().filter(|c| *c != '-').collect();
        let is_uuid = digits.len() == 32 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        is_uuid
            .then(|| u128::from_str_radix(&digits, 16).ok().map(Self))
            .flatten()
    }

    /// Gives every point without an id the next one.
    pub(super) fn name_new_points(&mut self, points: &mut [FlightPlanWaypoint]) {
        for point in points.iter_mut().filter(|point| point.id.is_empty()) {
            point.id = self.next_id();
        }
    }

    /// The next id, in the upper-case form that Swift and Kotlin callers compare.
    pub(super) fn next_id(&mut self) -> String {
        let digits = format!("{:032X}", self.0);
        self.0 = self.0.wrapping_add(1);
        let part = |range| digits.get(range).unwrap_or_default();
        format!(
            "{}-{}-{}-{}-{}",
            part(0..8),
            part(8..12),
            part(12..16),
            part(16..20),
            part(20..32)
        )
    }
}

impl TryFrom<String> for PointIds {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::starting_at(&text).ok_or_else(|| format!("'{text}' is not a UUID"))
    }
}

impl From<PointIds> for String {
    fn from(mut ids: PointIds) -> Self {
        ids.next_id()
    }
}
