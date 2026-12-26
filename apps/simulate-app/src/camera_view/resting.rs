//! Where the pilot's eyes rest in the cockpit while nothing turns the head.

use glam::DVec3;
use sim_core::{AirframeVisibility, CameraMount, VirtualCameraPlacement, VirtualCameraSpec};

use super::LookOffset;

/// The view of its instruments that a package may bring among its camera views.
const PANEL_VIEW: &str = "cockpit_panel";
/// How far the head goes down to the panel of an aircraft that brings no such view, degrees.
const USUAL_PANEL_DOWN_DEG: f64 = 22.0;

/// What the pilot looks at with the stick released.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestingView {
    /// Over the nose, the view a flight starts with.
    #[default]
    Ahead,
    /// The aircraft's instrument panel.
    Panel,
    /// Where the mouse left the view.
    Turned(LookOffset),
}

impl RestingView {
    /// The next view of the key that goes through them: a view turned by hand goes back
    /// to the start, and an aircraft without a panel has no other.
    #[must_use]
    pub fn next(self, panel: Option<LookOffset>) -> Self {
        match self {
            Self::Ahead if panel.is_some() => Self::Panel,
            Self::Ahead | Self::Panel | Self::Turned(_) => Self::Ahead,
        }
    }

    /// The same view, turned no farther than the head goes.
    pub(super) fn within_limits(self) -> Self {
        match self {
            Self::Turned(look) => {
                let mut reached = LookOffset::default();
                reached.nudge(look.yaw_rad, look.pitch_rad);
                Self::Turned(reached)
            }
            Self::Ahead | Self::Panel => self,
        }
    }

    /// The turn of the head for this view, in an aircraft whose panel is seen at `panel`.
    #[must_use]
    pub fn look(self, panel: Option<LookOffset>) -> LookOffset {
        match self {
            Self::Ahead => LookOffset::default(),
            Self::Panel => panel.unwrap_or_default(),
            Self::Turned(look) => look,
        }
    }
}

/// Pan to the right and tilt up of what `mount` looks at, radians.
fn aim(mount: &CameraMount) -> [f64; 2] {
    let ahead = mount.body_to_camera.inverse() * DVec3::NEG_Z;
    [
        ahead.y.atan2(ahead.x),
        (-ahead.z).atan2(ahead.x.hypot(ahead.y)),
    ]
}

/// The turn of the head from the view of `eye` to the instrument panel, from the aircraft's
/// own `cameras`; `None` where nobody sits. The eye stays in its place, so that the mouse
/// works what it points at.
#[must_use]
pub fn panel_look(cameras: &[VirtualCameraSpec], eye: &CameraMount) -> Option<LookOffset> {
    let seated = |camera: &VirtualCameraSpec| camera.airframe == AirframeVisibility::PilotEye;
    let panel = cameras.iter().find(|camera| camera.id == PANEL_VIEW);
    let mut look = LookOffset::default();
    if let Some(VirtualCameraPlacement::BodyMounted(mount)) = panel.map(|view| &view.placement) {
        let ([yaw, pitch], [eye_yaw, eye_pitch]) = (aim(mount), aim(eye));
        look.nudge(yaw - eye_yaw, pitch - eye_pitch);
    } else if cameras.iter().any(seated) {
        look.nudge(0.0, -USUAL_PANEL_DOWN_DEG.to_radians());
    } else {
        return None;
    }
    Some(look)
}
