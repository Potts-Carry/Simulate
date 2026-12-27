//! The speeds that [`super::EfbAutopilot`] flies, for the aircraft it flies.

use sim_pack::ResolvedAirspeedEnvelope;

const KT_TO_M_S: f64 = 0.514_444;
/// Approach speed that the guidance is laid out for, a C172's.
const LAID_OUT_APPROACH_M_S: f64 = 33.0;
/// Share of the flap limit speeds at which the flaps are extended.
const FLAP_MARGIN: f64 = 0.95;
/// Scale height of the air density in the lower atmosphere, metres.
const DENSITY_SCALE_HEIGHT_M: f64 = 9_600.0;

/// Speeds an aircraft needs that is faster than the one the guidance is laid out for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct FasterAircraft {
    approach_m_s: f64,
    clean_m_s: f64,
    part_flaps_m_s: f64,
    full_flaps_m_s: f64,
}

impl FasterAircraft {
    /// The needs of an aircraft with `envelope`, or `None` when the speeds as laid out do.
    pub(super) fn from_envelope(envelope: &ResolvedAirspeedEnvelope) -> Option<Self> {
        let vref_kt = envelope.vref_kt.unwrap_or(1.3 * envelope.vs0_kt);
        let approach_m_s = f64::from(vref_kt) * KT_TO_M_S;
        let clean_kt = envelope.vy_kt.unwrap_or(1.4 * envelope.vs1_kt);
        let part_flaps_kt = envelope.vfe_takeoff_kt.unwrap_or(envelope.vfe_kt);
        (approach_m_s > LAID_OUT_APPROACH_M_S).then(|| Self {
            approach_m_s,
            clean_m_s: f64::from(clean_kt) * KT_TO_M_S,
            part_flaps_m_s: f64::from(part_flaps_kt) * FLAP_MARGIN * KT_TO_M_S,
            full_flaps_m_s: f64::from(envelope.vfe_kt) * FLAP_MARGIN * KT_TO_M_S,
        })
    }
}

/// Speed over the ground for `laid_out_m_s` with the flaps up, at `height_m`.
pub(super) fn clean(faster: Option<FasterAircraft>, laid_out_m_s: f64, height_m: f64) -> f64 {
    faster.map_or(laid_out_m_s, |aircraft| {
        // The air is thinner up there, so the same indicated speed is a higher true one.
        let true_over_indicated = (height_m.max(0.0) / (2.0 * DENSITY_SCALE_HEIGHT_M)).exp();
        laid_out_m_s.max(aircraft.clean_m_s * true_over_indicated)
    })
}

/// Approach speed for `laid_out_m_s`.
pub(super) fn approach(faster: Option<FasterAircraft>, laid_out_m_s: f64) -> f64 {
    faster.map_or(laid_out_m_s, |aircraft| aircraft.approach_m_s)
}

/// The speeds below which the flaps go to two thirds and all the way down.
pub(super) fn flap_gates(faster: Option<FasterAircraft>) -> (f64, f64) {
    faster.map_or((47.0, 43.5), |aircraft| {
        (aircraft.part_flaps_m_s, aircraft.full_flaps_m_s)
    })
}

/// How much faster than laid out the approach is flown, `1.0` for the C172.
pub(super) fn ratio(faster: Option<FasterAircraft>) -> f64 {
    faster.map_or(1.0, |aircraft| {
        aircraft.approach_m_s / LAID_OUT_APPROACH_M_S
    })
}

/// Climb rate along the glide path, which a C172 needs no help with: at its speed the height
/// error alone holds it close enough.
pub(super) fn path_climb_m_s(
    faster: Option<FasterAircraft>,
    speed_m_s: f64,
    glidepath_rad: f64,
) -> f64 {
    faster.map_or(0.0, |_| -speed_m_s * glidepath_rad.tan())
}

/// The way that slowing down takes for `laid_out_m`: it grows with the square of the speed.
pub(super) fn way_to_slow_down_m(faster: Option<FasterAircraft>, laid_out_m: f64) -> f64 {
    laid_out_m * ratio(faster).powi(2)
}
