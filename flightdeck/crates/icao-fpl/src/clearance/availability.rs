//! Whether an airport delivers departure clearances by data, and how to get one by voice.

use serde::{Deserialize, Serialize};

use crate::clearance::FrequencyKhz;

/// Where a pilot can obtain the clearance by voice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceContact {
    /// Facility name to ask for (e.g. `Dover Clearance Delivery`).
    #[serde(default)]
    pub facility: Option<String>,
    /// Radio frequency in kHz.
    #[serde(default)]
    pub frequency_khz: Option<FrequencyKhz>,
    /// Telephone number, for airports without radio coverage on the ground.
    #[serde(default)]
    pub phone: Option<String>,
}

/// Data-link clearance service at one airport. Every variant can carry the voice contact, because
/// a request that fails or expires leaves the pilot needing it as much as an airport without service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClearanceAvailability {
    /// Not known yet, or the provider could not be asked.
    Unknown {
        /// Voice alternative, if known.
        #[serde(default)]
        voice: Option<VoiceContact>,
    },
    /// The airport does not deliver clearances by data.
    NotOffered {
        /// Voice alternative, if known.
        #[serde(default)]
        voice: Option<VoiceContact>,
    },
    /// The airport delivers clearances by data.
    Offered {
        /// Voice alternative, if known.
        #[serde(default)]
        voice: Option<VoiceContact>,
    },
}

impl ClearanceAvailability {
    /// The voice contact known for the airport.
    #[must_use]
    pub const fn voice(&self) -> Option<&VoiceContact> {
        match self {
            Self::Unknown { voice } | Self::NotOffered { voice } | Self::Offered { voice } => {
                voice.as_ref()
            }
        }
    }
}

impl Default for ClearanceAvailability {
    fn default() -> Self {
        Self::Unknown { voice: None }
    }
}
