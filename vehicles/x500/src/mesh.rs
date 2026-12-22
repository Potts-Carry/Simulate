//! Self-contained mesh builder, calibrated PBR materials, and OpenUSD descriptors
//! for `sim-x500`.

use glam::{DMat4, DVec3, Vec2, Vec3};

pub(crate) mod shapes;

/// Semantic articulation role exported as `custom token sim:partRole`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum X500PartRole {
    /// Rigid airframe, avionics, landing gear, or gimbal structural mesh.
    CabinExterior,
    /// Landing gear struts/skids.
    GearStruts,
    /// Rear anti-collision / orientation strobe LED lens.
    BeaconLight,
    /// Optical coated glass dome or lens element.
    CabinGlass,
    /// Rotating motor bell cap / spinner nut on local `+Y`.
    PropellerSpinner,
    /// Rotating twisted 1045 propeller blades on local `+Y`.
    PropellerBlades,
    /// Translucent motion-blurred propeller disc on local `+Y`.
    PropellerDisc,
}

impl X500PartRole {
    /// USD token written to `sim:partRole`.
    #[must_use]
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::CabinExterior => "cabin_interior_or_ext_unused",
            Self::GearStruts => "gear_struts",
            Self::BeaconLight => "beacon_light",
            Self::CabinGlass => "cabin_glass",
            Self::PropellerSpinner => "propeller_spinner",
            Self::PropellerBlades => "propeller_blades",
            Self::PropellerDisc => "propeller_disc",
        }
    }

    /// USD token matching `sim-maplibre`'s `PartRole::from_token`.
    #[must_use]
    pub const fn usd_token(self) -> &'static str {
        match self {
            Self::CabinExterior => "cabin_exterior",
            Self::GearStruts => "gear_struts",
            Self::BeaconLight => "beacon_light",
            Self::CabinGlass => "cabin_glass",
            Self::PropellerSpinner => "propeller_spinner",
            Self::PropellerBlades => "propeller_blades",
            Self::PropellerDisc => "propeller_disc",
        }
    }
}

/// Physically calibrated `UsdPreviewSurface` material parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct X500Material {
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

pub(crate) const fn mat(diffuse: [f32; 3], metallic: f32, roughness: f32) -> X500Material {
    X500Material {
        diffuse_rgb: diffuse,
        emissive_rgb: [0.0, 0.0, 0.0],
        metallic,
        roughness,
        opacity: 1.0,
    }
}

pub(crate) const fn glowing(diffuse: [f32; 3], emissive: [f32; 3]) -> X500Material {
    X500Material {
        diffuse_rgb: diffuse,
        emissive_rgb: emissive,
        metallic: 0.0,
        roughness: 0.16,
        opacity: 1.0,
    }
}

/// 2x2 twill carbon fiber laminate base (normal/albedo weave refined by skin bake).
pub(crate) const CARBON: X500Material = mat([0.048, 0.050, 0.056], 0.22, 0.31);
/// Carbon fiber tube (satin matte woven cylinder).
pub(crate) const CARBON_TUBE: X500Material = mat([0.040, 0.042, 0.048], 0.20, 0.34);
/// Black anodized CNC aluminum (motor mounts, clamps, gimbal housing, standoffs).
pub(crate) const ANODIZED_BLACK: X500Material = mat([0.055, 0.058, 0.066], 0.84, 0.30);
/// Dark gunmetal anodized aluminum (2216 motor bell, Pixhawk 6X housing).
pub(crate) const GUNMETAL: X500Material = mat([0.13, 0.14, 0.16], 0.86, 0.26);
/// Brushed/machined silver aluminum (M3/M5 hardware, spinner nut, gimbal trim rings).
pub(crate) const SILVER_AL: X500Material = mat([0.78, 0.80, 0.83], 0.94, 0.21);
/// Enameled copper stator coil windings.
pub(crate) const COPPER: X500Material = mat([0.78, 0.33, 0.12], 0.92, 0.27);
/// Brass SMA RF connector.
pub(crate) const BRASS: X500Material = mat([0.82, 0.64, 0.24], 0.94, 0.24);
/// Matte black silicone elastomer / rubber (dampers, isolation balls, skid foot caps).
pub(crate) const RUBBER: X500Material = mat([0.032, 0.033, 0.036], 0.0, 0.84);
/// Matte graphite engineering polymer (GPS case, clamps, ESC shrink wrap, antenna).
pub(crate) const POLYMER: X500Material = mat([0.095, 0.100, 0.110], 0.04, 0.56);
/// Dark matte PCB soldermask (integrated power distribution board).
pub(crate) const PDB_GREEN: X500Material = mat([0.045, 0.115, 0.072], 0.12, 0.42);
/// Nylon propeller composite (semi-gloss glass-filled black nylon).
pub(crate) const PROP_NYLON: X500Material = mat([0.052, 0.054, 0.060], 0.06, 0.36);
/// High-visibility safety orange propeller tip stripe / battery accent.
pub(crate) const SAFETY_ORANGE: X500Material = mat([0.86, 0.24, 0.03], 0.0, 0.34);
/// Light satin silver/white avionics silkscreen lid (Pixhawk top plate).
pub(crate) const AVIONICS_LID: X500Material = mat([0.16, 0.17, 0.19], 0.35, 0.38);
/// 4S LiPo hard pack wrap (slate graphite with matte finish).
pub(crate) const LIPO_WRAP: X500Material = mat([0.075, 0.082, 0.095], 0.05, 0.46);
/// Amass XT60 yellow nylon connector housing.
pub(crate) const XT60_YELLOW: X500Material = mat([0.88, 0.64, 0.04], 0.0, 0.38);
/// Coated EO optical glass dome.
pub(crate) const EO_GLASS: X500Material = X500Material {
    diffuse_rgb: [0.04, 0.12, 0.16],
    emissive_rgb: [0.0, 0.0, 0.0],
    metallic: 0.0,
    roughness: 0.04,
    opacity: 0.32,
};
/// Germanium IR thermal window (opaque coated specular metallic-bronze).
pub(crate) const IR_GERMANIUM: X500Material = mat([0.14, 0.11, 0.10], 0.88, 0.08);
/// Deep optical baffle black interior.
pub(crate) const BAFFLE_BLACK: X500Material = mat([0.012, 0.012, 0.014], 0.0, 0.92);
/// Cool-white/cyan front orientation LED.
pub(crate) const LED_FRONT: X500Material = glowing([0.45, 0.92, 1.0], [0.8, 3.0, 3.6]);
/// Aviation red rear orientation LED.
pub(crate) const LED_REAR: X500Material = glowing([0.95, 0.14, 0.08], [2.8, 0.25, 0.10]);
/// Subtle green/cyan Pixhawk status LED.
pub(crate) const LED_STATUS: X500Material = glowing([0.22, 0.95, 0.62], [0.3, 2.2, 1.3]);
/// Red braided motor phase wire jacket.
pub(crate) const WIRE_RED: X500Material = mat([0.48, 0.06, 0.05], 0.0, 0.62);
/// Blue braided motor phase wire jacket.
pub(crate) const WIRE_BLUE: X500Material = mat([0.06, 0.18, 0.48], 0.0, 0.62);
/// Dark charcoal Velcro strap / braided sleeve.
pub(crate) const VELCRO: X500Material = mat([0.042, 0.042, 0.046], 0.0, 0.90);
/// Translucent disc material for RPM blur crossfade.
pub(crate) const PROP_DISC_MAT: X500Material = X500Material {
    diffuse_rgb: [0.11, 0.115, 0.125],
    emissive_rgb: [0.85, 0.25, 0.04],
    metallic: 0.05,
    roughness: 0.45,
    opacity: 0.34,
};

/// Interleaved vertex in prim-local metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct X500MeshVertex {
    /// Position `(x_right, y_fwd, z_up)` in metres.
    pub position: [f32; 3],
    /// Unit normal `(nx, ny, nz)`.
    pub normal: [f32; 3],
    /// Texture coordinates `(u, v)`.
    pub uv: [f32; 2],
}

/// One articulation joint authored via `sim:control<i>:*` attributes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct X500ControlJoint {
    /// Channel token (`"gimbal_pan"`, `"gimbal_roll"`, `"gimbal_tilt"`).
    pub channel: &'static str,
    /// Point on the joint axis in part-local metres.
    pub origin_m: [f32; 3],
    /// Unit joint axis in part-local frame.
    pub axis: [f32; 3],
    /// Radians per unit of channel value.
    pub per_unit: f32,
    /// Rest value of the channel.
    pub rest: f32,
    /// `true` for prismatic joints, `false` for revolute joints.
    pub slides: bool,
}

/// One mesh prim in the X500 V2 OpenUSD stage.
#[derive(Clone, Debug)]
pub struct X500MeshPrim {
    /// Full composed USD prim path under `/X500`.
    pub prim_path: String,
    /// Semantic articulation role.
    pub role: X500PartRole,
    /// PBR surface material.
    pub material: X500Material,
    /// Whether backfaces should be rendered.
    pub double_sided: bool,
    /// Rest transform from mesh-local space to aircraft root (`/X500`).
    pub rest_to_aircraft: DMat4,
    /// Optional custom hinge/spin axis (`sim:hingeAxis`).
    pub custom_hinge_axis: Option<DVec3>,
    /// Articulation joint chain, outermost first.
    pub control_joints: Vec<X500ControlJoint>,
    /// Triangulated vertices.
    pub vertices: Vec<X500MeshVertex>,
    /// Triangle indices (`0..vertices.len()`).
    pub indices: Vec<u32>,
}

/// Constructs a part placed at `rest` in `/X500` frame.
pub(crate) fn part(
    path: &str,
    role: X500PartRole,
    material: X500Material,
    rest: DMat4,
    mesh: MeshBuilder,
) -> X500MeshPrim {
    let (vertices, indices) = mesh.into_buffers();
    X500MeshPrim {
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

/// Constructs a fixed part authored directly in aircraft frame.
pub(crate) fn fixed(
    path: &str,
    role: X500PartRole,
    material: X500Material,
    mesh: MeshBuilder,
) -> X500MeshPrim {
    part(path, role, material, DMat4::IDENTITY, mesh)
}

/// Indexed triangle mesh builder guaranteeing finite outward-oriented normals.
#[derive(Clone, Default)]
pub(crate) struct MeshBuilder {
    vertices: Vec<X500MeshVertex>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    /// Creates an empty builder.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Consumes the builder into vertex and index buffers.
    pub(crate) fn into_buffers(self) -> (Vec<X500MeshVertex>, Vec<u32>) {
        (self.vertices, self.indices)
    }

    /// Appends a single vertex and returns its index.
    pub(crate) fn push_vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        let index = u32::try_from(self.vertices.len()).unwrap_or(0);
        self.vertices.push(X500MeshVertex {
            position: position.to_array(),
            normal: normal.normalize_or(Vec3::Z).to_array(),
            uv: uv.to_array(),
        });
        index
    }

    /// Looks up vertex position safely.
    pub(crate) fn position(&self, index: u32) -> Vec3 {
        self.vertices
            .get(index as usize)
            .map_or(Vec3::ZERO, |v| Vec3::from_array(v.position))
    }

    /// Adds a triangle oriented so its geometric normal aligns with `outward`.
    pub(crate) fn push_oriented(&mut self, [a, b, c]: [u32; 3], outward: Vec3) -> Option<Vec3> {
        let (pa, pb, pc) = (self.position(a), self.position(b), self.position(c));
        let normal = (pb - pa).cross(pc - pa);
        if normal.length_squared() < 1e-16 {
            return None;
        }
        if outward.length_squared() > 1e-12 && normal.dot(outward) < 0.0 {
            self.indices.extend_from_slice(&[a, c, b]);
            Some(-normal)
        } else {
            self.indices.extend_from_slice(&[a, b, c]);
            Some(normal)
        }
    }

    /// Adds a flat convex polygon fan with a single shared normal.
    pub(crate) fn polygon(&mut self, points: &[Vec3], outward: Vec3) {
        if points.len() < 3 {
            return;
        }
        let n = outward.normalize_or(Vec3::Z);
        let (t, b) = n.any_orthonormal_pair();
        let center = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let ids: Vec<u32> = points
            .iter()
            .map(|&p| {
                let d = p - center;
                self.push_vertex(p, n, Vec2::new(d.dot(t), d.dot(b)))
            })
            .collect();
        let Some(&i0) = ids.first() else {
            return;
        };
        for idx in 1..ids.len().saturating_sub(1) {
            if let (Some(&i1), Some(&i2)) = (ids.get(idx), ids.get(idx.saturating_add(1))) {
                self.push_oriented([i0, i1, i2], n);
            }
        }
    }

    /// Merges another mesh transformed by `xf`.
    pub(crate) fn append(&mut self, other: Self, xf: glam::Mat4) {
        let base = u32::try_from(self.vertices.len()).unwrap_or(0);
        let nrm_mat = glam::Mat3::from_mat4(xf);
        for v in other.vertices {
            let p = xf.transform_point3(Vec3::from_array(v.position));
            let n = (nrm_mat * Vec3::from_array(v.normal)).normalize_or(Vec3::Z);
            self.vertices.push(X500MeshVertex {
                position: p.to_array(),
                normal: n.to_array(),
                uv: v.uv,
            });
        }
        let flip = nrm_mat.determinant() < 0.0;
        for &[i0, i1, i2] in other.indices.as_chunks::<3>().0 {
            let a = base.wrapping_add(i0);
            let b = base.wrapping_add(i1);
            let c = base.wrapping_add(i2);
            if flip {
                self.indices.extend_from_slice(&[a, c, b]);
            } else {
                self.indices.extend_from_slice(&[a, b, c]);
            }
        }
    }
}
