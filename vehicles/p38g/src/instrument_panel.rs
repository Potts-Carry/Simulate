//! The black main instrument panel, cut to the measured P-38G-13 outline, and,
//! at every layout slot of the pinned instrument pack (`usaaf-1943-fighter`)
//! and every empty case the pack cannot fill yet, an instrument's physical
//! depth stack
//! sized from the pack's bezel: the hole in the board, the bezel ring standing
//! proud of it and bored back to the dial, the dial face recessed in the bore,
//! and the cover glass just behind the bezel front. The gap between dial and
//! glass is left for needles. The B-16 projects from its own bracket.
//! Its layout position locates the seat on the board.
//!
//! The dial face is a [`P38PartRole::DisplaySurface`] surface named
//! `/P38g/CockpitInterior/Instruments/<slot>/<instrument>`, whose `uv` span
//! `0..1` across the dial (`u` right, `v` down) so a rendered dial maps straight
//! on. Its own material is a matte black blank, which shows wherever no dial
//! is drawn. An empty case's face is named `.../<slot>/empty`.

use std::f32::consts::TAU;

use glam::{DMat4, DVec3, Vec3};
use syspack::InstrumentPackDocument;

use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{MeshBuilder, P38Material, P38MeshPrim, P38MeshVertex, P38PartRole, mat, part};

mod altimeter;
mod binding;
mod cases;
mod clock;
pub(crate) mod compass;
mod faces;
mod fittings;
mod horizon;
mod position;
mod spindles;
pub(crate) mod surround;
#[cfg(test)]
mod tests;
mod windows;

/// The instrument pack the P-38G's manifest pins.
const INSTRUMENT_PACK_JSON: &[u8] =
    include_bytes!("../../../instruments/usaaf-1943-fighter/instruments.json");

/// Centre of the vacuum selector in the measured plate plane.
pub(crate) const SELECTOR_MM: [f64; 2] = [331.4, -170.65];

// Survey datum relative to the FS 106 reference plane. The stock
// extends forward from the face. TM 1-413 §9a specifies 1/8 in
// aluminium as the standard. No G-specific gauge is established.
// <https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=15>
pub(crate) const FRONT_Y_M: f32 = -0.006;
const STOCK_M: f32 = 0.125 * 0.0254;
/// Bezel front, in front of the board face.
pub(crate) const BEZEL_PROUD_M: f32 = 0.004;
/// Dial face, behind the bezel front.
pub(crate) const FACE_RECESS_M: f32 = 0.008;
/// Rear glass seat, measured inwards from the bezel.
pub(crate) const GLASS_RECESS_M: f32 = 0.00245;
// Estimated thickness of the flat crystals. The dial stack and
// retaining lip constrain both faces, including the tall tach caps.
const CRYSTAL_M: f32 = 0.00127;
/// Visible dial diameter as a fraction of the case (bezel size) diameter,
/// where the pack does not print the face's own diameter.
pub(crate) const DIAL_FRACTION: f32 = 0.86;
/// Bezel flange beyond the case, overlapping the board around the hole.
const FLANGE_M: f32 = 0.0012;

/// A dark red glass jewel, unlit.
const LAMP_JEWEL: P38Material = mat([0.045, 0.0055, 0.004], 0.17, 0.12);
const DIAL_BLANK: P38Material = mat([0.03, 0.03, 0.032], 0.0, 0.92);
// TM 1-413 §9a gives a dull or black satin finish. A broad
// highlight moves across the board between the two wing views.
// Reflectance and roughness are estimates for the painted board.
const SATIN_BLACK: P38Material = mat([0.027, 0.027, 0.029], 0.02, 0.414);
const BEZEL_BLACK: P38Material = mat([0.023, 0.023, 0.026], 0.38, 0.4);
pub(crate) const COVER_GLASS: P38Material = P38Material {
    diffuse_rgb: [0.80, 0.84, 0.86],
    emissive_rgb: [0.0, 0.0, 0.0],
    metallic: 0.0,
    roughness: 0.05,
    opacity: 0.10,
};

/// The instruments document of the pack the P-38G's panel is built for, or
/// `None` if it does not parse.
pub fn p38g_instrument_pack() -> Option<InstrumentPackDocument> {
    InstrumentPackDocument::parse(INSTRUMENT_PACK_JSON).ok()
}

/// One instrument opening: its layout slot, instrument, centre on the board
/// plane (`[right, up]` from the panel origin) and case diameter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Opening {
    pub(crate) slot: String,
    pub(crate) instrument: String,
    pub(crate) centre: [f32; 2],
    pub(crate) case_diameter_m: f32,
    pub(crate) dial_diameter_m: f32,
}

impl Opening {
    pub(crate) fn dial_radius(&self) -> f32 {
        0.5 * self.dial_diameter_m
    }

    fn hole_radius(&self) -> f32 {
        0.5 * self.case_diameter_m
    }

    /// The opening's centre `depth` in front of the board face, panel-local.
    pub(crate) fn at(&self, depth: f32) -> Vec3 {
        let [x, z] = self.centre;
        Vec3::new(x, FRONT_Y_M - depth, z)
    }
}

/// Instrument name of an empty case's opening.
pub(crate) const EMPTY_INSTRUMENT: &str = "empty";

/// Every layout slot of the pinned pack as an opening, then every empty case.
pub(crate) fn openings() -> Vec<Opening> {
    let empty = cases::EMPTY_CASES.iter().map(|c| Opening {
        slot: c.slot.to_owned(),
        instrument: EMPTY_INSTRUMENT.to_owned(),
        centre: c.centre,
        case_diameter_m: c.diameter_m,
        dial_diameter_m: c.diameter_m * DIAL_FRACTION,
    });
    let Some(pack) = p38g_instrument_pack() else {
        return empty.collect();
    };
    pack.layout
        .iter()
        .filter_map(|place| {
            let spec = pack.instrument(&place.instrument)?;
            let case_diameter_m = spec.bezel.diameter_m() as f32;
            let dial_diameter_m = spec
                .dial
                .as_ref()
                .and_then(|dial| dial.face_diameter_m)
                .map_or(case_diameter_m * DIAL_FRACTION, |d| d as f32);
            Some(Opening {
                slot: place.slot.clone(),
                instrument: place.instrument.clone(),
                centre: place.offset_m.map(|v| v as f32),
                case_diameter_m,
                dial_diameter_m,
            })
        })
        .chain(empty)
        .collect()
}

/// Panel plane to aircraft: origin at the contract's panel centre, `+X` right,
/// `+Z` up the tilted face, `+Y` into the board.
pub(crate) fn panel_frame() -> DMat4 {
    let panel = p38g_cockpit_contract().main_instrument_panel;
    let [x, y, z] = panel.center_m.map(f64::from);
    DMat4::from_translation(DVec3::new(x, y, z))
        * DMat4::from_rotation_x(-f64::from(panel.tilt_deg).to_radians())
}

pub(crate) fn instrument_panel_prims() -> Vec<P38MeshPrim> {
    let frame = panel_frame();
    let openings = openings();
    let lamps = cases::WARNING_LAMPS;
    let holes: Vec<([f32; 2], f32)> = openings
        .iter()
        .filter(|o| o.slot != compass::SLOT)
        .map(|o| (o.centre, o.hole_radius()))
        .chain(lamps.iter().map(|l| (l.centre, 0.5 * l.diameter_m)))
        .collect();
    let board = crate::mesh::plate::punched_plate(&binding::contour(), STOCK_M * 0.5, &holes)
        .placed(Vec3::Y * (FRONT_Y_M + 0.5 * STOCK_M), glam::Quat::IDENTITY);
    let mut bezels = MeshBuilder::new();
    let mut glass = MeshBuilder::new();
    for opening in openings.iter().filter(|o| o.slot != compass::SLOT) {
        bezel(&mut bezels, opening);
        glazing(&mut glass, opening);
    }
    let bezel_prim = part(
        "/P38g/CockpitInterior/InstrumentPanel/Bezels",
        P38PartRole::CabinInterior,
        BEZEL_BLACK,
        frame,
        bezels,
    );
    let mut glass_prim = part(
        "/P38g/CockpitInterior/InstrumentPanel/CoverGlass",
        P38PartRole::CabinGlass,
        // Both interfaces contribute to the simulator's alpha blend.
        P38Material {
            opacity: 1. - (1. - COVER_GLASS.opacity).sqrt(),
            ..COVER_GLASS
        },
        frame,
        glass,
    );
    glass_prim.double_sided = true;
    let mut prims = vec![
        part(
            "/P38g/CockpitInterior/InstrumentPanel/Board",
            P38PartRole::CabinInterior,
            SATIN_BLACK,
            frame,
            board,
        ),
        bezel_prim,
        glass_prim,
    ];
    for opening in &openings {
        if opening.slot == compass::SLOT {
            prims.extend(compass::hardware(frame, opening));
        } else {
            prims.push(dial_face(frame, opening));
        }
    }
    if let Some(o) = openings.iter().find(|o| o.slot == position::SLOT) {
        prims.extend(position::hardware(frame, o));
    }
    if let Some(o) = openings.iter().find(|o| o.slot == "gyro_horizon") {
        prims.extend(horizon::fittings(frame, o));
    }
    if let Some(o) = openings.iter().find(|o| o.slot == "flight_altimeter") {
        prims.extend(altimeter::fittings(frame, o));
    }
    prims.extend(faces::details(frame, &openings));
    prims.extend(spindles::details(frame, &openings));
    prims.extend(windows::drums(frame, &openings));
    prims.extend(surround::hardware(frame, &openings));
    prims.push(warning_lamps(frame, &lamps));
    prims
}

/// The lamps' red jewels, domed proud of the board: unlit, since nothing
/// in the flight model drives them.
fn warning_lamps(frame: DMat4, lamps: &[cases::WarningLamp]) -> P38MeshPrim {
    let mut jewels = MeshBuilder::new();
    for lamp in lamps {
        let r = 0.5 * lamp.diameter_m;
        let [x, z] = lamp.centre;
        jewels.ellipsoid(
            Vec3::new(x, FRONT_Y_M - lamp.stand_off, z),
            Vec3::new(r * 0.905, 0.39 * r, r * 0.905),
            32,
            12,
        );
    }
    part(
        "/P38g/CockpitInterior/InstrumentPanel/WarningLenses",
        P38PartRole::CabinInterior,
        LAMP_JEWEL,
        frame,
        jewels,
    )
}

fn ring(centre: Vec3, radius: f32) -> Vec<Vec3> {
    (0..=64)
        .map(|i| {
            let a = TAU * i as f32 / 64.0;
            centre + Vec3::new(a.sin(), 0.0, a.cos()) * radius
        })
        .collect()
}

/// Roll over the board edge, return under the glass and close the
/// shell against the recessed dial. The dark reveal and the retaining
/// groove are distinct in the frontal photograph of 43-2285.
fn bezel(mesh: &mut MeshBuilder, o: &Opening) {
    let hole = o.hole_radius();
    let collar = hole + FLANGE_M;
    let inner = o.dial_radius();
    let rim = match o.slot.as_str() {
        "directional_gyro" => 0.04023,
        "clock" | "synchroscope" => 0.02744,
        "engine_coolant_left" | "engine_coolant_right" => 0.02761,
        _ => hole - 0.00034,
    };
    let shoulder = rim - 0.00054;
    let edge = inner + 0.00153;
    let seat = BEZEL_PROUD_M - GLASS_RECESS_M;
    let front = seat + CRYSTAL_M;
    let face = BEZEL_PROUD_M - FACE_RECESS_M;
    let foot = [0., collar - 0.00016];
    mesh.revolve(
        o.at(0.0),
        Vec3::NEG_Y,
        &[
            foot,
            [0.00021, collar],
            [0.00043, collar - 0.00028],
            [0.00049, hole + 0.00046],
            [0.00021, hole + 0.00018],
            [0.00021, rim + 0.00019],
            [0.00053, rim],
            [0.00297, rim],
            [0.00362, rim - 0.00016],
            [BEZEL_PROUD_M, shoulder],
            [BEZEL_PROUD_M, shoulder - 0.00026],
            [0.00352, shoulder - 0.00044],
            [0.00352, shoulder - 0.00074],
            [BEZEL_PROUD_M, shoulder - 0.00089],
            [BEZEL_PROUD_M, edge],
            [0.00381, inner + 0.00067],
            [0.00307, inner],
            [front, inner],
            [front, inner + 0.00053],
            [seat, inner + 0.00053],
            [seat, inner],
            [face + 0.00015, inner],
            [face, inner + 0.00013],
            [face, hole - 0.00048],
            [face + 0.00034, hole - 0.00022],
            [0., hole - 0.00022],
            foot,
        ],
        72,
    );
}

fn glazing(mesh: &mut MeshBuilder, o: &Opening) {
    let base = o.at(BEZEL_PROUD_M - GLASS_RECESS_M);
    let radius = o.dial_radius() + 0.00032;
    mesh.tube(base, base - Vec3::Y * CRYSTAL_M, radius, radius, 72);
}

fn disc(mesh: &mut MeshBuilder, centre: Vec3, radius: f32) {
    let mut rim = ring(centre, radius);
    rim.pop();
    mesh.polygon(&rim, Vec3::NEG_Y);
}

/// The dial face: a square spanning the visible dial, facing the pilot, with
/// `uv` `(0, 0)` at its top left. Its corners lie behind the board face, so only
/// the circle inside the bore shows.
fn dial_face(frame: DMat4, o: &Opening) -> P38MeshPrim {
    let r = o.dial_radius();
    let c = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
    let corner = |x: f32, z: f32, u: f32, v: f32| P38MeshVertex {
        position: (c + Vec3::new(x * r, 0.0, z * r)).to_array(),
        normal: [0.0, -1.0, 0.0],
        uv: [u, v],
    };
    let mut prim = part(
        &format!(
            "/P38g/CockpitInterior/Instruments/{}/{}",
            o.slot, o.instrument
        ),
        P38PartRole::DisplaySurface,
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
    // Counter-clockwise seen from the pilot (`-Y`).
    prim.indices = vec![0, 2, 1, 0, 3, 2];
    if o.slot == position::SLOT {
        position::perforate(&mut prim, o);
    }
    prim
}
