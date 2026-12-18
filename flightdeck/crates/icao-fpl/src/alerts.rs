//! Flight-plan webhook push notifications covering all 12 audited alert types (audit I-01).

use serde::{Deserialize, Serialize};

use crate::error::FplError;

/// All 12 operational and weather webhook alert categories required by audit criterion I-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FlightPlanAlertKind {
    /// Temporary Flight Restriction (`TFR`).
    Tfr,
    /// Airport or Runway Restriction (`AirportRunwayRestriction`).
    AirportRunwayRestriction,
    /// Convective SIGMET (`Convective SIGMET`).
    ConvectiveSigmet,
    /// Non-convective SIGMET (`SIGMET`).
    Sigmet,
    /// Weather Watch (`WeatherWatch`).
    WeatherWatch,
    /// Center Weather Advisory (`CenterWeatherAdvisory`).
    CenterWeatherAdvisory,
    /// AIRMET (`AIRMET`).
    Airmet,
    /// Aviation Weather Watch (`AviationWeatherWatch`).
    AviationWeatherWatch,
    /// Urgent Pilot Report (`UrgentPIREP`).
    UrgentPirep,
    /// Urgent Aircraft Report (`UrgentAIREP`).
    UrgentAirep,
    /// Combined Urgent PIREP/AIREP (`UrgentPIREPAIREP`).
    UrgentPirepAirep,
    /// Unmanned Aircraft System operating area (`UAS`).
    Uas,
}

impl FlightPlanAlertKind {
    /// Every supported alert type in canonical audit order.
    pub const ALL: [Self; 12] = [
        Self::Tfr,
        Self::AirportRunwayRestriction,
        Self::ConvectiveSigmet,
        Self::Sigmet,
        Self::WeatherWatch,
        Self::CenterWeatherAdvisory,
        Self::Airmet,
        Self::AviationWeatherWatch,
        Self::UrgentPirep,
        Self::UrgentAirep,
        Self::UrgentPirepAirep,
        Self::Uas,
    ];

    /// Canonical wire string from the I-01 specification.
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::Tfr => "TFR",
            Self::AirportRunwayRestriction => "AirportRunwayRestriction",
            Self::ConvectiveSigmet => "Convective SIGMET",
            Self::Sigmet => "SIGMET",
            Self::WeatherWatch => "WeatherWatch",
            Self::CenterWeatherAdvisory => "CenterWeatherAdvisory",
            Self::Airmet => "AIRMET",
            Self::AviationWeatherWatch => "AviationWeatherWatch",
            Self::UrgentPirep => "UrgentPIREP",
            Self::UrgentAirep => "UrgentAIREP",
            Self::UrgentPirepAirep => "UrgentPIREPAIREP",
            Self::Uas => "UAS",
        }
    }

    /// Operational severity banner tier used when surfacing webhook alerts in the EFB.
    #[must_use]
    pub const fn is_high_priority(self) -> bool {
        matches!(
            self,
            Self::Tfr
                | Self::AirportRunwayRestriction
                | Self::ConvectiveSigmet
                | Self::Sigmet
                | Self::UrgentPirep
                | Self::UrgentAirep
                | Self::UrgentPirepAirep
        )
    }

    /// Actionable pilot-facing handling description for each alert category.
    #[must_use]
    pub const fn handling_policy(self) -> &'static str {
        match self {
            Self::Tfr => "Highlight TFR boundary on map and alert pilot immediately.",
            Self::AirportRunwayRestriction => {
                "Warn pilot of departure/destination/alternate runway or airport closure."
            }
            Self::ConvectiveSigmet => {
                "Raise weather hazard banner and display convective polygon on route map."
            }
            Self::Sigmet => "Raise severe weather advisory banner and display SIGMET area.",
            Self::WeatherWatch => "Display severe weather watch notice along corridor.",
            Self::CenterWeatherAdvisory => "Display ARTCC Center Weather Advisory on corridor.",
            Self::Airmet => "Surface AIRMET hazard card in weather advisory list.",
            Self::AviationWeatherWatch => {
                "Surface Aviation Weather Watch advisory in flight-plan alerts."
            }
            Self::UrgentPirep => "Pin urgent pilot report along route with warning priority.",
            Self::UrgentAirep => "Pin urgent aircraft report along route with warning priority.",
            Self::UrgentPirepAirep => {
                "Pin combined urgent PIREP/AIREP report along route with warning priority."
            }
            Self::Uas => "Display active UAS operating notice near route or terminal.",
        }
    }

    /// Parses an incoming webhook alert type string, tolerating spacing and case differences.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let compact: String = raw
            .trim()
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .map(|ch| ch.to_ascii_uppercase())
            .collect();
        match compact.as_str() {
            "TFR" => Some(Self::Tfr),
            "AIRPORTRUNWAYRESTRICTION" => Some(Self::AirportRunwayRestriction),
            "CONVECTIVESIGMET" | "CONVECTIONSIGMET" => Some(Self::ConvectiveSigmet),
            "SIGMET" => Some(Self::Sigmet),
            "WEATHERWATCH" => Some(Self::WeatherWatch),
            "CENTERWEATHERADVISORY" => Some(Self::CenterWeatherAdvisory),
            "AIRMET" => Some(Self::Airmet),
            "AVIATIONWEATHERWATCH" => Some(Self::AviationWeatherWatch),
            "URGENTPIREP" => Some(Self::UrgentPirep),
            "URGENTAIREP" => Some(Self::UrgentAirep),
            "URGENTPIREPAIREP" => Some(Self::UrgentPirepAirep),
            "UAS" => Some(Self::Uas),
            _ => None,
        }
    }
}

/// Normalized webhook alert attached to a filed flight plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightPlanAlert {
    /// Unique alert identifier.
    pub alert_id: String,
    /// Provider flight-plan identifier this alert applies to.
    pub provider_plan_id: String,
    /// Recognized alert category.
    pub kind: FlightPlanAlertKind,
    /// Reception timestamp in UTC UNIX seconds.
    pub received_at_unix: i64,
    /// Plain-language alert summary.
    pub summary: String,
    /// Optional raw encoded advisory text.
    pub raw_text: Option<String>,
}

/// Incoming JSON webhook envelope decoded by [`parse_webhook_alert_json`].
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawWebhookEnvelope {
    #[serde(alias = "alert_id", alias = "id")]
    alert_id: Option<String>,
    #[serde(alias = "provider_plan_id", alias = "flightPlanId", alias = "planId")]
    provider_plan_id: String,
    #[serde(alias = "alert_type", alias = "type")]
    alert_type: String,
    #[serde(alias = "received_at_unix", alias = "timestamp")]
    received_at_unix: Option<i64>,
    #[serde(alias = "message", alias = "title")]
    summary: Option<String>,
    #[serde(alias = "raw_text", alias = "encodedText")]
    raw_text: Option<String>,
}

/// Parses a webhook JSON payload into a strongly typed [`FlightPlanAlert`].
///
/// # Errors
///
/// Returns [`FplError::InvalidAlert`] if the JSON is malformed or the alert type is unknown.
pub fn parse_webhook_alert_json(
    json_str: &str,
    default_now_unix: i64,
) -> Result<FlightPlanAlert, FplError> {
    let raw: RawWebhookEnvelope =
        serde_json::from_str(json_str).map_err(|err| FplError::InvalidAlert(err.to_string()))?;
    let kind = FlightPlanAlertKind::parse(&raw.alert_type).ok_or_else(|| {
        FplError::InvalidAlert(format!("Unknown alert type '{}'", raw.alert_type))
    })?;
    let received_at_unix = raw.received_at_unix.unwrap_or(default_now_unix);
    let summary = raw
        .summary
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| kind.wire_name().to_owned());
    let alert_id = raw
        .alert_id
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            format!(
                "{}-{}-{}",
                raw.provider_plan_id,
                kind.wire_name(),
                received_at_unix
            )
        });
    Ok(FlightPlanAlert {
        alert_id,
        provider_plan_id: raw.provider_plan_id.trim().to_owned(),
        kind,
        received_at_unix,
        summary,
        raw_text: raw.raw_text,
    })
}
