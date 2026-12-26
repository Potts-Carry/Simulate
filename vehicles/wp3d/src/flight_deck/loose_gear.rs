//! What the crew leaves hanging about: headsets on the windshield posts, the long black cord
//! and the coiled microphone cord from the overhead panel, and a dusting brush
//! (`cockpit_01`, `cockpit_03`, N42RF).
//!
//! The things themselves are read from the photographs; how each hangs is posed by eye.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::shell::{lining, post_inward};
use super::{BRUSHED_STEEL, COAMING_VINYL, DECK_GREY, POUCH_OLIVE, SHEEPSKIN_CREAM, interior};
use crate::drawing::station_to_m;
use crate::fuselage::{fuselage_theta_for_wl, windshield_pillar_ends};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, fair_curve};

#[derive(Default)]
struct Gear {
    shells: MeshBuilder,
    dark: MeshBuilder,
    metal: MeshBuilder,
}

/// Builds the loose equipment.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut g = Gear::default();
    for (post, share, swing) in [(1_usize, 0.60_f32, 0.35_f32), (4, 0.52, -0.25)] {
        if let Some(&(sill, header)) = windshield_pillar_ends().get(post) {
            let n = post_inward(sill.lerp(header, share));
            let hook = sill.lerp(header, share) + n * 0.088;
            let across = Vec3::Z.cross(n).normalize_or(Vec3::X);
            hang_headset(&mut g, hook, n, (across + n * swing).normalize_or(across));
        }
    }
    for side in [-1.0_f32, 1.0] {
        let (hook, n) = lining(269.0, fuselage_theta_for_wl(269.0, 187.0, side));
        hang_headset(&mut g, hook + n * 0.02, n, Vec3::Y);
    }
    add_cords(&mut g.dark);
    let (bristles, handle) = brush();
    [
        ("LooseGear/HeadsetShells", DECK_GREY, g.shells),
        ("LooseGear/HeadsetPadsAndCords", COAMING_VINYL, g.dark),
        ("LooseGear/HeadsetBands", BRUSHED_STEEL, g.metal),
        ("LooseGear/BrushBristles", SHEEPSKIN_CREAM, bristles),
        ("LooseGear/BrushHandle", POUCH_OLIVE, handle),
    ]
    .into_iter()
    .map(|(name, material, mesh)| interior(name, material, mesh))
    .collect()
}

/// A headset hung by its band from a hook that stands out along `out`, its cups `across` from
/// one another, with a boom microphone and a cord that loops back up to the hook.
fn hang_headset(g: &mut Gear, hook: Vec3, out: Vec3, across: Vec3) {
    let hang = hook + out * 0.050;
    g.metal.tube(hook, hang + out * 0.012, 0.0038, 0.0038, 8);
    let face = across.cross(Vec3::Z).normalize_or(out);
    let arc = |half: f32, top: f32| -> Vec<Vec3> {
        (0..=20_u32)
            .map(|i| {
                let (s, c) = (PI * i as f32 / 20.0).sin_cos();
                hang + across * (half * c) + Vec3::Z * (top * s - 0.098)
            })
            .collect()
    };
    g.metal.conduit(&arc(0.083, 0.100), 0.0034, 8);
    // The pad is slung under the crown of the spring.
    let pad: Vec<Vec3> = arc(0.076, 0.091).into_iter().skip(5).take(11).collect();
    g.dark.conduit(&pad, 0.0085, 10);
    for side in [-1.0_f32, 1.0] {
        let cup = hang + across * (side * 0.082) - Vec3::Z * 0.132;
        let axle = across * side;
        let tall = (Vec3::Z + across * (0.12 * side)).normalize_or(Vec3::Z);
        g.metal.tube(
            hang + across * (side * 0.083) - Vec3::Z * 0.096,
            cup + axle * 0.018 + tall * 0.020,
            0.0040,
            0.0040,
            8,
        );
        g.shells.casting(
            cup + axle * 0.010,
            face * 0.029,
            tall * 0.040,
            axle * 0.013,
            0.027,
        );
        g.dark.casting(
            cup - axle * 0.013,
            face * 0.032,
            tall * 0.044,
            axle * 0.010,
            0.030,
        );
    }
    let low = hang - across * 0.095 - Vec3::Z * 0.155;
    let boom = [
        low,
        low + face * 0.045 - Vec3::Z * 0.030,
        low + face * 0.085 - Vec3::Z * 0.035 + across * 0.040,
    ];
    g.metal.conduit(&fair_curve(&boom, 6), 0.0020, 6);
    let [.., mic] = boom;
    g.dark.ellipsoid(mic, Vec3::new(0.011, 0.011, 0.008), 12, 8);
    let cord = [
        low - Vec3::Z * 0.015,
        low + face * 0.020 - Vec3::Z * 0.110,
        low + face * 0.045 + across * 0.070 - Vec3::Z * 0.150,
        low + face * 0.030 + across * 0.120 - Vec3::Z * 0.040,
        hook + across * 0.010 - Vec3::Z * 0.012,
    ];
    g.dark.conduit(&fair_curve(&cord, 8), 0.0024, 6);
}

/// The straight cord that sags from the overhead panel to the starboard post, and the coiled
/// one that hangs from the lamp box.
fn add_cords(dark: &mut MeshBuilder) {
    if let Some(&(sill, header)) = windshield_pillar_ends().get(4) {
        let post = sill.lerp(header, 0.60);
        let cord = [
            station_to_m(214.0, 14.5, 194.0),
            station_to_m(214.0, 15.0, 192.6),
            station_to_m(212.0, 22.0, 189.4),
            post + post_inward(post) * 0.115,
        ];
        dark.conduit(&fair_curve(&cord, 12), 0.0032, 8);
    }
    let (top, turns, pitch) = (station_to_m(230.4, 9.4, 199.0), 30.0_f32, 0.0088_f32);
    let straight = 0.050;
    let mut coil = vec![top, top - Vec3::Z * (0.6 * straight)];
    coil.extend((0..=300_u32).map(|i| {
        let t = i as f32 / 300.0;
        // The weight of the plug opens the upper turns.
        let fall = straight + pitch * turns * (1.25 * t - 0.25 * t * t);
        let (s, c) = (TAU * turns * t).sin_cos();
        top + Vec3::new(0.0062 * c, 0.0062 * s, -fall)
    }));
    let end = coil.last().copied().unwrap_or(top);
    coil.push(end - Vec3::Z * 0.030);
    dark.conduit(&coil, 0.0019, 5);
    let plug = end - Vec3::Z * 0.030;
    dark.tube(plug, plug - Vec3::Z * 0.040, 0.0065, 0.0050, 12);
}

/// Dusting brush standing in the corner of the glareshield by the port post.
fn brush() -> (MeshBuilder, MeshBuilder) {
    let (mut bristles, mut handle) = (MeshBuilder::new(), MeshBuilder::new());
    if let Some(&(sill, header)) = windshield_pillar_ends().get(1) {
        let n = post_inward(sill);
        let at = sill.lerp(header, 0.80) + n * 0.098;
        let down = (sill - header).normalize_or(Vec3::NEG_Z);
        let wide = down.cross(n).normalize_or(Vec3::X);
        handle.casting(at, wide * 0.011, down * 0.050, n * 0.006, 0.005);
        let foot = at + down * 0.050;
        handle.casting(foot, wide * 0.021, down * 0.009, n * 0.008, 0.003);
        bristles.casting(
            foot + down * 0.030,
            wide * 0.020,
            down * 0.022,
            n * 0.007,
            0.002,
        );
    }
    (bristles, handle)
}
