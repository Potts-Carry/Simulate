//! Fittings hung from the mission-cabin ceiling (`cabin_07`, `cabin_08`): the cream air channel
//! with its gold-tan louvred diffusers, the grab pipe, recessed lights, loudspeakers, eyeball
//! air outlets, and the `FASTEN SEAT BELT` signs.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::Face;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::lettering::letter;
use super::materials::{
    BEZEL_CHARCOAL, CABIN_FLUORESCENT, CABINET_CREAM, DIFFUSER_TAN, PIPE_GREY, SIGN_RED,
    TRACK_ALUMINUM, inches, station_cuboid,
};

/// Underside of the air channel.
const CHANNEL_WL: f32 = 202.6;
/// Underside of fittings let into the hung ceiling.
const FLUSH_WL: f32 = 203.6;

#[derive(Default)]
struct Fittings {
    cream: MeshBuilder,
    tan: MeshBuilder,
    pipe: MeshBuilder,
    light: MeshBuilder,
    dark: MeshBuilder,
    metal: MeshBuilder,
    red: MeshBuilder,
}

/// Builds every ceiling fitting of the mission cabin.
pub(super) fn ceiling_prims() -> Vec<Wp3dMeshPrim> {
    let mut f = Fittings::default();
    build_channel(&mut f);
    build_grab_pipe(&mut f);
    for k in 0..11_u32 {
        let fs = 336.0 + 62.0 * k as f32;
        recessed_light(&mut f, fs, -9.5);
        eyeball_outlet(&mut f, fs + 20.0, -17.0);
        eyeball_outlet(&mut f, fs + 8.0, 23.0);
        if k % 2 == 0 {
            loudspeaker(&mut f, fs + 30.0, -9.5);
        }
    }
    seat_belt_sign(&mut f, [300.2, 0.0, 199.6], 1.0);
    // Its end stands about 5 in inboard of the locker below it (`cabin_08`).
    seat_belt_sign(&mut f, [706.0, -13.4, 200.8], 0.78);
    [
        ("Ceiling/AirChannel", CABINET_CREAM, f.cream),
        ("Ceiling/LouvredDiffusers", DIFFUSER_TAN, f.tan),
        ("Ceiling/GrabPipe", PIPE_GREY, f.pipe),
        ("Ceiling/FluorescentLights", CABIN_FLUORESCENT, f.light),
        ("Ceiling/DarkFittings", BEZEL_CHARCOAL, f.dark),
        ("Ceiling/OutletNozzles", TRACK_ALUMINUM, f.metal),
        ("Ceiling/SeatBeltSigns", SIGN_RED, f.red),
    ]
    .into_iter()
    .map(|(sub, mat, mesh)| {
        fixed(
            &format!("/Wp3d/MissionCabin/{sub}"),
            Wp3dPartRole::CabinInterior,
            mat,
            mesh,
        )
    })
    .collect()
}

/// Cream air channel just starboard of centre, with a pair of louvred diffusers in every bay.
fn build_channel(f: &mut Fittings) {
    station_cuboid(
        &mut f.cream,
        [298.0, 985.0],
        [2.5, 14.5],
        [CHANNEL_WL, 206.0],
    );
    for bay in 0..9_u32 {
        let from = 322.0 + 72.0 * bay as f32;
        for [b0, b1] in [[2.9_f32, 8.2_f32], [8.8, 14.1]] {
            diffuser(f, [from, from + 44.0], [b0, b1]);
        }
        // Riveted gusset beside the pipe between diffusers.
        let g = |fs: f32, bl: f32, wl: f32| station_to_m(fs, bl, wl);
        for out in [Vec3::Y, Vec3::NEG_Y] {
            f.cream.polygon(
                &[
                    g(from + 58.0, 2.5, CHANNEL_WL),
                    g(from + 58.0, -1.5, 204.4),
                    g(from + 58.0, 2.5, 204.4),
                ],
                out,
            );
        }
    }
}

/// One louvred diffuser: a riveted frame round closely pitched slats over a dark throat.
fn diffuser(f: &mut Fittings, [fs0, fs1]: [f32; 2], [b0, b1]: [f32; 2]) {
    let (low, face) = (CHANNEL_WL - 0.45, CHANNEL_WL + 0.1);
    station_cuboid(
        &mut f.dark,
        [fs0 + 0.8, fs1 - 0.8],
        [b0 + 0.7, b1 - 0.7],
        [CHANNEL_WL - 0.06, face],
    );
    for (fs, bl) in [
        ([fs0, fs0 + 1.0], [b0, b1]),
        ([fs1 - 1.0, fs1], [b0, b1]),
        ([fs0, fs1], [b0, b0 + 0.8]),
        ([fs0, fs1], [b1 - 0.8, b1]),
    ] {
        station_cuboid(&mut f.tan, fs, bl, [low, face]);
    }
    let slats = ((fs1 - fs0 - 2.0) / 0.62) as u32;
    for i in 0..slats {
        let c = station_to_m(
            fs0 + 1.3 + 0.62 * i as f32,
            0.5 * (b0 + b1),
            CHANNEL_WL - 0.2,
        );
        f.tan.slab(
            c,
            Vec3::X * inches(0.5 * (b1 - b0) - 0.75),
            Vec3::new(0.0, 0.75, 0.66) * inches(0.24),
            Vec3::new(0.0, -0.66, 0.75) * inches(0.05),
        );
    }
    for i in 0..5_u32 {
        let fs = fs0 + 0.5 + (fs1 - fs0 - 1.0) * i as f32 / 4.0;
        for bl in [b0 + 0.4, b1 - 0.4] {
            f.dark
                .screw(station_to_m(fs, bl, low), Vec3::NEG_Z, 0.0036, fs);
        }
    }
}

fn build_grab_pipe(f: &mut Fittings) {
    let point = |fs: f32| station_to_m(fs, 0.6, 201.6);
    f.pipe
        .tube(point(332.0), point(936.0), inches(0.62), inches(0.62), 14);
    for k in 0..14_u32 {
        let fs = 340.0 + 45.0 * k as f32;
        f.metal
            .tube(point(fs), station_to_m(fs, 0.6, 205.0), 0.006, 0.006, 8);
        f.metal
            .tube(point(fs - 0.6), point(fs + 0.6), 0.0185, 0.0185, 14);
    }
}

/// Recessed cabin light behind a dimpled diffuser in a metal frame.
fn recessed_light(f: &mut Fittings, fs: f32, bl: f32) {
    let c = station_to_m(fs, bl, FLUSH_WL);
    f.metal.casting(
        c,
        Vec3::X * inches(5.2),
        Vec3::Y * inches(7.4),
        Vec3::Z * inches(0.35),
        inches(0.3),
    );
    f.light.slab(
        c - Vec3::Z * inches(0.36),
        Vec3::X * inches(4.0),
        Vec3::Y * inches(6.2),
        Vec3::Z * inches(0.04),
    );
}

/// Square loudspeaker: dished grille in a painted frame.
fn loudspeaker(f: &mut Fittings, fs: f32, bl: f32) {
    let c = station_to_m(fs, bl, FLUSH_WL);
    f.cream.casting(
        c,
        Vec3::X * inches(3.9),
        Vec3::Y * inches(3.9),
        Vec3::Z * inches(0.35),
        inches(0.3),
    );
    for i in 0..5_u32 {
        let r = inches(0.55 + 0.55 * i as f32);
        let base = c - Vec3::Z * inches(0.36);
        f.dark.revolve(
            base,
            Vec3::NEG_Z,
            &[
                [0.0, r],
                [0.0015, r - 0.002],
                [0.0015, r - 0.007],
                [0.0, r - 0.009],
                [0.0, r],
            ],
            24,
        );
    }
}

/// Eyeball air outlet in a dark recessed tray.
fn eyeball_outlet(f: &mut Fittings, fs: f32, bl: f32) {
    let c = station_to_m(fs, bl, FLUSH_WL - 0.1);
    f.dark.casting(
        c,
        Vec3::X * inches(3.4),
        Vec3::Y * inches(2.3),
        Vec3::Z * inches(0.3),
        inches(0.3),
    );
    let ball = c - Vec3::Z * inches(0.5);
    f.metal.ellipsoid(ball, Vec3::splat(inches(0.95)), 16, 10);
    let aim = Vec3::new(-0.35 * bl.signum(), -0.25, -1.0).normalize();
    f.metal.tube(
        ball + aim * inches(0.6),
        ball + aim * inches(1.7),
        inches(0.52),
        inches(0.46),
        14,
    );
}

/// Cream-boxed `FASTEN SEAT BELT` sign facing the cabin aft of it, `size` times the 18.8-inch
/// one over the flight deck door.
fn seat_belt_sign(f: &mut Fittings, [fs, bl, wl]: [f32; 3], size: f32) {
    let (wide, tall) = (9.4 * size, 2.2 * size);
    station_cuboid(
        &mut f.cream,
        [fs, fs + 3.0],
        [bl - wide, bl + wide],
        [wl - tall, wl + tall],
    );
    let face = Face::new(station_to_m(fs + 3.0, bl, wl), Vec3::X, Vec3::Z);
    f.dark.slab(
        face.at([0.0, 0.0]) + face.normal() * 0.0008,
        Vec3::X * inches(8.6 * size),
        Vec3::Z * inches(1.45 * size),
        Vec3::Y * 0.0008,
    );
    let glass = Face::new(
        face.at([0.0, 0.0]) + face.normal() * 0.0017,
        Vec3::X,
        Vec3::Z,
    );
    letter(
        &mut f.red,
        glass,
        [0.0, 0.0],
        1.15 * size,
        "FASTEN SEAT BELT",
    );
}
