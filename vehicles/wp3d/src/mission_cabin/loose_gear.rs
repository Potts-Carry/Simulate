//! The long unit over the wing box and the loose things of a working cabin: cable runs, hanging
//! headsets, fire extinguishers, bags, placards, and taped-on sheets.
//!
//! The placard over the starboard window and the tape beside it are in `cabin_04` and
//! `cabin_08`, the lead slung from the grab pipe in `csl_2004_at_work_looking_aft`, the orange
//! rucksack and the clear plastic sack in `cabin_03`, the headset by the starboard window in
//! `cabin_08` (hung just aft of the glass here, so that it stays clear). The other places are estimates. Print is
//! suggested by lines and never readable.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fair_curve, fixed, mat};
use crate::upholstery::pad;

use super::floor_plan::OVERWING_FS;
use super::liner::{floor_wl, hem_wl};
use super::materials::{
    BEZEL_CHARCOAL, PAPER_WHITE, STAINLESS_STEEL, VALVE_SAFETY_RED, inches, inner_wall_normal,
    wall_point,
};
use super::racks::{Finish, Rack, RackKit, Unit};

/// Yellowed masking tape.
const TAPE_TAN: Wp3dMaterial = mat([0.50, 0.41, 0.25], 0.0, 0.75);
/// Orange nylon of the rucksack.
const BAG_ORANGE: Wp3dMaterial = mat([0.55, 0.17, 0.03], 0.0, 0.75);
/// Olive canvas of the crew bags.
const BAG_OLIVE: Wp3dMaterial = mat([0.055, 0.060, 0.035], 0.0, 0.88);
/// Cloudy white plastic sheet.
const SACK_WHITE: Wp3dMaterial = mat([0.52, 0.53, 0.54], 0.0, 0.32);

#[derive(Default)]
struct Loose {
    cable: MeshBuilder,
    pale: MeshBuilder,
    red: MeshBuilder,
    steel: MeshBuilder,
    paper: MeshBuilder,
    tape: MeshBuilder,
    orange: MeshBuilder,
    olive: MeshBuilder,
    sack: MeshBuilder,
}

/// Builds the overwing unit and the loose gear.
pub(super) fn loose_gear_prims() -> Vec<Wp3dMeshPrim> {
    let mut kit = RackKit::new();
    let mut m = Loose::default();
    build_overwing_unit(&mut kit);
    build_cables(&mut m);
    for (fs, bl) in [(377.6, -29.0), (617.0, 45.0), (876.0, 24.0)] {
        extinguisher(&mut m, fs, bl);
    }
    placard(&mut m, 779.0, 178.0, 1.0, [10.0, 7.4]);
    placard(&mut m, 530.0, 176.0, -1.0, [8.0, 6.0]);
    placard(&mut m, 1037.0, 176.0, -1.0, [7.4, 5.6]);
    placard(&mut m, 668.0, 172.0, 1.0, [6.4, 8.2]);
    for (fs, wl, side) in [(740.0, 177.0, 1.0), (596.0, 174.0, -1.0)] {
        sheet(&mut m.tape, [fs, wl], side, [5.2, 9.6], 3.05);
    }
    hung_headset(&mut m, [767.0, 166.0], 1.0);
    build_bags(&mut m);
    let mut prims = kit.into_prims("/Wp3d/MissionCabin/OverwingUnit");
    prims.extend(
        [
            ("Cables", BEZEL_CHARCOAL, m.cable),
            ("PaleLeads", PAPER_WHITE, m.pale),
            ("RedFittings", VALVE_SAFETY_RED, m.red),
            ("Brackets", STAINLESS_STEEL, m.steel),
            ("Placards", PAPER_WHITE, m.paper),
            ("Tape", TAPE_TAN, m.tape),
            ("Rucksack", BAG_ORANGE, m.orange),
            ("CrewBags", BAG_OLIVE, m.olive),
            ("PlasticSack", SACK_WHITE, m.sack),
        ]
        .map(|(name, material, mesh)| {
            fixed(
                &format!("/Wp3d/MissionCabin/LooseGear/{name}"),
                Wp3dPartRole::CabinInterior,
                material,
                mesh,
            )
        }),
    );
    prims
}

/// Desk-high unit along the starboard side over the wing box, below the window sills.
fn build_overwing_unit(kit: &mut RackKit) {
    use Finish::{Black, Grey};
    use Unit::{Chassis, Door, Drives, Modules, Open, Panel, Patch, Receiver, Shelf};
    let [fore, aft] = OVERWING_FS;
    let mid = 0.5 * (fore + aft);
    let f = Face::new(
        station_to_m(mid, 38.6, floor_wl(mid) + 4.6),
        Vec3::NEG_Y,
        Vec3::Z,
    );
    kit.rack(&Rack {
        face: f,
        size: [aft - fore - 1.0, 28.0, 13.0],
        bays: &[
            &[
                (Panel(Grey, Bank::Switches), 4.4),
                (Chassis, 8.6),
                (Open, 11.0),
            ],
            &[(Patch, 4.4), (Modules, 6.0), (Shelf, 9.0), (Open, 4.6)],
            &[(Drives, 11.0), (Receiver(Black), 5.0), (Open, 8.0)],
            &[(Panel(Black, Bank::Selectors), 5.0), (Door, 19.0)],
        ],
    });
    kit.chassis_on_top(f, [-32.0, 28.0], [16.0, 5.6, 11.0]);
    kit.laptop(f, [-8.0, 28.0], 2.0, true);
    kit.printer(f, [32.0, 28.0], 0.6);
    kit.binders(f, [9.0, 28.0], 1.0, &[1.8, 1.2, 2.2, 1.6]);
}

/// Smooth cable of `radius` inches through station points.
fn cable(mesh: &mut MeshBuilder, points: &[[f32; 3]], radius: f32) {
    let path: Vec<Vec3> = points
        .iter()
        .map(|&[fs, bl, wl]| station_to_m(fs, bl, wl))
        .collect();
    mesh.conduit(&fair_curve(&path, 6), inches(radius), 7);
}

/// Bundles down the walls behind the racks and leads slung along the grab pipe.
fn build_cables(m: &mut Loose) {
    for (fs, side) in [
        (318.0_f32, -1.0_f32),
        (452.0, 1.0),
        (470.0, -1.0),
        (540.0, -1.0),
        (622.0, -1.0),
        (686.0, 1.0),
        (722.0, 1.0),
    ] {
        for k in 0..4_u32 {
            let k = k as f32;
            // Out from under the blanket's hem and down behind the rack.
            let path: Vec<Vec3> = [-2.0_f32, 5.0, 12.0, 20.0, 29.0]
                .into_iter()
                .enumerate()
                .map(|(i, drop)| {
                    let wander = 1.1 * (fs + 1.9 * i as f32 + 2.3 * k).sin();
                    let inset = 3.5 + 0.12 * k + 0.05 * drop.max(0.0);
                    wall_point(fs + 1.5 * k + wander, hem_wl(side) - drop, side, inset)
                })
                .collect();
            let mesh = if k > 2.0 { &mut m.pale } else { &mut m.cable };
            mesh.conduit(&fair_curve(&path, 6), inches(0.17 + 0.05 * (k % 2.0)), 7);
        }
    }
    // Lead tied along the pipe, hanging in loops between its ties.
    for k in 0..9_u32 {
        let from = 440.0 + 28.0 * k as f32;
        let drop = 0.8 + 0.9 * (from * 0.7).sin().abs();
        cable(
            &mut m.pale,
            &[
                [from, 1.4, 201.4],
                [from + 14.0, 1.9, 201.2 - drop],
                [from + 28.0, 1.4, 201.4],
            ],
            0.14,
        );
        cable(
            &mut m.cable,
            &[
                [from + 27.4, 0.0, 200.8],
                [from + 27.6, 1.8, 200.7],
                [from + 27.4, 1.8, 202.2],
            ],
            0.08,
        );
    }
}

/// Headset on a wall hook at `[fs, wl]`, its microphone boom and its coiled lead down to the
/// ledge.
fn hung_headset(m: &mut Loose, [fs, wl]: [f32; 2], side: f32) {
    let at = |along: f32, down: f32, out: f32| wall_point(fs + along, wl - down, side, 3.1 + out);
    m.steel
        .tube(at(0.0, 0.0, 0.0), at(0.0, -0.3, 1.8), 0.0025, 0.0025, 8);
    let band: Vec<Vec3> = (0..=16_u32)
        .map(|i| {
            let (s, c) = (std::f32::consts::PI * i as f32 / 16.0).sin_cos();
            at(2.9 * c, 4.4 - 4.3 * s, 1.5)
        })
        .collect();
    m.cable.conduit(&band, inches(0.26), 8);
    for along in [-2.9_f32, 2.9] {
        let cup = at(along, 5.4, 1.6);
        let shell = Vec3::new(inches(1.25), inches(1.0), inches(1.6));
        m.cable.ellipsoid(cup, shell, 16, 10);
        let rim = Vec3::new(inches(1.35), inches(0.45), inches(1.7));
        m.olive.ellipsoid(cup, rim, 16, 10);
    }
    let boom = [
        at(-2.9, 5.6, 2.4),
        at(-4.4, 4.0, 3.0),
        at(-4.7, 1.8, 3.4),
        at(-4.6, 0.6, 3.4),
    ];
    m.cable.conduit(&fair_curve(&boom, 5), inches(0.09), 6);
    m.cable.tube(
        at(-4.6, 1.0, 3.4),
        at(-4.6, -0.5, 3.4),
        inches(0.36),
        inches(0.3),
        10,
    );
    let coil: Vec<Vec3> = (0..=160_u32)
        .map(|i| {
            let t = i as f32 / 160.0;
            let (s, c) = (t * 26.0 * std::f32::consts::TAU).sin_cos();
            at(3.0 + 3.6 * t + 0.4 * c, 7.0 + 11.0 * t, 1.6 + 0.4 * s)
        })
        .collect();
    m.cable.conduit(&coil, inches(0.07), 4);
}

/// Red bottle in a steel clip, standing against the end of a rack.
fn extinguisher(m: &mut Loose, fs: f32, bl: f32) {
    let foot = station_to_m(fs, bl, floor_wl(fs) + 1.0);
    let profile = [
        [0.0, 0.0],
        [0.1, 2.0],
        [0.6, 2.3],
        [12.0, 2.3],
        [13.6, 1.5],
        [14.2, 0.7],
        [15.4, 0.7],
        [15.4, 0.0],
    ]
    .map(|[h, r]| [inches(h), inches(r)]);
    m.red.revolve(foot, Vec3::Z, &profile, 26);
    let up = |h: f32| foot + Vec3::Z * inches(h);
    for h in [3.0_f32, 9.6] {
        m.steel
            .tube(up(h), up(h + 0.8), inches(2.38), inches(2.38), 26);
    }
    m.steel.slab(
        up(16.0),
        Vec3::Y * inches(2.4),
        Vec3::X * inches(0.4),
        Vec3::Z * inches(0.2),
    );
    let hose = [
        up(15.0),
        up(15.2) + Vec3::Y * inches(2.6),
        up(11.0) + Vec3::Y * inches(3.2),
        up(5.0) + Vec3::Y * inches(2.8),
    ];
    m.cable.conduit(&fair_curve(&hose, 6), inches(0.33), 9);
}

/// Sheet of `[along, up]` inches lying on the sidewall, `inset` inches in from the skin.
fn sheet(mesh: &mut MeshBuilder, [fs, wl]: [f32; 2], side: f32, [w, h]: [f32; 2], inset: f32) {
    let n = inner_wall_normal(fs, wl, side);
    let up = n.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = if up.z < 0.0 { -up } else { up };
    mesh.slab(
        wall_point(fs, wl, side, inset) + n * inches(0.05),
        Vec3::Y * inches(0.5 * w),
        up * inches(0.5 * h),
        n * inches(0.03),
    );
}

/// Red-edged emergency card with lines for its print.
fn placard(m: &mut Loose, fs: f32, wl: f32, side: f32, [w, h]: [f32; 2]) {
    sheet(&mut m.red, [fs, wl], side, [w, h], 3.12);
    sheet(&mut m.paper, [fs, wl], side, [w - 0.7, h - 0.7], 3.18);
    for i in 0..6_u32 {
        let at = [fs, wl + (0.32 - 0.12 * i as f32) * h];
        let len = (0.8 - 0.09 * (i % 3) as f32) * w;
        sheet(&mut m.cable, at, side, [len, 0.16], 3.24);
    }
}

/// Rucksack and plastic sack beside the launch chutes, crew bags on the lockers and the deck.
fn build_bags(m: &mut Loose) {
    let floor = floor_wl(782.0);
    pad(
        &mut m.orange,
        station_to_m(784.0, 51.0, floor + 7.0),
        Vec3::Z * inches(1.0) + Vec3::Y * inches(14.0),
        Vec3::X * inches(5.2),
        Vec3::Z * inches(6.6),
        0,
    );
    pad(
        &mut m.cable,
        station_to_m(782.0, 46.6, floor + 5.0),
        Vec3::Y * inches(10.0),
        Vec3::Z * inches(4.2),
        Vec3::X * inches(1.8),
        0,
    );
    for (fs, bl, up, size) in [
        (822.0_f32, 50.0_f32, 7.0_f32, [17.0_f32, 6.4_f32, 6.6_f32]),
        (826.0, 45.0, 4.6, [12.0, 5.6, 4.2]),
    ] {
        pad(
            &mut m.sack,
            station_to_m(fs, bl, floor_wl(fs) + up),
            Vec3::new(0.0, inches(size[0]), inches(1.4)),
            Vec3::X * inches(size[1]),
            Vec3::Z * inches(size[2]),
            1,
        );
    }
    for (fs, bl, up, long) in [
        (948.0_f32, 30.0_f32, 44.6_f32, 19.0_f32),
        (742.0, -44.0, 5.0, 18.0),
        (930.0, -34.0, 6.0, 20.0),
    ] {
        pad(
            &mut m.olive,
            station_to_m(fs, bl, floor_wl(fs) + up),
            Vec3::Y * inches(long),
            Vec3::X * inches(6.0),
            Vec3::Z * inches(4.6),
            1,
        );
    }
}
