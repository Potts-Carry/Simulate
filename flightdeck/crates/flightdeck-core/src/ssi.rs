//! Pure-Rust Floating 3D Spatial Situation Instrument (`SSI`) and `VR Planning` state machine.
//!
//! Contains zero Apple SDK, Metal, or MapLibre dependencies so it can be upstreamed directly into
//! `~/Indicate` as `indicate-instrument-ssi`.

mod frame;
mod intent;
mod state;

pub use frame::{
    SsiAirspaceRing, SsiFrameInput, SsiOwnshipMarker, SsiRenderFrame, SsiTrafficMarker,
    SsiWaypointMarker, build_ssi_frame,
};
pub use intent::SsiIntent;
pub use state::{
    SSI_CYLINDER_HALF_HEIGHT_RATIO, SSI_DEFAULT_ANCHOR_CABIN_M, SSI_DEFAULT_ZOOM_M_PER_M,
    SSI_FOCUS_RETURN_DELAY_S, SSI_MAX_TILT_DEG, SSI_MAX_ZOOM_M_PER_M, SSI_MIN_TILT_DEG,
    SSI_MIN_ZOOM_M_PER_M, SSI_PHYSICAL_RADIUS_M, SSI_ROTATE_DEADZONE_DEG, SSI_TILT_DEADZONE_DEG,
    SSI_TRANSITION_DURATION_S, SSI_WHOLE_EARTH_ZOOM_M_PER_M, SsiClipShape, SsiClipVolume, SsiMode,
    SsiOrientationMode, SsiState,
};
