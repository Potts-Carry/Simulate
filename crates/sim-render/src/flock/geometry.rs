//! Procedural minimalist silhouette meshes for collective-motion rendering.
//!
//! All meshes live in local right-handed coordinates (`+X` right, `+Y` up,
//! `+Z` forward) with unit-length face normals computed analytically from
//! triangle edges so faceted wings and flanks catch crisp directional shimmer.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// One vertex of a minimalist biological silhouette mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct FlockVertex {
    /// Local position (`+X` right, `+Y` up, `+Z` forward).
    pub pos: [f32; 3],
    /// Outward-oriented facet normal.
    pub normal: [f32; 3],
    /// Articulation and shading hints: `[lateral_span, axial_coord, countershade]`.
    pub part: [f32; 3],
}

fn push_tri(
    out: &mut Vec<FlockVertex>,
    a: (Vec3, [f32; 3]),
    b: (Vec3, [f32; 3]),
    c: (Vec3, [f32; 3]),
    normal_hint: Vec3,
) {
    let raw = (b.0 - a.0).cross(c.0 - a.0);
    let len_sq = raw.length_squared();
    if len_sq <= 1e-10 {
        return;
    }
    let mut n = raw / len_sq.sqrt();
    if n.dot(normal_hint) < 0.0 {
        n = -n;
    }
    let normal = n.to_array();
    out.push(FlockVertex {
        pos: a.0.to_array(),
        normal,
        part: a.1,
    });
    out.push(FlockVertex {
        pos: b.0.to_array(),
        normal,
        part: b.1,
    });
    out.push(FlockVertex {
        pos: c.0.to_array(),
        normal,
        part: c.1,
    });
}

/// Builds the swept-back dihedral starling chevron dart (14 crisp triangles).
///
/// Designed for unmistakable aerial silhouette readability and dramatic
/// dark-to-light murmuration banking shimmer waves.
pub(super) fn build_avian_chevron() -> Vec<FlockVertex> {
    let mut out = Vec::with_capacity(48);
    let nose = (Vec3::new(0.0, 0.02, 1.02), [0.0, 1.0, 0.2]);
    let dorsal = (Vec3::new(0.0, 0.14, 0.18), [0.0, 0.2, 0.9]);
    let belly = (Vec3::new(0.0, -0.09, 0.18), [0.0, 0.2, -0.9]);
    let tail_c = (Vec3::new(0.0, 0.01, -0.58), [0.0, -0.6, 0.1]);

    for sign in [-1.0_f32, 1.0_f32] {
        let shoulder = (Vec3::new(0.18 * sign, 0.04, 0.36), [0.18 * sign, 0.36, 0.3]);
        let flank = (
            Vec3::new(0.16 * sign, 0.0, -0.24),
            [0.16 * sign, -0.24, -0.2],
        );
        let elbow_hi = (Vec3::new(0.68 * sign, 0.15, 0.06), [0.62 * sign, 0.06, 0.2]);
        let elbow_te = (
            Vec3::new(0.56 * sign, 0.07, -0.34),
            [0.54 * sign, -0.34, -0.1],
        );
        let tip = (
            Vec3::new(1.22 * sign, 0.20, -0.56),
            [1.0 * sign, -0.56, 0.0],
        );
        let tail_tip = (
            Vec3::new(0.24 * sign, 0.02, -0.88),
            [0.22 * sign, -0.88, 0.0],
        );

        let up_hint = Vec3::new(0.15 * sign, 1.0, 0.05);
        let dn_hint = Vec3::new(0.25 * sign, -1.0, 0.0);
        // Fuselage dorsal & ventral facets.
        push_tri(&mut out, nose, dorsal, shoulder, up_hint);
        push_tri(&mut out, dorsal, flank, shoulder, up_hint);
        push_tri(&mut out, dorsal, tail_c, flank, up_hint);
        push_tri(&mut out, nose, shoulder, belly, dn_hint);
        push_tri(&mut out, belly, shoulder, flank, dn_hint);
        // Inner swept wing blade.
        push_tri(&mut out, shoulder, elbow_hi, flank, up_hint);
        push_tri(&mut out, flank, elbow_hi, elbow_te, up_hint);
        // Outer swept high-aspect wingtip dart.
        push_tri(&mut out, elbow_hi, tip, elbow_te, up_hint);
        // Forked tail wedge.
        push_tri(&mut out, flank, tail_c, tail_tip, up_hint);
    }
    out
}

/// Builds the sleek countershaded pelagic fusiform spindle with forked caudal fin (20 triangles).
///
/// Laterally compressed diamond cross-section catches sharp metallic silver
/// specular flashes from overhead sunbeams while dorsal facets stay deep teal.
pub(super) fn build_aquatic_fusiform() -> Vec<FlockVertex> {
    let mut out = Vec::with_capacity(66);
    let snout = (Vec3::new(0.0, 0.01, 1.00), [0.0, 1.0, 0.0]);
    let dorsal_f = (Vec3::new(0.0, 0.23, 0.24), [0.0, 0.24, 1.0]);
    let belly_f = (Vec3::new(0.0, -0.21, 0.22), [0.0, 0.22, -1.0]);
    let dorsal_a = (Vec3::new(0.0, 0.14, -0.34), [0.0, -0.34, 0.9]);
    let belly_a = (Vec3::new(0.0, -0.13, -0.34), [0.0, -0.34, -0.9]);
    let peduncle = (Vec3::new(0.0, 0.0, -0.68), [0.0, -0.68, 0.0]);
    let fin_root = (Vec3::new(0.0, 0.0, -0.84), [0.0, -0.84, 0.0]);
    let fin_up = (Vec3::new(0.0, 0.27, -1.16), [0.0, -1.0, 0.4]);
    let fin_dn = (Vec3::new(0.0, -0.26, -1.14), [0.0, -1.0, -0.4]);
    let dorsal_crest = (Vec3::new(0.0, 0.36, -0.12), [0.0, -0.12, 1.0]);

    for sign in [-1.0_f32, 1.0_f32] {
        let flank_f = (Vec3::new(0.14 * sign, 0.02, 0.24), [sign, 0.24, -0.1]);
        let flank_a = (Vec3::new(0.08 * sign, 0.01, -0.34), [sign, -0.34, -0.1]);
        let side_hi = Vec3::new(sign, 0.55, 0.1);
        let side_lo = Vec3::new(sign, -0.55, 0.1);
        let side_flat = Vec3::new(sign, 0.0, 0.0);

        // Forebody countershaded diamond.
        push_tri(&mut out, snout, dorsal_f, flank_f, side_hi);
        push_tri(&mut out, snout, flank_f, belly_f, side_lo);
        // Midbody tapered flanks.
        push_tri(&mut out, dorsal_f, dorsal_a, flank_f, side_hi);
        push_tri(&mut out, flank_f, dorsal_a, flank_a, side_hi);
        push_tri(&mut out, belly_f, flank_f, belly_a, side_lo);
        push_tri(&mut out, flank_f, flank_a, belly_a, side_lo);
        // Rear peduncle taper.
        push_tri(&mut out, dorsal_a, peduncle, flank_a, side_hi);
        push_tri(&mut out, flank_a, peduncle, belly_a, side_lo);
        // Slight dorsal ridge crest & forked caudal fin (one facet per lobe).
        push_tri(&mut out, dorsal_f, dorsal_crest, dorsal_a, side_flat);
        push_tri(&mut out, peduncle, fin_up, fin_root, side_flat);
        push_tri(&mut out, peduncle, fin_root, fin_dn, side_flat);
    }
    out
}

/// Builds the aggressive swept-delta predator dart (14 triangles).
///
/// Slightly longer chord and deeper wing sweep than prey silhouettes so attack
/// vectors and vacuole origins read cleanly at showcase distances.
pub(super) fn build_predator_delta() -> Vec<FlockVertex> {
    let mut out = Vec::with_capacity(48);
    let nose = (Vec3::new(0.0, 0.03, 1.38), [0.0, 1.0, 0.4]);
    let spine = (Vec3::new(0.0, 0.22, 0.10), [0.0, 0.1, 1.0]);
    let keel = (Vec3::new(0.0, -0.14, 0.10), [0.0, 0.1, -1.0]);
    let tail_c = (Vec3::new(0.0, 0.04, -0.95), [0.0, -0.95, 0.2]);

    for sign in [-1.0_f32, 1.0_f32] {
        let root_f = (Vec3::new(0.24 * sign, 0.05, 0.42), [0.2 * sign, 0.42, 0.3]);
        let root_a = (
            Vec3::new(0.22 * sign, 0.02, -0.58),
            [0.2 * sign, -0.58, -0.1],
        );
        let mid_le = (
            Vec3::new(0.76 * sign, 0.12, -0.06),
            [0.6 * sign, -0.06, 0.2],
        );
        let tip = (
            Vec3::new(1.36 * sign, 0.04, -0.98),
            [1.0 * sign, -0.98, 0.0],
        );
        let tail_f = (Vec3::new(0.38 * sign, 0.08, -1.16), [0.3 * sign, -1.0, 0.2]);

        let up_h = Vec3::new(0.18 * sign, 1.0, 0.06);
        let dn_h = Vec3::new(0.24 * sign, -1.0, 0.0);

        push_tri(&mut out, nose, spine, root_f, up_h);
        push_tri(&mut out, spine, root_a, root_f, up_h);
        push_tri(&mut out, spine, tail_c, root_a, up_h);
        push_tri(&mut out, nose, root_f, keel, dn_h);
        push_tri(&mut out, keel, root_f, root_a, dn_h);
        push_tri(&mut out, root_f, mid_le, root_a, up_h);
        push_tri(&mut out, mid_le, tip, root_a, up_h);
        push_tri(&mut out, root_a, tail_c, tail_f, up_h);
    }
    out
}
