//! Hands the radios of the panel to the display windows that Indicate writes. A change of
//! frequency never rebuilds a texture.

use indicate_instrument_analog::general_aviation::windows::{self, Distance, NavTuning, Window};
use sim_core::analog::{Panel, Receiver, Tuning};

use super::Input;

/// Metres in a nautical mile.
const METRES_PER_NM: f32 = 1_852.0;
/// Metres per second in a knot.
const M_S_PER_KNOT: f32 = METRES_PER_NM / 3_600.0;

impl Input {
    /// Sixteen ASCII characters in the range space through underscore.
    #[must_use]
    pub fn readout(self, panel: &Panel) -> Window {
        let [one, two] = panel.receivers;
        match self {
            Self::None => windows::DARK,
            Self::Nav1 => course_window(one),
            Self::Nav2 => course_window(two),
            Self::Adf => windows::adf(panel.adf.selected, panel.adf.khz, panel.adf.ident),
            Self::Dme => windows::dme(panel.dme.map(|dme| Distance {
                nm: dme.slant_m / METRES_PER_NM,
                knots: dme.closing_m_s.abs() / M_S_PER_KNOT,
            })),
        }
    }
}

fn course_window(nav: Receiver) -> Window {
    let tuning = match nav.tuning {
        Tuning::Off => return windows::DARK,
        Tuning::Runway => NavTuning::Label(*b"SIM RW"),
        Tuning::Vhf(khz) => NavTuning::Khz(khz),
    };
    let course_deg = (nav.course_rad.to_degrees().round() as i32).rem_euclid(360);
    windows::nav(nav.selected, tuning, nav.ident, course_deg as u32)
}
