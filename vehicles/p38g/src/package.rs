//! Standalone OpenUSD `.usda` export and embedded `syspack.json` manifest access for
//! `sim-p38g`.

use std::fmt::{self, Write as _};

use crate::airframe::airframe_prims;
use crate::articulated::articulated_prims;
use crate::cockpit_interior::cockpit_interior_prims;
use crate::mesh::{P38ControlJoint, P38Material, P38MeshPrim};
use crate::powerplant::powerplant_prims;

/// Error returned when formatting the OpenUSD `.usda` stage fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct P38UsdError(pub String);

impl fmt::Display for P38UsdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for P38UsdError {}

/// Returns the embedded `vehicles/p38g/syspack.json` manifest string.
#[must_use]
pub const fn p38g_package_source() -> &'static str {
    include_str!("../syspack.json")
}

/// Builds the complete list of station-calibrated 3D mesh prims for `P-38G-13-LO`.
#[must_use]
pub fn p38g_mesh_prims() -> Vec<P38MeshPrim> {
    let mut prims = Vec::with_capacity(64);
    prims.extend(airframe_prims());
    prims.extend(powerplant_prims());
    prims.extend(cockpit_interior_prims());
    prims.extend(articulated_prims());
    prims
}

/// Exports the P-38G-13-LO mesh and base materials as a standalone OpenUSD `.usda` stage.
/// The simulator bakes markings and weathering separately with [`crate::P38Skin`].
///
/// # Errors
///
/// Returns [`P38UsdError`] if formatting into the output buffer fails.
pub fn p38g_usda() -> Result<String, P38UsdError> {
    let prims = p38g_mesh_prims();
    let mut out = String::with_capacity(512 * 1024);
    writeln!(out, "#usda 1.0").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, "(").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, "    defaultPrim = \"P38g\"").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, "    metersPerUnit = 1").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, "    upAxis = \"Z\"").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, ")").map_err(|e| P38UsdError(e.to_string()))?;
    writeln!(out, "def Xform \"P38g\" {{").map_err(|e| P38UsdError(e.to_string()))?;
    for (idx, prim) in prims.iter().enumerate() {
        write_usda_prim(&mut out, idx, prim).map_err(|e| P38UsdError(e.to_string()))?;
    }
    writeln!(out, "}}").map_err(|e| P38UsdError(e.to_string()))?;
    Ok(out)
}

fn write_usda_prim(out: &mut String, idx: usize, prim: &P38MeshPrim) -> fmt::Result {
    let clean_name = prim
        .prim_path
        .trim_start_matches("/P38g/")
        .replace('/', "_");
    writeln!(out, r#"    def Mesh "{clean_name}" ("#)?;
    writeln!(
        out,
        r#"        prepend apiSchemas = ["MaterialBindingAPI"]"#
    )?;
    writeln!(out, "    ) {{")?;
    // The simulator crossfades to these discs at speed. A static stage shows the blades.
    if prim.role == crate::P38PartRole::PropellerDisc {
        writeln!(out, r#"        token visibility = "invisible""#)?;
    }
    // Subdivision would round off panel edges and change the measured silhouette.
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
    // Keep the pose and joint inputs round-trippable. Tiny angular truncations
    // accumulate across a compound hinge or the sweep of a dial.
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
    write_material(out, &format!("/P38g/{clean_name}"), idx, prim.material)?;
    writeln!(out, "    }}")
}

fn write_geometry(out: &mut String, prim: &P38MeshPrim) -> fmt::Result {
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

fn write_vertex_attributes(out: &mut String, prim: &P38MeshPrim) -> fmt::Result {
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

fn write_material(out: &mut String, path: &str, idx: usize, m: P38Material) -> fmt::Result {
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

fn write_control_joints(out: &mut String, joints: &[P38ControlJoint]) -> fmt::Result {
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
