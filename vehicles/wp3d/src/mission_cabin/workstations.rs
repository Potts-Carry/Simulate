//! Mission-cabin workstations: the flight director's console, the Doppler radar operator's
//! rack, the science racks, and the electrical load centre.
//!
//! Racks stand in rows with their fronts facing aft and a seat behind each, plain side panels
//! along the aisle (`cabin_07`, `cabin_08`). Which instruments sit in which rack is a plausible
//! arrangement, not a survey: no reference photograph shows the forward half of the cabin.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};

use super::liner::floor_wl;
use super::materials::{
    CLIPBOARD_BROWN, DESK_LAMINATE, MonitorSpec, build_monitor, inches, station_cuboid,
};
use super::racks::{Finish, Rack, RackKit, Unit, aft_face};
use Finish::{Black, Grey};
use Unit::{Blank, Chassis, Fitted, Keyboard, Modules, Open, Panel, Receiver, Scope, Screen};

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
    build_radar_operator(&mut kit, &mut desk, &mut prims);
    build_science_racks(&mut kit);
    build_load_centre(&mut kit);
    for (fs, bl) in [(323.0, -21.0), (407.5, -49.0)] {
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

/// Flight director's console against the forward bulkhead, beside the port forward bubble.
fn build_flight_director(kit: &mut RackKit, desk: &mut MeshBuilder, prims: &mut Vec<Wp3dMeshPrim>) {
    let face = aft_face(318.0, -RACK_BL_IN);
    kit.rack(&Rack {
        face,
        size: [40.0, 49.0, 20.0],
        bays: &[
            &[
                (Panel(Black, Bank::Switches), 3.6),
                (Fitted, 16.2),
                (Panel(Black, Bank::Keys), 3.6),
                (Blank, 3.4),
                (Receiver(Grey), 5.2),
                (Chassis, 8.8),
                (Blank, 5.8),
            ],
            &[
                (Panel(Black, Bank::Selectors), 3.6),
                (Fitted, 16.2),
                (Panel(Black, Bank::Switches), 3.6),
                (Blank, 3.4),
                (Panel(Black, Bank::Breakers), 6.6),
                (Open, 9.6),
                (Blank, 3.6),
            ],
        ],
    });
    for (name, key, x, size) in [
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
    ] {
        let prefix = format!("/Wp3d/MissionCabin/FlightDirector/{name}");
        fit_monitor(kit, prims, face, (&prefix, key), [x, 35.8], size);
    }
    work_desk(desk, kit, face, 39.0, 21.0, 11.0);
    let on_desk = Face::new(
        face.at([0.0, 21.6]) + face.normal() * inches(9.0),
        Vec3::X,
        Vec3::Z,
    );
    kit.laptop(on_desk, [-9.0, 0.0], 0.0, true);
    headset(kit, on_desk.at([3.0, 0.9]));
}

/// Tail Doppler and lower-fuselage radar rack.
fn build_radar_operator(kit: &mut RackKit, desk: &mut MeshBuilder, prims: &mut Vec<Wp3dMeshPrim>) {
    let face = aft_face(402.0, -RACK_BL_IN - 0.5);
    kit.rack(&Rack {
        face,
        size: [41.0, 47.0, 28.0],
        bays: &[
            &[
                (Scope, 5.6),
                (Fitted, 14.0),
                (Panel(Black, Bank::Switches), 4.4),
                (Blank, 2.6),
                (Modules, 5.6),
                (Chassis, 8.0),
                (Blank, 4.4),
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
    work_desk(desk, kit, face, 40.0, 21.0, 11.0);
    let keys = Face::new(
        face.at([6.0, 21.6]) + face.normal() * inches(5.6),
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
    headset(kit, face.at([-6.0, 22.5]) + face.normal() * inches(6.0));
    kit.printer(face, [9.0, 47.0], 7.0);
}

/// The three science racks aft of the radar station.
fn build_science_racks(kit: &mut RackKit) {
    let port = aft_face(478.0, -RACK_BL_IN);
    kit.rack(&Rack {
        face: port,
        size: DOUBLE_IN,
        bays: &[
            &[
                (Screen, 8.6),
                (Modules, 5.8),
                (Keyboard, 5.0),
                (Receiver(Grey), 5.2),
                (Blank, 3.2),
                (Chassis, 9.0),
                (Panel(Grey, Bank::Switches), 4.4),
                (Blank, 3.4),
            ],
            &[
                (Panel(Grey, Bank::Meters), 6.2),
                (Screen, 11.6),
                (Keyboard, 5.0),
                (Panel(Black, Bank::Selectors), 4.6),
                (Chassis, 8.0),
                (Open, 9.2),
            ],
        ],
    });
    kit.laptop(port, [-6.6, 46.5], 7.0, true);
    kit.laptop(port, [8.0, 46.5], 7.0, true);

    let port_aft = aft_face(604.0, -RACK_BL_IN);
    kit.rack(&Rack {
        face: port_aft,
        size: DOUBLE_IN,
        bays: &[
            &[
                (Panel(Grey, Bank::Switches), 4.4),
                (Scope, 6.0),
                (Modules, 5.8),
                (Keyboard, 5.0),
                (Chassis, 9.8),
                (Panel(Grey, Bank::Keys), 4.4),
                (Open, 9.2),
            ],
            &[
                (Screen, 9.4),
                (Receiver(Black), 5.2),
                (Panel(Black, Bank::Breakers), 5.8),
                (Blank, 4.4),
                (Modules, 5.8),
                (Chassis, 9.0),
                (Blank, 5.0),
            ],
        ],
    });
    kit.laptop(port_aft, [-7.6, 46.5], 6.0, true);
    kit.laptop(port_aft, [6.8, 46.5], 7.0, true);
    build_starboard_science_rack(kit);
}

/// The science rack across the aisle.
fn build_starboard_science_rack(kit: &mut RackKit) {
    let starboard = aft_face(548.0, RACK_BL_IN);
    kit.rack(&Rack {
        face: starboard,
        size: DOUBLE_IN,
        bays: &[
            &[
                (Screen, 10.4),
                (Panel(Grey, Bank::Selectors), 4.6),
                (Keyboard, 5.0),
                (Modules, 5.8),
                (Receiver(Grey), 5.2),
                (Chassis, 9.6),
                (Blank, 4.0),
            ],
            &[
                (Scope, 6.0),
                (Panel(Grey, Bank::Meters), 6.2),
                (Receiver(Black), 5.0),
                (Panel(Grey, Bank::Switches), 4.4),
                (Chassis, 8.0),
                (Chassis, 8.0),
                (Open, 7.0),
            ],
        ],
    });
    kit.printer(starboard, [9.0, 46.5], 7.0);
}

/// Electrical load centre along the starboard aisle: breakers, meters, and bus switching.
fn build_load_centre(kit: &mut RackKit) {
    let face = Face::new(
        station_to_m(415.0, 21.0, floor_wl(415.0) + 4.6),
        Vec3::NEG_Y,
        Vec3::Z,
    );
    let breakers = Panel(Black, Bank::Breakers);
    kit.rack(&Rack {
        face,
        size: [82.0, 62.0, 20.0],
        bays: &[
            &[(breakers, 19.0), (breakers, 19.0), (Blank, 21.6)],
            &[
                (Panel(Grey, Bank::Meters), 11.4),
                (Panel(Grey, Bank::Switches), 10.0),
                (breakers, 16.6),
                (Chassis, 10.6),
                (Blank, 11.0),
            ],
            &[
                (Panel(Grey, Bank::Selectors), 8.0),
                (breakers, 15.0),
                (breakers, 15.0),
                (Chassis, 10.6),
                (Blank, 11.0),
            ],
            &[(breakers, 19.0), (breakers, 19.0), (Blank, 21.6)],
        ],
    });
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
        kit.office.ellipsoid(
            cup,
            Vec3::new(inches(0.95), inches(1.35), inches(1.6)),
            18,
            12,
        );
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
