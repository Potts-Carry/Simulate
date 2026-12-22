//! Hierarchical OpenUSD `.usda` stage exporter for `sim-x500`.

use std::fmt::{self, Write as _};

use crate::mesh::{X500ControlJoint, X500Material, X500MeshPrim};
use crate::{arms, avionics, frame, gear, gimbal, propulsion};

/// Error returned when formatting the OpenUSD `.usda` stage fails.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("X500 OpenUSD export failed: {0}")]
pub struct X500UsdError(pub String);

/// Builds every mesh prim of the Holybro X500 V2 airframe and 3-axis gimbal.
#[must_use]
pub fn x500_mesh_prims() -> Vec<X500MeshPrim> {
    let mut prims = Vec::with_capacity(80);
    prims.extend(frame::prims());
    prims.extend(arms::prims());
    prims.extend(propulsion::prims());
    prims.extend(avionics::prims());
    prims.extend(gear::prims());
    prims.extend(gimbal::prims());
    prims
}

/// Exports the complete Holybro X500 V2 OpenUSD `.usda` stage rooted at `/X500`.
///
/// # Errors
///
/// Returns [`X500UsdError`] if formatting into the output string fails.
pub fn x500_usda() -> Result<String, X500UsdError> {
    let prims = x500_mesh_prims();
    let mut out = String::with_capacity(512 * 1024);
    write_stage_header(&mut out).map_err(|e| X500UsdError(e.to_string()))?;
    writeln!(out, "def Xform \"X500\" {{").map_err(|e| X500UsdError(e.to_string()))?;

    let mut idx = 0_usize;
    for section in [
        "Frame", "Power", "Arms", "Motors", "Avionics", "Gear", "Lights",
    ] {
        write_group(
            &mut out,
            &prims,
            &format!("/X500/{section}/"),
            section,
            1,
            &mut idx,
        )
        .map_err(|e| X500UsdError(e.to_string()))?;
    }
    write_rotors(&mut out, &prims, &mut idx).map_err(|e| X500UsdError(e.to_string()))?;
    write_gimbal(&mut out, &prims, &mut idx).map_err(|e| X500UsdError(e.to_string()))?;

    writeln!(out, "}}").map_err(|e| X500UsdError(e.to_string()))?;
    Ok(out)
}

fn write_stage_header(out: &mut String) -> fmt::Result {
    writeln!(out, "#usda 1.0")?;
    writeln!(out, "(")?;
    writeln!(out, "    defaultPrim = \"X500\"")?;
    writeln!(out, "    metersPerUnit = 1")?;
    writeln!(out, "    upAxis = \"Z\"")?;
    writeln!(out, ")")
}

fn write_group(
    out: &mut String,
    prims: &[X500MeshPrim],
    prefix: &str,
    name: &str,
    indent_lvl: usize,
    idx: &mut usize,
) -> fmt::Result {
    let ind = "    ".repeat(indent_lvl);
    writeln!(out, "{ind}def Xform \"{name}\" {{")?;
    for prim in prims.iter().filter(|p| p.prim_path.starts_with(prefix)) {
        let leaf = prim.prim_path.rsplit('/').next().unwrap_or("Mesh");
        write_mesh(out, prim, leaf, indent_lvl.wrapping_add(1), *idx)?;
        *idx = idx.wrapping_add(1);
    }
    writeln!(out, "{ind}}}")
}

fn write_rotors(out: &mut String, prims: &[X500MeshPrim], idx: &mut usize) -> fmt::Result {
    writeln!(out, "    def Xform \"Rotors\" {{")?;
    for r in 0..4_usize {
        let prefix = format!("/X500/Rotors/Rotor{r}/");
        write_group(out, prims, &prefix, &format!("Rotor{r}"), 2, idx)?;
    }
    writeln!(out, "    }}")
}

fn write_gimbal(out: &mut String, prims: &[X500MeshPrim], idx: &mut usize) -> fmt::Result {
    writeln!(out, "    def Xform \"Gimbal\" {{")?;
    writeln!(out, "        def Xform \"Base\" {{")?;
    write_filtered_meshes(out, prims, "/X500/Gimbal/Base/", 3, idx)?;
    writeln!(out, "            def Xform \"Yaw\" {{")?;
    write_filtered_meshes(out, prims, "/X500/Gimbal/Yaw/", 4, idx)?;
    writeln!(out, "                def Xform \"Roll\" {{")?;
    write_filtered_meshes(out, prims, "/X500/Gimbal/Roll/", 5, idx)?;
    writeln!(out, "                    def Xform \"Pitch\" {{")?;
    write_filtered_meshes(out, prims, "/X500/Gimbal/Pitch/", 6, idx)?;
    writeln!(out, "                    }}")?;
    writeln!(out, "                }}")?;
    writeln!(out, "            }}")?;
    writeln!(out, "        }}")?;
    writeln!(out, "    }}")
}

fn write_filtered_meshes(
    out: &mut String,
    prims: &[X500MeshPrim],
    prefix: &str,
    indent_lvl: usize,
    idx: &mut usize,
) -> fmt::Result {
    for prim in prims.iter().filter(|p| p.prim_path.starts_with(prefix)) {
        let leaf = prim.prim_path.rsplit('/').next().unwrap_or("Mesh");
        write_mesh(out, prim, leaf, indent_lvl, *idx)?;
        *idx = idx.wrapping_add(1);
    }
    Ok(())
}

fn write_mesh(
    out: &mut String,
    prim: &X500MeshPrim,
    leaf: &str,
    indent_lvl: usize,
    idx: usize,
) -> fmt::Result {
    let ind = "    ".repeat(indent_lvl);
    let inner = "    ".repeat(indent_lvl.wrapping_add(1));
    writeln!(out, "{ind}def Mesh \"{leaf}\" (")?;
    writeln!(out, "{inner}prepend apiSchemas = [\"MaterialBindingAPI\"]")?;
    writeln!(out, "{ind}) {{")?;
    if prim.role == crate::mesh::X500PartRole::PropellerDisc {
        writeln!(out, "{inner}token visibility = \"invisible\"")?;
    }
    writeln!(out, "{inner}uniform token subdivisionScheme = \"none\"")?;
    writeln!(
        out,
        "{inner}uniform bool doubleSided = {}",
        prim.double_sided
    )?;
    writeln!(
        out,
        "{inner}custom token sim:partRole = \"{}\"",
        prim.role.usd_token()
    )?;
    writeln!(
        out,
        "{inner}custom string sim:primPath = \"{}\"",
        prim.prim_path
    )?;
    if let Some(axis) = prim.custom_hinge_axis {
        writeln!(
            out,
            "{inner}custom double3 sim:hingeAxis = ({}, {}, {})",
            axis.x, axis.y, axis.z
        )?;
    }
    write_joints(out, &inner, &prim.control_joints)?;
    write_transform(out, &inner, prim)?;
    write_geometry(out, &inner, prim)?;
    write_material(out, &inner, idx, prim.material)?;
    writeln!(out, "{ind}}}")
}

fn write_transform(out: &mut String, inner: &str, prim: &X500MeshPrim) -> fmt::Result {
    let [
        [c00, c01, c02, c03],
        [c10, c11, c12, c13],
        [c20, c21, c22, c23],
        [c30, c31, c32, c33],
    ] = prim.rest_to_aircraft.to_cols_array_2d();
    writeln!(
        out,
        "{inner}matrix4d xformOp:transform = (( {c00}, {c01}, {c02}, {c03} ), ( {c10}, {c11}, {c12}, {c13} ), ( {c20}, {c21}, {c22}, {c23} ), ( {c30}, {c31}, {c32}, {c33} ))"
    )?;
    writeln!(
        out,
        "{inner}uniform token[] xformOpOrder = [\"xformOp:transform\"]"
    )
}

fn write_geometry(out: &mut String, inner: &str, prim: &X500MeshPrim) -> fmt::Result {
    let tris = prim.indices.len() / 3;
    write!(out, "{inner}int[] faceVertexCounts = [")?;
    for t in 0..tris {
        let sep = if t == 0 { "" } else { ", " };
        write!(out, "{sep}3")?;
    }
    writeln!(out, "]")?;
    write!(out, "{inner}int[] faceVertexIndices = [")?;
    for (i, v) in prim.indices.iter().enumerate() {
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}{v}")?;
    }
    writeln!(out, "]")?;
    write!(out, "{inner}point3f[] points = [")?;
    for (i, v) in prim.vertices.iter().enumerate() {
        let [x, y, z] = v.position;
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}({x}, {y}, {z})")?;
    }
    writeln!(out, "]")?;
    write!(out, "{inner}normal3f[] normals = [")?;
    for (i, v) in prim.vertices.iter().enumerate() {
        let [x, y, z] = v.normal;
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}({x}, {y}, {z})")?;
    }
    writeln!(out, "] (interpolation = \"vertex\")")?;
    write!(out, "{inner}texCoord2f[] primvars:st = [")?;
    for (i, v) in prim.vertices.iter().enumerate() {
        let [u, vv] = v.uv;
        let sep = if i == 0 { "" } else { ", " };
        write!(out, "{sep}({u}, {vv})")?;
    }
    writeln!(out, "] (interpolation = \"vertex\")")
}

fn write_material(out: &mut String, inner: &str, idx: usize, m: X500Material) -> fmt::Result {
    let [dr, dg, db] = m.diffuse_rgb;
    let [er, eg, eb] = m.emissive_rgb;
    let deep = format!("{inner}    ");
    let deeper = format!("{inner}        ");
    writeln!(out, "{inner}rel material:binding = <Mat_{idx}>")?;
    writeln!(out, "{inner}def Material \"Mat_{idx}\" {{")?;
    writeln!(
        out,
        "{deep}token outputs:surface.connect = <Surface.outputs:surface>"
    )?;
    writeln!(out, "{deep}def Shader \"Surface\" {{")?;
    writeln!(out, "{deeper}uniform token info:id = \"UsdPreviewSurface\"")?;
    writeln!(
        out,
        "{deeper}color3f inputs:diffuseColor = ({dr}, {dg}, {db})"
    )?;
    writeln!(
        out,
        "{deeper}color3f inputs:emissiveColor = ({er}, {eg}, {eb})"
    )?;
    writeln!(out, "{deeper}float inputs:metallic = {}", m.metallic)?;
    writeln!(out, "{deeper}float inputs:roughness = {}", m.roughness)?;
    writeln!(out, "{deeper}float inputs:opacity = {}", m.opacity)?;
    writeln!(out, "{deeper}token outputs:surface")?;
    writeln!(out, "{deep}}}")?;
    writeln!(out, "{inner}}}")
}

fn write_joints(out: &mut String, inner: &str, joints: &[X500ControlJoint]) -> fmt::Result {
    for (i, j) in joints.iter().enumerate() {
        let [ox, oy, oz] = j.origin_m.map(f64::from);
        let [ax, ay, az] = j.axis.map(f64::from);
        writeln!(
            out,
            "{inner}custom token sim:control{i}:channel = \"{}\"",
            j.channel
        )?;
        writeln!(
            out,
            "{inner}custom double3 sim:control{i}:origin = ({ox}, {oy}, {oz})"
        )?;
        writeln!(
            out,
            "{inner}custom double3 sim:control{i}:axis = ({ax}, {ay}, {az})"
        )?;
        writeln!(
            out,
            "{inner}custom double sim:control{i}:perUnit = {}",
            f64::from(j.per_unit)
        )?;
        writeln!(
            out,
            "{inner}custom double sim:control{i}:rest = {}",
            f64::from(j.rest)
        )?;
        writeln!(
            out,
            "{inner}custom bool sim:control{i}:slides = {}",
            j.slides
        )?;
    }
    Ok(())
}
