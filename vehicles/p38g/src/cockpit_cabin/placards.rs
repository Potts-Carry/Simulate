//! Placards whose wording a P-38G photograph shows, each a flat plate the
//! renderer letters with the panel's own typeface: `GUN HEAT` and `COCKPIT
//! HEAT` by their knobs on the forward frames, `SURFACE CONTROL LOCK` along the
//! stowed lock on the right sill, and `LITE` on the right switch box and the
//! left control box
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>,
//! <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>).
//! A placard whose wording no source shows is not drawn.

use glam::Vec3;

use super::{PLACARD_BLACK, sill_z, wall_x};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed};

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

/// The P-38G's sourced placards.
#[must_use]
pub fn p38g_placards() -> Vec<P38Placard> {
    let heat = |side: f32| Vec3::new(side * (wall_x(1.27) - 0.002), 1.275, 0.34);
    let (lock_x, lock_z) = (wall_x(-0.05) - 0.025, sill_z(-0.05) - 0.035);
    let switch_x = wall_x(0.44) - 0.0805;
    let radio_x = -wall_x(0.10) + 0.0755;
    vec![
        on_wall("GunHeat", "GUN HEAT", heat(-1.0), [0.035, 0.009]),
        on_wall("CockpitHeat", "COCKPIT HEAT", heat(1.0), [0.042, 0.009]),
        on_wall(
            "SurfaceControlLock",
            "SURFACE CONTROL LOCK",
            Vec3::new(lock_x - 0.0135, 0.42, lock_z),
            [0.11, 0.009],
        ),
        on_wall(
            "LiteSwitchBox",
            "LITE",
            Vec3::new(switch_x, 0.66, 0.305),
            [0.018, 0.008],
        ),
        on_wall(
            "LiteControlBox",
            "LITE",
            Vec3::new(radio_x, 0.20, 0.355),
            [0.018, 0.008],
        ),
    ]
}

/// One flat black plate per placard, `uv` spanning it for the lettering.
pub(super) fn prims() -> Vec<P38MeshPrim> {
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
