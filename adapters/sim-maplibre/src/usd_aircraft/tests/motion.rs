//! Kinematic tests for joint multiplication order on articulated surfaces.

use glam::{DMat4, DVec3};
use sim_core::{AirframeArticulation, CockpitControls};

use crate::{SlotCameraRole, UsdAircraftAsset};

fn pose(asset: &UsdAircraftAsset, art: &AirframeArticulation, suffix: &str) -> Option<DMat4> {
    asset
        .evaluate_draws(art, SlotCameraRole::External)
        .into_iter()
        .find_map(|d| {
            let p = asset.parts().get(d.part_index)?;
            p.prim_path.ends_with(suffix).then_some(d.part_to_aircraft)
        })
}

fn joint_mat(origin: DVec3, axis: DVec3, angle: f64) -> DMat4 {
    DMat4::from_translation(origin)
        * DMat4::from_axis_angle(axis.normalize(), angle)
        * DMat4::from_translation(-origin)
}

#[test]
fn tailplane_turns_outside_elevator_and_tab() {
    let usda = r#"#usda 1.0
(
    defaultPrim = "Craft"
)
def Xform "Craft"
{
    def Cube "ElevatorWithTab"
    {
        custom token sim:partRole = "elevator"
        double3 xformOp:translate = (0, -5, 1)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        custom token sim:control0:channel = "tailplane"
        custom double3 sim:control0:origin = (0, 1.0, 0.2)
        custom double3 sim:control0:axis = (0.96, 0.28, 0.0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 0.0
        custom bool sim:control0:slides = false
        custom token sim:control1:channel = "tab_elevator"
        custom double3 sim:control1:origin = (0, -0.4, 0.05)
        custom double3 sim:control1:axis = (0.92, -0.39, 0.0)
        custom double sim:control1:perUnit = -0.3
        custom double sim:control1:rest = 0.0
        custom bool sim:control1:slides = false
    }
    def Cube "ElevatorOnTailplane"
    {
        custom token sim:partRole = "elevator"
        double3 xformOp:translate = (0, -5, 1)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        custom token sim:control0:channel = "tailplane"
        custom double3 sim:control0:origin = (0, 1.0, 0.2)
        custom double3 sim:control0:axis = (0.96, 0.28, 0.0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 0.0
        custom bool sim:control0:slides = false
    }
}
"#;
    let asset = UsdAircraftAsset::from_usd_bytes("chain.usda", usda.as_bytes().to_vec()).unwrap();
    let art = AirframeArticulation {
        tailplane_rad: 0.15,
        elevator_rad: 0.35,
        cockpit: CockpitControls {
            trim_norm: [0.0, 0.5, 0.0],
            ..CockpitControls::default()
        },
        ..AirframeArticulation::default()
    };
    let tailplane = joint_mat(DVec3::new(0.0, 1.0, 0.2), DVec3::new(0.96, 0.28, 0.0), 0.15);
    let elevator = DMat4::from_rotation_x(0.35);
    let tab = joint_mat(
        DVec3::new(0.0, -0.4, 0.05),
        DVec3::new(0.92, -0.39, 0.0),
        -0.15,
    );
    let rest = DMat4::from_translation(DVec3::new(0.0, -5.0, 1.0));

    let with_tab = pose(&asset, &art, "/ElevatorWithTab").unwrap();
    assert!(with_tab.abs_diff_eq(rest * tailplane * elevator * tab, 1e-10));
    assert!(!with_tab.abs_diff_eq(rest * elevator * tailplane * tab, 1e-4));

    let no_tab = pose(&asset, &art, "/ElevatorOnTailplane").unwrap();
    assert!(no_tab.abs_diff_eq(rest * tailplane * elevator, 1e-10));
}

fn surface_chains_usda() -> &'static str {
    r#"#usda 1.0
(
    defaultPrim = "Craft"
)
def Xform "Craft"
{
    def Cube "FlapChain"
    {
        custom token sim:partRole = "flap_left"
        custom token sim:control0:channel = "speed_brake"
        custom double3 sim:control0:origin = (0, 0.5, 0.1)
        custom double3 sim:control0:axis = (0, 0, 1)
        custom double sim:control0:perUnit = 0.4
        custom double sim:control0:rest = 0.0
        custom bool sim:control0:slides = false
        custom token sim:control1:channel = "tab_aileron"
        custom double3 sim:control1:origin = (0, -0.2, 0.0)
        custom double3 sim:control1:axis = (1, 0.2, 0)
        custom double sim:control1:perUnit = 0.25
        custom double sim:control1:rest = 0.0
        custom bool sim:control1:slides = false
    }
    def Cube "AileronChain"
    {
        custom token sim:partRole = "aileron_left"
        custom token sim:control0:channel = "speed_brake"
        custom double3 sim:control0:origin = (0, 0.5, 0.1)
        custom double3 sim:control0:axis = (0, 0, 1)
        custom double sim:control0:perUnit = 0.4
        custom double sim:control0:rest = 0.0
        custom bool sim:control0:slides = false
        custom token sim:control1:channel = "tab_aileron"
        custom double3 sim:control1:origin = (0, -0.2, 0.0)
        custom double3 sim:control1:axis = (1, 0.2, 0)
        custom double sim:control1:perUnit = 0.25
        custom double sim:control1:rest = 0.0
        custom bool sim:control1:slides = false
    }
    def Cube "RudderChain"
    {
        custom token sim:partRole = "rudder"
        custom double3 sim:hingeAxis = (0, -0.25, 0.9682458365518543)
        custom token sim:control0:channel = "tailplane"
        custom double3 sim:control0:origin = (0, 0.5, 0.1)
        custom double3 sim:control0:axis = (1, 0, 0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 0.0
        custom bool sim:control0:slides = false
        custom token sim:control1:channel = "tab_rudder"
        custom double3 sim:control1:origin = (0, -0.2, 0.0)
        custom double3 sim:control1:axis = (0, 0, 1)
        custom double sim:control1:perUnit = -0.3
        custom double sim:control1:rest = 0.0
        custom bool sim:control1:slides = false
    }
}
"#
}

#[test]
fn flap_aileron_and_rudder_carrier_joints_turn_outside_surface_and_tab() {
    let asset = UsdAircraftAsset::from_usd_bytes(
        "surfaces.usda",
        surface_chains_usda().as_bytes().to_vec(),
    )
    .unwrap();
    let art = AirframeArticulation {
        flap_deg: 20.0,
        left_aileron_rad: 0.25,
        rudder_rad: 0.3,
        speed_brake_norm: 0.5,
        tailplane_rad: 0.2,
        cockpit: CockpitControls {
            trim_norm: [0.6, 0.0, 0.5],
            ..CockpitControls::default()
        },
        ..AirframeArticulation::default()
    };
    let flap_outer = joint_mat(DVec3::new(0.0, 0.5, 0.1), DVec3::Z, 0.2);
    let flap_inner = joint_mat(DVec3::new(0.0, -0.2, 0.0), DVec3::new(1.0, 0.2, 0.0), 0.15);
    assert!(pose(&asset, &art, "/FlapChain").unwrap().abs_diff_eq(
        flap_outer * DMat4::from_rotation_x(20.0_f64.to_radians()) * flap_inner,
        1e-10
    ));
    assert!(pose(&asset, &art, "/AileronChain").unwrap().abs_diff_eq(
        flap_outer * DMat4::from_rotation_x(0.25) * flap_inner,
        1e-10
    ));
    let rud_outer = joint_mat(DVec3::new(0.0, 0.5, 0.1), DVec3::X, 0.2);
    let rud_surf = DMat4::from_axis_angle(
        DVec3::new(0.0, -0.25, 0.968_245_836_551_854_3).normalize(),
        -0.3,
    );
    let rud_inner = joint_mat(DVec3::new(0.0, -0.2, 0.0), DVec3::Z, -0.15);
    assert!(
        pose(&asset, &art, "/RudderChain")
            .unwrap()
            .abs_diff_eq(rud_outer * rud_surf * rud_inner, 1e-10)
    );
}

fn retracting_gear_usda() -> &'static str {
    r#"#usda 1.0
(
    defaultPrim = "Craft"
)
def Xform "Craft"
{
    def Cube "NoseWheel" { custom token sim:partRole = "nose_wheel" }
    def Cube "WheelLeft" { custom token sim:partRole = "wheel_left" }
    def Cube "WheelRight" { custom token sim:partRole = "wheel_right" }
    def Cube "NoseStrut"
    {
        custom token sim:partRole = "gear_struts"
        custom token sim:control0:channel = "gear_position_nose"
        custom double3 sim:control0:origin = (0, 0, 0)
        custom double3 sim:control0:axis = (1, 0, 0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 1.0
        custom bool sim:control0:slides = false
    }
    def Cube "LeftStrut"
    {
        custom token sim:partRole = "gear_struts"
        custom token sim:control0:channel = "gear_position_left"
        custom double3 sim:control0:origin = (0, 0, 0)
        custom double3 sim:control0:axis = (1, 0, 0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 1.0
        custom bool sim:control0:slides = false
    }
    def Cube "NoseDoor"
    {
        custom token sim:partRole = "cabin_exterior"
        custom token sim:control0:channel = "gear_position_nose"
        custom double3 sim:control0:origin = (0, 0, 0)
        custom double3 sim:control0:axis = (0, 1, 0)
        custom double sim:control0:perUnit = 1.0
        custom double sim:control0:rest = 1.0
        custom bool sim:control0:slides = false
    }
}
"#
}

#[test]
fn stowed_gear_legs_are_omitted_independently_of_common_gear_position() {
    let asset =
        UsdAircraftAsset::from_usd_bytes("gear.usda", retracting_gear_usda().as_bytes().to_vec())
            .unwrap();
    let shown = |art: &AirframeArticulation, suffix: &str| pose(&asset, art, suffix).is_some();

    let nose_stowed = AirframeArticulation {
        gear_pos_norm: 1.0,
        gear_leg_pos_norm: Some([0.0, 1.0, 1.0]),
        ..AirframeArticulation::default()
    };
    assert!(!shown(&nose_stowed, "/NoseWheel"));
    assert!(!shown(&nose_stowed, "/NoseStrut"));
    assert!(shown(&nose_stowed, "/WheelLeft"));
    assert!(shown(&nose_stowed, "/WheelRight"));
    assert!(shown(&nose_stowed, "/LeftStrut"));
    assert!(shown(&nose_stowed, "/NoseDoor"));

    let nose_partial = AirframeArticulation {
        gear_pos_norm: 1.0,
        gear_leg_pos_norm: Some([0.05, 1.0, 1.0]),
        ..AirframeArticulation::default()
    };
    assert!(shown(&nose_partial, "/NoseWheel"));

    let all_stowed = AirframeArticulation {
        gear_pos_norm: 1.0,
        gear_leg_pos_norm: Some([0.0, 0.0, 0.0]),
        ..AirframeArticulation::default()
    };
    assert!(!shown(&all_stowed, "/NoseWheel"));
    assert!(!shown(&all_stowed, "/WheelLeft"));
    assert!(!shown(&all_stowed, "/WheelRight"));
    assert!(!shown(&all_stowed, "/NoseStrut"));
    assert!(!shown(&all_stowed, "/LeftStrut"));
    assert!(shown(&all_stowed, "/NoseDoor"));

    let legacy_stowed = AirframeArticulation {
        gear_pos_norm: 0.0,
        gear_leg_pos_norm: None,
        ..AirframeArticulation::default()
    };
    assert!(!shown(&legacy_stowed, "/NoseWheel"));
    assert!(!shown(&legacy_stowed, "/WheelLeft"));
    assert!(!shown(&legacy_stowed, "/WheelRight"));
    assert!(!shown(&legacy_stowed, "/NoseStrut"));
    assert!(!shown(&legacy_stowed, "/LeftStrut"));
}
