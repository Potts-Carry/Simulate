//! Keys that tune the NAV receivers and turn their course selectors.

use winit::keyboard::KeyCode;

use crate::host_guidance::radio::Command;

/// What a key does to the selected receiver. Only the rotary controls auto-repeat.
pub(super) fn command(code: KeyCode, repeat: bool) -> Option<Command> {
    Some(match code {
        KeyCode::F1 => Command::Tune(-20),
        KeyCode::F2 => Command::Tune(20),
        KeyCode::F3 => Command::Course(-10),
        KeyCode::F4 => Command::Course(10),
        KeyCode::PageDown => Command::Tune(-1),
        KeyCode::PageUp => Command::Tune(1),
        KeyCode::Home => Command::Course(-1),
        KeyCode::End => Command::Course(1),
        _ if repeat => return None,
        KeyCode::F5 => Command::Training,
        KeyCode::F9 => Command::Select,
        KeyCode::F10 => Command::Vor,
        KeyCode::F11 => Command::Loc,
        KeyCode::F12 => Command::Direct,
        _ => return None,
    })
}
