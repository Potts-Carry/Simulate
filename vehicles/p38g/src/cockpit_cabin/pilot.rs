//! The seated pilot, for the outside views: flying suit, life vest, leather helmet
//! and goggles, the right hand on the wheel's horn and the left on the throttles,
//! boots on the pedals. The pilot's own eye never sees the figure, so it stands
//! still while the controls move.

use glam::Vec3;

use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::{LEATHER_BROWN, PILOT_SUIT, PROP_YELLOW};

/// Centre of the head: its front, where the eyes are, sits on the contract's design
/// eyepoint `[0, 0.42, 0.68]`.
const HEAD: Vec3 = Vec3::new(0.0, 0.325, 0.66);
const SHOULDER: Vec3 = Vec3::new(0.18, 0.24, 0.44);
const HIP: Vec3 = Vec3::new(0.10, 0.30, -0.01);
/// Goggle lenses and frames.
const GOGGLE_GLASS: crate::mesh::P38Material = mat([0.06, 0.07, 0.07], 0.6, 0.12);
/// Boots and gloves, darker leather.
const BOOT_LEATHER: crate::mesh::P38Material = mat([0.10, 0.065, 0.04], 0.0, 0.6);

/// A limb segment: a tapered tube with a ball at its far joint.
fn limb(mesh: &mut MeshBuilder, from: Vec3, to: Vec3, r_from: f32, r_to: f32) {
    mesh.tube(from, to, r_from, r_to, 12);
    mesh.ellipsoid(to, Vec3::splat(r_to), 12, 6);
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let (suit, vest, leather) = body();
    let (helmet, goggles) = head();
    let figure = P38PartRole::PilotFigure;
    vec![
        fixed("/P38g/CockpitInterior/PilotSuit", figure, PILOT_SUIT, suit),
        fixed(
            "/P38g/CockpitInterior/MaeWestVest",
            figure,
            PROP_YELLOW,
            vest,
        ),
        fixed(
            "/P38g/CockpitInterior/PilotHelmet",
            figure,
            LEATHER_BROWN,
            helmet,
        ),
        fixed(
            "/P38g/CockpitInterior/PilotGoggles",
            figure,
            GOGGLE_GLASS,
            goggles,
        ),
        fixed(
            "/P38g/CockpitInterior/PilotBootsAndGloves",
            figure,
            BOOT_LEATHER,
            leather,
        ),
    ]
}

/// Torso, arms and legs in the suit, the life vest, and the gloves and boots.
fn body() -> (MeshBuilder, MeshBuilder, MeshBuilder) {
    let mut suit = MeshBuilder::new();
    suit.ellipsoid(
        Vec3::new(0.0, 0.27, 0.22),
        Vec3::new(0.18, 0.12, 0.25),
        16,
        10,
    );
    suit.tube(
        Vec3::new(0.0, 0.28, 0.48),
        Vec3::new(0.0, 0.31, 0.56),
        0.055,
        0.05,
        12,
    );
    let mut leather = MeshBuilder::new();
    let mut vest = MeshBuilder::new();
    vest.ellipsoid(
        Vec3::new(0.0, 0.31, 0.32),
        Vec3::new(0.17, 0.10, 0.13),
        14,
        8,
    );
    for side in [-1.0_f32, 1.0] {
        let s = Vec3::new(side, 1.0, 1.0);
        let shoulder = SHOULDER * s;
        suit.ellipsoid(shoulder, Vec3::splat(0.06), 12, 6);
        // Arms: right to the wheel's right horn, left to the throttles.
        let (elbow, hand) = if side > 0.0 {
            (Vec3::new(0.25, 0.52, 0.27), Vec3::new(0.17, 0.885, 0.47))
        } else {
            (Vec3::new(-0.29, 0.47, 0.25), Vec3::new(-0.312, 0.70, 0.355))
        };
        limb(&mut suit, shoulder, elbow, 0.05, 0.043);
        limb(&mut suit, elbow, hand, 0.042, 0.034);
        leather.ellipsoid(hand, Vec3::new(0.038, 0.05, 0.03), 12, 6);
        // Legs: thighs forward from the seat, shins down to the pedals.
        let hip = HIP * s;
        let knee = Vec3::new(side * 0.13, 0.72, 0.13);
        let ankle = Vec3::new(side * 0.15, 1.03, -0.09);
        suit.ellipsoid(hip, Vec3::splat(0.08), 12, 6);
        limb(&mut suit, hip, knee, 0.078, 0.058);
        limb(&mut suit, knee, ankle, 0.056, 0.042);
        leather.ellipsoid(
            ankle + Vec3::new(0.0, 0.05, -0.02),
            Vec3::new(0.05, 0.12, 0.05),
            12,
            6,
        );
    }
    (suit, vest, leather)
}

/// The leather helmet with its ear pieces, and the goggles pushed up on the brow.
fn head() -> (MeshBuilder, MeshBuilder) {
    let mut helmet = MeshBuilder::new();
    helmet.ellipsoid(HEAD, Vec3::new(0.095, 0.105, 0.12), 16, 10);
    for side in [-1.0_f32, 1.0] {
        // Ear pieces.
        helmet.ellipsoid(
            HEAD + Vec3::new(side * 0.09, -0.01, -0.02),
            Vec3::new(0.025, 0.04, 0.045),
            10,
            6,
        );
    }
    // Goggles pushed up on the helmet's brow.
    let mut goggles = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let lens = HEAD + Vec3::new(side * 0.04, 0.085, 0.075);
        goggles.tube(
            lens - Vec3::Y * 0.012,
            lens + Vec3::Y * 0.008,
            0.026,
            0.026,
            12,
        );
    }
    (helmet, goggles)
}
