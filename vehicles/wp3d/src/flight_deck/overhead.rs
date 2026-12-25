//! WP-3D overhead switch panels (`FS 204..229`) read from `cockpit_01`, `cockpit_02`, and
//! `cockpit_03`: the exterior-light bar over the centre windshield, a broad centre panel dense
//! with electrical, start, and anti-ice switches, two short wings falling outboard, the
//! engine oil gauges to starboard, and the lamp box and ditching hatch behind. The plates are
//! pale grey with black lettering; only the light bar is black.
//!
//! Widths scale from the light bar, which spans the same `31.5 in` in all three photographs.

use glam::Vec3;

use super::{
    BRUSHED_STEEL, CONSOLE_SLATE, DECK_GREY, HAZARD_YELLOW, LAMP_RED, LAMP_WARM, MACHINED_ALU,
    OVERHEAD_BLUE_GREY, SWITCH_COVER, interior, overhead_gauges, wp3d_flood_lamp_m,
};
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit, outline_block};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim};

/// Forward edge of the centre panel `(FS, WL)`, inches.
const FRONT_FS_WL_IN: (f32, f32) = (206.0, 192.7);
/// Aft edge of the centre panel `(FS, WL)`, inches.
const AFT_FS_WL_IN: (f32, f32) = (228.6, 199.2);
/// Station of the middle of every overhead panel, inches.
const CENTRE_FS_IN: f32 = 217.3;
/// Half-width of the flat centre panel, inches.
const CENTRE_HALF_BL_IN: f32 = 26.4;
/// Outward fall of the wing panels, radians.
const WING_FALL_RAD: f32 = 0.40;
/// Width of a wing panel from its hinge line outboard, inches.
const WING_WIDTH_IN: f32 = 13.2;
/// Front edge of every panel at the centre and at the wings' hinges, inches ahead of the middle.
const FRONT_Y_IN: f32 = -11.6;
/// How much farther aft the outer front corner of a wing panel lies than the hinge corner, inches.
/// Rays through that corner in `cockpit_01` and `cockpit_02` agree on one fall (19 to 23 degrees)
/// only if it lies 6 to 8 inches back, which also keeps the panel behind the windshield header.
const WING_SWEEP_IN: f32 = 6.5;

/// Panel waterline at station `fs` on the centreline, inches.
pub(super) fn overhead_wl(fs: f32) -> f32 {
    let ((f0, w0), (f1, w1)) = (FRONT_FS_WL_IN, AFT_FS_WL_IN);
    w0 + (w1 - w0) * (fs - f0) / (f1 - f0)
}

/// Direction from the panel's front edge to its aft edge.
fn aftward() -> Vec3 {
    let ((f0, w0), (f1, w1)) = (FRONT_FS_WL_IN, AFT_FS_WL_IN);
    station_to_m(f1, 0.0, w1) - station_to_m(f0, 0.0, w0)
}

fn centre_face() -> Face {
    Face::new(
        station_to_m(CENTRE_FS_IN, 0.0, overhead_wl(CENTRE_FS_IN)),
        Vec3::X,
        aftward(),
    )
}

/// Wing panel face on `side`, its origin 6.6 in outboard of the hinge line.
fn wing_face(side: f32) -> Face {
    let (sin, cos) = WING_FALL_RAD.sin_cos();
    let outward = Vec3::new(side * cos, 0.0, -sin);
    let hinge = station_to_m(
        CENTRE_FS_IN,
        side * CENTRE_HALF_BL_IN,
        overhead_wl(CENTRE_FS_IN),
    );
    Face::new(hinge + outward * (6.6 * INCH_M), outward * side, aftward())
}

/// Front edge of a wing panel at `x` inches outboard of its middle: the panel's own `y`.
pub(super) fn wing_front_y(x: f32) -> f32 {
    let along = (0.5 + x / WING_WIDTH_IN).clamp(0.0, 1.0);
    FRONT_Y_IN + WING_SWEEP_IN * along
}

/// Point on the front edge of the overhead panels at model `x`, metres.
pub(super) fn front_edge(x: f32) -> Vec3 {
    let (side, bl) = (x.signum(), x.abs() / INCH_M);
    if bl <= CENTRE_HALF_BL_IN {
        return centre_face().at([x / INCH_M, FRONT_Y_IN]);
    }
    let half = 0.5 * WING_WIDTH_IN;
    let out = ((bl - CENTRE_HALF_BL_IN) / WING_FALL_RAD.cos() - half).min(half);
    wing_face(side).at([side * out, wing_front_y(out)])
}

/// Corners of a plate on the wing at `side` that follows the swept front edge and ends at `aft`,
/// `inset` inches inside the panel's edges.
fn wing_outline(side: f32, inset: f32, aft: f32) -> [[f32; 2]; 4] {
    let half = 0.5 * WING_WIDTH_IN - inset;
    [
        [-side * half, wing_front_y(-half) + inset],
        [side * half, wing_front_y(half) + inset],
        [side * half, aft],
        [-side * half, aft],
    ]
}

/// Builds all overhead panel, light bar, gauge block, flood lamp, and ditching-hatch prims.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    let mut covers = MeshBuilder::new();
    add_centre_banks(&mut kit, &mut covers);
    add_wing_banks(&mut kit);
    let mut out = forward_light_bar();
    out.push(interior("Overhead/ConsoleTray", DECK_GREY, tray()));
    out.push(interior("Overhead/SwitchCovers", SWITCH_COVER, covers));
    out.extend(overhead_gauges::prims(wing_face(-1.0), wing_face(1.0)));
    out.extend(kit.into_prims("/Wp3d/FlightDeck/Overhead/", OVERHEAD_BLUE_GREY));
    out.extend(lamps_and_ditching_hatch());
    out
}

/// Sheet-metal tray and dividers the switch panels are screwed to.
fn tray() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let f = centre_face();
    let n = f.normal();
    // The front edge stops at the panel plates, where the windshield header leaves no room.
    let half_length = aftward() * 0.486;
    let shift = aftward() * 0.026;
    mesh.slab(
        f.at([0.0, 0.0]) + shift - n * 0.012,
        Vec3::X * (26.6 * INCH_M),
        half_length,
        n * 0.0115,
    );
    for side in [-1.0_f32, 1.0] {
        outline_block(
            &mut mesh,
            wing_face(side),
            &wing_outline(side, 0.3, 12.0),
            [-0.0165, -0.0005],
        );
        mesh.slab(
            f.at([side * 26.5, 0.0]) + shift + n * 0.002,
            Vec3::X * 0.005,
            half_length,
            n * 0.006,
        );
    }
    mesh
}

/// Switch banks of the centre panel: five columns, front row first.
const CENTRE_BANKS: [[Bank; 5]; 3] = [
    [
        Bank::Meters,
        Bank::Switches,
        Bank::Selectors,
        Bank::Switches,
        Bank::Meters,
    ],
    [
        Bank::Switches,
        Bank::Selectors,
        Bank::Switches,
        Bank::Switches,
        Bank::Selectors,
    ],
    [
        Bank::Selectors,
        Bank::Switches,
        Bank::Selectors,
        Bank::Switches,
        Bank::Switches,
    ],
];

fn add_centre_banks(kit: &mut PanelKit, covers: &mut MeshBuilder) {
    let f = centre_face();
    let columns = [
        (-21.2_f32, 10.2_f32),
        (-10.9, 10.0),
        (0.0, 11.4),
        (10.9, 10.0),
        (21.2, 10.2),
    ];
    for (banks, (y, h)) in
        CENTRE_BANKS
            .into_iter()
            .zip([(-9.0_f32, 5.2_f32), (-3.0, 6.4), (3.7, 6.6)])
    {
        for (kind, (x, w)) in banks.into_iter().zip(columns) {
            kit.bank(f, [x, y], [w, h], kind);
        }
    }
    // Rows of switches along the aft edge, a few guarded (`cockpit_03`).
    let n = f.normal();
    for (i, (x, w)) in columns.into_iter().enumerate() {
        kit.plate(f, [x, 9.4], [w, 4.4]);
        for k in 0..4_u32 {
            let at = [x + (k as f32 - 1.5) * 2.3, 9.9];
            match (i, k) {
                (0 | 1, _) => continue,
                (3, 1 | 2) => kit.guard(f, at),
                (2, _) => kit.knob(f, at, 0.30),
                _ => kit.toggle(f, at),
            }
            kit.legend(f, [at[0], 8.0], 1.3);
        }
    }
    // Four large clear covers over the port columns.
    for x in [-23.4_f32, -18.8, -13.5, -8.9] {
        covers.casting(
            f.on_plate([x, 9.7]) + n * 0.012,
            Vec3::X * 0.041,
            f.up_axis() * 0.036,
            n * 0.012,
            0.005,
        );
        kit.legend(f, [x, 7.75], 2.6);
    }
}

fn add_wing_banks(kit: &mut PanelKit) {
    let port = wing_face(-1.0);
    kit.plate_outline(port, &wing_outline(-1.0, 0.15, 3.1));
    kit.bank(port, [0.0, 7.2], [12.8, 8.0], Bank::Selectors);
    let starboard = wing_face(1.0);
    kit.plate_outline(starboard, &wing_outline(1.0, 0.15, 9.1));
    kit.bank(starboard, [0.0, 10.4], [12.8, 2.4], Bank::Switches);
}

/// Exterior light, wiper, and bell cut-out bar hanging over the centre windshield.
fn forward_light_bar() -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    let mut housing = MeshBuilder::new();
    let mut button = MeshBuilder::new();
    let f = Face::new(station_to_m(205.4, 0.0, 191.2), Vec3::X, Vec3::Z);
    let n = f.normal();
    housing.slab(
        f.at([0.0, 0.0]) - n * 0.022,
        Vec3::X * (15.8 * INCH_M),
        Vec3::Z * (1.55 * INCH_M),
        n * 0.0215,
    );
    kit.plate(f, [0.0, 0.0], [31.4, 3.0]);
    for i in 0..15_u32 {
        let x = -13.6 + 1.94 * i as f32;
        match i {
            7 => {}
            0 | 1 | 13 | 14 => kit.knob(f, [x, -0.25], 0.40),
            _ => kit.toggle(f, [x, -0.35]),
        }
    }
    button.tube(
        f.at([0.0, 0.0]) + n * 0.002,
        f.at([0.0, 0.0]) + n * 0.020,
        0.015,
        0.0135,
        22,
    );
    let mut out = vec![
        interior("Overhead/ForwardLightBar", FACEPLATE_BLACK, housing),
        interior("Overhead/FireBellCutout", LAMP_RED, button),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/Overhead/LightBar", FACEPLATE_BLACK));
    out
}

/// Flood lamps and the `FS 262..286` ditching escape hatch with its yellow surround
/// (`cockpit_03`).
fn lamps_and_ditching_hatch() -> Vec<Wp3dMeshPrim> {
    let mut shrouds = MeshBuilder::new();
    let mut lenses = MeshBuilder::new();
    let mut surround = MeshBuilder::new();
    let mut hatch = MeshBuilder::new();
    let mut handle = MeshBuilder::new();
    let mut lamp_box = MeshBuilder::new();
    lamp_box.casting(
        station_to_m(231.6, 0.0, 201.4),
        Vec3::X * (20.0 * INCH_M),
        Vec3::Y * (2.9 * INCH_M),
        Vec3::Z * (1.4 * INCH_M),
        0.012,
    );
    for pos in [
        Vec3::from_array(wp3d_flood_lamp_m()),
        station_to_m(231.4, -11.5, 199.6),
        station_to_m(231.4, 11.5, 199.6),
    ] {
        shrouds.tube(pos + Vec3::Z * 0.020, pos, 0.032, 0.030, 24);
        lenses.ellipsoid(pos - Vec3::Z * 0.002, Vec3::new(0.027, 0.027, 0.008), 18, 8);
    }
    for (a, b) in [
        ((262.0_f32, -14.0_f32), (263.4_f32, 14.0_f32)),
        ((284.6, -14.0), (286.0, 14.0)),
        ((262.0, -14.6), (286.0, -13.2)),
        ((262.0, 13.2), (286.0, 14.6)),
    ] {
        surround.cuboid(station_to_m(b.0, a.1, 207.2), station_to_m(a.0, b.1, 209.0));
    }
    hatch.cuboid(
        station_to_m(284.6, -13.2, 208.3),
        station_to_m(263.4, 13.2, 209.0),
    );
    let grip: Vec<Vec3> = [
        (-4.0_f32, 208.2_f32),
        (-3.8, 206.6),
        (3.8, 206.6),
        (4.0, 208.2),
    ]
    .map(|(bl, wl)| station_to_m(266.0, bl, wl))
    .to_vec();
    handle.conduit(&grip, 0.008, 12);
    vec![
        interior("Overhead/LampBox", CONSOLE_SLATE, lamp_box),
        interior("Overhead/FloodLampShrouds", BRUSHED_STEEL, shrouds),
        interior("Overhead/FloodLampLenses", LAMP_WARM, lenses),
        interior("Overhead/DitchingHatchFrame", HAZARD_YELLOW, surround),
        interior("Overhead/DitchingHatchPanel", DECK_GREY, hatch),
        interior("Overhead/DitchingHatchHandle", MACHINED_ALU, handle),
    ]
}
