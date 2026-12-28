//! Shifted cockpit keys for the two 172S installations. Configured flight
//! bindings take priority. Release momentaries even if Shift came up first.

use sim_core::analog::auxiliary::Switches;
use winit::keyboard::KeyCode;

use crate::flight::Flight;
use crate::vehicles::FreeFlightVehicle;

/// What a key works with Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    GloveBox,
    /// The clock's three buttons.
    Environment,
    Select,
    Control,
    Dim,
    Test,
    Master,
    Alternator,
    Avionics,
    /// Failure of the left or the right vacuum pump.
    LeftPump,
    RightPump,
    /// The reference mark of the exhaust temperature.
    PeakDown,
    PeakUp,
}

/// The keys taken with Shift. Those of fitted avionics are asked first, so a key in both
/// lists would never reach this one.
pub(crate) const KEYS: [(KeyCode, Work); 13] = [
    (KeyCode::KeyO, Work::GloveBox),
    (KeyCode::Digit1, Work::Environment),
    (KeyCode::Digit2, Work::Select),
    (KeyCode::Digit3, Work::Control),
    (KeyCode::Digit4, Work::Dim),
    (KeyCode::Digit5, Work::Test),
    (KeyCode::Digit6, Work::Master),
    (KeyCode::Digit7, Work::Alternator),
    (KeyCode::Digit8, Work::Avionics),
    (KeyCode::Digit9, Work::LeftPump),
    (KeyCode::Digit0, Work::RightPump),
    (KeyCode::BracketLeft, Work::PeakDown),
    (KeyCode::BracketRight, Work::PeakUp),
];

/// Queue a shifted control for the selected installation.
pub(crate) fn key(
    flight: &mut Flight,
    code: KeyCode,
    shift: bool,
    pressed: bool,
    repeat: bool,
) -> bool {
    let Some((_, work)) = KEYS.into_iter().find(|(key, _)| *key == code) else {
        return false;
    };
    if pressed && !shift {
        return false;
    }
    if work == Work::GloveBox {
        return shift && glove_box(flight, pressed && !repeat);
    }
    let momentary = matches!(
        work,
        Work::Environment | Work::Select | Work::Control | Work::Test
    );
    let electric = matches!(work, Work::Master | Work::Alternator | Work::Avionics);
    let has_it = flight.conventional_panel() || (electric && flight.conventional_supply());
    if !has_it || !(pressed || momentary) {
        return false;
    }
    if !repeat || matches!(work, Work::PeakDown | Work::PeakUp) {
        flight.update_system_controls(|sys| switch(&mut sys.auxiliary, work, pressed));
    }
    true
}

/// Opens or closes the lid on a fresh press. Returns whether the aircraft has one.
fn glove_box(flight: &mut Flight, fresh: bool) -> bool {
    let vehicle = flight.free_vehicle();
    let fitted = vehicle.and_then(FreeFlightVehicle::aircraft_id) == Some("c172s");
    if fitted && fresh {
        flight.update_system_controls(|sys| {
            sys.glove_box_norm = if sys.glove_box_norm < 0.5 { 1. } else { 0. };
        });
    }
    fitted
}

/// Moves one switch of a 172S.
fn switch(s: &mut Switches, work: Work, pressed: bool) {
    match work {
        Work::Environment => s.buttons.environment = pressed,
        Work::Select => s.buttons.select = pressed,
        Work::Control => s.buttons.control = pressed,
        Work::Dim => s.dim = !s.dim,
        Work::Test => s.test = pressed,
        Work::Master => {
            s.battery = !s.battery;
            s.alternator = s.battery;
        }
        Work::Alternator => s.alternator = s.battery && !s.alternator,
        Work::Avionics => s.avionics = !s.avionics,
        Work::LeftPump | Work::RightPump => {
            let [left, right] = &mut s.failed_pumps;
            let pump = if work == Work::LeftPump { left } else { right };
            *pump = !*pump;
        }
        Work::PeakDown => s.peak_divisions = s.peak_divisions.saturating_sub(1),
        Work::PeakUp => s.peak_divisions = s.peak_divisions.saturating_add(1).min(18),
        Work::GloveBox => {}
    }
}

/// Release held keys on focus loss.
pub(super) fn release(flight: &mut Flight) {
    if flight.conventional_panel() {
        flight.update_system_controls(|sys| {
            sys.auxiliary.test = false;
            sys.auxiliary.buttons = Default::default();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppSimError;
    use sim_core::ControlInputs;
    use sim_scenario::SimTimeScale;

    #[test]
    fn both_tails_open_and_close_only_the_conventional_tail_has_test() -> Result<(), AppSimError> {
        let mut f = Flight::new()?;
        for tail in ["n642sp", "n172sp"] {
            f.select_livery("c172s", tail)?;
            for expected in [1., 0.] {
                assert!(key(&mut f, KeyCode::KeyO, true, true, false));
                assert!(key(&mut f, KeyCode::KeyO, true, true, true));
                f.advance_by(0.04, ControlInputs::default(), SimTimeScale::RealTime)?;
                let art = f.display_articulation();
                assert_eq!(art.cockpit.glove_box_norm, expected);
                assert_eq!(art.instrument_needles.auxiliary.is_some(), tail == "n172sp");
            }
            assert_eq!(
                key(&mut f, KeyCode::Digit5, true, true, false),
                tail == "n172sp"
            );
        }
        assert!(key(&mut f, KeyCode::Digit5, false, false, false));
        assert!(f.system_controls().is_some_and(|s| !s.auxiliary.test));
        f.select_vehicle(FreeFlightVehicle::JsbsimC172p)?;
        let before = f.system_controls();
        assert!(!key(&mut f, KeyCode::KeyO, true, true, false));
        assert!(!key(&mut f, KeyCode::Digit6, true, true, false));
        assert_eq!(before, f.system_controls());
        assert_eq!(f.display_articulation().instrument_needles.auxiliary, None);
        Ok(())
    }

    #[test]
    fn a_tap_between_batches_selects_once_even_when_shift_comes_up_first() -> Result<(), AppSimError>
    {
        use sim_core::analog::auxiliary::{Environment, Timing};
        let mut f = Flight::new()?;
        f.select_livery("c172s", "n172sp")?;
        f.update_system_controls(|s| s.auxiliary = Switches::new(true));
        let advance =
            |f: &mut Flight| f.advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime);
        advance(&mut f)?;
        for code in [KeyCode::Digit1, KeyCode::Digit2] {
            assert!(key(&mut f, code, true, true, false));
            assert!(key(&mut f, code, false, false, false));
        }
        for _ in 0..2 {
            advance(&mut f)?;
            let windows = f.display_articulation().instrument_needles.auxiliary;
            assert!(matches!(
                windows.and_then(|w| w.upper),
                Some(Environment::Fahrenheit(_))
            ));
            assert_eq!(
                windows.and_then(|w| w.lower).map(|t| t.mode),
                Some(Timing::Local)
            );
        }
        Ok(())
    }
}
