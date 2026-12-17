//! Placards whose wording a P-38G photograph shows, each a surface the
//! renderer letters with the panel's own typeface: `GUN HEAT` and `COCKPIT
//! HEAT` by their knobs on the windscreen's aft frame, `SURFACE CONTROL LOCK`
//! along the stowed lock on the right sill, and `MAIN SWITCH BOX` on that box
//! (<https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg>,
//! <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>).
//! Switch legends use the handbook callouts for text that is too small
//! to transcribe. Only fittings with visible hardware carry legends.

use glam::Vec3;

use crate::cockpit_controls::column::{cross_arm::notice, pitch_joint};
use crate::cockpit_controls::floor::fuel;
use crate::cockpit_controls::left_console::legends;
use crate::cockpit_interior::sidewalls::{banks, dimmer, lighting, port_liner};
use crate::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
use crate::gondola::gondola_half_width_at;
use crate::instrument_panel::{compass, surround};
use crate::mesh::{MeshBuilder, P38Material, P38MeshPrim, P38PartRole, PrintBend, fixed, mat};

/// Dark backing for lettering on separate data plates.
const PLACARD_BLACK: P38Material = mat([0.03, 0.03, 0.03], 0.3, 0.5);
/// Depth of the frame and skin a plate stands inboard of the mould line.
const FRAME_DEPTH_M: f32 = 0.03;
/// The heat knobs' height on the windscreen's aft frame, which runs on down
/// the cockpit wall below the sill: read off Lockheed's frontal photograph
/// Z-4986 at the frame's station, good to about 0.03 m.
const HEAT_KNOB_Z_M: f32 = 0.50;

/// A placard: its wording and where its plate is, aircraft frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P38Placard {
    /// Name of its prim under `/P38g/CockpitInterior/Placards/`.
    pub name: &'static str,
    /// Photograph or handbook wording.
    pub text: &'static str,
    /// Centre of the plate, m.
    pub centre_m: [f32; 3],
    /// Half the plate's width along the text's direction, m.
    pub right_m: [f32; 3],
    /// Half the plate's height, up the letters, m.
    pub up_m: [f32; 3],
}

impl P38Placard {
    fn paint(&self) -> Option<(P38Material, [u8; 3])> {
        let carbon = [19, 18, 16];
        let ivory = [222, 220, 210];
        Some(match self.name {
            "Lights" => (lighting::ENAMEL, carbon),
            "PortLights" => (dimmer::FINISH, carbon),
            "PortWalkLimit" => (port_liner::GREEN, carbon),
            "PortColdAir" => (port_liner::GREEN, ivory),
            "PanelSuction" | "PanelNormal" | "PanelPumpL" | "PanelPumpR" => {
                (surround::RING_FINISH, ivory)
            }
            "LeftTankFront" | "RightTankFront" | "LeftTankRear" | "RightTankRear"
            | "LeftTankSelector" | "RightTankSelector" | "LeftMain" | "RightMain"
            | "LeftReserve" | "RightReserve" | "LeftTankOff" | "RightTankOff" => {
                (fuel::BLACK, ivory)
            }
            "PanelCompassType" => (compass::PLATE_FINISH, ivory),
            "PanelCompassNS" | "PanelCompassEW" => (compass::RIM_FINISH, ivory),
            "FrontFuel" | "RearFuel" => (surround::PLATE_FINISH, ivory),
            _ => return None,
        })
    }

    /// Ink on the supporting material. Separate black data plates
    /// use the instrument pack's standard lettering instead.
    #[must_use]
    pub fn stencil_ink_srgb(&self) -> Option<[u8; 3]> {
        self.paint().map(|(_, ink)| ink)
    }
}

/// A plate on a wall facing inboard, read by someone looking at that wall.
fn on_wall(name: &'static str, text: &'static str, centre: Vec3, half: [f32; 2]) -> P38Placard {
    // Facing the left wall a reader looks outboard (-x) with forward on the
    // right; facing the right wall, aft is on the right.
    let along = if centre.x < 0.0 { Vec3::Y } else { Vec3::NEG_Y };
    P38Placard {
        name,
        text,
        centre_m: centre.to_array(),
        right_m: (along * half[0]).to_array(),
        up_m: (Vec3::Z * half[1]).to_array(),
    }
}

/// `MAIN SWITCH BOX`, lettered across the face of the box under the board,
/// printed between the toggle bank and the folded lip.
fn main_switch_box() -> P38Placard {
    let (centre, up) = crate::cockpit_fittings::legend_frame();
    P38Placard {
        name: "MainSwitchBox",
        text: "MAIN SWITCH BOX",
        centre_m: centre.to_array(),
        right_m: [0.050, 0.0, 0.0],
        up_m: (up * 0.00755).to_array(),
    }
}

/// The P-38G's sourced placards.
#[must_use]
pub fn p38g_placards() -> Vec<P38Placard> {
    // On the aft face of the windscreen's aft frame, just under each knob.
    let frame_y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN) - FRAME_DEPTH_M;
    let z = HEAT_KNOB_Z_M - 0.03;
    let heat = |side: f32| {
        Vec3::new(
            side * (gondola_half_width_at(frame_y, z) - FRAME_DEPTH_M),
            frame_y,
            z,
        )
    };
    let mut plates = vec![
        on_wall("GunHeat", "GUN HEAT", heat(-1.0), [0.035, 0.009]),
        P38Placard {
            name: "CockpitHeat",
            text: "COCKPIT",
            centre_m: (crate::canopy_frames::HEAT - Vec3::Y * 0.0004 + Vec3::Z * 0.0037).to_array(),
            right_m: [0.0134, -0.00134, 0.],
            up_m: [0., 0., 0.0036],
        },
        P38Placard {
            name: "CockpitHeatLower",
            text: "HEAT",
            centre_m: (crate::canopy_frames::HEAT - Vec3::Y * 0.0004 - Vec3::Z * 0.0037).to_array(),
            right_m: [0.0094, -0.00094, 0.],
            up_m: [0., 0., 0.0036],
        },
        main_switch_box(),
        notice::column_notice(),
        // Z-4972, above the vertical bank of four toggles.
        lighting::legend(),
        dimmer::legend(),
        P38Placard {
            name: "PortWalkLimit",
            text: "NO STEP",
            centre_m: [-0.406, 0.233, port_liner::TOP + 0.00018],
            right_m: [0., 0.027, 0.],
            up_m: [-0.0079, 0., 0.],
        },
        on_wall(
            "PortColdAir",
            "COLD\nAIR",
            Vec3::new(port_liner::FACE + 0.00018, 0.2052, 0.011),
            [0.0195, 0.017],
        ),
        P38Placard {
            name: "SurfaceControlLock",
            text: "SURFACE CONTROL LOCK",
            centre_m: banks::STENCIL.to_array(),
            right_m: (-banks::BAR * 0.164).to_array(),
            up_m: (banks::crown().cross(-banks::BAR) * 0.01012).to_array(),
        },
    ];
    crate::cockpit_interior::sidewalls::radio::legends(&mut plates);
    crate::cockpit_fittings::legends(&mut plates);
    legends::plates(&mut plates);
    crate::cockpit_controls::right_side::legends(&mut plates);
    fuel::legends(&mut plates);
    panel(&mut plates);
    crate::instrument_panel::compass::legends(&mut plates);
    plates
}

fn panel_label(
    name: &'static str,
    text: &'static str,
    [x, z, d]: [f64; 3],
    [w, h]: [f64; 2],
) -> P38Placard {
    let board = crate::instrument_panel::panel_frame();
    P38Placard {
        name,
        text,
        centre_m: board
            .transform_point3(glam::DVec3::new(x, -6. - d, z) * 0.001)
            .as_vec3()
            .to_array(),
        right_m: [(w * 0.0005) as f32, 0., 0.],
        up_m: board
            .transform_vector3(glam::DVec3::Z * (h * 0.0005))
            .as_vec3()
            .to_array(),
    }
}

// Plate positions and spans in mm, rectified on the fasteners of 43-2285.
// These legends reproduce the surviving hardware, with no flight-model
// limits or signals inferred from a refitted airframe.
fn panel(plates: &mut Vec<P38Placard>) {
    let mut label = |name, text, at, size| plates.push(panel_label(name, text, at, size));
    for (name, text, x, z) in surround::TANK_PLATES {
        label(name, text, [x, z, 0.715], [27.6, 9.98]);
    }
    label("PanelCoolantLeft", "LEFT", [-339., -97.4, 2.45], [12., 5.5]);
    label(
        "PanelCoolantRight",
        "RIGHT",
        [-338.6, -135., 2.45],
        [14., 5.5],
    );
    label(
        "PanelCoolant",
        "PRESTONE\nTEMPERATURE\nWARNING",
        [-338.5, -149., 0.42],
        [30., 16.],
    );
    label(
        "PanelHydraulicPump",
        "HYDRAULIC\nPUMP  PRESSURE",
        [207.1, -205.2, 0.52],
        [43., 10.3],
    );
    label(
        "PanelHydraulicSystem",
        "HYDRAULIC\nSYSTEM PRESSURE",
        [267.6, -205.2, 0.52],
        [43., 10.3],
    );
    label(
        "PanelGearTitle",
        "L.G. WARNING LIGHT",
        [-209., 101.7, 0.5],
        [43., 6.3],
    );
    label(
        "PanelGearCondition",
        "LIGHT ON\nWHEN\nGEAR UP\nAND\nTHROTTLE\nCLOSED",
        [-195., 85., 0.5],
        [19.6, 26.3],
    );
    label(
        "PanelFlap",
        "FLAP WARNING\nDO NOT OPERATE EXTENDED\nFLAPS ABOVE 150 M.P.H.",
        [-123.8, 103.7, 0.39],
        [75., 15.2],
    );
    label(
        "PanelManeuver",
        "DO NOT OPERATE MANEUVERING\nFLAPS ABOVE 250 M.P.H.",
        [-123.8, 90.4, 0.39],
        [75., 10.5],
    );
    label(
        "PanelGear",
        "LANDING GEAR WARNING\nDO NOT OPERATE LANDING GEAR\nIN EXCESS OF 175 M.P.H.",
        [-123.8, 77.2, 0.39],
        [75., 15.2],
    );
    label(
        "PanelReturn",
        "ATTENTION\nUP TO 10 GAL/HR RETURN FLOW\nTHROUGH CARBURETOR VENT\nLINE TO L AND R FORWARD FUEL TANK",
        [-294.5, -34.3, 0.44],
        [82., 25.],
    );
    vacuum_labels(plates);
}

// The surviving plate gives the upper and lower wording. The side
// markings follow T.O. 01-75FB-1's vacuum selector labels.
fn vacuum_labels(plates: &mut Vec<P38Placard>) {
    let [x, z] = crate::instrument_panel::SELECTOR_MM;
    for (name, text, heading, width) in [
        ("PanelSuction", "SUCTION\nPUMP", 0., 19.),
        ("PanelPumpL", "LEFT\nON", -0.782, 14.6),
        ("PanelPumpR", "RIGHT\nON", 0.782, 14.6),
        ("PanelNormal", "NORMAL\nOPERATION", 0., 21.),
    ] {
        let r = if name == "PanelNormal" {
            -LABEL_RADIUS_MM
        } else {
            LABEL_RADIUS_MM
        };
        let (s, k) = f64::sin_cos(heading);
        let mut label = panel_label(name, text, [x + r * s, z + r * k, 1.81], [width, 8.55]);
        let ex = Vec3::X;
        let ez = Vec3::from_array(label.up_m).normalize();
        let (s, k) = (s as f32, k as f32);
        label.right_m = ((ex * k - ez * s) * (width as f32 * 0.0005)).to_array();
        label.up_m = ((ex * s + ez * k) * 0.004275).to_array();
        plates.push(label);
    }
}

const LABEL_RADIUS_MM: f64 = 23.2;

/// Each placard spans one surface with UVs for its lettering.
pub(crate) fn prims() -> Vec<P38MeshPrim> {
    p38g_placards()
        .into_iter()
        .map(|placard| {
            let mut mesh = MeshBuilder::new();
            let centre = Vec3::from_array(placard.centre_m);
            let right = Vec3::from_array(placard.right_m);
            let up = Vec3::from_array(placard.up_m);
            if placard.name == notice::TITLE {
                mesh.stencil(centre, right, up, PrintBend::Along(notice::PRINT_RADIUS));
            } else if placard.name == "SurfaceControlLock" {
                mesh.stencil(centre, right, up, PrintBend::Across(banks::LOCK_RADIUS));
            } else if matches!(
                placard.name,
                "PanelSuction" | "PanelNormal" | "PanelPumpL" | "PanelPumpR"
            ) {
                let r = LABEL_RADIUS_MM as f32
                    * if placard.name == "PanelNormal" {
                        -0.001
                    } else {
                        0.001
                    };
                mesh.stencil(centre, right, up, PrintBend::Arc(r));
            } else if let Some(radius) = legends::radius(placard.name) {
                mesh.stencil(centre, right, up, PrintBend::Along(radius));
            } else {
                mesh.label_quad(centre, right, up);
            }
            let mut plate = fixed(
                &format!("/P38g/CockpitInterior/Placards/{}", placard.name),
                P38PartRole::DisplaySurface,
                placard.paint().map_or(PLACARD_BLACK, |(ground, _)| ground),
                mesh,
            );
            if placard.name == notice::TITLE {
                plate.control_joints.push(pitch_joint());
            }
            plate
        })
        .collect()
}
