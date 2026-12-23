//! Thin solid needles and hub caps extruded from Indicate's pointer outlines.
//!
//! Geometry is in the needle's own frame: origin on the pivot, `+X` right and
//! `+Z` up the dial as the pilot sees it, `-Y` out of the dial toward the
//! pilot. The sheet's back lies on `y = 0` and its front at `y = -thickness`,
//! so a part placed at a pointer's stack height stands that far off the face.

use glam::{Vec2, Vec3};

use super::{PartRole, PartSurface, SurfaceDetail, UsdMeshPart};
use crate::UsdMeshVertex;

/// Accumulates flat-shaded triangles.
#[derive(Default)]
pub(super) struct Solid {
    pub(super) vertices: Vec<UsdMeshVertex>,
    pub(super) indices: Vec<u32>,
}

impl Solid {
    // The flat pointer path only contains an octagon. Keep the same
    // centre and travel. The tangent nearest the glass lies at the
    // pointer's stack height, with the sphere extending behind it.
    pub(super) fn ball(&mut self, arm: f32, radius: f32) {
        const LAT: u32 = 16;
        const LON: u32 = 32;
        let centre = Vec3::new(0., radius, arm);
        for j in 0..=LAT {
            let (s, c) = (std::f32::consts::PI * j as f32 / LAT as f32).sin_cos();
            for k in 0..LON {
                let (u, v) = (std::f32::consts::TAU * k as f32 / LON as f32).sin_cos();
                let n = Vec3::new(s * v, c, s * u);
                self.vertices.push(UsdMeshVertex {
                    position: (centre + n * radius).to_array(),
                    normal: n.to_array(),
                    uv: [0.; 2],
                    occlusion: 1.,
                    tangent: UsdMeshVertex::NO_TANGENT,
                    window: crate::WindowLight::NONE,
                });
                let a = j * LON + k;
                let b = j * LON + (k + 1) % LON;
                if j > 0 && j < LAT {
                    self.indices.extend([a, b, a + LON]);
                }
                if j < LAT - 1 {
                    self.indices.extend([b, b + LON, a + LON]);
                }
            }
        }
    }

    /// One triangle facing `outward`, wound so `(b - a) x (c - a)` points out.
    pub(super) fn triangle(&mut self, [a, b, c]: [Vec3; 3], outward: Vec3) {
        let normal = (b - a).cross(c - a);
        let (b, c) = if normal.dot(outward) < 0.0 {
            (c, b)
        } else {
            (b, c)
        };
        let Ok(base) = u32::try_from(self.vertices.len()) else {
            return;
        };
        for p in [a, b, c] {
            self.vertices.push(UsdMeshVertex {
                position: p.to_array(),
                normal: outward.normalize_or_zero().to_array(),
                uv: [0.0, 0.0],
                occlusion: 1.0,
                tangent: UsdMeshVertex::NO_TANGENT,
                window: crate::WindowLight::NONE,
            });
        }
        self.indices.extend([base, base + 1, base + 2]);
    }

    pub(super) fn quad(&mut self, [a, b, c, d]: [Vec3; 4], outward: Vec3) {
        self.triangle([a, b, c], outward);
        self.triangle([a, c, d], outward);
    }

    /// The prism of `outline` (dial plane, `x` right, `z` up) between
    /// `y = back` and `y = front`, front toward `-Y`.
    pub(super) fn prism(&mut self, outline: &[Vec2], back: f32, front: f32) {
        self.extrude(outline, back, front, false);
    }

    fn extrude(&mut self, outline: &[Vec2], back: f32, front: f32, half: bool) {
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        for [a, b, c] in ear_clip(outline) {
            self.triangle([at(a, front), at(b, front), at(c, front)], Vec3::NEG_Y);
            self.triangle([at(a, back), at(b, back), at(c, back)], Vec3::Y);
        }
        let ccw = signed_area(outline) >= 0.0;
        for (i, &a) in outline.iter().enumerate() {
            let Some(&b) = outline.get((i + 1) % outline.len()) else {
                continue;
            };
            if half && a.x == 0. && b.x == 0. {
                continue;
            }
            let edge = b - a;
            let side = if ccw {
                Vec3::new(edge.y, 0.0, -edge.x)
            } else {
                Vec3::new(-edge.y, 0.0, edge.x)
            };
            self.quad([at(a, front), at(b, front), at(b, back), at(a, back)], side);
        }
    }

    // A blackened ferrule around each arbor. The rolled shoulder and a
    // recessed centre separate the fixed cap from the hand's painted tail.
    pub(super) fn ferrule(&mut self, r: f32, front: f32, segments: u32) {
        let bevel = (r * 0.185).min(0.00025);
        let profile = [
            (r, 0.),
            (r, front + bevel),
            (r - bevel, front),
            (0.52 * r, front),
            (0.425 * r, front + 0.6 * bevel),
            (0.26 * r, front + 0.6 * bevel),
            (0.215 * r, front),
        ];
        let ray = |i: u32| {
            let (sn, cs) =
                (std::f32::consts::TAU * (i % segments) as f32 / segments as f32).sin_cos();
            Vec3::new(sn, 0., cs)
        };
        for i in 0..segments {
            let a = ray(i);
            let b = ray(i + 1);
            for section in profile.windows(2) {
                let &[(ra, ya), (rb, yb)] = section else {
                    continue;
                };
                let side = (a + b).normalize_or_zero() * (ya - yb) + Vec3::Y * (rb - ra);
                let pa = Vec3::Y * ya;
                let pb = Vec3::Y * yb;
                self.quad([pa + a * ra, pa + b * ra, pb + b * rb, pb + a * rb], side);
            }
            let c = Vec3::Y * front;
            self.triangle([c, c + a * r * 0.215, c + b * r * 0.215], Vec3::NEG_Y);
            self.triangle([Vec3::ZERO, b * r, a * r], Vec3::Y);
        }
    }

    /// A round cap of `radius` between `y = back` and `y = front`.
    pub(super) fn cap(&mut self, radius: f32, back: f32, front: f32, segments: u32) {
        let rim: Vec<Vec2> = (0..segments)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / segments as f32;
                Vec2::new(a.cos(), a.sin()) * radius
            })
            .collect();
        self.prism(&rim, back, front);
    }
}

fn signed_area(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .filter_map(|i| Some(outline.get(i)?.perp_dot(*outline.get((i + 1) % n)?)))
        .sum::<f32>()
        * 0.5
}

/// Ear clipping keeps concave pointer outlines intact at both caps.
pub(super) fn ear_clip(outline: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut ring: Vec<Vec2> = outline.to_vec();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut out = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let ear = (0..n).find(|&i| {
            let (Some(&a), Some(&b), Some(&c)) = (
                ring.get((i + n - 1) % n),
                ring.get(i),
                ring.get((i + 1) % n),
            ) else {
                return false;
            };
            let convex = (b - a).perp_dot(c - b) > 0.0;
            convex
                && !ring
                    .iter()
                    .any(|&p| p != a && p != b && p != c && inside([a, b, c], p))
        });
        let Some(i) = ear else {
            break;
        };
        if let (Some(&a), Some(&b), Some(&c)) = (
            ring.get((i + n - 1) % n),
            ring.get(i),
            ring.get((i + 1) % n),
        ) {
            out.push([a, b, c]);
        }
        ring.remove(i);
    }
    if let [a, b, c] = *ring.as_slice() {
        out.push([a, b, c]);
    }
    out
}

fn inside([a, b, c]: [Vec2; 3], p: Vec2) -> bool {
    let d1 = (b - a).perp_dot(p - a);
    let d2 = (c - b).perp_dot(p - b);
    let d3 = (a - c).perp_dot(p - c);
    d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
}

// The carrier has its own material and follows its parent hand, including
// in stills and failure poses. Coordinates here are in the hand frame.
pub(super) fn carrier(part: &UsdMeshPart, solid: Solid) -> UsdMeshPart {
    UsdMeshPart {
        prim_path: format!("{}/Carrier", part.prim_path),
        role: PartRole::InstrumentNeedle,
        material: super::HUB,
        double_sided: false,
        rest_to_aircraft: part.rest_to_aircraft,
        custom_hinge_axis: None,
        needle_channel: part.needle_channel,
        control_joints: Vec::new(),
        detail: SurfaceDetail::default(),
        surface: PartSurface::Material,
        vertices: solid.vertices,
        indices: solid.indices,
    }
}

// The opposing patches of luminous paint are carried on a single
// blackened strip. Its half-sections meet on the centreline and stop
// at the journal so the fixed cap can pass through the moving strip.
pub(super) fn bridge(blade: &[[f32; 2]], radius: f32, journal: f32) -> Solid {
    let Some(&[x, y]) = blade.first() else {
        return Solid::default();
    };
    let w = x.abs() * radius;
    let extent = -y * radius;
    let bore = journal + 0.00006;
    let shoulder = vec![
        Vec2::Y * extent,
        Vec2::new(w, extent),
        Vec2::new(w * 0.83, extent * 0.58),
        Vec2::new(w * 1.07, extent * 0.32),
        Vec2::new(w * 1.22, 0.),
        Vec2::new(w * 1.07, -extent * 0.32),
        Vec2::new(w * 0.83, -extent * 0.58),
        Vec2::new(w, -extent),
        Vec2::NEG_Y * extent,
        Vec2::NEG_Y * bore,
    ];
    collar(shoulder, bore, radius)
}

// Use the two chord lengths where the enamel and balance meet the
// collar. Its outer edge is the circle through those four corners.
// Each half section runs up the bore and out to the side of the blade.
// The cut on the mirror plane is internal, so it carries no triangles.
pub(super) fn counterweight(
    profile: &[[f32; 2]],
    blade: &[[f32; 2]],
    radius: f32,
    journal: f32,
) -> Solid {
    let (Some(&[arm, top]), Some(&[neck, tail])) = (blade.first(), profile.first()) else {
        return Solid::default();
    };
    let a = Vec2::new(arm.abs(), -top) * radius;
    let b = Vec2::new(neck.abs(), -tail) * radius;
    let centre = (a.length_squared() - b.length_squared()) / (2. * (a.y - b.y));
    let c = Vec2::Y * centre;
    let circle = |v: Vec2| v.x.atan2(v.y - centre);
    let (start, end) = (circle(a), circle(b));
    let bore = journal + 0.00006;
    let mut half = vec![Vec2::Y * a.y, a];
    for i in 1..18 {
        let (s, t) = (start + (end - start) * i as f32 / 18.).sin_cos();
        half.push(c + a.distance(c) * Vec2::new(s, t));
    }
    for &[x, z] in profile {
        if x >= 0. {
            break;
        }
        half.push(Vec2::new(-x, -z) * radius);
    }
    let tip = profile.iter().map(|&[_, z]| z).fold(tail, f32::max);
    half.extend([Vec2::NEG_Y * (tip * radius), Vec2::NEG_Y * bore]);
    collar(half, bore, radius)
}

fn collar(mut half: Vec<Vec2>, bore: f32, radius: f32) -> Solid {
    let mut solid = Solid::default();
    for i in 1..24 {
        let (s, t) = (std::f32::consts::PI * i as f32 / 24.).sin_cos();
        half.push(Vec2::new(s, -t) * bore);
    }
    half.push(Vec2::Y * bore);
    for _ in 0..2 {
        solid.extrude(&half, 0., -0.009 * radius, true);
        for p in &mut half {
            p.x = -p.x;
        }
    }
    solid
}
