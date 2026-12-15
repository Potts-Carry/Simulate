//! User identity, pilot contact information (`pilotData`), and authentication gate (H-01, H-03).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{AuthGateError, ValidationField, ValidationIssue};

/// Stable user account identifier binding pilot profiles, aircraft, and flight plans.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct UserId(String);

impl UserId {
    /// Creates a validated [`UserId`], rejecting empty or whitespace-only identifiers.
    ///
    /// # Errors
    ///
    /// Returns an error string if `raw` trims to empty.
    pub fn new(raw: impl Into<String>) -> Result<Self, String> {
        let trimmed = raw.into().trim().to_owned();
        if trimmed.is_empty() {
            return Err("User identifier must not be empty.".to_owned());
        }
        Ok(Self(trimmed))
    }

    /// Returns the raw user identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns a filesystem-safe directory slug for per-user partitioning.
    #[must_use]
    pub fn storage_slug(&self) -> String {
        let mut out = String::with_capacity(self.0.len());
        for ch in self.0.chars() {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                out.push(ch);
            } else {
                out.push('_');
            }
        }
        if out.is_empty() {
            "user".to_owned()
        } else {
            out
        }
    }
}

/// Pilot-in-Command contact information transmitted in `pilotData` and Item 19 PIC (audit H-01).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PilotContact {
    /// Full name of the pilot in command (required for filing).
    pub full_name: String,
    /// Pilot contact phone number (required for filing).
    pub phone: String,
    /// Aircraft/pilot home base identifier or name (required for filing).
    pub home_base: String,
    /// Optional home base telephone number.
    pub home_base_phone: Option<String>,
}

impl PilotContact {
    /// Validates required pilot contact fields, naming every missing item clearly (H-01).
    #[must_use]
    pub fn validate_for_filing(&self) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        if self.full_name.trim().is_empty() {
            issues.push(ValidationIssue::error(
                ValidationField::PilotName,
                "missing_pilot_name",
                "Pilot name is required before filing, amending, or activating a flight plan.",
            ));
        }
        if self.phone.trim().is_empty() {
            issues.push(ValidationIssue::error(
                ValidationField::PilotPhone,
                "missing_pilot_phone",
                "Pilot phone number is required before filing, amending, or activating a flight plan.",
            ));
        }
        if self.home_base.trim().is_empty() {
            issues.push(ValidationIssue::error(
                ValidationField::PilotHomeBase,
                "missing_home_base",
                "Aircraft home base is required before filing, amending, or activating a flight plan.",
            ));
        }
        let formatted = self.format_pilot_data();
        if formatted.len() > 200 {
            issues.push(ValidationIssue::error(
                ValidationField::PilotData,
                "pilot_data_too_long",
                "Pilot Contact Information exceeds the 200-character limit.",
            ));
        }
        issues
    }

    /// Formats `pilotData` (1–200 characters) including name, phone, home base, and optional base phone.
    #[must_use]
    pub fn format_pilot_data(&self) -> String {
        let mut parts = Vec::new();
        let name = self.full_name.trim();
        if !name.is_empty() {
            parts.push(name.to_owned());
        }
        let phone = self.phone.trim();
        if !phone.is_empty() {
            parts.push(phone.to_owned());
        }
        let base = self.home_base.trim();
        if !base.is_empty() {
            parts.push(format!("BASE {base}"));
        }
        if let Some(base_phone) = self.home_base_phone.as_deref() {
            let trimmed = base_phone.trim();
            if !trimmed.is_empty() {
                parts.push(format!("BASE TEL {trimmed}"));
            }
        }
        let joined = parts.join(" ");
        truncate_chars(&joined, 200)
    }

    /// Formats Item 19 `Pilot in Command` using space/colon characters (`1–201` chars).
    #[must_use]
    pub fn format_pic(&self) -> Option<String> {
        let name = sanitize_colon_space(&self.full_name);
        let phone = sanitize_colon_space(&self.phone);
        if name.is_empty() && phone.is_empty() {
            return None;
        }
        let combined = match (name.is_empty(), phone.is_empty()) {
            (false, false) => format!("{name}:{phone}"),
            (false, true) => name,
            (true, false) => phone,
            (true, true) => return None,
        };
        Some(truncate_chars(&combined, 201))
    }
}

/// Complete user-bound pilot profile persisted per account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PilotProfile {
    /// Owning user identifier.
    pub user_id: UserId,
    /// Pilot contact information (`pilotData`).
    pub contact: PilotContact,
    /// External flight-service account identifiers keyed by provider slot (e.g. `"fss"`).
    pub provider_accounts: BTreeMap<String, String>,
    /// Preferred local time zone offset from UTC in minutes (for departure entry).
    pub preferred_tz_offset_minutes: i32,
    /// Human-readable time zone label (e.g. `"America/New_York"` or `"EST"`).
    pub preferred_tz_label: String,
}

impl PilotProfile {
    /// Creates a new pilot profile bound to `user_id` with explicit empty contact defaults.
    #[must_use]
    pub fn new(user_id: UserId) -> Self {
        Self {
            user_id,
            contact: PilotContact::default(),
            provider_accounts: BTreeMap::new(),
            preferred_tz_offset_minutes: 0,
            preferred_tz_label: "UTC".to_owned(),
        }
    }
}

/// Authentication state enforced before briefings or flight-plan filings (audit H-03).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AuthSessionGate {
    /// Signed out — all briefing and filing requests must be refused locally.
    #[default]
    SignedOut,
    /// Signed in as `user_id` with optional UTC expiration timestamp.
    Authenticated {
        /// Authenticated account identifier.
        user_id: UserId,
        /// Optional UNIX epoch seconds when the credential expires.
        expires_at_unix: Option<i64>,
    },
}

impl AuthSessionGate {
    /// Verifies that an authenticated, non-expired session exists at `now_unix`.
    ///
    /// # Errors
    ///
    /// Returns [`AuthGateError::SignedOut`] or [`AuthGateError::CredentialExpired`].
    pub fn require_authenticated(&self, now_unix: i64) -> Result<&UserId, AuthGateError> {
        match self {
            Self::SignedOut => Err(AuthGateError::SignedOut),
            Self::Authenticated {
                user_id,
                expires_at_unix,
            } => {
                if let Some(exp) = expires_at_unix
                    && *exp <= now_unix
                {
                    return Err(AuthGateError::CredentialExpired);
                }
                Ok(user_id)
            }
        }
    }
}

fn sanitize_colon_space(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == ' ' || *ch == ':')
        .collect()
}

fn truncate_chars(raw: &str, max_chars: usize) -> String {
    raw.chars().take(max_chars).collect()
}
