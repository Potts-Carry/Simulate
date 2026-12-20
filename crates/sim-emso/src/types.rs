//! Domain data types for `sim-emso`.

use serde::{Deserialize, Serialize};
use sim_geo::Geodetic;
use sim_oms::{ApertureGrant, ElementId, LinkChannelResponse, RfBandHz, SignalReport};
use sim_spacetime::{SimInstant, geodetic_serde, sim_instant_serde};

/// Force affiliation used to determine friendly vs hostile RF interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EmsoFaction {
    /// Blue / friendly force.
    Blue,
    /// Red / adversary force.
    Red,
    /// Neutral or civilian emitter/receiver.
    Neutral,
}

impl EmsoFaction {
    /// Returns `true` when two factions treat each other as hostile.
    #[must_use]
    pub const fn is_hostile_to(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Blue, Self::Red) | (Self::Red, Self::Blue)
        )
    }
}

/// Functional role of a simulated RF emitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EmitterKind {
    /// Active monostatic radar transmitter.
    Radar,
    /// In-band noise or barrage RF jammer.
    Jammer,
    /// GNSS L1/L2/L5 denial jammer.
    GnssJammer,
    /// GNSS position/velocity capture spoofer.
    GnssSpoofer,
    /// Tactical RF datalink transmitter.
    Datalink,
}

/// Configuration of a single RF emitter registered in [`crate::EmsoWorld`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmitterSpec {
    /// Unique OMS element identifier for this emitter.
    pub id: ElementId,
    /// Shared aperture identifier backing this emitter in the SAIF catalog.
    pub aperture_id: String,
    /// Owning force affiliation.
    pub faction: EmsoFaction,
    /// Functional emitter category.
    pub kind: EmitterKind,
    /// Current WGS84 geodetic position.
    #[serde(with = "geodetic_serde")]
    pub position: Geodetic,
    /// Instantaneous RF operating band.
    pub band: RfBandHz,
    /// Center carrier frequency in hertz.
    pub center_freq_hz: f64,
    /// Instantaneous signal bandwidth in hertz.
    pub bandwidth_hz: f64,
    /// Peak transmit power in dBm.
    pub tx_power_dbm: f64,
    /// Transmit antenna main-beam gain in dBi.
    pub tx_gain_dbi: f64,
    /// SAIF arbitration priority (higher preempts lower).
    pub priority: u8,
    /// Whether the emitter is actively radiating this step.
    pub active: bool,
    /// Optional spoof velocity drag magnitude in m/s (for [`EmitterKind::GnssSpoofer`]).
    pub spoof_drag_mps: Option<f64>,
    /// Optional spoof drag azimuth in degrees true north (for [`EmitterKind::GnssSpoofer`]).
    pub spoof_bearing_deg: Option<f64>,
}

/// Configuration of a platform receiver, ESM sensor, GNSS receiver, and radar target cross section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiverSpec {
    /// Unique OMS element identifier for this receiver/platform.
    pub id: ElementId,
    /// Shared aperture identifier used by this platform's RF front end.
    pub aperture_id: String,
    /// Owning force affiliation.
    pub faction: EmsoFaction,
    /// Current WGS84 geodetic position.
    #[serde(with = "geodetic_serde")]
    pub position: Geodetic,
    /// Tuned ESM/RF receive passband.
    pub band: RfBandHz,
    /// Receive antenna gain in dBi.
    pub rx_gain_dbi: f64,
    /// Receiver front-end noise figure in dB.
    pub noise_figure_db: f64,
    /// Instantaneous receiver bandwidth in hertz.
    pub bandwidth_hz: f64,
    /// Minimum SNR/SINR (dB) at which detection probability reaches 50%.
    pub min_snr_db: f64,
    /// Monostatic radar cross section (m^2) presented to hostile radars.
    pub rcs_m2: f64,
    /// Whether receiver hardware coordinates SAIF Jam Look-Thru blanking.
    pub supports_jam_look_thru: bool,
}

/// Closed-loop radar detection evaluation against a hostile target under jamming.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RadarTrackObservation {
    /// Observing radar emitter identifier.
    pub radar_id: ElementId,
    /// Target platform/receiver identifier.
    pub target_id: ElementId,
    /// One-way slant range in metres.
    pub range_m: f64,
    /// True-north bearing from radar to target in degrees `[0, 360)`.
    pub bearing_deg: f64,
    /// One-way propagation path loss (including diffraction/Earth curvature when applicable), dB.
    pub signal_loss_db: f64,
    /// Jammer-to-signal power ratio at the radar receiver in dB (`None` when unjammed).
    pub js_ratio_db: Option<f64>,
    /// Signal-to-interference-plus-noise ratio in dB.
    pub snr_db: f64,
    /// Analytic detection probability in `[0.0, 1.0]`.
    pub detection_probability: f64,
    /// Whether the radar declares a track (`detection_probability >= 0.5`).
    pub detected: bool,
    /// Whether SAIF `BlankingPulse` coordination was active for this radar window.
    pub blanking_applied: bool,
    /// Whether this radar was inhibited by a higher-priority SAIF `TransmitInhibit`.
    pub transmit_inhibited: bool,
}

/// Passive ESM intercept event emitted when a receiver detects a hostile radiation source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EsmInterceptEvent {
    /// Intercepting receiver identifier.
    pub receiver_id: ElementId,
    /// Intercepted emitter identifier.
    pub emitter_id: ElementId,
    /// Classified emitter kind.
    pub emitter_kind: EmitterKind,
    /// Intercepted center carrier frequency in hertz.
    pub center_freq_hz: f64,
    /// Intercepted signal bandwidth in hertz.
    pub bandwidth_hz: f64,
    /// Received signal power at the ESM antenna in dBm.
    pub rx_power_dbm: f64,
    /// True-north line-of-bearing from receiver to emitter in degrees `[0, 360)`.
    pub bearing_deg: f64,
    /// Slant range from receiver to emitter in metres.
    pub range_m: f64,
    /// Simulation master-clock timestamp of the intercept.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
}

impl EsmInterceptEvent {
    /// Converts this intercept into an OMS Tier 1 [`SignalReport`] suitable for CAL publication.
    #[must_use]
    pub fn to_signal_report(&self) -> SignalReport {
        SignalReport {
            signal_id: format!("esm:{}:{}", self.receiver_id.0, self.emitter_id.0),
            center_freq_hz: self.center_freq_hz,
            bandwidth_hz: self.bandwidth_hz,
            rx_power_dbm: self.rx_power_dbm,
            bearing_deg: self.bearing_deg,
        }
    }
}

/// Typed GNSS jamming/spoofing impairment hook consumable by `Navigate` and `sim-link`
/// (`Outage { sensor: Sensor::Gnss, .. }` / `Spoof { rate, bearing, .. }`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GnssImpairmentHook {
    /// Affected platform/receiver identifier.
    pub target_id: ElementId,
    /// Simulation master-clock timestamp.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// Normalized GNSS jamming intensity in `[0.0, 1.0]`.
    pub jamming_intensity: f64,
    /// Dominant in-band jammer-to-nominal-GNSS-signal ratio in dB, if jammed.
    pub jam_to_signal_db: Option<f64>,
    /// True when jamming crosses outage threshold (maps to `sim-link` `out=gnss:...`).
    pub outage_recommended: bool,
    /// True when a hostile spoofer captures the receiver (maps to `sim-link` `spoof=gnss:...`).
    pub spoof_recommended: bool,
    /// Spoof velocity drag in m/s when `spoof_recommended` is true.
    pub spoof_drag_mps: Option<f64>,
    /// Spoof drag bearing in degrees true north when `spoof_recommended` is true.
    pub spoof_bearing_deg: Option<f64>,
}

/// Output bundle returned by one deterministic step of [`crate::EmsoWorld`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmsoStepReport {
    /// Simulation timestamp of this step.
    #[serde(with = "sim_instant_serde")]
    pub at: SimInstant,
    /// SAIF shared-aperture grants produced by [`sim_oms::ApertureArbiter`].
    pub aperture_grants: Vec<ApertureGrant>,
    /// Number of grants requiring SAIF `BlankingPulse` coordination.
    pub blanking_pulses_issued: u64,
    /// Number of `TransmitInhibit` target directives issued.
    pub transmit_inhibits_issued: u64,
    /// Evaluated radar track observations.
    pub radar_observations: Vec<RadarTrackObservation>,
    /// Passive ESM intercept events generated this step.
    pub esm_intercepts: Vec<EsmInterceptEvent>,
    /// Per-receiver GNSS jamming/spoofing impairment hooks.
    pub gnss_impairments: Vec<GnssImpairmentHook>,
    /// RF link evaluations generated via [`sim_oms::LinkEmulatorPort`].
    pub link_evaluations: Vec<LinkChannelResponse>,
    /// Number of OMS `SignalReport` envelopes published to the CAL bus.
    pub cal_messages_published: u64,
}
