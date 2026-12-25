//! Devices whose axes have numbers but no meaning, as Windows reports joysticks and yokes that
//! have no SDL mapping.
//!
//! gilrs reports such a device as mapped by its driver and names the axes by their number alone:
//! axis 2, often a throttle lever, becomes the right stick, and axis 3 a trigger.

use gilrs::{Axis, EventType};
use sim_input::AxisSource;

/// Upper half of the code gilrs gives an axis on Windows; the lower half is its number.
const AXIS_KIND: u32 = 1;

/// Whether a device without an SDL mapping is one of these. Windows knows a real gamepad by
/// its layout, and gilrs gives that one no identity.
pub(super) fn is_numbered(uuid: [u8; 16], windows: bool) -> bool {
    windows && uuid != [0; 16]
}

/// The numbered axis `event` moves, in `-1..=1`.
pub(super) fn axis_moved(event: EventType) -> Option<(AxisSource, f32)> {
    match event {
        EventType::AxisChanged(axis, value, code) => named(axis, value, code.into_u32()),
        EventType::ButtonChanged(_, value, code) => pressed(value, code.into_u32()),
        _ => None,
    }
}

/// gilrs turns both vertical stick axes over. The joystick profile expects that of axis 1 only.
pub(super) fn named(axis: Axis, value: f32, code: u32) -> Option<(AxisSource, f32)> {
    let value = if axis == Axis::RightStickY {
        -value
    } else {
        value
    };
    Some((number(code)?, value))
}

/// An axis that gilrs takes for a trigger runs in `0..=1`.
pub(super) fn pressed(value: f32, code: u32) -> Option<(AxisSource, f32)> {
    Some((number(code)?, value.mul_add(2.0, -1.0)))
}

fn number(code: u32) -> Option<AxisSource> {
    (code >> 16 == AXIS_KIND).then_some(AxisSource::Raw(code & 0xFFFF))
}

#[cfg(test)]
mod tests {
    use gilrs::Axis;
    use sim_input::AxisSource;

    use super::{is_numbered, named, pressed};

    const AXIS: u32 = 1 << 16;

    #[test]
    fn a_throttle_lever_is_axis_two_and_no_stick() {
        let moved = named(Axis::RightStickX, -1.0, AXIS + 2);
        assert_eq!(moved, Some((AxisSource::Raw(2), -1.0)));
    }

    #[test]
    fn axes_named_as_triggers_keep_their_whole_range() {
        assert_eq!(pressed(0.0, AXIS + 3), Some((AxisSource::Raw(3), -1.0)));
        assert_eq!(pressed(0.5, AXIS + 3), Some((AxisSource::Raw(3), 0.0)));
        assert_eq!(pressed(1.0, AXIS + 4), Some((AxisSource::Raw(4), 1.0)));
    }

    #[test]
    fn the_twist_axis_is_not_turned_over() {
        let pitch = named(Axis::LeftStickY, 0.5, AXIS + 1);
        assert_eq!(pitch, Some((AxisSource::Raw(1), 0.5)));
        let twist = named(Axis::RightStickY, 0.5, AXIS + 5);
        assert_eq!(twist, Some((AxisSource::Raw(5), -0.5)));
    }

    #[test]
    fn buttons_and_hats_are_no_axes() {
        assert_eq!(pressed(1.0, 7), None);
        assert_eq!(named(Axis::DPadX, 1.0, 2 << 16), None);
    }

    #[test]
    fn only_an_unmapped_device_on_windows_is_numbered() {
        let joystick = [3; 16];
        assert!(is_numbered(joystick, true));
        assert!(!is_numbered(joystick, false));
        assert!(!is_numbered([0; 16], true));
    }
}
