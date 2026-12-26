//! Burnt-orange swivel seats of the mission cabin (`cabin_03`, `cabin_04`, `cabin_07`,
//! `cabin_08`): bouclé cushions with raised side bolsters and a rolled headrest on a red-brown
//! frame, a grey pedestal, bright deck rails, and a navy life vest strapped round the back.
//! The rear of the backrest is scaled in `cabin_08` on a back 20 in wide.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::Face;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};
use crate::upholstery::{Headrest, Section, cushion, pad, tapered_pad};

use super::lettering::letter;
use super::liner::floor_wl;
use super::materials::{JOINT_SHADOW, PAPER_WHITE, STAINLESS_STEEL, TRACK_ALUMINUM, inches};

const SEAT_ORANGE: Wp3dMaterial = mat([0.43, 0.088, 0.017], 0.0, 0.95);
const SEAT_FRAME_RED: Wp3dMaterial = mat([0.145, 0.026, 0.018], 0.04, 0.46);
const PEDESTAL_GREY: Wp3dMaterial = mat([0.060, 0.070, 0.076], 0.30, 0.50);
const VEST_NAVY: Wp3dMaterial = mat([0.016, 0.024, 0.062], 0.0, 0.80);
const WEBBING_GREY: Wp3dMaterial = mat([0.070, 0.086, 0.086], 0.0, 0.76);
const POUCH_OLIVE: Wp3dMaterial = mat([0.060, 0.058, 0.032], 0.0, 0.84);
const TAB_YELLOW: Wp3dMaterial = mat([0.72, 0.36, 0.010], 0.0, 0.60);
const TAG_CORAL: Wp3dMaterial = mat([0.56, 0.060, 0.040], 0.0, 0.60);

/// Where one seat is fixed and how it is set.
#[derive(Clone, Copy, Debug)]
pub(super) struct SeatPlace {
    /// Pedestal station and buttock line, inches.
    pub(super) at: [f32; 2],
    /// Heading: 0 faces forward, positive turns to starboard, degrees.
    pub(super) yaw_deg: f32,
    /// Whether a life vest is strapped round the back.
    pub(super) vest: bool,
    /// Whether the armrests are stowed upright.
    pub(super) arms_up: bool,
}

#[derive(Default)]
struct SeatMeshes {
    orange: MeshBuilder,
    frame: MeshBuilder,
    pedestal: MeshBuilder,
    vest: MeshBuilder,
    webbing: MeshBuilder,
    pouch: MeshBuilder,
    tag: MeshBuilder,
    ink: MeshBuilder,
    rails: MeshBuilder,
    buckles: MeshBuilder,
    labels: MeshBuilder,
    tabs: MeshBuilder,
}

/// Axes of one seat: `at` maps `[right, forward, up]` inches from the deck under the pedestal.
#[derive(Clone, Copy)]
struct SeatFrame {
    base: Vec3,
    right: Vec3,
    fwd: Vec3,
    /// Up the reclined back.
    back: Vec3,
    /// Out of the front of the back cushion.
    chest: Vec3,
}

impl SeatFrame {
    fn new(place: SeatPlace) -> Self {
        let [fs, bl] = place.at;
        let (s, c) = place.yaw_deg.to_radians().sin_cos();
        let fwd = Vec3::new(s, c, 0.0);
        let right = Vec3::new(c, -s, 0.0);
        let back = (Vec3::Z - fwd * 0.19).normalize();
        Self {
            base: station_to_m(fs, bl, floor_wl(fs)),
            right,
            fwd,
            back,
            chest: right.cross(back) * -1.0,
        }
    }

    fn at(self, [r, f, u]: [f32; 3]) -> Vec3 {
        self.base + (self.right * r + self.fwd * f + Vec3::Z * u) * crate::drawing::INCH_M
    }

    /// Point `[right, up the back, out of it]` inches from the root of the backrest.
    fn on_back(self, [r, u, o]: [f32; 3]) -> Vec3 {
        self.at([0.0, -7.6, 18.4])
            + (self.right * r + self.back * u + self.chest * o) * crate::drawing::INCH_M
    }
}

/// Builds every seat in `places`.
pub(super) fn seat_prims(places: &[SeatPlace]) -> Vec<Wp3dMeshPrim> {
    let mut m = SeatMeshes::default();
    for (i, &place) in places.iter().enumerate() {
        let s = SeatFrame::new(place);
        build_pedestal(&mut m, s, place);
        build_cushions(&mut m, s);
        build_armrests(&mut m, s, place.arms_up);
        build_belts(&mut m, s);
        if place.vest {
            build_vest(&mut m, s, &format!("02-0{}", 31 + 7 * i));
        } else {
            build_shoulder_straps(&mut m, s);
        }
        build_back_pouch(&mut m, s);
    }
    [
        ("Seats/OrangeCushions", SEAT_ORANGE, m.orange),
        ("Seats/RedFrames", SEAT_FRAME_RED, m.frame),
        ("Seats/Pedestals", PEDESTAL_GREY, m.pedestal),
        ("Seats/LifeVests", VEST_NAVY, m.vest),
        ("Seats/Webbing", WEBBING_GREY, m.webbing),
        ("Seats/SurvivalPouches", POUCH_OLIVE, m.pouch),
        ("Seats/CrewIdTags", TAG_CORAL, m.tag),
        ("Seats/TagInk", JOINT_SHADOW, m.ink),
        ("Seats/DeckRails", TRACK_ALUMINUM, m.rails),
        ("Seats/Buckles", STAINLESS_STEEL, m.buckles),
        ("Seats/PouchLabels", PAPER_WHITE, m.labels),
        ("Seats/PouchTabs", TAB_YELLOW, m.tabs),
    ]
    .into_iter()
    .filter(|(_, _, mesh)| !mesh.is_empty())
    .map(|(sub, material, mesh)| {
        fixed(
            &format!("/Wp3d/MissionCabin/{sub}"),
            Wp3dPartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

fn build_pedestal(m: &mut SeatMeshes, s: SeatFrame, place: SeatPlace) {
    let [fs, bl] = place.at;
    // Shortened where the wall is near.
    let reach = (62.0 - bl.abs()).min(17.0);
    // Slotted rails laid across the deck, whatever way the seat is turned (`cabin_03`).
    for side in [-1.0_f32, 1.0] {
        let c = station_to_m(fs + side * 6.7, bl, floor_wl(fs) + 0.45);
        m.rails.slab(
            c,
            Vec3::X * inches(reach),
            Vec3::Y * inches(1.1),
            Vec3::Z * inches(0.12),
        );
        for lip in [-0.95_f32, 0.95] {
            m.rails.slab(
                c + (Vec3::Y * lip + Vec3::Z * 0.4) * crate::drawing::INCH_M,
                Vec3::X * inches(reach),
                Vec3::Y * inches(0.14),
                Vec3::Z * inches(0.45),
            );
        }
        for end in [-1.0_f32, 1.0] {
            let foot = c + Vec3::X * inches(end * 8.5) + Vec3::Z * inches(0.8);
            m.pedestal.casting(
                foot,
                Vec3::X * inches(1.7),
                Vec3::Y * inches(1.0),
                Vec3::Z * inches(0.7),
                inches(0.3),
            );
            m.pedestal
                .tube(foot, s.at([0.0, 0.0, 8.0]), inches(0.75), inches(0.75), 10);
        }
    }
    let lift = |u: f32| s.at([0.0, 0.0, u]);
    m.pedestal
        .tube(lift(3.0), lift(11.0), inches(3.3), inches(3.1), 24);
    m.pedestal
        .tube(lift(11.0), lift(14.6), inches(2.2), inches(2.2), 20);
    m.pedestal
        .tube(lift(13.2), lift(14.9), inches(5.4), inches(5.4), 28);
    // Red-brown pan with turned-up sides.
    m.frame.casting(
        s.at([0.0, 0.6, 15.6]),
        s.right * inches(9.4),
        s.fwd * inches(9.2),
        Vec3::Z * inches(0.8),
        inches(0.4),
    );
    for side in [-1.0_f32, 1.0] {
        m.frame.casting(
            s.at([side * 9.8, -4.4, 17.0]),
            s.right * inches(0.35),
            s.fwd * inches(4.6),
            Vec3::Z * inches(1.9),
            inches(0.25),
        );
    }
}

/// Used cushion from `ends`, `across` at each end: sat down in the middle and creased across
/// where it bends. `sat` is how far it is pressed in, as a share of `through`.
fn used_cushion(
    mesh: &mut MeshBuilder,
    ends: [Vec3; 2],
    across: [Vec3; 2],
    through: Vec3,
    [sat, phase]: [f32; 2],
) {
    const STEPS: u32 = 20;
    let ([start, end], [wide, narrow]) = (ends, across);
    let sections: Vec<Section> = (0..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let edge = (t.min(1.0 - t) / 0.16).clamp(0.0, 1.0);
            let round = 0.34 + 0.66 * (1.0 - (1.0 - edge) * (1.0 - edge)).max(0.0).sqrt();
            let pressed = sat * (PI * t).sin().max(0.0);
            let bend = (0.5 + 0.5 * (TAU * (3.3 * t + phase)).cos()).powi(5);
            let full = round * (1.0 - pressed) - 0.07 * bend * edge;
            Section {
                centre: start.lerp(end, t) - through * (0.5 * pressed),
                across: wide.lerp(narrow, t) * (0.84 + 0.16 * round - 0.012 * bend),
                through: through * full,
            }
        })
        .collect();
    cushion(mesh, &sections);
}

fn build_cushions(m: &mut SeatMeshes, s: SeatFrame) {
    used_cushion(
        &mut m.orange,
        [s.at([0.0, -8.0, 18.6]), s.at([0.0, 11.6, 18.9])],
        [s.right * inches(9.9); 2],
        Vec3::Z * inches(2.9),
        [0.24, 0.15],
    );
    // Upholstered rear of the back, its cushion, and the bolsters rising to shoulder height.
    used_cushion(
        &mut m.orange,
        [s.on_back([0.0, -0.4, -2.0]), s.on_back([0.0, 26.8, -2.0])],
        [s.right * inches(10.0), s.right * inches(9.8)],
        s.chest * inches(1.2),
        [0.0, 0.6],
    );
    used_cushion(
        &mut m.orange,
        [s.on_back([0.0, -0.6, 0.0]), s.on_back([0.0, 27.2, 0.0])],
        [s.right * inches(9.8), s.right * inches(9.0)],
        s.chest * inches(2.0),
        [0.16, 0.42],
    );
    for side in [-1.0_f32, 1.0] {
        used_cushion(
            &mut m.orange,
            [
                s.on_back([side * 8.7, 2.4, 1.5]),
                s.on_back([side * 8.2, 26.8, 1.7]),
            ],
            [s.right * inches(1.7), s.right * inches(1.9)],
            s.chest * inches(2.5),
            [0.10, 0.5 + 0.2 * side],
        );
    }
    Headrest {
        centre: s.on_back([0.0, 29.6, 0.9]),
        across: s.right * inches(7.4),
        up: s.back * inches(2.6),
        forward: s.chest * inches(2.0),
        curl: [0.42, 0.40],
    }
    .build(&mut m.orange);
}

fn build_armrests(m: &mut SeatMeshes, s: SeatFrame, up: bool) {
    for side in [-1.0_f32, 1.0] {
        let pivot = s.on_back([side * 11.3, 6.6, 0.6]);
        let (along, broad) = if up {
            (s.back, s.chest)
        } else {
            (s.fwd, s.back)
        };
        m.frame.casting(
            pivot + along * inches(5.6),
            s.right * inches(1.05),
            along * inches(7.2),
            broad * inches(1.35),
            inches(0.35),
        );
        // Padded insert on the face that supports the arm.
        m.pouch.casting(
            pivot + along * inches(6.4) + broad * inches(1.35),
            s.right * inches(0.75),
            along * inches(5.4),
            broad * inches(0.35),
            inches(0.25),
        );
        m.buckles.tube(
            pivot,
            pivot + s.right * inches(side * 1.35),
            inches(0.55),
            inches(0.5),
            14,
        );
    }
}

/// Flat strap `width` inches wide through `points`, lying against a surface facing `out`.
fn strap(mesh: &mut MeshBuilder, points: &[Vec3], out: Vec3, width: f32) {
    for pair in points.windows(2) {
        let &[a, b] = pair else { continue };
        let along = 0.5 * (b - a);
        let across = along.cross(out).normalize_or(Vec3::X) * inches(0.5 * width);
        let thick = across.cross(along).normalize_or(out) * inches(0.05);
        mesh.slab(0.5 * (a + b), along * 1.02, across, thick);
    }
}

fn build_belts(m: &mut SeatMeshes, s: SeatFrame) {
    for side in [-1.0_f32, 1.0] {
        let drape = [
            s.at([side * 10.2, -5.0, 16.4]),
            s.at([side * 10.7, -3.4, 12.0]),
            s.at([side * 11.0, -2.6, 7.4]),
        ];
        strap(&mut m.webbing, &drape, s.right * side, 1.9);
        let [_, _, end] = drape;
        m.buckles.casting(
            end - Vec3::Z * inches(0.8),
            s.fwd * inches(1.3),
            Vec3::Z * inches(1.0),
            s.right * inches(0.22),
            inches(0.15),
        );
    }
    // Headrest webbing.
    for x in [-1.9_f32, 1.9] {
        let over = [
            s.on_back([x, 27.0, 2.6]),
            s.on_back([x, 29.4, 3.1]),
            s.on_back([x, 32.0, 2.0]),
            s.on_back([x, 32.5, 0.4]),
            s.on_back([x, 30.0, -1.4]),
            s.on_back([x, 27.6, -2.0]),
        ];
        strap(&mut m.webbing, &over, s.chest, 1.5);
    }
}

fn build_shoulder_straps(m: &mut SeatMeshes, s: SeatFrame) {
    for side in [-1.0_f32, 1.0] {
        let run = [
            s.on_back([side * 3.0, 27.0, 2.2]),
            s.on_back([side * 3.4, 14.0, 2.3]),
            s.on_back([side * 4.4, 3.4, 2.4]),
            s.at([side * 5.2, -1.0, 20.7]),
        ];
        strap(&mut m.webbing, &run, s.chest, 1.8);
    }
}

/// Life vest strapped over the backrest, with its red number tag and trailing straps.
fn build_vest(m: &mut SeatMeshes, s: SeatFrame, tag: &str) {
    tapered_pad(
        &mut m.vest,
        [s.on_back([0.0, 9.0, 2.0]), s.on_back([0.0, 26.6, 2.0])],
        [s.right * inches(6.9), s.right * inches(5.2)],
        s.chest * inches(0.9),
        0,
    );
    pad(
        &mut m.vest,
        s.on_back([0.0, 7.0, 1.5]),
        s.back * inches(5.6),
        s.right * inches(10.9),
        s.chest * inches(3.1),
        0,
    );
    for side in [-1.0_f32, 1.0] {
        let trail = [
            s.on_back([side * 3.6, 10.0, 3.2]),
            s.on_back([side * 4.0, 3.6, 2.6]),
            s.at([side * 4.6, -3.0, 20.6]),
            s.at([side * 3.2, 1.6, 20.9]),
        ];
        strap(&mut m.vest, &trail, s.chest, 1.4);
    }
    let face = Face::new(s.on_back([0.0, 20.4, 2.95]), -s.right, s.back);
    m.tag.casting(
        face.at([0.0, 0.0]),
        s.right * inches(3.8),
        s.back * inches(1.45),
        s.chest * inches(0.12),
        inches(0.05),
    );
    let print = Face::new(
        face.at([0.0, 0.0]) + s.chest * inches(0.13),
        -s.right,
        s.back,
    );
    letter(&mut m.ink, print, [0.0, 0.0], 1.4, tag);
}

/// Rear of the backrest: headrest tubing, a doubled strap with its adjuster, and the olive
/// pouch with its flap, instruction card, and yellow tab (`cabin_08`).
fn build_back_pouch(m: &mut SeatMeshes, s: SeatFrame) {
    let at = |x: f32, u: f32, o: f32| s.on_back([x, u, o]);
    let block = |mesh: &mut MeshBuilder, c: [f32; 3], half: [f32; 3], radius: f32| {
        let [x, u, o] = c;
        let [w, h, d] = half;
        mesh.casting(
            at(x, u, o),
            s.right * inches(w),
            s.back * inches(h),
            s.chest * inches(d),
            inches(radius),
        );
    };
    // Tubing that carries the headrest.
    let tube = inches(0.38);
    let bar = [at(-5.6, 28.1, -1.9), at(5.2, 28.1, -1.9)];
    let [left, right] = bar;
    m.pedestal.tube(left, right, tube, tube, 10);
    for x in [-5.6_f32, 5.2] {
        m.pedestal
            .tube(at(x, 28.1, -1.9), at(x, 25.0, -1.4), tube, tube, 10);
    }
    block(&mut m.pouch, [2.7, 19.6, -3.9], [3.9, 4.6, 0.75], 0.5);
    block(&mut m.pouch, [2.9, 23.8, -4.7], [4.3, 2.0, 0.22], 0.18);
    for x in [-0.4_f32, 6.0] {
        let hung = [at(x + 0.5, 25.6, -4.6), at(x - 0.3, 28.3, -2.4)];
        strap(&mut m.pouch, &hung, s.chest, 0.9);
    }
    m.tag.tube(
        at(-0.6, 23.4, -4.9),
        at(-0.6, 23.4, -5.02),
        inches(0.22),
        inches(0.22),
        10,
    );
    let plate = |mesh: &mut MeshBuilder, c: [f32; 3], half: [f32; 2]| {
        let [x, u, o] = c;
        let [w, h] = half;
        mesh.slab(
            at(x, u, o),
            s.right * inches(w),
            s.back * inches(h),
            s.chest * inches(0.02),
        );
    };
    plate(&mut m.labels, [2.7, 20.3, -4.68], [3.8, 1.65]);
    plate(&mut m.labels, [3.4, 16.9, -4.68], [2.2, 0.75]);
    plate(&mut m.tabs, [0.1, 20.0, -4.73], [0.6, 1.55]);
    // Pictures and print are too small to read: dark marks only.
    for x in [1.7_f32, 3.2, 4.7] {
        plate(&mut m.ink, [x, 20.8, -4.71], [0.42, 0.42]);
    }
    for u in [19.9_f32, 19.55, 19.2] {
        plate(&mut m.ink, [3.5, u, -4.71], [2.5, 0.05]);
    }
    plate(&mut m.ink, [2.6, 16.8, -4.71], [0.7, 0.35]);
    for x in [-3.5_f32, -2.3] {
        let run = [at(x, 28.4, -2.4), at(x, 26.8, -3.3), at(x, 11.0, -3.3)];
        strap(&mut m.webbing, &run, s.chest, 1.1);
    }
    block(&mut m.buckles, [-2.9, 10.6, -3.4], [1.3, 0.6, 0.16], 0.1);
}
