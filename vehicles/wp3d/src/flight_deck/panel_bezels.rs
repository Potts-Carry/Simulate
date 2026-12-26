//! High-detail P-38G-grade 72-segment revolved stepped instrument bezels, corner mounting
//! screws, recessed `CoverGlass` crystals, `DisplaySurface` dial faces, and the glareshield
//! standby magnetic compass.

use glam::{DMat4, DVec3, Vec3};

use super::{BEZEL_BLACK, BRUSHED_STEEL, CADMIUM, COVER_GLASS, DECK_GREY, DIAL_BLANK, GUARD_RED};
use crate::drawing::station_to_m;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dMeshVertex, Wp3dPartRole, part};

/// Panel board front plane in panel-local `Y` (`-Y` faces the flight crew).
pub(super) const FRONT_Y_M: f32 = -0.004;
/// Instrument board aluminium plate thickness (`1/8 in`).
pub(super) const STOCK_M: f32 = 0.003_175;
/// Bezel rim stand-off proud of the board face.
pub(super) const BEZEL_PROUD_M: f32 = 0.0042;
/// Dial face recess measured inward behind bezel front.
pub(super) const FACE_RECESS_M: f32 = 0.0082;
/// Glass seat recess measured inward behind bezel front.
pub(super) const GLASS_RECESS_M: f32 = 0.0025;
/// Cover crystal thickness.
const CRYSTAL_M: f32 = 0.0013;
/// Bezel outer flange overlap around the punched hole.
const FLANGE_M: f32 = 0.0014;

/// One circular instrument opening on the main panel board.
#[derive(Clone, Copy, Debug)]
pub(super) struct DialSpec {
    /// Place on the board: an instrument-pack layout slot, or a name the pack's layered
    /// instruments list.
    pub(super) slot: &'static str,
    /// Pack instrument the face shows, or `gauge` for a layered one.
    pub(super) instrument: &'static str,
    /// Panel-local `[right_m, up_m]` centre on the board.
    pub(super) centre: [f32; 2],
    /// Outer case/hole diameter, metres.
    pub(super) case_diameter_m: f32,
    /// Visible dial face diameter, metres.
    pub(super) dial_diameter_m: f32,
}

impl DialSpec {
    pub(super) const fn hole_radius(self) -> f32 {
        0.5 * self.case_diameter_m
    }

    pub(super) const fn dial_radius(self) -> f32 {
        0.5 * self.dial_diameter_m
    }

    /// Position in panel-local space `depth` metres proud of the board front face.
    pub(super) const fn at(self, depth: f32) -> Vec3 {
        let [x, z] = self.centre;
        Vec3::new(x, FRONT_Y_M - depth, z)
    }
}

/// 72-segment revolved stepped instrument bezel (matching and exceeding P-38G profile),
/// plus 4 corner slotted mounting screws recessed into the flange ears.
pub(super) fn add_stepped_bezel(bezels: &mut MeshBuilder, screws: &mut MeshBuilder, d: DialSpec) {
    let hole = d.hole_radius();
    let collar = hole + FLANGE_M;
    let inner = d.dial_radius();
    let rim = hole - 0.00035;
    let shoulder = rim - 0.00055;
    let edge = inner + 0.00155;
    let seat = BEZEL_PROUD_M - GLASS_RECESS_M;
    let front = seat + CRYSTAL_M;
    let face = BEZEL_PROUD_M - FACE_RECESS_M;
    let foot = [0.0, collar - 0.00018];
    bezels.revolve(
        d.at(0.0),
        Vec3::NEG_Y,
        &[
            foot,
            [0.00022, collar],
            [0.00045, collar - 0.00028],
            [0.00050, hole + 0.00045],
            [0.00022, hole + 0.00018],
            [0.00022, rim + 0.00019],
            [0.00055, rim],
            [0.00305, rim],
            [0.00375, rim - 0.00018],
            [BEZEL_PROUD_M, shoulder],
            [BEZEL_PROUD_M, shoulder - 0.00028],
            [0.00365, shoulder - 0.00046],
            [0.00365, shoulder - 0.00076],
            [BEZEL_PROUD_M, shoulder - 0.00092],
            [BEZEL_PROUD_M, edge],
            [0.00395, inner + 0.00068],
            [0.00315, inner],
            [front, inner],
            [front, inner + 0.00052],
            [seat, inner + 0.00052],
            [seat, inner],
            [face + 0.00015, inner],
            [face, inner + 0.00014],
            [face, hole - 0.00048],
            [face + 0.00034, hole - 0.00022],
            [0.0, hole - 0.00022],
            foot,
        ],
        72,
    );
    // Four corner mounting screws on standard AN square bolt circle outside the bezel ring.
    let bolt_offset = hole * 0.84;
    let screw_r = (hole * 0.072).clamp(0.0020, 0.0032);
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let pos = d.at(0.0002) + Vec3::new(sx * bolt_offset, 0.0, sz * bolt_offset);
            let angle = (sx * 0.7 + sz * 1.1) + d.centre[0] * 7.0;
            screws.screw(pos, Vec3::NEG_Y, screw_r, angle);
        }
    }
}

/// Recessed 72-segment instrument crystal seated behind the bezel retaining lip.
pub(super) fn add_cover_glass(glass: &mut MeshBuilder, d: DialSpec) {
    let base = d.at(BEZEL_PROUD_M - GLASS_RECESS_M);
    let radius = d.dial_radius() + 0.00032;
    glass.tube(base, base - Vec3::Y * CRYSTAL_M, radius, radius, 72);
}

/// Builds a [`Wp3dPartRole::DisplaySurface`] dial quad at
/// `/Wp3d/FlightDeck/InstrumentPanel/<slot>/<instrument>`.
pub(super) fn dial_face(frame: DMat4, d: DialSpec) -> Wp3dMeshPrim {
    let r = d.dial_radius();
    let c = d.at(BEZEL_PROUD_M - FACE_RECESS_M);
    let corner = |x: f32, z: f32, u: f32, v: f32| Wp3dMeshVertex {
        position: (c + Vec3::new(x * r, 0.0, z * r)).to_array(),
        normal: [0.0, -1.0, 0.0],
        uv: [u, v],
    };
    let mut prim = part(
        &format!(
            "/Wp3d/FlightDeck/InstrumentPanel/{}/{}",
            d.slot, d.instrument
        ),
        Wp3dPartRole::DisplaySurface,
        DIAL_BLANK,
        frame,
        MeshBuilder::new(),
    );
    prim.vertices = vec![
        corner(-1.0, 1.0, 0.0, 0.0),
        corner(1.0, 1.0, 1.0, 0.0),
        corner(1.0, -1.0, 1.0, 1.0),
        corner(-1.0, -1.0, 0.0, 1.0),
    ];
    // Counter-clockwise seen from the flight crew (`-Y`).
    prim.indices = vec![0, 2, 1, 0, 3, 2];
    prim
}

/// Builds panel-mounted adjustment knobs (baro setting, ADI pitch trim, HSI course/heading,
/// clock winding stem) on the lower corners of primary flight instruments.
pub(super) fn add_instrument_knobs(knobs: &mut MeshBuilder, stems: &mut MeshBuilder, d: DialSpec) {
    let corner_sign = match d.slot {
        "flight_altimeter" | "copilot_altimeter" | "clock" | "copilot_clock" => {
            Some((-1.0_f32, -1.0_f32))
        }
        "standby_attitude" | "captain_radar_altimeter" | "copilot_radar_altimeter" => {
            Some((1.0_f32, -1.0_f32))
        }
        _ => None,
    };
    let Some((sx, sz)) = corner_sign else { return };
    let r = d.hole_radius();
    let pos = d.at(0.0) + Vec3::new(sx * r * 0.92, 0.0, sz * r * 0.96);
    stems.tube(pos, pos - Vec3::Y * 0.009, 0.0032, 0.0032, 12);
    knobs.fluted(pos - Vec3::Y * 0.009, Vec3::NEG_Y, 0.0068, 0.0085, 10);
}

/// Builds the glareshield-mounted Standby Magnetic Compass (`magnetic_compass` live slot),
/// deviation card plate, brass compensating screws, and `/Wp3d/FlightDeck/InstrumentPanel/Compass/CoverGlass`.
pub(super) fn magnetic_compass_prims() -> Vec<Wp3dMeshPrim> {
    let origin = station_to_m(199.5, -0.5, 182.3);
    let frame = DMat4::from_translation(DVec3::new(
        f64::from(origin.x),
        f64::from(origin.y),
        f64::from(origin.z),
    ));
    let case_dia = 0.0762_f32;
    let spec = DialSpec {
        slot: "magnetic_compass",
        instrument: "magnetic_compass",
        centre: [0.0, 0.0],
        case_diameter_m: case_dia,
        dial_diameter_m: case_dia * 0.86,
    };
    let (housing, screws, red_lubber, glass_m) = build_compass_meshes(spec);
    let mut glass_prim = part(
        "/Wp3d/FlightDeck/InstrumentPanel/Compass/CoverGlass",
        Wp3dPartRole::CabinGlass,
        Wp3dMaterial {
            opacity: 1.0 - (1.0 - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        frame,
        glass_m,
    );
    glass_prim.double_sided = true;

    let mk = |path: &str, mat, mesh| part(path, Wp3dPartRole::CabinInterior, mat, frame, mesh);
    vec![
        dial_face(frame, spec),
        mk(
            "/Wp3d/FlightDeck/InstrumentPanel/Compass/Housing",
            BEZEL_BLACK,
            housing,
        ),
        mk(
            "/Wp3d/FlightDeck/InstrumentPanel/Compass/Screws",
            CADMIUM,
            screws,
        ),
        mk(
            "/Wp3d/FlightDeck/InstrumentPanel/Compass/LubberLine",
            GUARD_RED,
            red_lubber,
        ),
        glass_prim,
    ]
}

fn build_compass_meshes(spec: DialSpec) -> (MeshBuilder, MeshBuilder, MeshBuilder, MeshBuilder) {
    let mut housing = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut red_lubber = MeshBuilder::new();
    let mut glass_m = MeshBuilder::new();

    housing.casting(
        Vec3::new(0.0, 0.032, 0.0),
        Vec3::X * 0.048,
        Vec3::Z * 0.046,
        Vec3::Y * 0.036,
        0.008,
    );
    // Wide hooded box on two feet that carries it (`cockpit_01`).
    housing.casting(
        Vec3::new(0.0, 0.056, 0.002),
        Vec3::X * 0.108,
        Vec3::Z * 0.052,
        Vec3::Y * 0.050,
        0.006,
    );
    for side in [-1.0_f32, 1.0] {
        housing.cuboid(
            Vec3::new(side * 0.085 - 0.010, 0.030, -0.072),
            Vec3::new(side * 0.085 + 0.010, 0.080, -0.046),
        );
    }
    add_stepped_bezel(&mut housing, &mut screws, spec);
    add_cover_glass(&mut glass_m, spec);
    red_lubber.tube(
        Vec3::new(0.0, FRONT_Y_M - 0.001, -0.024),
        Vec3::new(0.0, FRONT_Y_M - 0.001, 0.024),
        0.0008,
        0.0008,
        8,
    );
    for sx in [-0.014_f32, 0.014] {
        screws.screw(
            Vec3::new(sx, FRONT_Y_M - 0.0035, 0.036),
            Vec3::NEG_Y,
            0.0028,
            sx * 30.0,
        );
    }
    (housing, screws, red_lubber, glass_m)
}

/// Builds a rectangular fixed-artwork `DisplaySurface` screen + beveled bezel + cover glass.
#[allow(clippy::too_many_arguments)]
pub(super) fn rectangular_display_prim(
    frame: DMat4,
    prim_path: &str,
    centre: [f32; 2],
    half: [f32; 2],
    bezels: &mut MeshBuilder,
    screws: &mut MeshBuilder,
    glass: &mut MeshBuilder,
) -> Wp3dMeshPrim {
    let [cx, cz] = centre;
    let [hw, hh] = half;
    let face_y = FRONT_Y_M - (BEZEL_PROUD_M - FACE_RECESS_M);
    let glass_y = FRONT_Y_M - (BEZEL_PROUD_M - GLASS_RECESS_M);

    // Four-bar beveled frame surrounding the aperture.
    let rim = 0.007_f32;
    let depth = 0.0055_f32;
    bezels.cuboid(
        Vec3::new(cx - hw - rim, FRONT_Y_M - depth, cz + hh),
        Vec3::new(cx + hw + rim, FRONT_Y_M + 0.004, cz + hh + rim),
    );
    bezels.cuboid(
        Vec3::new(cx - hw - rim, FRONT_Y_M - depth, cz - hh - rim),
        Vec3::new(cx + hw + rim, FRONT_Y_M + 0.004, cz - hh),
    );
    bezels.cuboid(
        Vec3::new(cx - hw - rim, FRONT_Y_M - depth, cz - hh),
        Vec3::new(cx - hw, FRONT_Y_M + 0.004, cz + hh),
    );
    bezels.cuboid(
        Vec3::new(cx + hw, FRONT_Y_M - depth, cz - hh),
        Vec3::new(cx + hw + rim, FRONT_Y_M + 0.004, cz + hh),
    );
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            screws.screw(
                Vec3::new(
                    cx + sx * (hw + 0.5 * rim),
                    FRONT_Y_M - depth,
                    cz + sz * (hh + 0.5 * rim),
                ),
                Vec3::NEG_Y,
                0.0024,
                sx * sz * 0.6,
            );
        }
    }
    glass.label_quad(Vec3::new(cx, glass_y, cz), Vec3::X * hw, Vec3::Z * hh);

    let mut mesh = MeshBuilder::new();
    mesh.label_quad(Vec3::new(cx, face_y, cz), Vec3::X * hw, Vec3::Z * hh);
    part(
        prim_path,
        Wp3dPartRole::DisplaySurface,
        DIAL_BLANK,
        frame,
        mesh,
    )
}

/// Shared panel finish re-exports used by `panel.rs`.
pub(super) const PANEL_KNOB_METAL: Wp3dMaterial = BRUSHED_STEEL;
pub(super) const PANEL_SCREW_METAL: Wp3dMaterial = CADMIUM;
pub(super) const PANEL_SUBFRAME_GREY: Wp3dMaterial = DECK_GREY;
