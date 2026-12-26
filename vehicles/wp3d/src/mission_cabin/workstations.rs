//! Mission-cabin workstations: the flight director's and navigator's consoles, the radar rack,
//! and the science stations 2, 3, 4, and C3X.
//!
//! Positions come from the published floor plan (`floor_plan`). Racks face aft with a seat
//! behind each; station 3 also carries a tower facing forward (`csl_2008_pushing_buttons`,
//! `csl_2008_N43RF_interior_during_preflight`, both N43RF). Which unit sits where is taken from
//! those photographs where they show it and is otherwise an estimate.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::floor_plan::{
    C3X_FACE_FS, FORWARD_FACE_FS, STATION_2_FACE_FS, STATION_3_FS, STATION_4_FACE_FS,
};
use super::liner::floor_wl;
use super::materials::{
    CLIPBOARD_BROWN, DESK_LAMINATE, MonitorSpec, build_monitor, inches, station_cuboid,
};
use super::racks::{Finish, Rack, RackKit, Unit, aft_face, fore_face};
use Finish::{Black, Grey};
use Unit::{
    Blank, Chassis, Clocks, Door, Drives, Fitted, Keyboard, Modules, Open, Panel, Patch, Receiver,
    Scope, Screen, Shelf,
};

/// Buttock line of the middle of the 40-inch double racks.
const RACK_BL_IN: f32 = 35.0;
/// Usual `[width, height, depth]` of a double rack, inches.
const DOUBLE_IN: [f32; 3] = [40.0, 46.5, 26.0];

/// Builds every workstation forward of the dropsonde station.
pub(super) fn workstation_prims() -> Vec<Wp3dMeshPrim> {
    let mut kit = RackKit::new();
    let mut desk = MeshBuilder::new();
    let mut wood = MeshBuilder::new();
    let mut prims = Vec::new();
    build_flight_director(&mut kit, &mut desk, &mut prims);
    build_navigator(&mut kit, &mut desk);
    build_radar_rack(&mut kit, &mut desk, &mut prims);
    build_station_3(&mut kit);
    build_station_4(&mut kit);
    build_c3x(&mut kit);
    for (fs, bl) in [(338.0, -47.6), (493.5, -47.0)] {
        clipboard(&mut kit, &mut wood, fs, bl);
    }
    prims.extend(kit.into_prims("/Wp3d/MissionCabin/ScienceConsoles"));
    for (name, material, mesh) in [
        ("WorkDesks", DESK_LAMINATE, desk),
        ("Clipboards", CLIPBOARD_BROWN, wood),
    ] {
        prims.push(fixed(
            &format!("/Wp3d/MissionCabin/ScienceConsoles/{name}"),
            Wp3dPartRole::CabinInterior,
            material,
            mesh,
        ));
    }
    prims
}

/// Monitor let into a rack: `[x, y]` on the face and `[w, h]` of the picture, inches.
pub(super) fn fit_monitor(
    kit: &mut RackKit,
    prims: &mut Vec<Wp3dMeshPrim>,
    f: Face,
    (prefix, artwork_key): (&str, &str),
    xy: [f32; 2],
    [w, h]: [f32; 2],
) {
    let spec = MonitorSpec {
        prefix,
        artwork_key,
        centre: f.at(xy) + f.normal() * inches(0.7),
        facing: f.normal(),
        up_hint: f.up_axis(),
        width_m: inches(w),
        height_m: inches(h),
        depth_m: inches(2.0),
    };
    build_monitor(&spec, &mut kit.bezel, &mut kit.metal, &mut kit.green, prims);
}

/// Work surface `deep` inches out from a rack at `height` inches up its face, on two brackets.
fn work_desk(desk: &mut MeshBuilder, kit: &mut RackKit, f: Face, width: f32, y: f32, deep: f32) {
    RackKit::block(desk, f, [0.0, y], [width, 1.1, deep], deep, 0.3);
    let (u, n) = (f.up_axis(), f.normal());
    for side in [-1.0_f32, 1.0] {
        let foot = f.at([side * (0.5 * width - 2.0), y - 0.6]);
        let bracket = [foot, foot + n * inches(deep - 2.0), foot - u * inches(5.0)];
        for out in [f.right_axis(), -f.right_axis()] {
            kit.cream.polygon(&bracket, out);
        }
    }
}

fn clipboard(kit: &mut RackKit, wood: &mut MeshBuilder, fs: f32, bl: f32) {
    let wl = floor_wl(fs) + 26.2;
    station_cuboid(
        wood,
        [fs - 4.6, fs + 4.6],
        [bl - 3.4, bl + 3.4],
        [wl, wl + 0.14],
    );
    station_cuboid(
        &mut kit.paper,
        [fs - 3.9, fs + 4.4],
        [bl - 3.1, bl + 3.1],
        [wl + 0.14, wl + 0.2],
    );
    kit.logs.label_quad(
        station_to_m(fs + 0.6, bl, wl + 0.23),
        Vec3::X * inches(3.0),
        Vec3::Y * inches(3.7),
    );
    station_cuboid(
        &mut kit.steel,
        [fs - 4.5, fs - 3.4],
        [bl - 1.6, bl + 1.6],
        [wl + 0.2, wl + 0.5],
    );
}

/// Surface lying flat `out` inches in front of `f` at `y` inches up it.
fn on_desk(f: Face, y: f32, out: f32) -> Face {
    Face::new(f.at([0.0, y]) + f.normal() * inches(out), Vec3::X, Vec3::Z)
}

/// Flight director's console beside the port forward bubble (`cabin_01`,
/// `csl_2008_Marty_flight_directing`): two displays over a cream desk with charts on it.
fn build_flight_director(kit: &mut RackKit, desk: &mut MeshBuilder, prims: &mut Vec<Wp3dMeshPrim>) {
    let face = aft_face(FORWARD_FACE_FS, -RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: [40.0, 49.0, 26.0],
        bays: &[
            &[
                (Panel(Black, Bank::Switches), 3.6),
                (Fitted, 16.2),
                (Panel(Black, Bank::Keys), 3.6),
                (Blank, 3.4),
                (Receiver(Grey), 5.2),
                (Chassis, 8.8),
                (Open, 5.8),
            ],
            &[
                (Panel(Black, Bank::Selectors), 3.6),
                (Fitted, 16.2),
                (Panel(Black, Bank::Switches), 3.6),
                (Blank, 3.4),
                (Panel(Black, Bank::Breakers), 6.6),
                (Drives, 9.6),
                (Blank, 3.6),
            ],
        ],
    });
    let shown = [
        (
            "WeatherRadarMonitor",
            "weather_radar_ppi",
            -9.7,
            [14.5, 11.8],
        ),
        (
            "ProfileMonitor",
            "flight_director_profile",
            9.7,
            [15.0, 11.8],
        ),
    ];
    for (name, key, x, size) in shown {
        let prefix = format!("/Wp3d/MissionCabin/FlightDirector/{name}");
        fit_monitor(kit, prims, face, (&prefix, key), [x, 35.8], size);
    }
    work_desk(desk, kit, face, 39.0, 21.0, 10.0);
    let top = on_desk(face, 21.6, 8.0);
    kit.laptop(top, [8.0, 0.0], 0.0, true);
    headset(kit, top.at([-5.0, 0.9]));
    rack_top_phone(kit, face);
    kit.binders(face, [-17.0, 49.6], 9.0, &[1.6, 2.4, 1.2, 2.0, 1.5]);
    kit.gooseneck(face.at([17.6, 47.5]), Vec3::new(-0.5, -0.6, -0.5));
}

/// Carpeted rack top with the cabin telephone in its cream box, and a card of numbers taped to
/// the frame (`cabin_05`, N43RF). The card's print is only lines.
fn rack_top_phone(kit: &mut RackKit, face: Face) {
    RackKit::block(
        &mut kit.bezel,
        face,
        [0.0, 49.7],
        [40.0, 0.7, 25.0],
        0.4,
        0.3,
    );
    let mid = [1.0, 56.0];
    RackKit::block(&mut kit.cream, face, mid, [9.0, 12.0, 8.0], -4.0, 0.2);
    RackKit::block(&mut kit.office, face, mid, [5.4, 10.4, 1.0], -3.4, 0.7);
    let front = Face::new(
        face.at([0.0, 0.0]) - face.normal() * inches(3.4),
        face.right_axis(),
        face.up_axis(),
    );
    kit.black.readout(front, [1.0, 59.6], [3.0, 1.2]);
    kit.black.bank(front, [1.0, 55.4], [3.6, 5.0], Bank::Keys);
    let card = [17.9, 41.0];
    RackKit::block(&mut kit.paper, face, card, [3.0, 12.6, 0.05], 0.06, 0.02);
    for i in 0..15_u32 {
        let line = [17.7, 46.4 - 0.78 * i as f32];
        let len = 2.3 - 0.4 * (i % 3) as f32;
        RackKit::mark(&mut kit.bezel, face, line, [len, 0.10], 0.07);
    }
}

/// Navigator's rack beside the starboard forward bubble (`csl_2008_Ryan_navigating`): a raked
/// instrument face over a desk with a sloped keyboard tray and a gooseneck lamp.
fn build_navigator(kit: &mut RackKit, desk: &mut MeshBuilder) {
    let face = aft_face(FORWARD_FACE_FS, RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: [40.0, 53.0, 26.0],
        bays: &[
            &[
                (Panel(Black, Bank::Selectors), 6.4),
                (Screen, 9.6),
                (Panel(Black, Bank::Keys), 5.0),
                (Panel(Grey, Bank::Switches), 4.2),
                (Blank, 3.0),
                (Drives, 10.0),
                (Door, 12.0),
            ],
            &[
                (Panel(Black, Bank::Meters), 6.6),
                (Panel(Black, Bank::Switches), 5.4),
                (Scope, 6.4),
                (Panel(Black, Bank::Selectors), 6.4),
                (Blank, 3.4),
                (Chassis, 8.0),
                (Open, 14.0),
            ],
        ],
    });
    work_desk(desk, kit, face, 39.0, 23.0, 10.0);
    // Keyboard tray hung from the desk edge, sloping down to the lap.
    let edge = face.at([-7.0, 21.8]) + face.normal() * inches(10.5);
    let slope = Vec3::new(0.0, 0.72, 0.69);
    let tray = Face::new(edge, Vec3::X, slope);
    RackKit::block(
        &mut kit.office,
        tray,
        [0.0, -4.2],
        [19.0, 8.6, 0.5],
        0.5,
        0.2,
    );
    RackKit::block(
        &mut kit.bezel,
        tray,
        [0.0, -4.2],
        [16.5, 6.4, 0.8],
        1.2,
        0.2,
    );
    let caps = Face::new(
        tray.at([0.0, -4.2]) + tray.normal() * inches(1.15),
        Vec3::X,
        slope,
    );
    kit.black.bank(caps, [0.0, 0.0], [15.6, 5.4], Bank::Keys);
    kit.gooseneck(face.at([12.0, 51.0]), Vec3::new(-0.4, -0.7, -0.6));
    let top = on_desk(face, 23.6, 7.0);
    kit.sheets(top.at([-4.0, 0.0]), &[-14.0, 6.0, 21.0]);
    kit.binders(face, [-13.0, 53.0], 6.0, &[2.2, 1.2, 1.8]);
}

/// Station 2: the tail Doppler and lower-fuselage radar rack.
fn build_radar_rack(kit: &mut RackKit, desk: &mut MeshBuilder, prims: &mut Vec<Wp3dMeshPrim>) {
    let face = aft_face(STATION_2_FACE_FS, -RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: [41.0, 47.0, 27.0],
        bays: &[
            &[
                (Scope, 5.6),
                (Fitted, 14.0),
                (Panel(Black, Bank::Switches), 4.4),
                (Blank, 2.6),
                (Modules, 5.6),
                (Chassis, 8.0),
                (Open, 4.4),
            ],
            &[
                (Panel(Grey, Bank::Selectors), 4.2),
                (Fitted, 15.4),
                (Panel(Black, Bank::Selectors), 4.4),
                (Blank, 2.6),
                (Receiver(Grey), 5.2),
                (Panel(Grey, Bank::Breakers), 5.0),
                (Open, 7.8),
            ],
        ],
    });
    for (name, key, x, y, size) in [
        ("LfRadarPpi", "weather_radar_ppi", -9.9, 33.2, [13.0, 10.6]),
        ("TdrConsole", "doppler_tdr_console", 9.9, 34.0, [15.2, 12.2]),
    ] {
        let prefix = format!("/Wp3d/MissionCabin/RadarScientist/{name}");
        fit_monitor(kit, prims, face, (&prefix, key), [x, y], size);
    }
    work_desk(desk, kit, face, 40.0, 21.0, 9.0);
    let keys = Face::new(
        face.at([6.0, 21.6]) + face.normal() * inches(4.8),
        Vec3::X,
        Vec3::Y,
    );
    RackKit::block(&mut kit.bezel, keys, [0.0, 0.0], [15.5, 6.2, 0.9], 0.9, 0.2);
    let caps = Face::new(
        keys.at([0.0, 0.0]) + Vec3::Z * inches(0.85),
        Vec3::X,
        Vec3::Y,
    );
    kit.black.bank(caps, [0.0, 0.0], [14.6, 5.2], Bank::Keys);
    headset(kit, face.at([-6.0, 22.5]) + face.normal() * inches(5.0));
    kit.printer(face, [9.0, 47.0], 7.0);
    kit.chassis_on_top(face, [-10.0, 47.0], [15.0, 4.4, 14.0]);
}

/// Station 3: the tall forward-facing tower inboard with a lower half beside it, and two
/// operators' consoles on the aft side.
fn build_station_3(kit: &mut RackKit) {
    let [fore, aft] = STATION_3_FS;
    let tower = fore_face(fore, -22.6);
    kit.cabinet(&Rack {
        face: tower,
        size: [20.0, 58.5, aft - fore - 1.9],
        bays: &[&[
            (Patch, 5.2),
            (Panel(Black, Bank::Keys), 4.4),
            (Clocks, 3.6),
            (Chassis, 4.6),
            (Modules, 9.0),
            (Drives, 14.0),
            (Door, 14.8),
        ]],
    });
    let low = fore_face(fore, -44.0);
    kit.cabinet(&Rack {
        face: low,
        size: [22.0, 44.0, aft - fore - 1.9],
        bays: &[&[
            (Screen, 8.6),
            (Panel(Grey, Bank::Selectors), 3.4),
            (Shelf, 9.0),
            (Keyboard, 4.6),
            (Chassis, 7.6),
            (Open, 8.0),
        ]],
    });
    kit.twin_screens(low, [0.0, 38.4]);
    build_station_3_aft(kit);
    kit.sheets(low.at([3.0, 44.2]) - low.normal() * inches(8.0), &[11.0]);
    kit.binders(low, [-6.0, 44.0], 5.0, &[1.4, 2.2, 1.2, 1.8]);
}

/// The consoles let into the aft side of station 3.
fn build_station_3_aft(kit: &mut RackKit) {
    let aft = STATION_3_FS[1];
    let inboard = aft_face(aft, -22.6);
    let units: [(Unit, f32); 8] = [
        (Panel(Grey, Bank::Switches), 4.2),
        (Patch, 4.0),
        (Screen, 11.4),
        (Receiver(Grey), 4.6),
        (Keyboard, 5.0),
        (Chassis, 9.0),
        (Modules, 5.8),
        (Open, 10.0),
    ];
    kit.front(inboard, [20.0, 58.5], &[&units]);
    let outboard = aft_face(aft, -44.0);
    let units: [(Unit, f32); 7] = [
        (Panel(Black, Bank::Selectors), 4.2),
        (Screen, 10.6),
        (Receiver(Black), 4.4),
        (Keyboard, 5.0),
        (Panel(Grey, Bank::Meters), 5.6),
        (Chassis, 6.6),
        (Open, 5.0),
    ];
    kit.front(outboard, [22.0, 44.0], &[&units]);
}

/// Station 4, ahead of the port locker.
fn build_station_4(kit: &mut RackKit) {
    let face = aft_face(STATION_4_FACE_FS, -RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: DOUBLE_IN,
        bays: &[
            &[
                (Screen, 10.6),
                (Modules, 5.8),
                (Keyboard, 5.0),
                (Receiver(Grey), 5.2),
                (Chassis, 9.0),
                (Open, 8.8),
            ],
            &[
                (Panel(Grey, Bank::Meters), 6.2),
                (Patch, 4.0),
                (Shelf, 9.0),
                (Panel(Black, Bank::Selectors), 4.6),
                (Drives, 9.4),
                (Open, 11.0),
            ],
        ],
    });
    kit.laptop(face, [9.4, 46.5], 7.0, true);
    kit.chassis_on_top(face, [-8.6, 46.5], [17.0, 5.2, 16.0]);
    headset(kit, face.at([-8.0, 52.4]) - face.normal() * inches(8.0));
}

/// Station C3X, across the aisle behind the load centre.
fn build_c3x(kit: &mut RackKit) {
    let face = aft_face(C3X_FACE_FS, RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: DOUBLE_IN,
        bays: &[
            &[
                (Scope, 6.0),
                (Panel(Grey, Bank::Meters), 6.2),
                (Receiver(Black), 5.0),
                (Panel(Grey, Bank::Switches), 4.4),
                (Chassis, 8.0),
                (Drives, 8.0),
                (Open, 6.8),
            ],
            &[
                (Screen, 10.4),
                (Panel(Grey, Bank::Selectors), 4.6),
                (Keyboard, 5.0),
                (Modules, 5.8),
                (Receiver(Grey), 5.2),
                (Chassis, 7.4),
                (Open, 6.0),
            ],
        ],
    });
    kit.printer(face, [9.0, 46.5], 7.0);
    kit.laptop(face, [-9.6, 46.5], 7.0, true);
}

/// Green-cupped headset lying on its side, `at` the middle of its band.
pub(super) fn headset(kit: &mut RackKit, at: Vec3) {
    let band: Vec<Vec3> = (0..=14_u32)
        .map(|i| {
            let (s, c) = (std::f32::consts::PI * i as f32 / 14.0).sin_cos();
            at + Vec3::new(inches(3.3) * c, inches(3.4) * s, inches(0.5 + 1.2 * s))
        })
        .collect();
    kit.bezel.conduit(&band, inches(0.28), 8);
    for side in [-1.0_f32, 1.0] {
        let cup = at + Vec3::new(inches(3.3 * side), 0.0, inches(0.6));
        let shell = Vec3::new(inches(0.95), inches(1.35), inches(1.6));
        kit.office.ellipsoid(cup, shell, 18, 12);
        kit.bezel.ellipsoid(
            cup - Vec3::X * inches(0.7 * side),
            Vec3::new(inches(0.65), inches(1.2), inches(1.45)),
            18,
            12,
        );
    }
    let lead: Vec<Vec3> = (0..=90_u32)
        .map(|i| {
            let t = i as f32 / 90.0;
            let (s, c) = (t * 15.0 * std::f32::consts::TAU).sin_cos();
            at + Vec3::new(
                inches(-3.8 - 5.0 * t + 0.28 * c),
                inches(-1.0 + 2.5 * (3.0 * t).sin()),
                inches(0.45 + 0.28 * s),
            )
        })
        .collect();
    kit.bezel.conduit(&lead, inches(0.07), 5);
}
