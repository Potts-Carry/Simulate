//! Dropsonde station (`cabin_03`, `cabin_04`, `cabin_07`): the AVAPS rack and its lashed-down
//! sondes, the two launch chutes let into the deck, and the stowage rack aft of them.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::cabin_contract::AVAPS_LAUNCH_CHUTE_FS_BL_IN;
use crate::drawing::station_to_m;
use crate::faceplate::Bank;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::floor_plan::AFT_RACK_FACE_FS;
use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, CHUTE_CREAM, DROPSONDE_KRAFT, JOINT_SHADOW, SONDE_CAP, TRACK_ALUMINUM,
    TUBE_OLIVE, VALVE_SAFETY_RED, inches,
};
use super::racks::{Finish, Rack, RackKit, Unit, aft_face, fore_face};
use super::workstations::{fit_monitor, headset};

/// Station of the front of the AVAPS rack, just ahead of the starboard window at FS 753.
const AVAPS_FACE_FS_IN: f32 = 735.0;

#[derive(Default)]
struct Chutes {
    cream: MeshBuilder,
    olive: MeshBuilder,
    metal: MeshBuilder,
    black: MeshBuilder,
    shadow: MeshBuilder,
    red: MeshBuilder,
    kraft: MeshBuilder,
    paper: MeshBuilder,
}

/// Builds the dropsonde station.
pub(super) fn dropsonde_station_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::new();
    let mut kit = RackKit::new();
    let mut c = Chutes::default();
    build_avaps_rack(&mut kit, &mut c, &mut prims);
    build_stowage(&mut kit, &mut c);
    let [fore, aft, bl] = AVAPS_LAUNCH_CHUTE_FS_BL_IN;
    let mid = 0.5 * (fore + aft);
    build_free_fall_chute(&mut c, mid - 4.0, bl - 1.0);
    build_sonde_launcher(&mut c, mid + 5.0, bl + 8.0);
    deck_cover(&mut c, mid - 12.0, bl - 8.5);
    prims.extend(kit.into_prims("/Wp3d/MissionCabin/AvapsDropsonde"));
    for (name, material, mesh) in [
        ("ChuteCastings", CHUTE_CREAM, c.cream),
        ("OliveLaunchTube", TUBE_OLIVE, c.olive),
        ("ChuteRings", TRACK_ALUMINUM, c.metal),
        ("ChainDrive", BEZEL_CHARCOAL, c.black),
        ("TubeBores", JOINT_SHADOW, c.shadow),
        ("ValveHandwheels", VALVE_SAFETY_RED, c.red),
        ("SondeSleeves", DROPSONDE_KRAFT, c.kraft),
        ("SondeCaps", SONDE_CAP, c.paper),
    ] {
        prims.push(fixed(
            &format!("/Wp3d/MissionCabin/AvapsDropsonde/{name}"),
            Wp3dPartRole::CabinInterior,
            material,
            mesh,
        ));
    }
    prims
}

fn build_avaps_rack(kit: &mut RackKit, c: &mut Chutes, prims: &mut Vec<Wp3dMeshPrim>) {
    use Finish::Grey;
    use Unit::{Blank, Chassis, Fitted, Keyboard, Modules, Panel, Receiver};
    let face = aft_face(AVAPS_FACE_FS_IN, 35.0);
    kit.rack(&Rack {
        face,
        size: [41.0, 46.5, 27.0],
        bays: &[
            &[
                (Fitted, 8.4),
                (Modules, 6.4),
                (Keyboard, 5.4),
                (Blank, 3.4),
                (Receiver(Grey), 5.6),
                (Chassis, 11.0),
                (Panel(Grey, Bank::Switches), 4.4),
            ],
            &[
                (Panel(Grey, Bank::Switches), 4.0),
                (Fitted, 13.4),
                (Keyboard, 5.4),
                (Receiver(Grey), 5.4),
                (Chassis, 10.6),
                (Panel(Grey, Bank::Selectors), 5.8),
            ],
        ],
    });
    for (name, x, y, size) in [
        ("SonyLeft", -14.2, 41.1, [7.2, 5.6]),
        ("SonyRight", -5.2, 41.1, [7.2, 5.6]),
        ("MainTelemetry", 9.7, 34.5, [14.4, 10.8]),
    ] {
        let prefix = format!("/Wp3d/MissionCabin/AvapsDropsonde/{name}");
        let art = (prefix.as_str(), "avaps_dropsonde_display");
        fit_monitor(kit, prims, face, art, [x, y], size);
    }
    kit.printer(face, [-9.5, 46.5], 7.0);
    kit.laptop(face, [9.5, 46.5], 8.0, true);
    // Sondes standing at the foot of the rack behind a bungee cord.
    for k in 0..4_u32 {
        let foot = station_to_m(738.2, 18.2 + 3.9 * k as f32, floor_wl(738.0) + 0.1);
        sonde(c, foot, Vec3::Z);
    }
    let cord: Vec<Vec3> = (0..=16_u32)
        .map(|i| {
            let t = i as f32 / 16.0;
            let ripple = 0.35 * (t * 30.0).sin();
            station_to_m(740.4, 16.0 + 17.0 * t, floor_wl(740.0) + 11.5 + ripple)
        })
        .collect();
    kit.yellow.conduit(&cord, inches(0.17), 7);
    // Spare launch tube clamped upright beside the rack (`cabin_07`).
    let base = station_to_m(741.0, 51.5, floor_wl(741.0));
    tube_shell(c, base, Vec3::Z, 33.0, 2.9);
    for h in [9.0_f32, 24.0] {
        let at = base + Vec3::Z * inches(h);
        c.metal.tube(
            at,
            at + Vec3::Z * inches(1.0),
            inches(3.05),
            inches(3.05),
            28,
        );
    }
    headset(kit, face.at([13.0, 23.2]) + face.normal() * inches(5.0));
}

/// Cream launch tube `length` by `radius` inches, open at the far end.
fn tube_shell(c: &mut Chutes, base: Vec3, dir: Vec3, length: f32, radius: f32) {
    let (l, r) = (inches(length), inches(radius));
    c.cream.tube(base, base + dir * l, r, r, 30);
    c.shadow.tube(
        base + dir * (l + 0.0002),
        base + dir * (l + 0.0006),
        0.88 * r,
        0.88 * r,
        30,
    );
}

/// One packed dropsonde: a brown cardboard sleeve with white caps and a label.
fn sonde(c: &mut Chutes, foot: Vec3, dir: Vec3) {
    let r = inches(1.62);
    let at = |d: f32| foot + dir * inches(d);
    c.paper.tube(at(0.0), at(1.0), r * 1.04, r * 1.04, 22);
    c.kraft.tube(at(1.0), at(15.2), r, r, 22);
    c.paper.tube(at(3.0), at(5.2), r * 1.006, r * 1.006, 22);
    c.paper.tube(at(15.2), at(16.4), r * 1.04, r * 0.98, 22);
}

/// The end of a sonde lying in the stowage rack; the rest of it cannot be seen.
fn sonde_end(c: &mut Chutes, foot: Vec3, dir: Vec3) {
    let r = inches(1.62);
    let at = |d: f32| foot + dir * inches(d);
    c.kraft.tube(at(11.0), at(15.2), r, r, 14);
    c.paper.tube(at(15.2), at(16.4), r * 1.04, r * 0.98, 14);
}

/// Free-fall chute: a cast elbow with a hinged pressure lid, the long olive tube seated in it.
fn build_free_fall_chute(c: &mut Chutes, fs: f32, bl: f32) {
    let floor = floor_wl(fs);
    let dir = Vec3::new(-0.20, 0.64, 0.74).normalize();
    let root = station_to_m(fs, bl, floor);
    let at = |d: f32| root + dir * inches(d);
    c.cream.casting(
        root + Vec3::Z * inches(0.3),
        Vec3::X * inches(6.4),
        Vec3::Y * inches(8.4),
        Vec3::Z * inches(0.3),
        inches(0.25),
    );
    c.cream
        .tube(at(-3.0), at(9.4), inches(4.4), inches(3.7), 40);
    c.metal
        .tube(at(9.0), at(10.4), inches(4.3), inches(4.3), 40);
    c.shadow
        .tube(at(10.4), at(10.45), inches(3.6), inches(3.6), 40);
    c.olive
        .tube(at(4.0), at(46.0), inches(2.65), inches(2.65), 36);
    c.metal
        .tube(at(45.4), at(46.3), inches(2.78), inches(2.78), 36);
    c.shadow
        .tube(at(46.3), at(46.34), inches(2.4), inches(2.4), 36);
    // Lid swung open to starboard on its hinge.
    let hinge = at(9.7) + Vec3::X * inches(4.5);
    let lid = (dir * 0.35 + Vec3::X * 0.42 + Vec3::Z * 0.55).normalize();
    let reach = (Vec3::X - lid * lid.x).normalize();
    let middle = hinge + reach * inches(5.0);
    c.cream.tube(
        middle - lid * inches(0.35),
        middle + lid * inches(0.35),
        inches(4.9),
        inches(4.9),
        40,
    );
    c.shadow.tube(
        middle + lid * inches(0.35),
        middle + lid * inches(0.40),
        inches(4.5),
        inches(4.5),
        40,
    );
    c.cream.tube(
        middle + lid * inches(0.40),
        middle + lid * inches(0.46),
        inches(4.1),
        inches(4.1),
        40,
    );
    c.metal.tube(
        hinge - Vec3::Y * inches(1.6),
        hinge + Vec3::Y * inches(1.6),
        inches(0.42),
        inches(0.42),
        14,
    );
    // Latch bail.
    let side = dir.cross(Vec3::X).normalize_or(Vec3::Y);
    let bail = [
        at(8.0) - Vec3::X * inches(4.6) + side * inches(2.4),
        at(12.0) - Vec3::X * inches(8.2) + side * inches(1.6),
        at(12.0) - Vec3::X * inches(8.2) - side * inches(1.6),
        at(8.0) - Vec3::X * inches(4.6) - side * inches(2.4),
    ];
    c.metal.conduit(&bail, inches(0.27), 8);
    handwheel(c, at(4.5) - side * inches(6.6), -side, inches(2.1));
}

/// Pressurised sonde launcher: a cream tube standing in a chain-driven gate valve.
fn build_sonde_launcher(c: &mut Chutes, fs: f32, bl: f32) {
    let floor = floor_wl(fs);
    let dir = Vec3::new(-0.29, 0.35, 0.89).normalize();
    let root = station_to_m(fs, bl, floor);
    let at = |d: f32| root + dir * inches(d);
    c.cream.casting(
        root + Vec3::Z * inches(0.3),
        Vec3::X * inches(6.0),
        Vec3::Y * inches(7.6),
        Vec3::Z * inches(0.3),
        inches(0.25),
    );
    c.cream
        .tube(at(-2.0), at(5.0), inches(3.9), inches(3.5), 34);
    c.black.tube(at(5.0), at(6.0), inches(4.6), inches(4.6), 40);
    c.metal.tube(at(6.0), at(6.8), inches(4.2), inches(4.2), 40);
    c.black.tube(at(6.8), at(7.8), inches(2.9), inches(2.9), 34);
    let (u, v) = {
        let u = dir.any_orthonormal_vector();
        (u, dir.cross(u))
    };
    for k in 0..26_u32 {
        let (s, co) = (TAU * k as f32 / 26.0).sin_cos();
        let out = u * co + v * s;
        c.black.casting(
            at(5.5) + out * inches(4.75),
            out * inches(0.22),
            dir * inches(0.62),
            dir.cross(out) * inches(0.40),
            inches(0.12),
        );
    }
    c.cream
        .tube(at(7.8), at(25.4), inches(2.0), inches(2.0), 34);
    c.metal
        .tube(at(24.2), at(26.0), inches(2.15), inches(2.15), 34);
    c.shadow
        .tube(at(26.0), at(26.05), inches(1.8), inches(1.8), 34);
    // Gate valve body and hand crank outboard of the tube.
    c.cream.casting(
        at(3.0) + Vec3::X * inches(4.6),
        Vec3::X * inches(2.4),
        Vec3::Y * inches(1.9),
        Vec3::Z * inches(2.2),
        inches(0.5),
    );
    handwheel(c, at(3.0) + Vec3::X * inches(8.4), Vec3::X, inches(2.0));
}

/// Loose deck cover for a chute, with its bow handle.
fn deck_cover(c: &mut Chutes, fs: f32, bl: f32) {
    let base = station_to_m(fs, bl, floor_wl(fs));
    c.cream.tube(
        base,
        base + Vec3::Z * inches(0.7),
        inches(5.6),
        inches(5.4),
        40,
    );
    let grip: Vec<Vec3> = [-2.4_f32, -2.0, 0.0, 2.0, 2.4]
        .into_iter()
        .zip([0.6_f32, 1.7, 2.1, 1.7, 0.6])
        .map(|(x, z)| base + Vec3::new(inches(x), inches(0.4 * x), inches(z)))
        .collect();
    c.black.conduit(&grip, inches(0.32), 8);
}

/// Spoked red handwheel on a short stem along `axis`.
fn handwheel(c: &mut Chutes, centre: Vec3, axis: Vec3, radius: f32) {
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    c.metal
        .tube(centre - axis * inches(2.4), centre, 0.011, 0.010, 12);
    let at = |k: u32, n: u32| {
        let (s, co) = (TAU * k as f32 / n as f32).sin_cos();
        centre + (u * co + v * s) * radius
    };
    let rim: Vec<Vec3> = (0..=28_u32).map(|k| at(k, 28)).collect();
    c.red.conduit(&rim, inches(0.24), 8);
    for spoke in 0..3_u32 {
        c.red
            .tube(centre, at(spoke, 3), inches(0.22), inches(0.18), 8);
    }
}

/// Stowage rack of packed sondes aft of the chutes, their ends facing the operator.
fn build_stowage(kit: &mut RackKit, c: &mut Chutes) {
    let face = fore_face(AFT_RACK_FACE_FS, 35.0);
    let empty: &[(Unit, f32)] = &[(Unit::Fitted, 34.0)];
    kit.rack(&Rack {
        face,
        size: [38.0, 36.0, 26.0],
        bays: &[empty, empty],
    });
    for row in 0..7_u32 {
        for column in 0..8_u32 {
            // Four to a bay, either side of the middle post.
            let bay = if column < 4 { -9.3 } else { 9.3 };
            let x = bay + 4.1 * ((column % 4) as f32 - 1.5);
            let packed = (row * 5 + column * 3) % 7 != 0;
            if packed {
                let foot = face.at([x, 4.0 + 4.5 * row as f32]) - face.normal() * inches(16.0);
                sonde_end(c, foot, face.normal());
            }
        }
    }
}
