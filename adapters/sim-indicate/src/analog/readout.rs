//! The fixed-width NAV display uses sixteen cells from a single static
//! alphabet. A change of frequency never rebuilds a texture.

use super::Input;
use sim_core::analog::{Panel, Tuning};

fn digit(n: u32) -> u8 {
    b'0' + (n % 10) as u8
}

impl Input {
    /// Sixteen ASCII characters in the range space through underscore.
    /// A chevron identifies which receiver the pilot is adjusting.
    #[must_use]
    pub fn readout(self, panel: &Panel) -> [u8; 16] {
        let [one, two] = panel.receivers;
        let nav = match self {
            Self::None => return [b' '; 16],
            Self::Nav1 => one,
            Self::Nav2 => two,
        };
        let active = if nav.selected { b'>' } else { b' ' };
        let [a, b, c, d, e, f] = match nav.tuning {
            Tuning::Off => return [b' '; 16],
            Tuning::Runway => *b"SIM RW",
            Tuning::Vhf(khz) => [
                digit(khz / 100000),
                digit(khz / 10000),
                digit(khz / 1000),
                b'.',
                digit(khz / 100),
                digit(khz / 10),
            ],
        };
        let [g, h, i, j] = if nav.ident == [0; 4] {
            *b"----"
        } else {
            nav.ident
                .map(|byte| if (32..96).contains(&byte) { byte } else { b' ' })
        };
        let crs = (nav.course_rad.to_degrees().round() as i32).rem_euclid(360) as u32;
        [
            active,
            a,
            b,
            c,
            d,
            e,
            f,
            b' ',
            g,
            h,
            i,
            j,
            b' ',
            digit(crs / 100),
            digit(crs / 10),
            digit(crs),
        ]
    }
}

#[test]
fn fixed_width_selected_station_and_loss() {
    use sim_core::analog::Receiver;
    let rx = Receiver {
        selected: true,
        tuning: Tuning::Vhf(108700),
        ident: *b"ILSQ",
        course_rad: 219_f32.to_radians(),
        ..Receiver::default()
    };
    let other = Receiver {
        tuning: Tuning::Vhf(111450),
        ..Receiver::default()
    };
    let p = Panel {
        receivers: [rx, other],
        ..Panel::default()
    };
    assert_eq!(Input::Nav1.readout(&p), *b">108.70 ILSQ 219");
    assert_eq!(Input::Nav2.readout(&p), *b" 111.45 ---- 000");
}
