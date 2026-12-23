//! Dual heavy-duty hurricane windshield wipers mounted at the base of the Captain (port)
//! and Co-Pilot (starboard) front windscreens (`user_01`, `ext_05`).
//!
//! Each wiper assembly includes a splined rotary drive shaft & housing emerging cleanly from
//! the sloped windshield brow sill, twin parallel pantograph linkage rods with spring-tensioner
//! bridge, stainless steel blade carrier spine with 4 pressure claws, and matte black rubber
//! squeegee blade seated flush against the front glass plane.

use glam::Vec3;

use crate::drawing::INCH_M;
use crate::fuselage::windshield_pillar_ends;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::powerplant::{CHROME_OLEO, GUNMETAL};
use crate::stations::PROP_BOOT_BLACK;

/// Builds the left and right flight-deck hurricane windshield wiper assemblies.
pub(super) fn build_windshield_wipers(prims: &mut Vec<Wp3dMeshPrim>) {
    let mut hubs = MeshBuilder::new();
    let mut arms = MeshBuilder::new();
    let mut blades = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        add_wiper_assembly(side, &mut hubs, &mut arms, &mut blades);
    }

    prims.push(fixed(
        "/Wp3d/Wipers/WiperHubs",
        Wp3dPartRole::CabinExterior,
        GUNMETAL,
        hubs,
    ));
    prims.push(fixed(
        "/Wp3d/Wipers/WiperArms",
        Wp3dPartRole::CabinExterior,
        CHROME_OLEO,
        arms,
    ));
    prims.push(fixed(
        "/Wp3d/Wipers/WiperBlades",
        Wp3dPartRole::CabinExterior,
        PROP_BOOT_BLACK,
        blades,
    ));
}

/// Point `aft_in` inches up the pilot's pane from its sill at fraction `across` from the
/// centre post to the outboard post, with the pane's outward normal.
fn pane_point(side: f32, across: f32, aft_in: f32) -> (Vec3, Vec3) {
    let ends = windshield_pillar_ends();
    let (inner, outer) = if side < 0.0 { (2, 1) } else { (3, 4) };
    let (Some(&(s0, h0)), Some(&(s1, h1))) = (ends.get(inner), ends.get(outer)) else {
        return (Vec3::ZERO, Vec3::Z);
    };
    let sill = s0.lerp(s1, across);
    let up = (h0.lerp(h1, across) - sill).normalize_or(Vec3::Z);
    let n = (s1 - s0).cross(up).normalize_or(Vec3::Y);
    let n = if n.y < 0.0 { -n } else { n };
    (sill + up * (aft_in * INCH_M), n)
}

fn add_wiper_assembly(
    side: f32,
    hubs: &mut MeshBuilder,
    arms: &mut MeshBuilder,
    blades: &mut MeshBuilder,
) {
    // Rotary drive motor hub emerging cleanly at the outboard-lower corner of each front pane.
    let (hub_base, n_hub) = pane_point(side, 0.90, -2.6);
    let hub_top = hub_base + n_hub * 0.036;
    hubs.tube(
        hub_base - n_hub * 0.020,
        hub_base + n_hub * 0.014,
        0.022,
        0.019,
        14,
    );
    hubs.tube(hub_base + n_hub * 0.014, hub_top, 0.013, 0.012, 12);
    hubs.tube(hub_top, hub_top + n_hub * 0.012, 0.015, 0.015, 6);

    // Secondary pantograph idler post adjacent to the main drive shaft.
    let (idler_base, _) = pane_point(side, 0.84, -2.2);
    let idler_top = idler_base + n_hub * 0.032;
    hubs.tube(idler_base - n_hub * 0.018, idler_top, 0.011, 0.010, 10);

    // Blade carrier parked flat along the sill of the pilot's pane (`user_01`, `cockpit_02`).
    let (blade_mid_s, n_mid) = pane_point(side, 0.36, 1.1);
    let blade_mid = blade_mid_s + n_mid * 0.026;
    let arm_dir = (blade_mid - hub_top).normalize_or(Vec3::X);
    let perp = n_mid.cross(arm_dir).normalize_or(Vec3::Z);

    // Twin parallel pantograph linkage rods + spring tensioner housing.
    let primary_end = blade_mid + perp * 0.010;
    let secondary_end = blade_mid - perp * 0.010;
    arms.tube(hub_top, primary_end, 0.0055, 0.0045, 10);
    arms.tube(idler_top, secondary_end, 0.0045, 0.0040, 10);
    // Tension spring sleeve near the hub end of the primary wiper arm.
    let spring0 = hub_top.lerp(primary_end, 0.08);
    let spring1 = hub_top.lerp(primary_end, 0.34);
    hubs.tube(spring0, spring1, 0.011, 0.010, 12);
    // Swivel yoke clamping the pantograph rods to the wiper blade spine.
    hubs.slab(blade_mid, arm_dir * 0.022, perp * 0.018, n_mid * 0.009);

    // Heavy-duty 18-inch rubber squeegee blade + articulated pressure claws hugging the pane.
    let (b_in_s, n_in) = pane_point(side, 0.10, 0.9);
    let (b_out_s, n_out) = pane_point(side, 0.62, 1.3);
    let b_in = b_in_s + n_in * 0.008;
    let b_out = b_out_s + n_out * 0.008;
    let b_axis = (b_out - b_in).normalize_or(Vec3::X);
    let b_side = n_mid.cross(b_axis).normalize_or(Vec3::Z);
    let b_half_len = 0.5 * b_in.distance(b_out).min(10.0 * INCH_M * 1.1);
    let b_center = 0.5 * (b_in + b_out);

    // Stainless carrier spine & 4 spring-loaded pressure claws.
    arms.tube(
        b_in + n_mid * 0.014,
        b_out + n_mid * 0.014,
        0.0045,
        0.0045,
        8,
    );
    for frac in [-0.72_f32, -0.26, 0.26, 0.72] {
        let claw_p = b_center + b_axis * (frac * b_half_len) + n_mid * 0.009;
        arms.slab(claw_p, b_axis * 0.014, b_side * 0.007, n_mid * 0.008);
    }
    // Matte black rubber squeegee element touching the glass.
    blades.slab(
        b_center + n_mid * 0.003,
        b_axis * b_half_len,
        b_side * 0.004,
        n_mid * 0.008,
    );
}
