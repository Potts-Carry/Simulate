//! Self-contained mesh builder and OpenUSD `UsdGeomMesh` + `UsdPreviewSurface` descriptors
//! for the standalone `sim-wp3d` vehicle crate.

use std::f32::consts::TAU;

use glam::{DMat4, DVec3, Vec2, Vec3};

pub use crate::role::Wp3dPartRole;
mod hardware;
pub(crate) use hardware::fair_curve;
mod lining;
mod loft;
pub(crate) use loft::aerofoil;
pub(crate) mod plate;
mod polygon;
mod revolution;
mod stitch;
pub(crate) use stitch::{blend_joints, stitch};

pub(crate) const MIN_NORMAL_SQUARED: f32 = 1e-14;

/// Largest gap between a curved surface and the flat facets standing in for it.
pub(crate) const SAGITTA_M: f32 = 0.001;

/// PBR `UsdPreviewSurface` material parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wp3dMaterial {
    /// Linear base reflectance RGB in `[0, 1]`.
    pub diffuse_rgb: [f32; 3],
    /// Linear emissive radiance RGB.
    pub emissive_rgb: [f32; 3],
    /// Metallic factor in `[0, 1]`.
    pub metallic: f32,
    /// Perceptual roughness in `[0, 1]`.
    pub roughness: f32,
    /// Rest opacity in `[0, 1]`.
    pub opacity: f32,
}

pub(crate) const fn mat(diffuse: [f32; 3], metallic: f32, roughness: f32) -> Wp3dMaterial {
    Wp3dMaterial {
        diffuse_rgb: diffuse,
        emissive_rgb: [0.0, 0.0, 0.0],
        metallic,
        roughness,
        opacity: 1.0,
    }
}

pub(crate) const fn glowing(diffuse: [f32; 3], emissive: [f32; 3]) -> Wp3dMaterial {
    Wp3dMaterial {
        diffuse_rgb: diffuse,
        emissive_rgb: emissive,
        metallic: 0.0,
        roughness: 0.2,
        opacity: 1.0,
    }
}

pub(crate) const fn glass(diffuse: [f32; 3], roughness: f32, opacity: f32) -> Wp3dMaterial {
    Wp3dMaterial {
        diffuse_rgb: diffuse,
        emissive_rgb: [0.0, 0.0, 0.0],
        metallic: 0.0,
        roughness,
        opacity,
    }
}

/// Interleaved vertex (`position`, `normal`, `uv`) in prim-local metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wp3dMeshVertex {
    /// Prim-local position `(x_right, y_fwd, z_up)` in metres.
    pub position: [f32; 3],
    /// Prim-local unit normal `(nx, ny, nz)`.
    pub normal: [f32; 3],
    /// Texture or metric coordinate `(u, v)`.
    pub uv: [f32; 2],
}

/// One joint a cockpit control moves on, authored as `sim:control<i>:*` attributes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wp3dControlJoint {
    /// Channel token (`pitch`, `roll`, `yaw`, `throttle_0`..`throttle_3`, `propeller_0`..`3`,
    /// `mixture_0`..`3`, `trim_elevator`, `flap_selector`, `gear_lever`, etc.).
    pub channel: &'static str,
    /// Point on the joint axis in part-local metres.
    pub origin_m: [f32; 3],
    /// Unit joint axis vector in part-local coordinates.
    pub axis: [f32; 3],
    /// Radians (or metres when sliding) per unit of channel displacement from `rest`.
    pub per_unit: f32,
    /// Channel value at which the mesh is authored.
    pub rest: f32,
    /// Whether the joint translates along `axis` rather than rotating about it.
    pub slides: bool,
}

/// One articulated or fixed mesh prim in the WP-3D OpenUSD stage.
#[derive(Clone, Debug)]
pub struct Wp3dMeshPrim {
    /// Full USD prim path (e.g. `/Wp3d/Fuselage/UpperWhite`).
    pub prim_path: String,
    /// Semantic articulation role.
    pub role: Wp3dPartRole,
    /// PBR surface material.
    pub material: Wp3dMaterial,
    /// Whether backfaces should be rendered.
    pub double_sided: bool,
    /// Rest transform from mesh-local space to aircraft root (`+X` right, `+Y` fwd, `+Z` up).
    pub rest_to_aircraft: DMat4,
    /// Optional custom hinge axis (`sim:hingeAxis`).
    pub custom_hinge_axis: Option<DVec3>,
    /// Cockpit control joints, outermost first.
    pub control_joints: Vec<Wp3dControlJoint>,
    /// Triangulated vertex buffer.
    pub vertices: Vec<Wp3dMeshVertex>,
    /// Triangle index buffer (`0..vertices.len()`).
    pub indices: Vec<u32>,
}

pub(crate) fn part(
    path: &str,
    role: Wp3dPartRole,
    material: Wp3dMaterial,
    rest: DMat4,
    mesh: MeshBuilder,
) -> Wp3dMeshPrim {
    let (vertices, indices) = mesh.into_buffers();
    Wp3dMeshPrim {
        prim_path: path.to_owned(),
        role,
        material,
        double_sided: false,
        rest_to_aircraft: rest,
        custom_hinge_axis: None,
        control_joints: Vec::new(),
        vertices,
        indices,
    }
}

pub(crate) fn fixed(
    path: &str,
    role: Wp3dPartRole,
    material: Wp3dMaterial,
    mesh: MeshBuilder,
) -> Wp3dMeshPrim {
    part(path, role, material, DMat4::IDENTITY, mesh)
}

/// Creates a `CabinGlass` prim recentered around its vertex centroid with
/// `rest_to_aircraft = DMat4::from_translation(centroid)` so `sim-maplibre` sorts
/// translucent panes accurately back-to-front from every exterior and interior camera.
pub(crate) fn centroid_glass_prim(
    path: &str,
    material: Wp3dMaterial,
    mesh: MeshBuilder,
) -> Wp3dMeshPrim {
    let (mut vertices, indices) = mesh.into_buffers();
    let centroid = if vertices.is_empty() {
        Vec3::ZERO
    } else {
        vertices
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .sum::<Vec3>()
            / vertices.len() as f32
    };
    for v in &mut vertices {
        let local = Vec3::from_array(v.position) - centroid;
        v.position = local.to_array();
    }
    Wp3dMeshPrim {
        prim_path: path.to_owned(),
        role: Wp3dPartRole::CabinGlass,
        material,
        double_sided: true,
        rest_to_aircraft: DMat4::from_translation(centroid.as_dvec3()),
        custom_hinge_axis: None,
        control_joints: Vec::new(),
        vertices,
        indices,
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Inside {
    /// Rows ordered so column cross row points outward.
    Winding,
    /// Rows ordered so row cross column points outward.
    ReverseWinding,
    /// Outward vector measured away from each ring's centroid axis.
    Axis,
    /// Outward vector measured away from a fixed interior point.
    Point(Vec3),
}

#[derive(Clone, Default)]
pub(crate) struct MeshBuilder {
    pub(super) vertices: Vec<Wp3dMeshVertex>,
    pub(super) indices: Vec<u32>,
}

impl MeshBuilder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub(crate) fn into_buffers(self) -> (Vec<Wp3dMeshVertex>, Vec<u32>) {
        (self.vertices, self.indices)
    }

    pub(crate) fn push_vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        let index = u32::try_from(self.vertices.len()).unwrap_or(0);
        self.vertices.push(Wp3dMeshVertex {
            position: position.to_array(),
            normal: normal.normalize_or(Vec3::Z).to_array(),
            uv: uv.to_array(),
        });
        index
    }

    pub(crate) fn position(&self, index: u32) -> Vec3 {
        self.vertices
            .get(index as usize)
            .map_or(Vec3::ZERO, |v| Vec3::from_array(v.position))
    }

    pub(crate) fn push_oriented(&mut self, [a, b, c]: [u32; 3], outward: Vec3) -> Option<Vec3> {
        let (pa, pb, pc) = (self.position(a), self.position(b), self.position(c));
        let normal = (pb - pa).cross(pc - pa);
        if normal.length_squared() < MIN_NORMAL_SQUARED {
            return None;
        }
        if normal.dot(outward) < 0.0 {
            self.indices.extend_from_slice(&[a, c, b]);
            Some(-normal)
        } else {
            self.indices.extend_from_slice(&[a, b, c]);
            Some(normal)
        }
    }

    pub(crate) fn ellipsoid(&mut self, centre: Vec3, radii: Vec3, slices: u32, stacks: u32) {
        let slices = slices.max(4);
        let stacks = stacks.max(3);
        let start = self.vertices.len();
        let rings: Vec<Vec<Vec3>> = (0..=stacks)
            .map(|st| {
                let t = st as f32 / stacks as f32;
                let phi = std::f32::consts::PI * (t - 0.5);
                let (sin_p, cos_p) = if st == 0 || st == stacks {
                    (phi.signum(), 0.0)
                } else {
                    phi.sin_cos()
                };
                (0..slices)
                    .map(|sl| {
                        let theta = TAU * sl as f32 / slices as f32;
                        let (sin_t, cos_t) = theta.sin_cos();
                        centre + Vec3::new(cos_p * cos_t, sin_p, cos_p * sin_t) * radii
                    })
                    .collect()
            })
            .collect();
        self.loft(&rings, false, Inside::Point(centre));
        for v in self.vertices.iter_mut().skip(start) {
            let local = Vec3::from_array(v.position) - centre;
            v.normal = (local / (radii * radii)).normalize_or(Vec3::Z).to_array();
        }
    }

    pub(crate) fn cuboid(&mut self, min: Vec3, max: Vec3) {
        let [x0, y0, z0] = min.to_array();
        let [x1, y1, z1] = max.to_array();
        let p = [
            Vec3::new(x0, y0, z0),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
        ];
        for ([a, b, c, d], n) in [
            ([1, 2, 6, 5], Vec3::X),
            ([3, 0, 4, 7], Vec3::NEG_X),
            ([2, 3, 7, 6], Vec3::Y),
            ([0, 1, 5, 4], Vec3::NEG_Y),
            ([4, 5, 6, 7], Vec3::Z),
            ([3, 2, 1, 0], Vec3::NEG_Z),
        ] {
            if let (Some(&va), Some(&vb), Some(&vc), Some(&vd)) =
                (p.get(a), p.get(b), p.get(c), p.get(d))
            {
                self.polygon(&[va, vb, vc, vd], n);
            }
        }
    }

    /// Flat quad at `centre` spanning `right` and `up` half-extents, facing `right × up`.
    pub(crate) fn label_quad(&mut self, centre: Vec3, right: Vec3, up: Vec3) {
        let normal = right.cross(up);
        let corners = [
            (centre - right + up, Vec2::new(0.0, 0.0)),
            (centre + right + up, Vec2::new(1.0, 0.0)),
            (centre + right - up, Vec2::new(1.0, 1.0)),
            (centre - right - up, Vec2::new(0.0, 1.0)),
        ];
        let [a, b, c, d] = corners.map(|(p, uv)| self.push_vertex(p, normal, uv));
        self.push_oriented([a, b, c], normal);
        self.push_oriented([a, c, d], normal);
    }

    /// Oriented box at `centre` with orthogonal half-extent vectors `u`, `v`, `w`.
    pub(crate) fn slab(&mut self, centre: Vec3, u: Vec3, v: Vec3, w: Vec3) {
        let square = |half| {
            let base = centre + half;
            [base - u - v, base + u - v, base + u + v, base - u + v]
        };
        let [a, b, c, d] = square(-w);
        let [e, f, g, h] = square(w);
        for (axis, face) in [
            (-u, [a, d, h, e]),
            (u, [b, c, g, f]),
            (-v, [a, e, f, b]),
            (v, [d, h, g, c]),
            (-w, [a, b, c, d]),
            (w, [e, f, g, h]),
        ] {
            self.polygon(&face, axis);
        }
    }

    /// Propeller blur disc in the XZ plane centred at origin with polar UVs in `[-1, 1]`.
    pub(crate) fn disc_xz(&mut self, radius: f32, segments: u32) {
        let segs = segments.max(6);
        let centre = self.push_vertex(Vec3::ZERO, Vec3::NEG_Y, Vec2::ZERO);
        let rim_base = u32::try_from(self.vertices.len()).unwrap_or(0);
        for i in 0..segs {
            let a = TAU * i as f32 / segs as f32;
            let (s, c) = a.sin_cos();
            self.push_vertex(
                Vec3::new(c * radius, 0.0, s * radius),
                Vec3::NEG_Y,
                Vec2::new(c, s),
            );
        }
        for i in 0..segs {
            let cur = rim_base + i;
            let next = rim_base + ((i + 1) % segs);
            self.push_oriented([centre, cur, next], Vec3::NEG_Y);
        }
    }
}

/// Segments for a circle of radius `radius_m` with chord sagitta at most [`SAGITTA_M`].
pub(crate) fn circle_segments(radius_m: f32) -> u32 {
    let half_angle = (1.0 - SAGITTA_M / radius_m.max(SAGITTA_M))
        .clamp(-1.0, 1.0)
        .acos();
    ((std::f32::consts::PI / half_angle.max(1e-3)).ceil() as u32).clamp(12, 96)
}

pub(crate) fn row_centroid(ring: Option<&Vec<Vec3>>) -> Option<Vec3> {
    let ring = ring?;
    if ring.is_empty() {
        return None;
    }
    Some(ring.iter().copied().sum::<Vec3>() / ring.len() as f32)
}
