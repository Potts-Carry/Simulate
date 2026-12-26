//! The tall port locker and the one standing behind the dropsonde rack, traced from `cabin_07`
//! and `cabin_08`.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::upholstery::pad;

use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, BLANKET_VINYL, CABINET_CREAM, FACEPLATE_GREY, JOINT_SHADOW, STAINLESS_STEEL,
    inches,
};
use super::racks::RackKit;

#[derive(Default)]
struct Stowage {
    cream: MeshBuilder,
    shadow: MeshBuilder,
    steel: MeshBuilder,
    dark: MeshBuilder,
    vinyl: MeshBuilder,
    panel: PanelKit,
}

/// Builds the two tall lockers.
pub(super) fn stowage_prims() -> Vec<Wp3dMeshPrim> {
    let mut s = Stowage::default();
    build_port_locker(&mut s);
    build_starboard_locker(&mut s);
    let mut prims = s
        .panel
        .into_prims("/Wp3d/MissionCabin/Stowage/Grey", FACEPLATE_GREY);
    prims.extend(
        [
            ("Cabinets", CABINET_CREAM, s.cream),
            ("PanelGaps", JOINT_SHADOW, s.shadow),
            ("Latches", STAINLESS_STEEL, s.steel),
            ("DarkTrim", BEZEL_CHARCOAL, s.dark),
            ("VinylPockets", BLANKET_VINYL, s.vinyl),
        ]
        .into_iter()
        .map(|(sub, material, mesh)| {
            fixed(
                &format!("/Wp3d/MissionCabin/Stowage/{sub}"),
                Wp3dPartRole::CabinInterior,
                material,
                mesh,
            )
        }),
    );
    prims
}

/// Cabinet of `[width, height, depth]` inches with its front, facing aft, centred on `f`.
fn carcass(s: &mut Stowage, f: Face, [w, h, d]: [f32; 3]) {
    RackKit::leaf(&mut s.cream, f, [0.0, 0.5 * h], [w, h, d], 0.0, 0.3);
    RackKit::block(
        &mut s.cream,
        f,
        [0.0, -0.8],
        [w + 0.8, 2.0, d + 0.8],
        0.4,
        0.2,
    );
}

/// Hairline gap round a door or drawer front of `[w, h]` at `[x, y]`.
fn door_gap(s: &mut Stowage, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
    let (hw, hh) = (0.5 * w, 0.5 * h);
    for (c, size) in [
        ([x - hw, y], [0.12, h]),
        ([x + hw, y], [0.12, h]),
        ([x, y - hh], [w, 0.12]),
        ([x, y + hh], [w, 0.12]),
    ] {
        RackKit::block(&mut s.shadow, f, c, [size[0], size[1], 0.05], 0.03, 0.01);
    }
}

/// Flush paddle latch: a chrome pan with its folding ring.
fn paddle_latch(s: &mut Stowage, f: Face, [x, y]: [f32; 2]) {
    RackKit::block(&mut s.steel, f, [x, y], [1.9, 3.4, 0.25], 0.14, 0.7);
    RackKit::block(&mut s.shadow, f, [x, y + 0.2], [1.2, 1.9, 0.1], 0.17, 0.3);
    let n = f.normal() * inches(0.3);
    let ring = [
        [x - 0.45, y + 0.9],
        [x - 0.45, y - 0.7],
        [x, y - 1.0],
        [x + 0.45, y - 0.7],
        [x + 0.45, y + 0.9],
        [x - 0.45, y + 0.9],
    ]
    .map(|p| f.at(p) + n);
    s.steel.conduit(&ring, inches(0.13), 7);
}

/// Tall double-door locker ahead of the port emergency exit.
fn build_port_locker(s: &mut Stowage) {
    let f = Face::new(
        station_to_m(703.0, -26.2, floor_wl(703.0) + 1.8),
        Vec3::X,
        Vec3::Z,
    );
    carcass(s, f, [25.0, 69.0, 30.0]);
    for side in [-1.0_f32, 1.0] {
        door_gap(s, f, [side * 6.0, 40.5], [11.8, 54.0]);
        paddle_latch(s, f, [side * 3.0, 45.0]);
    }
    for k in 0..15_u32 {
        let x = -7.7 + 1.1 * k as f32;
        RackKit::block(&mut s.shadow, f, [x, 5.4], [0.42, 4.2, 0.2], 0.04, 0.1);
    }
    pad(
        &mut s.vinyl,
        f.at([0.0, 9.0]) + f.normal() * inches(1.0),
        Vec3::Z * inches(8.4),
        Vec3::X * inches(11.0),
        f.normal() * inches(1.5),
        0,
    );
}

/// Locker standing behind the dropsonde rack, its ribbed door showing above the rack top.
fn build_starboard_locker(s: &mut Stowage) {
    let f = Face::new(
        station_to_m(699.0, 28.0, floor_wl(699.0) + 1.8),
        Vec3::X,
        Vec3::Z,
    );
    carcass(s, f, [22.0, 71.0, 28.0]);
    door_gap(s, f, [0.0, 38.0], [19.5, 62.0]);
    for x in [-6.6_f32, -2.2, 2.2, 6.6] {
        RackKit::block(&mut s.cream, f, [x, 60.5], [1.7, 13.5, 0.5], 0.4, 0.4);
    }
    // Interphone box screwed to the door.
    RackKit::block(&mut s.dark, f, [1.0, 60.0], [4.4, 5.4, 1.6], 1.5, 0.2);
    let front = Face::new(
        f.at([0.0, 0.0]) + f.normal() * inches(1.55),
        Vec3::X,
        Vec3::Z,
    );
    s.panel
        .bank(front, [1.0, 60.0], [4.2, 5.2], Bank::Selectors);
}
