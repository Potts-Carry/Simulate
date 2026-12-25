//! Standalone OpenUSD `.usda` export and embedded `syspack.json` manifest access for
//! `sim-wp3d`.

use std::fmt::{self, Write as _};

use crate::articulated::articulated_prims;
use crate::flight_deck::flight_deck_prims;
use crate::fuselage::fuselage_prims;
use crate::mesh::{Wp3dControlJoint, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole};
use crate::mission_cabin::mission_cabin_prims;
use crate::powerplant::powerplant_prims;
use crate::skin::Wp3dLivery;

/// Error returned when formatting the OpenUSD `.usda` stage fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wp3dUsdError(pub String);

impl fmt::Display for Wp3dUsdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Wp3dUsdError {}

/// Returns the embedded `vehicles/wp3d/syspack.json` manifest string.
#[must_use]
pub const fn wp3d_package_source() -> &'static str {
    include_str!("../syspack.json")
}

/// Builds every station-calibrated mesh prim of both WP-3D airframes. The parts that only one of
/// them carries overlap; use [`wp3d_airframe_prims`] for one aircraft.
#[must_use]
pub fn wp3d_mesh_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(280);
    prims.extend(fuselage_prims());
    prims.extend(powerplant_prims());
    prims.extend(flight_deck_prims());
    prims.extend(mission_cabin_prims());
    prims.extend(articulated_prims());
    prims
}

/// Builds the mesh prims that the airframe wearing `livery` carries.
#[must_use]
pub fn wp3d_airframe_prims(livery: Wp3dLivery) -> Vec<Wp3dMeshPrim> {
    let mut prims = wp3d_mesh_prims();
    prims.retain(|prim| livery.carries(&prim.prim_path));
    prims
}

/// Exports one airframe's mesh and base materials as a standalone OpenUSD `.usda` stage.
/// Markings and weathering are baked separately by [`crate::Wp3dSkin`].
///
/// # Errors
///
/// Returns [`Wp3dUsdError`] if formatting into the output buffer fails.
pub fn wp3d_usda(livery: Wp3dLivery) -> Result<String, Wp3dUsdError> {
    let prims = wp3d_airframe_prims(livery);
    let mut out = String::with_capacity(512 * 1024);
    writeln!(out, "#usda 1.0").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, "(").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, "    defaultPrim = \"Wp3d\"").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, "    metersPerUnit = 1").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, "    upAxis = \"Z\"").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, ")").map_err(|e| Wp3dUsdError(e.to_string()))?;
    writeln!(out, "def Xform \"Wp3d\" {{").map_err(|e| Wp3dUsdError(e.to_string()))?;
    for (idx, prim) in prims.iter().enumerate() {
        write_usda_prim(&mut out, idx, prim).map_err(|e| Wp3dUsdError(e.to_string()))?;
    }
    writeln!(out, "}}").map_err(|e| Wp3dUsdError(e.to_string()))?;
    Ok(out)
}

fn write_usda_prim(out: &mut String, idx: usize, prim: &Wp3dMeshPrim) -> fmt::Result {
    let clean_name = prim
        .prim_path
        .trim_start_matches("/Wp3d/")
        .replace('/', "_");
    writeln!(out, r#"    def Mesh "{clean_name}" ("#)?;
    writeln!(
        out,
        r#"        prepend apiSchemas = ["MaterialBindingAPI"]"#
    )?;
    writeln!(out, "    ) {{")?;
    if prim.role == Wp3dPartRole::PropellerDisc {
        writeln!(out, r#"        token visibility = "invisible""#)?;
    }
    writeln!(out, r#"        uniform token subdivisionScheme = "none""#)?;
    writeln!(
        out,
        "        uniform bool doubleSided = {}",
        prim.double_sided
    )?;
    writeln!(
        out,
        "        custom token sim:partRole = \"{}\"",
        prim.role.as_token()
    )?;
    writeln!(
        out,
        "        custom string sim:primPath = \"{}\"",
        prim.prim_path
    )?;
    if let Some(axis) = prim.custom_hinge_axis {
        writeln!(
            out,
            "        custom double3 sim:hingeAxis = ({}, {}, {})",
            axis.x, axis.y, axis.z
        )?;
    }
    write_control_joints(out, &prim.control_joints)?;
    let [
        [c00, c01, c02, c03],
        [c10, c11, c12, c13],
        [c20, c21, c22, c23],
        [c30, c31, c32, c33],
    ] = prim.rest_to_aircraft.to_cols_array_2d();
    writeln!(
        out,
        "        matrix4d xformOp:transform = (( {c00}, {c01}, {c02}, {c03} ), ( {c10}, {c11}, {c12}, {c13} ), ( {c20}, {c21}, {c22}, {c23} ), ( {c30}, {c31}, {c32}, {c33} ))",
    )?;
    writeln!(
        out,
        "        uniform token[] xformOpOrder = [\"xformOp:transform\"]"
    )?;
    write_geometry(out, prim)?;
    write_vertex_attributes(out, prim)?;
    write_material(out, &format!("/Wp3d/{clean_name}"), idx, prim.material)?;
    writeln!(out, "    }}")
}

fn write_geometry(out: &mut String, prim: &Wp3dMeshPrim) -> fmt::Result {
    let tri_count = prim.indices.len() / 3;
    write!(out, "        int[] faceVertexCounts = [")?;
    for t in 0..tri_count {
        if t > 0 {
            write!(out, ", ")?;
        }
        write!(out, "3")?;
    }
    writeln!(out, "]")?;
    write!(out, "        int[] faceVertexIndices = [")?;
    for (i, idx_val) in prim.indices.iter().enumerate() {
        if i > 0 {
            write!(out, ", ")?;
        }
        write!(out, "{idx_val}")?;
    }
    writeln!(out, "]")?;
    write!(out, "        point3f[] points = [")?;
    for (i, v) in prim.vertices.iter().enumerate() {
        if i > 0 {
            write!(out, ", ")?;
        }
        let [px, py, pz] = v.position;
        write!(out, "({px}, {py}, {pz})")?;
    }
    writeln!(out, "]")
}

fn write_vertex_attributes(out: &mut String, prim: &Wp3dMeshPrim) -> fmt::Result {
    write!(out, "        normal3f[] normals = [")?;
    for (i, vertex) in prim.vertices.iter().enumerate() {
        let [x, y, z] = vertex.normal;
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}({x}, {y}, {z})")?;
    }
    writeln!(out, r#"] (interpolation = "vertex")"#)?;
    write!(out, "        texCoord2f[] primvars:st = [")?;
    for (i, vertex) in prim.vertices.iter().enumerate() {
        let [u, v] = vertex.uv;
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}({u}, {v})")?;
    }
    writeln!(out, r#"] (interpolation = "vertex")"#)
}

fn write_material(out: &mut String, path: &str, idx: usize, m: Wp3dMaterial) -> fmt::Result {
    let [dr, dg, db] = m.diffuse_rgb;
    let [er, eg, eb] = m.emissive_rgb;
    writeln!(
        out,
        r#"        rel material:binding = <{path}/Mat_{idx}>
        def Material "Mat_{idx}" {{
            token outputs:surface.connect = <{path}/Mat_{idx}/Surface.outputs:surface>
            def Shader "Surface" {{
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = ({dr}, {dg}, {db})
                color3f inputs:emissiveColor = ({er}, {eg}, {eb})
                float inputs:metallic = {}
                float inputs:roughness = {}
                float inputs:opacity = {}
                token outputs:surface
            }}
        }}"#,
        m.metallic, m.roughness, m.opacity
    )
}

fn write_control_joints(out: &mut String, joints: &[Wp3dControlJoint]) -> fmt::Result {
    for (i, j) in joints.iter().enumerate() {
        let [ox, oy, oz] = j.origin_m.map(f64::from);
        let [ax, ay, az] = j.axis.map(f64::from);
        writeln!(
            out,
            "        custom token sim:control{i}:channel = \"{}\"",
            j.channel
        )?;
        writeln!(
            out,
            "        custom double3 sim:control{i}:origin = ({ox}, {oy}, {oz})"
        )?;
        writeln!(
            out,
            "        custom double3 sim:control{i}:axis = ({ax}, {ay}, {az})"
        )?;
        writeln!(
            out,
            "        custom double sim:control{i}:perUnit = {}",
            f64::from(j.per_unit)
        )?;
        writeln!(
            out,
            "        custom double sim:control{i}:rest = {}",
            f64::from(j.rest)
        )?;
        writeln!(
            out,
            "        custom bool sim:control{i}:slides = {}",
            j.slides
        )?;
    }
    Ok(())
}
