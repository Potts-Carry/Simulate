//! Lockers, bench, life-raft valise, galley, and lavatory of the mission cabin.
//!
//! The tall port locker and the one behind the dropsonde rack are traced from `cabin_07` and
//! `cabin_08`. Everything aft of FS 920 is unphotographed and only a plausible arrangement.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};
use crate::upholstery::pad;

use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, BLANKET_VINYL, CABINET_CREAM, FACEPLATE_GREY, JOINT_SHADOW, SAFETY_YELLOW,
    STAINLESS_STEEL, inches, station_cuboid,
};
use super::racks::RackKit;

const BENCH_ORANGE: Wp3dMaterial = mat([0.50, 0.118, 0.024], 0.0, 0.92);

#[derive(Default)]
struct Stowage {
    cream: MeshBuilder,
    shadow: MeshBuilder,
    steel: MeshBuilder,
    dark: MeshBuilder,
    vinyl: MeshBuilder,
    orange: MeshBuilder,
    yellow: MeshBuilder,
    panel: PanelKit,
}

/// Builds the lockers and the aft cabin fittings.
pub(super) fn stowage_prims() -> Vec<Wp3dMeshPrim> {
    let mut s = Stowage::default();
    build_port_locker(&mut s);
    build_starboard_locker(&mut s);
    build_bench_and_raft(&mut s);
    build_galley(&mut s);
    build_lavatory(&mut s);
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
            ("BenchCushions", BENCH_ORANGE, s.orange),
            ("LifeRaftValise", SAFETY_YELLOW, s.yellow),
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
    RackKit::block(&mut s.cream, f, [0.0, 0.5 * h], [w, h, d], 0.0, 0.3);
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
        station_to_m(703.0, -28.2, floor_wl(703.0) + 1.8),
        Vec3::X,
        Vec3::Z,
    );
    carcass(s, f, [25.0, 72.0, 30.0]);
    for side in [-1.0_f32, 1.0] {
        door_gap(s, f, [side * 6.0, 42.0], [11.8, 57.0]);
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

fn build_bench_and_raft(s: &mut Stowage) {
    let floor = floor_wl(948.0);
    station_cuboid(
        &mut s.cream,
        [924.0, 974.0],
        [26.0, 45.0],
        [floor, floor + 14.0],
    );
    pad(
        &mut s.orange,
        station_to_m(974.0, 35.5, floor + 16.0),
        Vec3::Y * inches(50.0),
        Vec3::X * inches(10.0),
        Vec3::Z * inches(2.2),
        1,
    );
    pad(
        &mut s.orange,
        station_to_m(974.0, 47.0, floor + 26.0),
        Vec3::Y * inches(50.0),
        Vec3::Z * inches(8.0),
        Vec3::X * inches(1.8),
        1,
    );
    // Ten-man life raft in its valise, lashed to the deck.
    pad(
        &mut s.yellow,
        station_to_m(966.0, -36.0, floor + 8.0),
        Vec3::Y * inches(36.0),
        Vec3::X * inches(10.5),
        Vec3::Z * inches(7.6),
        2,
    );
    for fs in [939.0_f32, 951.0] {
        for (bl, wl, half) in [
            (-36.0, floor + 15.3, Vec3::X * inches(10.4)),
            (-47.0, floor + 7.8, Vec3::Z * inches(7.6)),
            (-25.0, floor + 7.8, Vec3::Z * inches(7.6)),
        ] {
            let across = half.cross(Vec3::Y).normalize_or(Vec3::X) * inches(0.12);
            s.dark.slab(
                station_to_m(fs, bl, wl),
                Vec3::Y * inches(0.9),
                half,
                across,
            );
        }
    }
}

/// Starboard galley: counter with sink and urn, oven, and lockers over it.
fn build_galley(s: &mut Stowage) {
    let floor = floor_wl(1020.0);
    let f = Face::new(
        station_to_m(1020.0, 16.0, floor + 1.8),
        Vec3::NEG_Y,
        Vec3::Z,
    );
    let top = 160.0 - floor - 1.8;
    station_cuboid(&mut s.cream, [990.0, 1050.0], [16.0, 28.0], [floor, 144.0]);
    station_cuboid(&mut s.cream, [990.0, 1050.0], [16.0, 38.0], [144.0, 160.0]);
    RackKit::block(
        &mut s.steel,
        Face::new(station_to_m(1020.0, 27.2, 160.6), Vec3::NEG_Y, Vec3::NEG_X),
        [0.0, 0.0],
        [61.0, 23.0, 1.0],
        0.5,
        0.3,
    );
    for (x, w) in [(-20.0_f32, 18.0_f32), (20.0, 18.0)] {
        door_gap(s, f, [x, 0.5 * top], [w, top - 3.0]);
        paddle_latch(s, f, [x + 0.3 * w, top - 6.0]);
    }
    RackKit::block(
        &mut s.dark,
        f,
        [0.0, 0.55 * top],
        [17.0, 14.0, 0.8],
        0.6,
        0.4,
    );
    let bar = f.normal() * inches(1.8);
    let ends = [
        f.at([-7.0, 0.55 * top + 5.0]),
        f.at([7.0, 0.55 * top + 5.0]),
    ];
    let [a, b] = ends;
    s.steel.conduit(&[a, a + bar, b + bar, b], inches(0.3), 8);
    build_urn_and_sink(s);
    station_cuboid(&mut s.cream, [990.0, 1046.0], [18.0, 30.0], [180.0, 199.0]);
    let upper = Face::new(station_to_m(1018.0, 18.0, 180.0), Vec3::NEG_Y, Vec3::Z);
    for x in [-14.0_f32, 14.0] {
        door_gap(s, upper, [x, 9.5], [26.0, 16.5]);
        paddle_latch(s, upper, [x, 4.4]);
    }
}

/// Coffee urn, sink, and tap standing on the galley counter.
fn build_urn_and_sink(s: &mut Stowage) {
    let urn = station_to_m(1034.0, 28.0, 161.0);
    s.steel.revolve(
        urn,
        Vec3::Z,
        &[
            [0.0, inches(4.6)],
            [inches(0.8), inches(4.6)],
            [inches(1.0), inches(4.2)],
            [inches(12.0), inches(4.2)],
            [inches(13.4), inches(3.4)],
            [inches(13.8), inches(0.6)],
            [inches(14.6), inches(0.6)],
            [inches(14.7), 0.0],
        ],
        32,
    );
    s.dark.casting(
        urn - Vec3::X * inches(4.9) + Vec3::Z * inches(2.6),
        Vec3::X * inches(1.0),
        Vec3::Y * inches(0.5),
        Vec3::Z * inches(0.7),
        inches(0.2),
    );
    let tap = station_to_m(1004.0, 34.0, 161.0);
    s.steel.conduit(
        &[
            tap,
            tap + Vec3::Z * inches(8.0),
            tap + Vec3::new(inches(-2.0), 0.0, inches(9.6)),
            tap + Vec3::new(inches(-5.0), 0.0, inches(9.0)),
            tap + Vec3::new(inches(-5.6), 0.0, inches(7.4)),
        ],
        inches(0.38),
        10,
    );
    station_cuboid(
        &mut s.shadow,
        [997.0, 1011.0],
        [20.0, 31.0],
        [161.0, 161.15],
    );
}

/// Port lavatory compartment.
fn build_lavatory(s: &mut Stowage) {
    let floor = floor_wl(1030.0);
    station_cuboid(
        &mut s.cream,
        [990.0, 991.6],
        [-40.0, -16.0],
        [floor_wl(991.0), 183.0],
    );
    station_cuboid(&mut s.cream, [990.0, 991.6], [-31.0, -16.0], [183.0, 201.0]);
    station_cuboid(
        &mut s.cream,
        [990.0, 1070.0],
        [-17.6, -16.0],
        [floor, 201.0],
    );
    let f = Face::new(station_to_m(1030.0, -16.0, floor + 1.0), Vec3::Y, Vec3::Z);
    door_gap(s, f, [0.0, 34.0], [26.0, 66.0]);
    paddle_latch(s, f, [9.5, 34.0]);
    for k in 0..9_u32 {
        let y = 5.0 + 0.9 * k as f32;
        RackKit::block(&mut s.shadow, f, [0.0, y], [16.0, 0.34, 0.1], 0.03, 0.05);
    }
}
