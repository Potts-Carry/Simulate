//! The output of a navigation receiver on the glass displays.
//!
//! The bar, the diamond and the distance are what the receiver measured. The displays never
//! work a deviation out from a position, so a station that is off the air, out of reach or
//! behind a hill takes its bar away.

use indicate_instrument_state::{
    HeadingReference, IdentStr, NavData, NavFacility, NavFromTo, NavScale, NavSequencing,
    NavSource, PositionIntegrity, PositionSource, Stamped,
};
use sim_core::analog::{Distance, Receiver, Sense, Tuning};

use super::METRES_PER_NM;

#[cfg(test)]
mod tests;

/// Dots at the end of a receiver's deviation scale.
const FULL_SCALE_DOTS: f32 = 2.0;
/// Lowest channel, kHz, that no localizer shares with the VORs.
const VOR_ONLY_KHZ: u32 = 112_000;

/// What the first navigation receiver and the distance measuring set beside it put out.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReceiverNavGuidance {
    /// The receiver.
    pub receiver: Receiver,
    /// The distance measuring set, while it has an answer.
    pub distance: Option<Distance>,
    /// Whether the receiver's course counts from magnetic north. Where the panel has no
    /// variation it counts from the local true north.
    pub magnetic: bool,
}

/// The nav group a receiver drives. It keeps the course arrow without a signal and takes the
/// deviation bar away. A receiver that is switched off drives nothing.
pub(super) fn receiver_nav(guidance: &ReceiverNavGuidance) -> Stamped<NavData> {
    let receiver = &guidance.receiver;
    let Some(facility) = facility(receiver) else {
        return Stamped::default();
    };
    let fromto = match receiver.sense {
        _ if receiver.right.is_none() => NavFromTo::Off,
        Sense::Off => NavFromTo::Off,
        Sense::To | Sense::Localizer => NavFromTo::To,
        Sense::From => NavFromTo::From,
    };
    Stamped {
        data: Some(NavData {
            source: NavSource::Nav1,
            course_rad: receiver.course_rad,
            course_reference: if guidance.magnetic {
                HeadingReference::Magnetic
            } else {
                HeadingReference::SimLocalTrue
            },
            // The bar is not drawn without a flag, but the group fails on a value that is
            // not a number.
            cdi_dots: receiver.right.unwrap_or_default() * FULL_SCALE_DOTS,
            fromto,
            // The needle points up at a path above. The diamond counts its dots downward.
            vdev_dots: receiver.up.map(|up| -up * FULL_SCALE_DOTS),
            dist_nm: guidance
                .distance
                .map(|dme| (f64::from(dme.slant_m) / METRES_PER_NM) as f32),
            to_ident: ident(&receiver.ident),
            from_ident: IdentStr::EMPTY,
            scale: match facility {
                NavFacility::Localizer => NavScale::Approach,
                _ => NavScale::Enroute,
            },
            facility,
            sequencing: NavSequencing::Sequencing,
            // A receiver is its own sensor: no position source stands behind it.
            position_source: PositionSource::None,
            position_integrity: PositionIntegrity::Normal,
        }),
        age_ms: Some(0.0),
    }
}

/// What the channel belongs to, which the receiver knows without a signal: localizers have
/// the odd tenths of a megahertz below 112 MHz.
fn facility(receiver: &Receiver) -> Option<NavFacility> {
    match receiver.tuning {
        Tuning::Off => None,
        Tuning::Runway => Some(NavFacility::Localizer),
        Tuning::Vhf(khz) if khz < VOR_ONLY_KHZ && (khz / 100) % 2 == 1 => {
            Some(NavFacility::Localizer)
        }
        Tuning::Vhf(_) => Some(NavFacility::Vor),
    }
}

/// The zero-padded identifier a receiver decoded, blank without one.
fn ident(padded: &[u8; 4]) -> IdentStr {
    core::str::from_utf8(padded)
        .ok()
        .and_then(|text| IdentStr::new(text.trim_end_matches('\0')).ok())
        .unwrap_or_default()
}
