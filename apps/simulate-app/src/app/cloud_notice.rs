//! Tells the pilot why the sky has no clouds when the graphics driver can't draw them.

use super::FlightApp;

const NO_CLOUDS: &str = "NO CLOUDS - THIS GRAPHICS DRIVER CAN'T DRAW THEM";
/// Seconds of flight for which the notice stays up.
const HOLD_S: f64 = 12.0;

/// The notice, shown once for each start of the program.
#[derive(Debug, Clone, Copy, Default)]
pub struct CloudNotice {
    shown_s: f64,
    up: bool,
}

impl CloudNotice {
    /// Lets `elapsed_s` pass. `due` says that clouds are missing and the pilot can read it.
    fn update(&mut self, due: bool, elapsed_s: f64) {
        self.up = due && self.shown_s < HOLD_S;
        if self.up {
            self.shown_s += elapsed_s.max(0.0);
        }
    }

    /// The words to show, if any.
    pub(super) fn text(self) -> Option<&'static str> {
        self.up.then_some(NO_CLOUDS)
    }
}

impl FlightApp {
    /// Keeps the notice up to date. Time under the menu or the loading picture doesn't count.
    pub(super) fn update_cloud_notice(&mut self, elapsed_s: f64) {
        let maps = self.cockpit_rig.as_ref().and_then(|rig| rig.maps());
        let due = maps.is_some_and(|maps| maps.clouds_refused())
            && !self.esc_menu.is_open()
            && self.loading_chrome().is_none();
        self.hub.clouds.update(due, elapsed_s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_waits_until_it_can_be_read_and_then_ends() {
        let mut notice = CloudNotice::default();
        notice.update(false, 60.0);
        assert_eq!(notice.text(), None);
        notice.update(true, HOLD_S / 2.0);
        assert_eq!(notice.text(), Some(NO_CLOUDS));
        notice.update(false, 60.0);
        assert_eq!(notice.text(), None, "hidden under the menu");
        notice.update(true, HOLD_S / 2.0);
        assert_eq!(notice.text(), Some(NO_CLOUDS));
        notice.update(true, 1.0);
        assert_eq!(notice.text(), None, "it has been read");
    }
}
