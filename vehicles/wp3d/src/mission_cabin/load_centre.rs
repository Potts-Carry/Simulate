//! The electrical load centre along the starboard side of the aisle and the electronics
//! lockers across from it.
//!
//! `csl_2004_at_work_looking_forward` and `csl_2008_N43RF_interior_during_integration` show the
//! load centre as three riveted cream cabinets up to the ceiling, with two rows of breakers
//! behind smoked covers at chest height. The electronics lockers are only outlines on the floor
//! plan; their height and their contents are estimates.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};

use super::floor_plan::{ELECTRONICS_FS, LOAD_CENTRE_FS};
use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, CABINET_CREAM, JOINT_SHADOW, PAPER_WHITE, STAINLESS_STEEL, TRACK_ALUMINUM,
    inches,
};
use super::racks::{Finish, Rack, RackKit, Unit, fore_face};

/// Smoked acrylic over the breakers, drawn as a dark gloss frame between the rows.
const SMOKED_COVER: Wp3dMaterial = mat([0.030, 0.027, 0.022], 0.0, 0.12);
/// Front of the load centre.
const FRONT_BL: f32 = 15.6;
/// Height of the cabinets above their plinth, inches.
const TALL_IN: f32 = 73.0;

#[derive(Default)]
struct Cabinets {
    cream: MeshBuilder,
    shadow: MeshBuilder,
    rivets: MeshBuilder,
    steel: MeshBuilder,
    smoked: MeshBuilder,
    paper: MeshBuilder,
    frame: MeshBuilder,
    breakers: PanelKit,
}

/// Builds the load centre and the electronics lockers.
pub(super) fn load_centre_prims() -> Vec<Wp3dMeshPrim> {
    let mut c = Cabinets {
        breakers: PanelKit::coarse(),
        ..Cabinets::default()
    };
    let [fore, aft] = LOAD_CENTRE_FS;
    let width = (aft - fore) / 3.0;
    for k in 0..3_u32 {
        let fs = fore + (k as f32 + 0.5) * width;
        let f = Face::new(
            station_to_m(fs, FRONT_BL, floor_wl(fs) + 1.4),
            Vec3::NEG_Y,
            Vec3::Z,
        );
        cabinet(&mut c, f, width - 0.25, k);
    }
    // Bare riveted end that faces the navigator's station.
    let end = fore_face(fore, FRONT_BL + 14.0);
    rivet_edge(&mut c, end, [0.0, 32.4], [26.0, 68.0]);
    let mut kit = RackKit::new();
    build_electronics(&mut kit);
    let mut prims = kit.into_prims("/Wp3d/MissionCabin/ElectronicsLockers");
    prims.extend(
        c.breakers
            .into_prims("/Wp3d/MissionCabin/LoadCentre/Breakers", BEZEL_CHARCOAL),
    );
    prims.extend(
        [
            ("Cabinets", CABINET_CREAM, c.cream),
            ("Gaps", JOINT_SHADOW, c.shadow),
            ("Rivets", TRACK_ALUMINUM, c.rivets),
            ("Latches", STAINLESS_STEEL, c.steel),
            ("SmokedCovers", SMOKED_COVER, c.smoked),
            ("Charts", PAPER_WHITE, c.paper),
            ("ChartFrames", BEZEL_CHARCOAL, c.frame),
        ]
        .map(|(name, material, mesh)| {
            fixed(
                &format!("/Wp3d/MissionCabin/LoadCentre/{name}"),
                Wp3dPartRole::CabinInterior,
                material,
                mesh,
            )
        }),
    );
    prims
}

/// One cabinet `w` inches wide: a door with a chart, the breaker band, and a vented lower door.
fn cabinet(c: &mut Cabinets, f: Face, w: f32, k: u32) {
    RackKit::block(
        &mut c.cream,
        f,
        [0.0, 0.5 * TALL_IN],
        [w, TALL_IN, 28.5],
        0.0,
        0.2,
    );
    RackKit::block(
        &mut c.shadow,
        f,
        [0.0, -0.7],
        [w - 1.0, 1.4, 27.0],
        -1.0,
        0.1,
    );
    for (y, h) in [(17.0_f32, 31.6_f32), (61.0, 22.6)] {
        RackKit::leaf(&mut c.cream, f, [0.0, y], [w - 0.7, h, 0.3], 0.16, 0.15);
        rivet_edge(c, f, [0.0, y], [w - 1.7, h - 1.0]);
    }
    // Breaker band: two rows, each behind its own hinged cover.
    for y in [38.2_f32, 45.0] {
        c.breakers.bank(f, [0.0, y], [w - 2.4, 5.6], Bank::Breakers);
        for (dx, dy, size) in [
            (0.0, 3.0, [w - 1.2, 0.5, 1.3]),
            (0.0, -3.0, [w - 1.2, 0.5, 1.3]),
            (0.5 * w - 0.8, 0.0, [0.5, 6.4, 1.3]),
            (0.8 - 0.5 * w, 0.0, [0.5, 6.4, 1.3]),
        ] {
            RackKit::block(&mut c.smoked, f, [dx, y + dy], size, 1.2, 0.08);
        }
        for x in [-0.32_f32, 0.32] {
            RackKit::block(&mut c.steel, f, [x * w, y + 3.0], [1.1, 0.7, 0.2], 1.3, 0.1);
        }
    }
    for x in [-0.20_f32, 0.20] {
        RackKit::block(&mut c.steel, f, [x * w, 51.8], [1.5, 2.2, 0.2], 0.30, 0.3);
        RackKit::block(&mut c.shadow, f, [x * w, 51.9], [0.8, 1.2, 0.1], 0.33, 0.2);
    }
    let vent_y = if k == 2 { 7.0 } else { 9.0 };
    for i in 0..9_u32 {
        let y = vent_y + 0.62 * i as f32;
        RackKit::mark(&mut c.shadow, f, [0.18 * w, y], [6.4, 0.24], 0.18);
    }
    RackKit::block(
        &mut c.steel,
        f,
        [-0.3 * w, 22.0],
        [1.4, 3.0, 0.2],
        0.30,
        0.3,
    );
    chart(c, f, [0.0, 63.6], [0.62 * w, 14.0]);
}

/// Round heads along the four edges of a door.
fn rivet_edge(c: &mut Cabinets, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
    let across = (w / 2.6).round().max(1.0) as u32;
    let up = (h / 2.6).round().max(1.0) as u32;
    let mut head = |at: [f32; 2]| {
        let base = f.at(at) + f.normal() * inches(0.16);
        c.rivets.screw(base, f.normal(), 0.0030, at[0] + at[1]);
    };
    for i in 0..=across {
        let px = x + (i as f32 / across as f32 - 0.5) * w;
        head([px, y - 0.5 * h]);
        head([px, y + 0.5 * h]);
    }
    for i in 1..up {
        let py = y + (i as f32 / up as f32 - 0.5) * h;
        head([x - 0.5 * w, py]);
        head([x + 0.5 * w, py]);
    }
}

/// Framed sheet of small print, suggested by grey lines and never readable.
fn chart(c: &mut Cabinets, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
    RackKit::block(&mut c.frame, f, [x, y], [w + 0.5, h + 0.5, 0.2], 0.24, 0.05);
    RackKit::block(&mut c.paper, f, [x, y], [w, h, 0.2], 0.27, 0.02);
    for i in 0..26_u32 {
        let short = 0.35 * ((i * 5) % 4) as f32 / 4.0;
        let len = (0.84 - short) * w;
        let at = [x - 0.42 * w + 0.5 * len, y + (0.44 - 0.034 * i as f32) * h];
        RackKit::mark(&mut c.frame, f, at, [len, 0.05], 0.275);
    }
}

/// Waist-high open racks along the port side, instruments lashed on top.
fn build_electronics(kit: &mut RackKit) {
    use Finish::{Black, Grey};
    use Unit::{Blank, Chassis, Drives, Modules, Open, Panel, Patch, Receiver, Shelf};
    let [fore, aft] = ELECTRONICS_FS;
    let mid = 0.5 * (fore + aft);
    let f = Face::new(
        station_to_m(mid, -21.0, floor_wl(mid) + 4.6),
        Vec3::Y,
        Vec3::Z,
    );
    kit.rack(&Rack {
        face: f,
        size: [aft - fore - 0.6, 42.0, 24.0],
        bays: &[
            &[
                (Panel(Grey, Bank::Breakers), 6.0),
                (Drives, 11.2),
                (Patch, 4.4),
                (Chassis, 9.0),
                (Open, 9.4),
            ],
            &[
                (Receiver(Black), 5.2),
                (Shelf, 10.0),
                (Modules, 6.0),
                (Panel(Black, Bank::Switches), 4.6),
                (Blank, 3.4),
                (Open, 10.8),
            ],
        ],
    });
    kit.chassis_on_top(f, [-11.0, 42.0], [17.0, 5.2, 15.0]);
    kit.chassis_on_top(f, [12.0, 42.0], [15.0, 3.6, 13.0]);
    kit.binders(f, [-1.2, 42.0], 4.0, &[1.6, 2.2, 1.2]);
}
