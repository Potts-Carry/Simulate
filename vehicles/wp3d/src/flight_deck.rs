//! Three-crew Lockheed WP-3D Orion flight deck (Captain, Co-Pilot, Flight Engineer):
//! structural cockpit shell, glareshield with four engine fire E-handles, punched main
//! instrument panel with live dials and displays, dual 4+4 ganged center pedestal quadrant,
//! overhead systems and engine oil gauges, dual Lockheed W-yokes and rudder
//! pedals, three crew seats with Captain pilot figure, and engraved placards.

mod centre_displays;
mod controls;
mod fire_panel;
mod fittings;
mod glareshield;
mod headliner;
mod levers;
mod loose_gear;
mod overhead;
mod overhead_centre;
mod overhead_gauges;
mod panel;
mod panel_bezels;
mod panel_displays;
mod panel_layout;
mod pedestal;
mod pedestal_details;
mod placards;
mod seat_covers;
mod seat_rear;
mod seats;
mod shell;
#[cfg(test)]
mod tests;
mod treadplate;

use glam::Vec3;

use crate::drawing::{fs_to_y, wl_to_z};
use crate::mesh::{
    MeshBuilder, Wp3dControlJoint, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, glass, glowing,
    mat,
};

/// An engraved flight-deck or mission-cabin placard positioned in aircraft metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wp3dPlacard {
    /// Prim name under `/Wp3d/FlightDeck/Placards/`.
    pub name: &'static str,
    /// Verified placard legend text.
    pub text: &'static str,
    /// Centre of the placard quad `(x_right, y_fwd, z_up)`, metres.
    pub centre_m: [f32; 3],
    /// Half-width vector along reading direction, metres.
    pub right_m: [f32; 3],
    /// Half-height vector pointing up the lettering, metres.
    pub up_m: [f32; 3],
}

impl Wp3dPlacard {
    /// Optional ink sRGB override for stenciled placards printed directly on structure.
    #[must_use]
    pub const fn stencil_ink_srgb(&self) -> Option<[u8; 3]> {
        placards::stencil_ink_srgb(self.name)
    }
}

/// Returns the instrument pack id pinned by the WP-3D flight deck.
#[must_use]
pub const fn wp3d_instrument_pack() -> &'static str {
    "wp3d-orion"
}

/// Returns all flight-deck placards rendered into the display atlas.
#[must_use]
pub fn wp3d_placards() -> Vec<Wp3dPlacard> {
    placards::all_placards()
}

/// Position of the flight-deck overhead instrument flood lamp in aircraft metres.
#[must_use]
pub const fn wp3d_flood_lamp_m() -> [f32; 3] {
    [0.0, fs_to_y(209.5), wl_to_z(192.9)]
}

/// Builds all 3-crew flight-deck interior mesh prims.
pub(crate) fn flight_deck_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(140);
    prims.extend(shell::prims());
    prims.extend(headliner::prims());
    prims.extend(fittings::prims());
    prims.extend(loose_gear::prims());
    prims.extend(glareshield::prims());
    prims.extend(fire_panel::prims());
    prims.extend(glareshield::outboard_subpanels());
    prims.extend(panel::prims());
    prims.extend(pedestal::prims());
    prims.extend(levers::prims());
    prims.extend(overhead::prims());
    prims.extend(controls::prims());
    prims.extend(seats::prims());
    prims.extend(placards::prims());
    prims
}

// --- Shared flight-deck linear PBR material palette ---

/// Matte dark charcoal instrument board (`FS 36118` / classic NOAA finish).
pub(super) const BOARD_CHARCOAL: Wp3dMaterial = mat([0.034, 0.035, 0.036], 0.14, 0.62);
/// Anodized satin black instrument bezel metal.
pub(super) const BEZEL_BLACK: Wp3dMaterial = mat([0.022, 0.023, 0.026], 0.36, 0.38);
/// Matte black dial blank backing (visible only when a display atlas is absent).
pub(super) const DIAL_BLANK: Wp3dMaterial = mat([0.018, 0.019, 0.022], 0.0, 0.90);
/// Recessed anti-reflective instrument crystal cover glass.
pub(super) const COVER_GLASS: Wp3dMaterial = glass([0.82, 0.88, 0.92], 0.05, 0.11);
/// Padded vinyl matte-black glareshield coaming and yoke grips.
pub(super) const COAMING_VINYL: Wp3dMaterial = mat([0.024, 0.024, 0.024], 0.0, 0.93);
/// Pale cloth laid over the glareshield. Both `cockpit_01` and `cockpit_02` show it far
/// lighter than the panel; its reflectance is judged from the sky beside it in `cockpit_02`.
pub(super) const SHIELD_CLOTH: Wp3dMaterial = mat([0.25, 0.25, 0.245], 0.0, 0.92);
/// Medium light gull-grey structural flight-deck castings and window mullions.
pub(super) const DECK_GREY: Wp3dMaterial = mat([0.24, 0.26, 0.27], 0.16, 0.54);
/// Darker slate structural bulkheads, side consoles, and headliner trim.
pub(super) const CONSOLE_SLATE: Wp3dMaterial = mat([0.095, 0.105, 0.115], 0.18, 0.58);
/// Brushed stainless steel shafts, quadrant plates, and fasteners.
pub(super) const BRUSHED_STEEL: Wp3dMaterial = mat([0.58, 0.59, 0.60], 0.88, 0.28);
/// Machined knurled aluminum for AFCS turn knob, trim wheels, and seat tracks.
pub(super) const MACHINED_ALU: Wp3dMaterial = mat([0.66, 0.68, 0.70], 0.86, 0.24);
/// Cadmium-plated steel fittings, screw heads, and toggle switch bats.
pub(super) const CADMIUM: Wp3dMaterial = mat([0.42, 0.41, 0.37], 0.82, 0.34);
/// Worn pale grey rim of the large elevator trim wheels (`cockpit_01`).
pub(super) const TRIM_WHEEL_GREY: Wp3dMaterial = mat([0.36, 0.37, 0.35], 0.0, 0.52);
/// Yoke grips, worn down to pale metal (`cockpit_01`).
pub(super) const GRIP_WORN: Wp3dMaterial = mat([0.30, 0.31, 0.30], 0.35, 0.50);
/// Light grey paint of the control columns (`cockpit_01`).
pub(super) const COLUMN_GREY: Wp3dMaterial = mat([0.44, 0.45, 0.43], 0.0, 0.50);
/// Semi-gloss blue-grey paint of the overhead switch panels. Beside the seats and posts of
/// `cockpit_01` and `cockpit_02` it is dark; in `cockpit_03` it shines with the sky ahead.
pub(super) const OVERHEAD_BLUE_GREY: Wp3dMaterial = mat([0.086, 0.097, 0.101], 0.03, 0.42);
/// Tan card on the overhead panel (`cockpit_03`).
pub(super) const SWITCH_COVER: Wp3dMaterial = mat([0.46, 0.38, 0.24], 0.0, 0.30);
/// Dark coated face of an electronic display.
pub(super) const PLACARD_BLUE_GLASS: Wp3dMaterial = mat([0.010, 0.013, 0.018], 0.0, 0.16);
/// Tan/beige phenolic power lever grips (verified on NOAA `N42RF` `cockpit_01`).
pub(super) const GRIP_TAN: Wp3dMaterial = mat([0.56, 0.46, 0.33], 0.04, 0.38);
/// Hazard yellow for engine fire E-handles and emergency exit frames.
pub(super) const HAZARD_YELLOW: Wp3dMaterial = mat([0.78, 0.58, 0.02], 0.05, 0.38);
/// Crimson red for fire guard covers, switch caps, and warning bezels.
pub(super) const GUARD_RED: Wp3dMaterial = mat([0.55, 0.022, 0.022], 0.08, 0.36);
/// Worn brown handle of the flap lever.
pub(super) const FLAP_BROWN: Wp3dMaterial = mat([0.27, 0.135, 0.050], 0.0, 0.45);
/// Faded red of the guards on the fire panel.
pub(super) const GUARD_DULL: Wp3dMaterial = mat([0.30, 0.075, 0.055], 0.0, 0.55);
/// Red lens with its lamp off.
pub(super) const LENS_UNLIT: Wp3dMaterial = mat([0.060, 0.012, 0.010], 0.0, 0.22);
/// Glowing warm-red fire annunciator / master warning lamp lens.
pub(super) const LAMP_RED: Wp3dMaterial = glowing([0.45, 0.02, 0.015], [0.85, 0.06, 0.03]);
/// Glowing amber engine flag / master caution / fasten-seat-belt annunciator lens.
pub(super) const LAMP_AMBER: Wp3dMaterial = glowing([0.55, 0.28, 0.02], [0.95, 0.45, 0.05]);
/// Glowing warm-white overhead dome / instrument flood lamp lens.
pub(super) const LAMP_WARM: Wp3dMaterial = glowing([0.92, 0.86, 0.72], [0.95, 0.82, 0.55]);
/// Glowing emerald-green radar / 3-green gear / avionics indicator.
pub(super) const LAMP_GREEN: Wp3dMaterial = glowing([0.08, 0.42, 0.14], [0.12, 0.75, 0.22]);
/// White instrument pointer paint and index stripes.
pub(super) const POINTER_WHITE: Wp3dMaterial = mat([0.86, 0.86, 0.82], 0.0, 0.42);
/// Cream sheepskin pilot seat bottom cushion (`cockpit_01`).
pub(super) const SHEEPSKIN_CREAM: Wp3dMaterial = mat([0.50, 0.48, 0.44], 0.0, 0.94);
/// Tan-brown padded Hardman seat headrest (`cockpit_01`).
pub(super) const HEADREST_TAN: Wp3dMaterial = mat([0.350, 0.190, 0.085], 0.0, 0.92);
/// Mahogany-brown hinged crew seat armrests (`cockpit_01`).
pub(super) const ARMREST_BROWN: Wp3dMaterial = mat([0.085, 0.027, 0.021], 0.0, 0.50);
/// Slate-blue woven 5-point seat harness webbing (`cockpit_01`).
pub(super) const HARNESS_SLATE: Wp3dMaterial = mat([0.115, 0.165, 0.175], 0.0, 0.86);
/// Olive-drab seatback survival pouch and acoustic curtain folds.
pub(super) const POUCH_OLIVE: Wp3dMaterial = mat([0.11, 0.14, 0.075], 0.0, 0.88);
/// Worn brown-grey non-skid flight-deck floor (`cockpit_05`).
pub(super) const DECK_WORN: Wp3dMaterial = mat([0.120, 0.094, 0.066], 0.04, 0.70);
/// Dark quilted sidewall pads below the side windows.
pub(super) const SIDEWALL_PAD: Wp3dMaterial = mat([0.085, 0.090, 0.092], 0.0, 0.74);
/// Grey quilted headliner vinyl (`cockpit_03`).
pub(super) const HEADLINER_VINYL: Wp3dMaterial = mat([0.100, 0.100, 0.092], 0.0, 0.58);
/// Dark grey privacy curtain fabric at `FS 295` cockpit doorway.
pub(super) const CURTAIN_GREY: Wp3dMaterial = mat([0.09, 0.095, 0.10], 0.0, 0.92);
/// NOAA Corps royal-navy flight suit fabric (`cockpit_02`).
pub(super) const NOAA_FLIGHT_SUIT: Wp3dMaterial = mat([0.022, 0.062, 0.175], 0.0, 0.82);
/// Natural skin tone for pilot figure head/hands (hidden in pilot-eye camera).
pub(super) const PILOT_SKIN: Wp3dMaterial = mat([0.46, 0.29, 0.21], 0.0, 0.68);
/// Dark hair / aviation cap for pilot figure.
pub(super) const PILOT_CAP: Wp3dMaterial = mat([0.025, 0.030, 0.042], 0.0, 0.80);

/// Creates a rotational [`Wp3dControlJoint`] about `axis` through `origin` in aircraft frame.
pub(super) const fn turn(
    channel: &'static str,
    origin: Vec3,
    axis: Vec3,
    per_unit: f32,
    rest: f32,
) -> Wp3dControlJoint {
    Wp3dControlJoint {
        channel,
        origin_m: [origin.x, origin.y, origin.z],
        axis: [axis.x, axis.y, axis.z],
        per_unit,
        rest,
        slides: false,
    }
}

/// Builds an articulated [`Wp3dPartRole::CockpitControl`] prim on `joints` (outermost first).
pub(super) fn control(
    path: &str,
    material: Wp3dMaterial,
    mesh: MeshBuilder,
    joints: &[Wp3dControlJoint],
) -> Wp3dMeshPrim {
    let mut prim = fixed(path, Wp3dPartRole::CockpitControl, material, mesh);
    prim.control_joints = joints.to_vec();
    prim
}

/// Builds a fixed satin black bezel prim under `/Wp3d/FlightDeck/`.
pub(super) fn control_bezel(name: &str, mesh: MeshBuilder) -> Wp3dMeshPrim {
    interior(name, BEZEL_BLACK, mesh)
}

/// Builds a fixed [`Wp3dPartRole::CabinInterior`] prim under `/Wp3d/FlightDeck/`.
pub(super) fn interior(name: &str, material: Wp3dMaterial, mesh: MeshBuilder) -> Wp3dMeshPrim {
    fixed(
        &format!("/Wp3d/FlightDeck/{name}"),
        Wp3dPartRole::CabinInterior,
        material,
        mesh,
    )
}
