//! Exterior fuselage, true window/bay openings, glazing, mission radomes/probes,
//! and wing/empennage prims for `sim-wp3d` (owned by exterior-airframe builder).

mod cutouts;
mod doors;
mod empennage;
mod fillets;
mod fin;
mod glazing;
mod hardware;
mod mission_pods;
mod probes;
mod shell;
#[cfg(test)]
mod tests;
mod window_frames;
pub(crate) mod windshield_spec;
mod wing_empennage;

#[cfg(test)]
pub(crate) use windshield_spec::sculpted_fuselage_section;
pub(crate) use windshield_spec::{
    fuselage_theta_for_wl, nose_radome_edge_fs, sculpted_fuselage_normal, sculpted_fuselage_point,
    windshield_pillar_ends,
};

pub(crate) use shell::flight_deck_lining;

use crate::mesh::Wp3dMeshPrim;
pub use hardware::HF_WIRE_RADIUS_M;

/// Builds all exterior fuselage, glazing, mission-pod, wing, and empennage mesh prims.
pub(crate) fn fuselage_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(80);
    prims.extend(shell::shell_prims());
    prims.extend(window_frames::window_frame_prims());
    prims.extend(glazing::glazing_prims());
    prims.extend(wing_empennage::wing_prims());
    prims.extend(empennage::empennage_prims());
    prims.extend(fillets::fillet_prims());
    prims.extend(mission_pods::radome_prims());
    prims.extend(probes::probe_and_pod_prims());
    prims.extend(hardware::hardware_prims());
    prims
}
