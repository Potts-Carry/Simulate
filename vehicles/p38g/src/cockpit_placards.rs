//! Placards whose wording a P-38G photograph shows, each a flat plate the
//! renderer letters with the panel's own typeface: `GUN HEAT` and `COCKPIT
//! HEAT` by their knobs on the windscreen's aft frame, `SURFACE CONTROL LOCK`
//! along the stowed lock on the right sill, and `MAIN SWITCH BOX` on that box
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>,
//! <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>).
//! A placard whose wording no source shows is not drawn, nor one whose box is
//! not modelled.

use glam::Vec3;

use crate::cockpit_interior::sidewalls::banks;
use crate::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::gondola_half_width_at;
use crate::mesh::{MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat};

/// Data and instruction placards: black-painted plates, lettered by the renderer.
const PLACARD_BLACK: P38Material = mat([0.03, 0.03, 0.03], 0.3, 0.5);
/// Depth of the frame and skin a plate stands inboard of the mould line.
const FRAME_DEPTH_M: f32 = 0.03;
/// The heat knobs' height on the windscreen's aft frame, which runs on down
/// the cockpit wall below the sill: read off Lockheed's frontal photograph
/// Z-4986 at the frame's station, good to about 0.03 m.
const HEAT_KNOB_Z_M: f32 = 0.50;

/// A placard: its wording and where its plate is, aircraft frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P38Placard {
    /// Name of its prim under `/P38g/CockpitInterior/Placards/`.
    pub name: &'static str,
    /// The wording, as the photographs show it.
    pub text: &'static str,
    /// Centre of the plate, m.
    pub centre_m: [f32; 3],
    /// Half the plate's width along the text's direction, m.
    pub right_m: [f32; 3],
    /// Half the plate's height, up the letters, m.
    pub up_m: [f32; 3],
}

/// A plate on a wall facing inboard, read by someone looking at that wall.
fn on_wall(name: &'static str, text: &'static str, centre: Vec3, half: [f32; 2]) -> P38Placard {
    // Facing the left wall a reader looks outboard (-x) with forward on the
    // right; facing the right wall, aft is on the right.
    let along = if centre.x < 0.0 { Vec3::Y } else { Vec3::NEG_Y };
    P38Placard {
        name,
        text,
        centre_m: centre.to_array(),
        right_m: (along * half[0]).to_array(),
        up_m: (Vec3::Z * half[1]).to_array(),
    }
}

/// `MAIN SWITCH BOX`, lettered across the face of the box under the board,
/// facing aft, where Z-4986 shows it.
fn main_switch_box() -> P38Placard {
    let (centre, up) = crate::cockpit_fittings::legend_frame();
    P38Placard {
        name: "MainSwitchBox",
        text: "MAIN SWITCH BOX",
        centre_m: centre.to_array(),
        right_m: [0.045, 0.0, 0.0],
        up_m: (up * 0.006).to_array(),
    }
}

/// The P-38G's sourced placards.
#[must_use]
pub fn p38g_placards() -> Vec<P38Placard> {
    // On the aft face of the windscreen's aft frame, just under each knob.
    let frame_y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN) - FRAME_DEPTH_M;
    let z = HEAT_KNOB_Z_M - 0.03;
    let heat = |side: f32| {
        Vec3::new(
            side * (gondola_half_width_at(frame_y, z) - FRAME_DEPTH_M),
            frame_y,
            z,
        )
    };
    let mut plates = vec![
        on_wall("GunHeat", "GUN HEAT", heat(-1.0), [0.035, 0.009]),
        P38Placard {
            name: "CockpitHeat",
            text: "COCKPIT",
            centre_m: (crate::canopy_frames::HEAT - Vec3::Y * 0.0004 + Vec3::Z * 0.0034).to_array(),
            right_m: [0.013, -0.0013, 0.],
            up_m: [0., 0., 0.0032],
        },
        P38Placard {
            name: "CockpitHeatLower",
            text: "HEAT",
            centre_m: (crate::canopy_frames::HEAT - Vec3::Y * 0.0004 - Vec3::Z * 0.0034).to_array(),
            right_m: [0.009, -0.0009, 0.],
            up_m: [0., 0., 0.0032],
        },
        main_switch_box(),
        // Z-4972, above the vertical bank of four toggles.
        on_wall("Lights", "LITE", banks::LIGHTS_LEGEND, [0.015, 0.0065]),
        on_wall("PortLights", "LITE", banks::PORT_LEGEND, [0.016, 0.0065]),
        on_wall(
            "SurfaceControlLock",
            "SURFACE CONTROL LOCK",
            banks::LOCK - Vec3::X * 0.0122,
            [0.094, 0.0058],
        ),
    ];
    let board = crate::instrument_panel::panel_frame();
    // The two tank headings are legible on the 43-2285 panel and in Z-4986.
    for (name, text, x, z) in [
        ("FrontFuel", "FRONT", -0.0992, 0.175),
        ("RearFuel", "REAR", -0.0375, 0.182),
    ] {
        plates.push(P38Placard {
            name,
            text,
            centre_m: board
                .transform_point3(glam::DVec3::new(x, -0.0066, z))
                .as_vec3()
                .to_array(),
            right_m: [0.017, 0., 0.],
            up_m: board
                .transform_vector3(glam::DVec3::Z * 0.005)
                .as_vec3()
                .to_array(),
        });
    }
    plates
}

/// One flat black plate per placard, `uv` spanning it for the lettering.
pub(crate) fn prims() -> Vec<P38MeshPrim> {
    p38g_placards()
        .into_iter()
        .map(|placard| {
            let mut mesh = MeshBuilder::new();
            mesh.label_quad(
                Vec3::from_array(placard.centre_m),
                Vec3::from_array(placard.right_m),
                Vec3::from_array(placard.up_m),
            );
            fixed(
                &format!("/P38g/CockpitInterior/Placards/{}", placard.name),
                P38PartRole::DisplaySurface,
                PLACARD_BLACK,
                mesh,
            )
        })
        .collect()
}
