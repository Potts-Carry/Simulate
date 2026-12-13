//! Assembled S variant, from verified layer stacks through to submitted part transforms.

use glam::{DMat4, DVec3};
use sim_core::{AirframeArticulation, CockpitControls, FlapSelector, InstrumentNeedles};
use sim_indicate::PanelDials;

use super::{
    BuiltinAirframe, MapAdapterError, PartRole, PartSurface, SlotCameraRole, UsdAircraftAsset,
};

type TestError = Box<dyn std::error::Error>;

pub(super) fn check_panel(asset: &UsdAircraftAsset) {
    assert!(asset.display_atlas().is_some());
    let surfaces: Vec<_> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::DisplaySurface)
        .collect();
    assert_eq!(
        surfaces
            .iter()
            .filter(|p| p.prim_path.contains("/Instruments/"))
            .count(),
        12
    );
    assert!(
        surfaces
            .iter()
            .any(|p| p.prim_path.ends_with("/Placards/Power"))
    );
    for part in surfaces {
        assert!(
            matches!(part.surface, PartSurface::Display { .. }),
            "{}",
            part.prim_path
        );
    }
    let art = AirframeArticulation::default();
    let window = asset.evaluate_draws(&art, SlotCameraRole::LeftCabinWindow);
    assert!(window.iter().all(|d| {
        asset
            .parts()
            .get(d.part_index)
            .is_some_and(|p| !p.role.is_cabin())
    }));
    assert!(window.iter().any(|d| {
        asset
            .parts()
            .get(d.part_index)
            .is_some_and(|p| p.role == PartRole::WingStrut)
    }));
}

#[test]
fn only_the_enclosed_cabin_receives_daytime_adaptation() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    check_panel(&asset);
    let part = PartRole::CabinInterior;
    let eye = SlotCameraRole::PilotEye;
    assert_eq!(asset.cabin_daylight(part, eye, 0.8), 0.8);
    assert_eq!(asset.cabin_daylight(part, eye, 0.), 0.);
    assert_eq!(asset.cabin_daylight(PartRole::NoseCowling, eye, 1.), 0.);
    assert_eq!(asset.cabin_daylight(part, SlotCameraRole::External, 1.), 0.);
    for other in [BuiltinAirframe::C172, BuiltinAirframe::DEcjb] {
        let open = UsdAircraftAsset::builtin(other)?;
        assert_eq!(open.cabin_daylight(part, eye, 1.), 0.);
        assert!(open.display_atlas().is_none());
    }
    Ok(())
}

fn pose(
    asset: &UsdAircraftAsset,
    art: &AirframeArticulation,
    suffix: &str,
) -> Result<DMat4, TestError> {
    asset
        .evaluate_draws(art, SlotCameraRole::PilotEye)
        .into_iter()
        .find_map(|draw| {
            let p = asset.parts().get(draw.part_index)?;
            p.prim_path
                .ends_with(suffix)
                .then_some(draw.part_to_aircraft)
        })
        .ok_or_else(|| format!("missing draw for {suffix}").into())
}

#[test]
fn painted_horizon_turns_translates_and_hides_with_its_indicate_card() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let package = sim_pack::builtin_c172s_package()?;
    let pack = package.instrument_pack().ok_or("missing instrument pack")?;
    let (dials, refused) = PanelDials::from_pack(pack, &[]);
    assert!(refused.is_empty());
    let slot = dials
        .slots()
        .iter()
        .find(|d| d.instrument == "attitude")
        .ok_or("missing attitude dial")?
        .slot;
    let channel = InstrumentNeedles::card_channel(slot, 0).ok_or("missing card")?;
    let mut art = AirframeArticulation::default();
    let travel = 0.012;
    for suffix in ["/attitude/Card0/HorizonSky", "/attitude/Card0/HorizonEarth"] {
        let p = asset
            .parts()
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .ok_or("missing paint")?;
        assert_eq!(p.needle_channel, Some(channel));
        for sign in [-1., 1.] {
            let roll = sign * 0.42;
            let motion =
                DMat4::from_rotation_y(roll) * DMat4::from_translation(-DVec3::Z * sign * travel);
            art.instrument_needles
                .set_card(slot, 0, roll, sign * travel, true);
            let actual = pose(&asset, &art, suffix)?;
            assert!(actual.abs_diff_eq(p.rest_to_aircraft * motion, 1e-6));
        }
        art.instrument_needles.set_card(slot, 0, 0., 0., false);
        assert!(pose(&asset, &art, suffix).is_err());
    }
    Ok(())
}

#[test]
fn both_seats_and_the_engine_controls_follow_their_commands() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    for sign in [-1., 1.] {
        let power = (1. + sign) * 0.5;
        let art = AirframeArticulation {
            cockpit: CockpitControls {
                pitch_norm: sign,
                roll_norm: sign,
                yaw_norm: sign,
                throttle_norm: [power, 0.],
                mixture_norm: [1. - power, 0.],
                trim_norm: [0., sign, 0.],
                flap_selector: FlapSelector::Down,
                ..CockpitControls::default()
            },
            ..AirframeArticulation::default()
        };
        for (seat, x) in [("Pilot", -0.232), ("Copilot", 0.268)] {
            let pivot = DVec3::new(x, 0.365, 0.049);
            let wheel = pose(&asset, &art, &format!("/{seat}/ControlWheel"))?;
            let rotated = wheel.transform_vector3(DVec3::Z);
            assert!(rotated.x * sign > 0.98);
            assert!(
                wheel
                    .transform_point3(pivot)
                    .abs_diff_eq(pivot - sign * DVec3::Y * 0.069, 1e-6)
            );
        }
        for (suffix, expected) in [
            ("/LeftPedals/Charcoal", -DVec3::Y * sign * 0.048),
            ("/RightPedals/Charcoal", DVec3::Y * sign * 0.048),
            ("/throttle_left/Yoke", DVec3::Y * power * 0.062),
            ("/mixture_left/Red", DVec3::Y * (1. - power) * 0.062),
            ("/Flap/Selector", -DVec3::Z * 0.066),
            ("/TrimPointer/Selector", -DVec3::Z * sign * 0.055),
        ] {
            let shift = pose(&asset, &art, suffix)?.transform_point3(DVec3::ZERO);
            assert!(
                shift.abs_diff_eq(expected, 1e-6),
                "{suffix} moved to {shift}"
            );
        }
    }
    Ok(())
}

#[test]
fn struts_and_brakes_follow_their_wheel_centres_without_spinning() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let art = AirframeArticulation {
        gear_pos_norm: 1.,
        gear_compression_m: [0.043, 0.027, 0.033],
        nosewheel_steer_rad: 0.2,
        flap_deg: 25.,
        left_aileron_rad: 0.13,
        right_aileron_rad: -0.14,
        ..AirframeArticulation::default()
    };
    let spinning = AirframeArticulation {
        wheel_phase_rad: [1., 2., 3.],
        ..art
    };
    for (wheel, finish, travel) in [
        ("NoseWheel", "WhitePaint", 0.043),
        ("WheelLeft", "Forging", 0.027),
        ("WheelRight", "Forging", 0.033),
    ] {
        let carrier = format!("/{wheel}/Carrier/{finish}");
        let tire = format!("/{wheel}/Tire");
        let at_rest = pose(&asset, &AirframeArticulation::default(), &tire)?;
        let fixed = pose(&asset, &art, &carrier)?;
        let moving = pose(&asset, &spinning, &tire)?;
        assert!(fixed.abs_diff_eq(pose(&asset, &spinning, &carrier)?, 1e-8));
        assert!(fixed.abs_diff_eq(pose(&asset, &art, &tire)?, 1e-8));
        assert!(!fixed.abs_diff_eq(moving, 1e-5));
        let centre = fixed.transform_point3(DVec3::ZERO);
        assert!(centre.abs_diff_eq(moving.transform_point3(DVec3::ZERO), 1e-8));
        assert!((centre.z - at_rest.transform_point3(DVec3::ZERO).z - travel).abs() < 1e-6);
        if wheel == "NoseWheel" {
            assert!(fixed.transform_vector3(DVec3::Y).x > 0.19);
        }
    }
    for name in ["FlapLeft", "FlapRight", "AileronLeft", "AileronRight"] {
        let surface = pose(&asset, &art, &format!("/{name}/Surface"))?;
        let ridges = pose(&asset, &art, &format!("/{name}/Pressings"))?;
        assert!(surface.abs_diff_eq(ridges, 1e-6), "{name}");
    }
    Ok(())
}

#[test]
fn the_spring_ends_follow_the_axles_and_stay_in_the_sill() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let art = AirframeArticulation {
        gear_compression_m: [0.06, 0.052, 0.028],
        wheel_phase_rad: [0.7, 0.8, 0.9],
        ..AirframeArticulation::default()
    };
    for (hand, side) in [("Left", -1.), ("Right", 1.)] {
        let name = format!("/MainGearLeg{hand}");
        let spring = pose(&asset, &art, &name)?;
        let wheel = pose(&asset, &art, &format!("/Wheel{hand}/Tire"))?;
        let boss = wheel.transform_point3(-DVec3::X * side * 0.132);
        assert!(spring.transform_point3(DVec3::ZERO).abs_diff_eq(boss, 1e-6));
        let sill = DVec3::new(side * 0.486, -0.418, -0.654);
        let neutral = pose(&asset, &AirframeArticulation::default(), &name)?;
        let loaded = spring.transform_point3(neutral.inverse().transform_point3(sill));
        assert!((loaded.z - sill.z).abs() < 0.005);
        assert!(loaded.x.abs() < sill.x.abs());
    }
    Ok(())
}

#[test]
fn malformed_authored_controls_are_reported_before_drawing() {
    for (channel, axis) in [("unknown", "0,1,0"), ("roll", "0,0,0")] {
        let text = format!(
            r#"#usda 1.0
def Cube "Bad"
{{
    custom token sim:partRole = "cockpit_control"
    custom token sim:control0:channel = "{channel}"
    custom double3 sim:control0:origin = (0,0,0)
    custom double3 sim:control0:axis = ({axis})
    custom double sim:control0:perUnit = 1
    custom double sim:control0:rest = 0
    custom bool sim:control0:slides = false
}}
"#
        );
        let err = UsdAircraftAsset::from_usd_bytes("bad.usda", text.into_bytes()).err();
        assert!(
            matches!(&err,Some(MapAdapterError::OpenUsd{detail}) if detail.contains("sim:control0") && detail.contains("/Bad")),
            "{err:?}"
        );
    }
}
