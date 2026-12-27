//! Shift with a key of the keyboard: with F1 to F12 the softkeys of the display that the crew
//! points at, or of its first display, and with letters other keys of the avionics. Without
//! Shift, and where the avionics have no such key, they belong to the simulator.

use std::collections::BTreeMap;

use sim_aircraft_systems::ControlId;
use sim_avionics_bay::PanelUse;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::FlightApp;
use crate::flight::Flight;

/// The keys of the avionics that keys of the keyboard hold in.
#[derive(Debug, Default)]
pub(super) struct AvionicsKeys {
    held: BTreeMap<KeyCode, ControlId>,
}

/// What a key of the keyboard does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    code: KeyCode,
    pressed: bool,
    /// The keyboard repeats a key that is held.
    repeat: bool,
    shift: bool,
}

/// What the key `code` works with Shift.
const fn worked_by(code: KeyCode) -> Option<PanelUse> {
    Some(match code {
        KeyCode::PageUp | KeyCode::PageDown => PanelUse::Altitude,
        KeyCode::KeyH => PanelUse::HeadingMode,
        KeyCode::KeyN => PanelUse::NavigationMode,
        KeyCode::KeyP => PanelUse::ApproachMode,
        KeyCode::KeyT => PanelUse::AltitudeMode,
        KeyCode::KeyV => PanelUse::VerticalSpeedMode,
        KeyCode::KeyI => PanelUse::AirspeedMode,
        KeyCode::KeyL => PanelUse::Level,
        KeyCode::KeyX => PanelUse::Disconnect,
        KeyCode::KeyG => PanelUse::GoAround,
        KeyCode::KeyF => PanelUse::DirectTo,
        KeyCode::KeyK => PanelUse::Nearest,
        KeyCode::KeyM => PanelUse::Menu,
        KeyCode::Backspace => PanelUse::Back,
        KeyCode::F1 => PanelUse::Softkey(1),
        KeyCode::F2 => PanelUse::Softkey(2),
        KeyCode::F3 => PanelUse::Softkey(3),
        KeyCode::F4 => PanelUse::Softkey(4),
        KeyCode::F5 => PanelUse::Softkey(5),
        KeyCode::F6 => PanelUse::Softkey(6),
        KeyCode::F7 => PanelUse::Softkey(7),
        KeyCode::F8 => PanelUse::Softkey(8),
        KeyCode::F9 => PanelUse::Softkey(9),
        KeyCode::F10 => PanelUse::Softkey(10),
        KeyCode::F11 => PanelUse::Softkey(11),
        KeyCode::F12 => PanelUse::Softkey(12),
        _ => return None,
    })
}

impl AvionicsKeys {
    /// Does what `stroke` means for the avionics of `flight`, whose unit `pointed` the crew
    /// points at. Returns whether nothing else is to be done for it. A softkey stays in until
    /// its key comes up, whatever becomes of Shift meanwhile.
    fn stroke(&mut self, flight: &mut Flight, stroke: Stroke, pointed: Option<&str>) -> bool {
        let Stroke {
            code,
            pressed,
            repeat,
            shift,
        } = stroke;
        if pressed && repeat && self.held.contains_key(&code) {
            return true;
        }
        if let Some(held) = self.held.remove(&code) {
            flight.hold_key(held, false);
            if !pressed {
                return true;
            }
        }
        if !pressed || !shift {
            return false;
        }
        let Some(used_as) = worked_by(code) else {
            return false;
        };
        if used_as == PanelUse::Altitude {
            let clicks = if code == KeyCode::PageUp { 1 } else { -1 };
            return flight.work_used(used_as, Some(clicks));
        }
        let Some(key) = flight.avionics_key(used_as, pointed) else {
            return false;
        };
        if !repeat {
            flight.hold_key(key, true);
            self.held.insert(code, key);
        }
        true
    }
}

impl FlightApp {
    /// Takes a key that works one of the avionics. The hub has these keys while it is open,
    /// and the tablet has all but the function keys while something is typed into it.
    pub(super) fn avionics_key_input(&mut self, event: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        let Some(used_as) = worked_by(code) else {
            return false;
        };
        let typed = self.efb_takes_text() && !matches!(used_as, PanelUse::Softkey(_));
        let stroke = Stroke {
            code,
            pressed: event.state == ElementState::Pressed,
            repeat: event.repeat,
            shift: self.hub.shift && !self.esc_menu.is_open() && !typed,
        };
        let pointed = self.pointed_unit();
        let keys = &mut self.cockpit_3d.avionics_keys;
        keys.stroke(&mut self.flight, stroke, pointed.as_deref())
    }

    /// The unit the crew points at: the one whose control, or whose screen, is the nearest
    /// thing under the cursor.
    fn pointed_unit(&self) -> Option<String> {
        if !self.cockpit_in_reach() {
            return None;
        }
        let ray = self.cockpit_3d_ray(self.cursor_px)?;
        let screen = self
            .cockpit_rig
            .as_ref()
            .and_then(|rig| rig.screen_at(&self.flight, ray));
        match (self.cockpit_3d_unit(ray), screen) {
            (Some((unit, at_m)), Some((_, screen_m))) if at_m <= screen_m => Some(unit),
            (unit, screen) => Some(screen.or(unit)?.0),
        }
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests;
