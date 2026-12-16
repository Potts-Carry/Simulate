//! Canopy glazing lofted over the gondola's canopy sections, the flush frame straps
//! over the drawn bows, and the flat armoured glass behind the windscreen.

use std::f32::consts::PI;

use glam::{DMat4, DVec3, Vec3};

use crate::cockpit_reservation::{
    AUX_SIGHT_LINE_ABOVE_FRL_IN, AUX_SIGHT_PORT_IN, BEAD_SIGHT_FS_IN, RING_SIGHT_FS_IN,
};
use crate::drawing::{
    FRL_Z_M, HATCH_AFT_FRAME_FS_IN, INCH_M, MIRROR_FAIRING_APEX_ABOVE_FRL_IN, MIRROR_FAIRING_FS_IN,
    MIRROR_FAIRING_WIDTH_IN, WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN, frl_to_z, fs_to_y,
};
use crate::gondola::{
    GONDOLA_SECTIONS, REAR_RIM_END_FS_IN, canopy_point, canopy_sill_z, section_y,
};
use crate::mesh::{Inside, MeshBuilder, P38ControlJoint, P38MeshPrim, P38PartRole, fixed, part};
use crate::stations::{ARMOR_GLASS, CANOPY_FRAME, CANOPY_GLASS, GUNMETAL};

/// Model `y` of the middle of the top hatch.
pub(crate) fn hatch_mid_y() -> f32 {
    fs_to_y(0.5 * (WINDSCREEN_TOP_FRAME_FS_IN + HATCH_AFT_FRAME_FS_IN))
}

/// Inner windscreen, rear face. The perforated shelf's two rear
/// corners register in all three Lockheed plates. Its upper rail is
/// immediately under the padded beam in the two wing views. The taper
/// and concealed edges are estimates. These are visual surfaces.
pub(crate) fn inner_pane() -> [Vec3; 4] {
    let lower = Vec3::new(-0.002, 0.467, 0.658);
    let upper = Vec3::new(-0.002, 0.261, 0.856);
    [
        lower - Vec3::X * 0.155,
        lower + Vec3::X * 0.155,
        upper + Vec3::X * 0.116,
        upper - Vec3::X * 0.116,
    ]
}

pub(crate) fn canopy_prims() -> Vec<P38MeshPrim> {
    let mut prims = Vec::new();
    const STEPS: usize = FULL_BOW_STEPS;
    prims.extend(glazing_prims());

    // Internal flat bulletproof windshield pane behind the windscreen
    let mut armor_pane = MeshBuilder::new();
    let glass = inner_pane();
    let normal = (glass[1] - glass[0]).cross(glass[3] - glass[0]).normalize();
    armor_pane.polygon(&glass, normal);
    let mut centre = fixed(
        "/P38g/Canopy/BulletproofWindshield",
        P38PartRole::CabinInterior,
        ARMOR_GLASS,
        armor_pane,
    );
    centre.double_sided = true;
    prims.push(centre);

    // Flush canopy framing straps over the bows
    let mut frames = MeshBuilder::new();
    for bow_fs in [WINDSCREEN_TOP_FRAME_FS_IN, HATCH_AFT_FRAME_FS_IN] {
        let mut strip = Vec::with_capacity(2);
        for dy in [-0.015_f32, 0.015] {
            strip.push(
                (0..=STEPS)
                    .map(|i| {
                        let y = fs_to_y(bow_fs) + dy;
                        let p = canopy_point(y, -0.5 * PI + PI * i as f32 / STEPS as f32);
                        let out = (p - Vec3::new(0.0, y, canopy_sill_z(y))).normalize_or(Vec3::Z);
                        p + out * 0.0025
                    })
                    .collect(),
            );
        }
        frames.loft_open(
            &strip,
            Inside::Point(Vec3::new(0.0, fs_to_y(bow_fs), FRL_Z_M + 0.6)),
        );
    }
    prims.push(fixed(
        "/P38g/Canopy/Frames",
        P38PartRole::CabinExterior,
        CANOPY_FRAME,
        frames,
    ));
    prims.push(mirror_fairing());
    prims.extend(auxiliary_sight());
    prims
}

/// The auxiliary ring-and-bead sight of T.O. 01-75FG-2 (Lightning I; taken for the G,
/// whose 339th FS photographs show the bead post at the left of the windscreen base):
/// the bead on a post on the nose deck and the ring on the windscreen's top frame, on
/// a line three inches to port.
fn auxiliary_sight() -> [P38MeshPrim; 2] {
    let x = -AUX_SIGHT_PORT_IN * INCH_M;
    let line_z = frl_to_z(AUX_SIGHT_LINE_ABOVE_FRL_IN);
    let bead_y = fs_to_y(BEAD_SIGHT_FS_IN);
    let mut bead = MeshBuilder::new();
    // The post starts just under the deck skin so no gap shows at its foot.
    let foot = Vec3::new(x, bead_y, canopy_sill_z(bead_y) - 0.04);
    let tip = Vec3::new(x, bead_y, line_z);
    bead.tube(foot, tip, 0.004, 0.003, 8);
    bead.ellipsoid(tip, Vec3::splat(0.006), 8, 4);
    let mut ring = MeshBuilder::new();
    let ring_y = fs_to_y(RING_SIGHT_FS_IN) + 0.02;
    let rim: Vec<Vec3> = (0..=16)
        .map(|i| {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 16.0).sin_cos();
            Vec3::new(x + 0.028 * c, ring_y, line_z + 0.028 * s)
        })
        .collect();
    for pair in rim.windows(2) {
        if let [a, b] = pair {
            ring.tube(*a, *b, 0.003, 0.003, 6);
        }
    }
    [
        fixed(
            "/P38g/Gondola/BeadSight",
            P38PartRole::CabinExterior,
            GUNMETAL,
            bead,
        ),
        fixed(
            "/P38g/Canopy/RingSight",
            P38PartRole::CabinInterior,
            GUNMETAL,
            ring,
        ),
    ]
}

/// The rear-view mirror's fairing on the hatch, as the general arrangement draws it: a
/// wedge rising aft from the canopy top to a square back, where the mirror faces the pilot.
fn mirror_fairing() -> P38MeshPrim {
    let hinge = hatch_hinge();
    let (fwd, aft) = (
        fs_to_y(MIRROR_FAIRING_FS_IN.0),
        fs_to_y(MIRROR_FAIRING_FS_IN.1),
    );
    let half = 0.5 * MIRROR_FAIRING_WIDTH_IN * INCH_M;
    let apex = frl_to_z(MIRROR_FAIRING_APEX_ABOVE_FRL_IN);
    // Sunk a little into the glazing so no gap shows under the wedge.
    let on_canopy = |y: f32, x: f32| canopy_point(y, 0.0) + Vec3::new(x, 0.0, -0.01);
    let section = |y: f32, top: f32, half: f32| {
        vec![
            on_canopy(y, -half),
            Vec3::new(-0.7 * half, y, top),
            Vec3::new(0.7 * half, y, top),
            on_canopy(y, half),
        ]
        .into_iter()
        .map(|point| point - hinge)
        .collect()
    };
    let nose = canopy_point(fwd, 0.0).z + 0.004;
    let mut mesh = MeshBuilder::new();
    mesh.loft(
        &[section(fwd, nose, 0.4 * half), section(aft, apex, half)],
        true,
        Inside::Axis,
    );
    let mut fairing = part(
        "/P38g/Canopy/MirrorFairing",
        P38PartRole::CabinExterior,
        GUNMETAL,
        DMat4::from_translation(hinge.as_dvec3()),
        mesh,
    );
    fairing.custom_hinge_axis = Some(DVec3::X);
    fairing.control_joints = pane_joint("Hatch").into_iter().collect();
    fairing
}

/// Arc angle of the hatch's side rails, where the top hatch meets the wind-down side
/// windows. Uses the outermost buttock of the station 130 roof profile.
pub(crate) use crate::gondola::HATCH_RAIL_A;

// Stations refer to frame centrelines. The front lip must lift past
// the catches, and the sliding lights run between the fixed posts.
// Rebate depths and pin height are estimated, in metres.
pub(crate) const HATCH_REBATES: (f32, f32) = (0.050, 0.030);
pub(crate) const POST_REBATE: f32 = 0.023;
pub(crate) const SASH_EDGE: f32 = HATCH_RAIL_A + 0.020;

pub(crate) fn hatch_hinge() -> Vec3 {
    canopy_point(fs_to_y(HATCH_AFT_FRAME_FS_IN), 0.) + Vec3::Z * 0.012
}

pub(crate) fn span(from: f32, to: f32) -> impl Iterator<Item = f32> {
    std::iter::once(from)
        .chain(
            GONDOLA_SECTIONS
                .iter()
                .map(section_y)
                .filter(move |y| *y < from - 0.0001 && *y > to + 0.0001),
        )
        .chain(std::iter::once(to))
}

// Each 3-inch grid interval occupies ten spans on each half of the roof.
pub(crate) const HATCH_STEPS: usize = 80;
const SIDE_STEPS: usize = HATCH_STEPS / 4;
pub(crate) const FULL_BOW_STEPS: usize = HATCH_STEPS + 2 * SIDE_STEPS;

/// The raised roof in the Goxhill side view of 41-7631 stands approximately
/// upright. The F is a proxy for the G here. The exact stop angle is uncertain.
const HATCH_OPEN_RAD: f32 = std::f32::consts::FRAC_PI_2;

/// One pane of the glazing: the stations and arc angles it spans, the arc steps it is
/// lofted with, and the point its prim is authored about.
struct Pane {
    name: &'static str,
    stations: (f32, f32),
    arc: (f32, f32),
    steps: usize,
    origin: Vec3,
}

/// The glazing in the panes that open or stay: the fixed windscreen and rear glazing,
/// the top hatch between its drawn frames (authored about its aft frame's crown, on
/// which it swings up, with the hinge axis across the ship), and a wind-down window
/// either side under the hatch's rails.
fn glazing_prims() -> Vec<P38MeshPrim> {
    use std::f32::consts::FRAC_PI_2;
    let (base, bow) = (WINDSCREEN_BASE_FS_IN, WINDSCREEN_TOP_FRAME_FS_IN);
    let (aft, tail) = (HATCH_AFT_FRAME_FS_IN, REAR_RIM_END_FS_IN);
    let hinge = hatch_hinge();
    let between = |fwd, rear| (fs_to_y(bow) - fwd, fs_to_y(aft) + rear);
    let windows = between(POST_REBATE, POST_REBATE);
    let pane = |name, stations, arc, steps, origin| Pane {
        name,
        stations,
        arc,
        steps,
        origin,
    };
    let panes = [
        pane(
            "Windscreen",
            (fs_to_y(base), fs_to_y(bow)),
            (-FRAC_PI_2, FRAC_PI_2),
            FULL_BOW_STEPS,
            Vec3::ZERO,
        ),
        pane(
            "Hatch",
            between(HATCH_REBATES.0, HATCH_REBATES.1),
            (-HATCH_RAIL_A, HATCH_RAIL_A),
            HATCH_STEPS,
            hinge,
        ),
        pane(
            "SideWindowLeft",
            windows,
            (-FRAC_PI_2, -SASH_EDGE),
            SIDE_STEPS,
            Vec3::ZERO,
        ),
        pane(
            "SideWindowRight",
            windows,
            (SASH_EDGE, FRAC_PI_2),
            SIDE_STEPS,
            Vec3::ZERO,
        ),
        pane(
            "Rear",
            (fs_to_y(aft), fs_to_y(tail)),
            (-FRAC_PI_2, FRAC_PI_2),
            FULL_BOW_STEPS,
            Vec3::ZERO,
        ),
    ];
    let inside = Vec3::new(0.0, hatch_mid_y(), FRL_Z_M + 0.6);
    panes
        .into_iter()
        .map(|pane| {
            let mut prim = pane.prim(inside);
            prim.control_joints = pane_joint(pane.name).into_iter().collect();
            prim
        })
        .collect()
}

/// The joint the pane named `name` opens on, if it opens: the hatch turning
/// about its hinge (the origin its prim is authored about), a side window
/// travelling on a curved guide into the pocket below the sill.
pub(crate) fn pane_joint(name: &str) -> Option<P38ControlJoint> {
    // A common virtual centre makes the whole pane rigid. Fitted to
    // keep its moving edges between the liner and the outside skin
    // along the taper. The regulator geometry is not dimensioned.
    const GUIDE_CENTRE_M: (f32, f32) = (0.831, 0.114);
    const TRAVEL_RAD: f32 = 0.339;
    let window = |side: f32| {
        (
            Vec3::new(-side * GUIDE_CENTRE_M.0, 0., GUIDE_CENTRE_M.1),
            side * Vec3::Y,
            TRAVEL_RAD,
        )
    };
    let (channel, (origin, axis, per_unit)) = match name {
        "Hatch" => ("canopy_hatch", (Vec3::ZERO, Vec3::X, HATCH_OPEN_RAD)),
        "SideWindowLeft" => ("window_left", window(-1.)),
        "SideWindowRight" => ("window_right", window(1.)),
        _ => return None,
    };
    Some(P38ControlJoint {
        channel,
        origin_m: origin.to_array(),
        axis: axis.to_array(),
        per_unit,
        rest: 0.0,
        slides: false,
    })
}

impl Pane {
    fn rings(&self) -> Vec<f32> {
        let (from, to) = self.stations;
        let mut rings = vec![from];
        let mut start = from;
        for end in span(from, to).skip(1) {
            // The rapidly shortening side panes meet the inclined
            // retainer. Sample the transition between fuselage frames.
            let count = if self.name == "Windscreen" {
                ((start - end) / 0.017).ceil().max(1.) as usize
            } else {
                1
            };
            for i in 1..count {
                rings.push(start + (end - start) * i as f32 / count as f32);
            }
            rings.push(end);
            start = end;
        }
        if self.name == "Windscreen" {
            rings.push(fs_to_y(crate::gondola::POST_FOOT));
            rings.sort_by(|a, b| b.total_cmp(a));
        }
        rings
    }

    /// The pane's prim, lofted over the canopy sections it spans; `inside` is a point
    /// in the cockpit.
    fn prim(&self, inside: Vec3) -> P38MeshPrim {
        let (a_from, a_to) = self.arc;
        let rows: Vec<Vec<Vec3>> = self
            .rings()
            .into_iter()
            .map(|y| {
                (0..=self.steps)
                    .map(|i| {
                        let a = a_from + (a_to - a_from) * i as f32 / self.steps as f32;
                        let p = canopy_point(y, a);
                        // The foot enters the slot inside the outer skin.
                        let rebate = if self.name.starts_with("SideWindow") {
                            let t =
                                (a.abs() - SASH_EDGE) / (std::f32::consts::FRAC_PI_2 - SASH_EDGE);
                            0.006 * t * t * a.signum()
                        } else {
                            0.
                        };
                        p - Vec3::X * rebate - self.origin
                    })
                    .collect()
            })
            .collect();
        let mut glass = MeshBuilder::new();
        glass.loft_open(&rows, Inside::Point(inside - self.origin));
        // The pilot looks out through the back faces.
        let mut pane = part(
            &format!("/P38g/Canopy/Glazing/{}", self.name),
            P38PartRole::CabinGlass,
            CANOPY_GLASS,
            DMat4::from_translation(self.origin.as_dvec3()),
            glass,
        );
        pane.double_sided = true;
        if self.origin != Vec3::ZERO {
            pane.custom_hinge_axis = Some(DVec3::X);
        }
        pane
    }
}
