//! Latch pocket and hinge fairings of the port aft entry door. The shut lines around this door
//! and the emergency exits are painted (`skin::panel_lines::DOOR_GAPS`).

use glam::Vec3;

use super::windshield_spec::{
    fuselage_theta_for_wl, sculpted_fuselage_normal, sculpted_fuselage_point,
};
use crate::cabin_contract::PORT_ENTRY_DOOR_FS_IN;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::BARE_ALUMINUM;

/// Builds the port entry door's latch pocket, handle, and hinge fairings.
pub(crate) fn entry_door_hardware() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    let (fs0, fs1) = PORT_ENTRY_DOOR_FS_IN;

    // Flush recessed door latch pocket & chrome T-handle on port entry door.
    let h_fs = fs0 + 5.0;
    let h_wl = 152.0;
    let h_th = fuselage_theta_for_wl(h_fs, h_wl, -1.0);
    let base = sculpted_fuselage_point(h_fs, h_th);
    let out = sculpted_fuselage_normal(h_fs, h_th);
    let up = Vec3::Z.cross(out).cross(out);
    let up = (-up).normalize_or(Vec3::Z);
    let fwd = out.cross(up).normalize_or(Vec3::Y);
    mesh.casting(
        base + out * 0.004,
        fwd * 0.045,
        up * 0.055,
        out * 0.005,
        0.010,
    );
    mesh.slab(base + out * 0.011, fwd * 0.036, up * 0.010, out * 0.006);
    // Upper and lower plug door hinge fairings.
    for wl in [136.0_f32, 188.0] {
        let th = fuselage_theta_for_wl(fs1, wl, -1.0);
        let p = sculpted_fuselage_point(fs1, th);
        let n = sculpted_fuselage_normal(fs1, th);
        mesh.casting(
            p + n * 0.008,
            Vec3::Y * 0.032,
            Vec3::Z * 0.024,
            n * 0.008,
            0.006,
        );
    }
    fixed(
        "/Wp3d/Fuselage/DoorRecessHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        mesh,
    )
}
