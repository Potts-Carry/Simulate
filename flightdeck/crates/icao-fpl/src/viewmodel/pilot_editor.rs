//! Headless ViewModel & reducer for Pilot Profile / Contact Information editing (H-01).

use serde::{Deserialize, Serialize};

use crate::error::ValidationIssue;
use crate::identity::PilotProfile;

/// Editable state + derived validation view for the Pilot Profile editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilotProfileEditorState {
    /// Pilot profile being edited.
    pub profile: PilotProfile,
    /// Active validation issues (`H-01` missing name/phone/home base).
    pub issues: Vec<ValidationIssue>,
    /// True when all required filing contact fields are valid.
    pub can_save: bool,
    /// Formatted `pilotData` preview (`1..=200` chars).
    pub pilot_data_preview: String,
    /// Formatted Item 19 PIC preview (`1..=201` chars).
    pub pic_preview: Option<String>,
}

/// Actions dispatched by any thin UI (SwiftUI, Kotlin, WASM) to update [`PilotProfileEditorState`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum PilotProfileEditorAction {
    /// Replaces the entire profile (e.g. initial load).
    Load {
        /// Profile loaded from store.
        profile: PilotProfile,
    },
    /// Updates pilot full name.
    SetFullName {
        /// Pilot full name.
        value: String,
    },
    /// Updates pilot phone number.
    SetPhone {
        /// Pilot telephone number.
        value: String,
    },
    /// Updates home base identifier/name.
    SetHomeBase {
        /// Home base airport/identifier.
        value: String,
    },
    /// Updates optional home base phone.
    SetHomeBasePhone {
        /// Home base phone (empty clears).
        value: String,
    },
    /// Updates preferred local departure timezone offset & label.
    SetTimezone {
        /// Offset from UTC in minutes.
        offset_minutes: i32,
        /// Display label (e.g. `"EST"`, `"UTC"`).
        label: String,
    },
    /// Updates an external Flight Service account username (`provider_key`, e.g. `"fss"`).
    SetProviderAccount {
        /// Provider slot key.
        provider_key: String,
        /// Username (empty clears).
        username: String,
    },
}

impl PilotProfileEditorState {
    /// Initializes an editor state from `profile` and computes initial validation.
    #[must_use]
    pub fn new(profile: PilotProfile) -> Self {
        let mut state = Self {
            profile,
            issues: Vec::new(),
            can_save: false,
            pilot_data_preview: String::new(),
            pic_preview: None,
        };
        state.recompute();
        state
    }

    /// Applies `action` deterministically and recomputes derived validation & previews.
    #[must_use]
    pub fn reduce(mut self, action: PilotProfileEditorAction) -> Self {
        match action {
            PilotProfileEditorAction::Load { profile } => {
                self.profile = profile;
            }
            PilotProfileEditorAction::SetFullName { value } => {
                self.profile.contact.full_name = value;
            }
            PilotProfileEditorAction::SetPhone { value } => {
                self.profile.contact.phone = value;
            }
            PilotProfileEditorAction::SetHomeBase { value } => {
                self.profile.contact.home_base = value.trim().to_ascii_uppercase();
            }
            PilotProfileEditorAction::SetHomeBasePhone { value } => {
                let clean = value.trim().to_owned();
                self.profile.contact.home_base_phone = (!clean.is_empty()).then_some(clean);
            }
            PilotProfileEditorAction::SetTimezone {
                offset_minutes,
                label,
            } => {
                self.profile.preferred_tz_offset_minutes = offset_minutes;
                self.profile.preferred_tz_label = label;
            }
            PilotProfileEditorAction::SetProviderAccount {
                provider_key,
                username,
            } => {
                let trimmed = username.trim().to_owned();
                if trimmed.is_empty() {
                    self.profile.provider_accounts.remove(&provider_key);
                } else {
                    self.profile.provider_accounts.insert(provider_key, trimmed);
                }
            }
        }
        self.recompute();
        self
    }

    fn recompute(&mut self) {
        self.issues = self.profile.contact.validate_for_filing();
        self.can_save = self.issues.is_empty();
        self.pilot_data_preview = self.profile.contact.format_pilot_data();
        self.pic_preview = self.profile.contact.format_pic();
    }
}
