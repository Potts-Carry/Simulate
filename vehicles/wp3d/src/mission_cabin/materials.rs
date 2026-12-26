//! Shared PBR materials, inner-hull geometry queries, and monitor/rack helpers
//! for the WP-3D scientific mission cabin (`FS 295..1117`).

use glam::Vec3;

use crate::drawing::{INCH_M, bl_to_x, fs_to_y, station_to_m, wl_to_z};
use crate::mesh::{
    MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, centroid_glass_prim, fixed, glass,
    glowing, mat,
};
use crate::stations::interpolate_fuselage;

// --- Mission-cabin specific linear PBR materials (albedos estimated from `cabin_03..08`) ---

/// Off-white vinyl of the hung ceiling and shoulder blankets.
pub(crate) const BLANKET_VINYL: Wp3dMaterial = mat([0.62, 0.565, 0.455], 0.0, 0.76);
/// Painted perforated hard panels round the windows.
pub(crate) const WALL_PANEL: Wp3dMaterial = mat([0.585, 0.54, 0.445], 0.0, 0.74);
/// Tan vinyl dado hung below the sidewall ledge.
pub(crate) const DADO_TAN: Wp3dMaterial = mat([0.33, 0.28, 0.21], 0.0, 0.66);
/// Cream enamel of the racks, lockers, ledge, and air channel.
pub(crate) const CABINET_CREAM: Wp3dMaterial = mat([0.57, 0.52, 0.40], 0.02, 0.42);
/// Worn brown non-skid deck.
pub(crate) const DECK_BROWN: Wp3dMaterial = mat([0.128, 0.107, 0.082], 0.02, 0.72);
/// Deck plates walked pale along the aisle (`cabin_07`).
pub(crate) const DECK_WORN: Wp3dMaterial = mat([0.150, 0.128, 0.100], 0.02, 0.66);
/// Deck plates dark with ground-in dirt.
pub(crate) const DECK_DIRTY: Wp3dMaterial = mat([0.110, 0.092, 0.071], 0.02, 0.78);
/// Butt joints between the painted wall panels.
pub(crate) const PANEL_SEAM: Wp3dMaterial = mat([0.215, 0.190, 0.145], 0.0, 0.85);
/// Shadowed joints, slots, and panel gaps.
pub(crate) const JOINT_SHADOW: Wp3dMaterial = mat([0.030, 0.025, 0.020], 0.0, 0.90);
/// Dull extruded aluminium of seat tracks, screws, and rails.
pub(crate) const TRACK_ALUMINUM: Wp3dMaterial = mat([0.50, 0.50, 0.49], 0.78, 0.40);
/// Gold-tan louvred air diffusers beside the ceiling channel.
pub(crate) const DIFFUSER_TAN: Wp3dMaterial = mat([0.40, 0.27, 0.115], 0.18, 0.46);
/// Dark grey overhead grab pipe.
pub(crate) const PIPE_GREY: Wp3dMaterial = mat([0.085, 0.085, 0.085], 0.35, 0.46);
/// Matte dark anodized aluminum for CRT/LCD monitor bezels and rack front panels.
pub(crate) const BEZEL_CHARCOAL: Wp3dMaterial = mat([0.025, 0.028, 0.032], 0.18, 0.56);
/// Light grey anodised instrument faceplates.
pub(crate) const FACEPLATE_GREY: Wp3dMaterial = mat([0.40, 0.40, 0.37], 0.25, 0.46);
/// Brushed stainless steel for the galley counter, handles, and latches.
pub(crate) const STAINLESS_STEEL: Wp3dMaterial = mat([0.60, 0.61, 0.62], 0.90, 0.26);
/// Canvas of the rolled window shades.
pub(crate) const SHADE_CANVAS: Wp3dMaterial = mat([0.50, 0.45, 0.35], 0.0, 0.86);
/// Diffuser of the recessed cabin lights. In `cabin_03`, `cabin_07`, and `cabin_08` daylight
/// from the windows outshines them; their strength is judged by eye.
pub(crate) const CABIN_FLUORESCENT: Wp3dMaterial = glowing([0.80, 0.74, 0.60], [0.50, 0.44, 0.32]);
/// Dim red lettering of the `FASTEN SEAT BELT` signs.
pub(crate) const SIGN_RED: Wp3dMaterial = glowing([0.30, 0.030, 0.015], [0.34, 0.030, 0.012]);
/// Grey plastic of office printers and laptops lashed to the rack tops.
pub(crate) const OFFICE_GREY: Wp3dMaterial = mat([0.36, 0.37, 0.38], 0.0, 0.50);
/// Backlit CRT/LCD `DisplaySurface` base material (subtle phosphor lift preserving artwork contrast).
pub(crate) const SCREEN_DISPLAY_MAT: Wp3dMaterial = Wp3dMaterial {
    diffuse_rgb: [0.06, 0.09, 0.08],
    emissive_rgb: [0.05, 0.09, 0.07],
    metallic: 0.0,
    roughness: 0.22,
    opacity: 1.0,
};
/// Interior monitor cover glass (`CoverGlass` in prim path so rain never renders indoors).
pub(crate) const MONITOR_COVER_GLASS: Wp3dMaterial = glass([0.80, 0.86, 0.90], 0.05, 0.11);
/// Glowing green oscilloscope phosphor CRT trace / active rack status LED.
pub(crate) const LED_GREEN_GLOW: Wp3dMaterial = glowing([0.06, 0.45, 0.14], [0.18, 1.25, 0.34]);
/// Olive translucent-looking fibreglass launch tube.
pub(crate) const TUBE_OLIVE: Wp3dMaterial = mat([0.23, 0.175, 0.040], 0.0, 0.30);
/// Off-white enamel of the launch chute castings and tubes.
pub(crate) const CHUTE_CREAM: Wp3dMaterial = mat([0.55, 0.52, 0.42], 0.05, 0.40);
/// Brown cardboard dropsonde sleeve.
pub(crate) const DROPSONDE_KRAFT: Wp3dMaterial = mat([0.26, 0.125, 0.055], 0.0, 0.72);
/// White paper labels, checklists, and tube caps.
pub(crate) const PAPER_WHITE: Wp3dMaterial = mat([0.58, 0.56, 0.50], 0.0, 0.84);
/// Off-white plastic dropsonde end cap.
pub(crate) const SONDE_CAP: Wp3dMaterial = mat([0.42, 0.40, 0.34], 0.0, 0.55);
/// Safety-red valve handwheels and exit handles.
pub(crate) const VALVE_SAFETY_RED: Wp3dMaterial = mat([0.50, 0.028, 0.022], 0.05, 0.40);
/// Clipboard backing.
pub(crate) const CLIPBOARD_BROWN: Wp3dMaterial = mat([0.12, 0.062, 0.030], 0.0, 0.70);
/// Yellow bungee cord and life-raft valise.
pub(crate) const SAFETY_YELLOW: Wp3dMaterial = mat([0.60, 0.33, 0.025], 0.0, 0.56);
/// Pale laminate work surfaces.
pub(crate) const DESK_LAMINATE: Wp3dMaterial = mat([0.42, 0.39, 0.32], 0.02, 0.50);

/// Returns inner-wall `(rx_in, rz_up_in, rz_dn_in, center_wl_in)` at `fs_in`
/// for a radial wall thickness `inset_in` inboard of the outer fuselage mould line.
pub(crate) fn wall_section(fs_in: f32, inset_in: f32) -> (f32, f32, f32, f32) {
    let st = interpolate_fuselage(fs_in);
    let rx = (st.half_width_in - inset_in).max(16.0);
    let rz_up = ((st.upper_wl_in - st.center_wl_in) - inset_in).max(16.0);
    let rz_dn = ((st.center_wl_in - st.lower_wl_in) - inset_in).max(16.0);
    (rx, rz_up, rz_dn, st.center_wl_in)
}

/// Returns the inner cabin half-width (`BL`, inches) at `(fs_in, wl_in)` for radial `inset_in`.
pub(crate) fn wall_half_width_in(fs_in: f32, wl_in: f32, inset_in: f32) -> f32 {
    let (rx, rz_up, rz_dn, cwl) = wall_section(fs_in, inset_in);
    let dz = wl_in - cwl;
    let rz = if dz >= 0.0 { rz_up } else { rz_dn };
    let frac = (dz / rz).clamp(-0.996, 0.996);
    rx * (1.0 - frac * frac).max(0.0).sqrt()
}

/// Evaluates a 3D point on the fuselage wall at `(fs_in, wl_in)` on `side` (`-1` port, `+1` stbd),
/// radially inset by `inset_in` inches from the outer mould line (`3.0` for `R65"` cabin liner).
pub(crate) fn wall_point(fs_in: f32, wl_in: f32, side: f32, inset_in: f32) -> Vec3 {
    let bl = side.signum() * wall_half_width_in(fs_in, wl_in, inset_in);
    station_to_m(fs_in, bl, wl_in)
}

/// Evaluates the inward-pointing unit normal on the curved cabin wall at `(fs_in, wl_in, side)`.
pub(crate) fn inner_wall_normal(fs_in: f32, wl_in: f32, side: f32) -> Vec3 {
    let (rx, rz_up, rz_dn, cwl) = wall_section(fs_in, 3.0);
    let dz = wl_in - cwl;
    let rz = if dz >= 0.0 { rz_up } else { rz_dn };
    let bl = side.signum() * wall_half_width_in(fs_in, wl_in, 3.0);
    Vec3::new(-bl / (rx * rx), 0.0, -dz / (rz * rz)).normalize_or(Vec3::new(-side, 0.0, 0.0))
}

/// Adds an axis-aligned cuboid in factory `(FS, BL, WL)` inches to `mesh`.
pub(crate) fn station_cuboid(
    mesh: &mut MeshBuilder,
    fs_in: [f32; 2],
    bl_in: [f32; 2],
    wl_in: [f32; 2],
) {
    let min = Vec3::new(
        bl_to_x(bl_in[0].min(bl_in[1])),
        fs_to_y(fs_in[0].max(fs_in[1])),
        wl_to_z(wl_in[0].min(wl_in[1])),
    );
    let max = Vec3::new(
        bl_to_x(bl_in[0].max(bl_in[1])),
        fs_to_y(fs_in[0].min(fs_in[1])),
        wl_to_z(wl_in[0].max(wl_in[1])),
    );
    mesh.cuboid(min, max);
}

/// Configuration for one scientific CRT/LCD monitor unit bound to a fixed `artwork.json` key.
pub(crate) struct MonitorSpec<'a> {
    /// Prim path prefix (e.g. `"/Wp3d/MissionCabin/FlightDirector/Primary"`).
    pub(crate) prefix: &'a str,
    /// Fixed artwork key in `instruments/wp3d-orion/artwork.json`.
    pub(crate) artwork_key: &'a str,
    /// Screen front-centre in aircraft metres.
    pub(crate) centre: Vec3,
    /// Unit outward-facing direction (toward the operator).
    pub(crate) facing: Vec3,
    /// Approximate up vector (re-orthogonalised against `facing`).
    pub(crate) up_hint: Vec3,
    /// Active screen width, metres.
    pub(crate) width_m: f32,
    /// Active screen height, metres.
    pub(crate) height_m: f32,
    /// Monitor body housing depth behind screen, metres.
    pub(crate) depth_m: f32,
}

/// Appends a complete CRT/LCD monitor (beveled bezel housing, `DisplaySurface` screen bound
/// to `artwork_key`, translucent `CoverGlass` prim, rotary control knobs, and power LED).
pub(crate) fn build_monitor(
    spec: &MonitorSpec<'_>,
    bezel_mesh: &mut MeshBuilder,
    metal_mesh: &mut MeshBuilder,
    led_green: &mut MeshBuilder,
    prims: &mut Vec<Wp3dMeshPrim>,
) {
    let f = spec.facing.normalize_or(Vec3::NEG_Y);
    let r = spec.up_hint.cross(f).normalize_or(Vec3::X);
    let u = f.cross(r).normalize_or(Vec3::Z);
    let hw = 0.5 * spec.width_m;
    let hh = 0.5 * spec.height_m;
    let frame = 0.024;
    let body_center = spec.centre - f * (0.5 * spec.depth_m + 0.008);
    bezel_mesh.casting(
        body_center,
        r * (hw + frame),
        u * (hh + frame),
        f * (0.5 * spec.depth_m),
        0.008,
    );
    let lip_d = 0.006;
    let lip_c = spec.centre - f * lip_d;
    bezel_mesh.slab(
        lip_c + u * (hh + 0.5 * frame),
        r * (hw + frame),
        u * (0.5 * frame),
        f * lip_d,
    );
    bezel_mesh.slab(
        lip_c - u * (hh + 0.5 * frame),
        r * (hw + frame),
        u * (0.5 * frame),
        f * lip_d,
    );
    bezel_mesh.slab(
        lip_c - r * (hw + 0.5 * frame),
        r * (0.5 * frame),
        u * hh,
        f * lip_d,
    );
    bezel_mesh.slab(
        lip_c + r * (hw + 0.5 * frame),
        r * (0.5 * frame),
        u * hh,
        f * lip_d,
    );
    for i in 0..3 {
        let kx = -hw * 0.55 + (i as f32) * (hw * 0.32);
        let k_base = spec.centre + r * kx - u * (hh + 0.5 * frame);
        metal_mesh.fluted(k_base, f, 0.0065, 0.009, 10);
    }
    let led_pos = spec.centre + r * (hw * 0.72) - u * (hh + 0.5 * frame) + f * 0.001;
    led_green.tube(led_pos, led_pos + f * 0.004, 0.0032, 0.0028, 10);

    let mut face = MeshBuilder::new();
    // Artwork is baked square. A radar scope keeps its circles round between dark margins.
    let half_width = if spec.artwork_key == "weather_radar_ppi" {
        hw.min(hh)
    } else {
        hw
    };
    face.label_quad(spec.centre - f * 0.006, r * half_width, u * hh);
    prims.push(fixed(
        &format!("{}/{}/print", spec.prefix, spec.artwork_key),
        Wp3dPartRole::DisplaySurface,
        SCREEN_DISPLAY_MAT,
        face,
    ));

    let mut glass_mesh = MeshBuilder::new();
    glass_mesh.label_quad(spec.centre - f * 0.002, r * (hw + 0.001), u * (hh + 0.001));
    prims.push(centroid_glass_prim(
        &format!("{}/CoverGlass", spec.prefix),
        MONITOR_COVER_GLASS,
        glass_mesh,
    ));
}

/// Converts inches to metres.
pub(crate) const fn inches(val: f32) -> f32 {
    val * INCH_M
}
