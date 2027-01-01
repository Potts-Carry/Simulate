//! Fingers on what the bench shows: the panel laid over the window, and the screens of the
//! drawn flight deck.

use sim_cockpit_3d::{PoseBuffer, Ray, screen_from_point};

use super::Bench;
use crate::avionics_panel::{Finger, FingerPhase};
use crate::cockpit_rig::SightedFinger;

impl Bench {
    /// Puts `finger` where it points in the window, as the app does: on the panel laid over
    /// it, or else on the nearest screen of the drawn flight deck, for a head turned by
    /// [`look`](Self::look). Returns whether one of them took it, as it is put down or then.
    ///
    /// A screen does not take a finger on a control that stands before it. The controls
    /// themselves are for [`work`](Self::work). [`seen_at`](Self::seen_at) tells where to
    /// point.
    pub fn touch(&mut self, finger: Finger) -> bool {
        let Some(screen) = &mut self.screen else {
            return false;
        };
        let (rig, flight) = (&mut screen.rig, &mut self.flight);
        if rig.work_panel(flight, |panel, avionics| panel.touch(avionics, finger)) {
            return true;
        }
        let Finger { id, phase, at_px } = finger;
        let sight = flight.cockpit_ray(&self.look, at_px, screen.size_px);
        let control_m = sight
            .filter(|_| phase == FingerPhase::Down)
            .and_then(|ray| self.control_m(ray));
        let sighted = SightedFinger {
            id,
            phase,
            sight,
            control_m,
        };
        let screen = self.screen.as_mut();
        screen.is_some_and(|screen| screen.rig.touch_screen(&mut self.flight, sighted))
    }

    /// The pixel of the window in which the pilot sees the pixel `at_px` of the picture on the
    /// screen called `screen` of the flight deck, for a head turned by [`look`](Self::look).
    ///
    /// `None` where that is outside of the window or not on the picture, for a flight deck
    /// without such a screen, and before the first frame is drawn. Something may stand before
    /// it: [`touch`](Self::touch) then finds that.
    #[must_use]
    pub fn seen_at(&self, screen: &str, at_px: [f64; 2]) -> Option<[f64; 2]> {
        let window = self.screen.as_ref()?;
        let mut glasses = window.rig.screens_in_reach(&self.flight).into_iter();
        let (place, glass) = glasses.find(|(place, _)| place.name == screen)?;
        let ([x, y], [wide, high]) = (at_px, place.size_px.map(f64::from));
        if !(0.0..wide).contains(&x) || !(0.0..high).contains(&y) {
            return None;
        }
        let camera = self.flight.cockpit_camera(&self.look)?;
        let point = glass.point([x / wide, y / high]);
        screen_from_point(&camera, point, window.size_px)
    }

    /// Turns the knob at a pixel of the window by `notches`. Returns whether the panel shown
    /// is there.
    pub fn turn(&mut self, at_px: [f64; 2], notches: f64) -> bool {
        self.screen.as_mut().is_some_and(|screen| {
            let rig = &mut screen.rig;
            rig.work_panel(&mut self.flight, |panel, avionics| {
                panel.turn(avionics, at_px, notches)
            })
        })
    }

    /// How far along `ray` the nearest control or guard is, metres.
    fn control_m(&self, ray: Ray) -> Option<f64> {
        let scene = self.flight.cockpit_3d_scene()?;
        let (_, positions) = self.flight.cockpit_3d_state()?;
        let screen = self.screen.as_ref();
        let hidden = screen.is_some_and(|screen| screen.rig.hides_cockpit_controls());
        let mut poses = PoseBuffer::default();
        self.flight.pose_cockpit(&positions, hidden, &mut poses);
        Some(scene.pick(ray, &positions, &poses)?.distance_m)
    }
}
