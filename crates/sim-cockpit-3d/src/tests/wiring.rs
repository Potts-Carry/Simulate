use std::f64::consts::{FRAC_PI_2, PI};

use glam::{DQuat, DVec3};
use sim_aircraft_systems::Travel;
use sim_core::{ControlWork, SimInstant};

use super::{mark, range_of, ray_to, sample_cockpit, sample_manifest};
use crate::{
    AirframeCamera, CockpitScene, HitTarget, PointerEvent, PointerSession, PoseBuffer,
    control_sign, ray_from_screen, screen_from_point,
};

fn assert_vec_close(actual: DVec3, expected: DVec3, tol: f64) {
    assert!(
        (actual - expected).length() <= tol,
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn ray_from_screen_maps_center_and_corners_for_identity_aircraft() {
    // Aircraft aligned with ECEF FRD (+X fwd, +Y right, +Z down).
    // OpenGL camera looking along FRD +X: cam +X = FRD +Y, cam +Y = FRD -Z, cam -Z = FRD +X.
    let cam_q = DQuat::from_mat3(&glam::DMat3::from_cols(DVec3::Y, -DVec3::Z, -DVec3::X));
    let cam = AirframeCamera {
        eye_ecef: DVec3::new(1.0, 0.5, -1.2),
        orientation_ecef: cam_q,
        fov_y_rad: FRAC_PI_2,
        vehicle_ecef: DVec3::ZERO,
        vehicle_attitude: DQuat::IDENTITY,
        model_origin_from_cg_frd_m: DVec3::ZERO,
    };

    let center = ray_from_screen(&cam, [400.0, 200.0], [800, 400]).unwrap();
    // FRD (1.0, 0.5, -1.2) -> USD (0.5, 1.0, 1.2), looking forward (+Y USD).
    assert_vec_close(center.origin, DVec3::new(0.5, 1.0, 1.2), 1e-12);
    assert_vec_close(center.direction, DVec3::Y, 1e-12);

    // Upper-left corner points left (-X USD), forward (+Y USD), up (+Z USD).
    let tl = ray_from_screen(&cam, [0.0, 0.0], [800, 400]).unwrap();
    assert!(tl.direction.x < -0.5);
    assert!(tl.direction.y > 0.2);
    assert!(tl.direction.z > 0.2);

    // Lower-right corner points right (+X USD), forward (+Y USD), down (-Z USD).
    let br = ray_from_screen(&cam, [800.0, 400.0], [800, 400]).unwrap();
    assert!(br.direction.x > 0.5);
    assert!(br.direction.y > 0.2);
    assert!(br.direction.z < -0.2);
}

#[test]
fn ray_from_screen_round_trips_rotated_aircraft_and_model_offset() {
    let att =
        (DQuat::from_rotation_z(0.6) * DQuat::from_rotation_y(-0.2) * DQuat::from_rotation_x(0.3))
            .normalize();
    let vehicle_ecef = DVec3::new(6_378_000.0, 120.0, -450.0);
    let model_offset_frd = DVec3::new(1.5, -0.2, 0.4);
    let model_origin_ecef = vehicle_ecef + att * model_offset_frd;

    // Target point in USD rest frame: right 0.2, forward 1.2, up 0.8.
    let target_usd = DVec3::new(0.2, 1.2, 0.8);
    let target_frd = DVec3::new(target_usd.y, target_usd.x, -target_usd.z);
    let target_ecef = model_origin_ecef + att * target_frd;

    let eye_usd = DVec3::new(-0.3, 0.2, 0.9);
    let eye_frd = DVec3::new(eye_usd.y, eye_usd.x, -eye_usd.z);
    let eye_ecef = model_origin_ecef + att * eye_frd;

    let forward_ecef = (target_ecef - eye_ecef).normalize();
    let right_ecef = forward_ecef.cross(att * -DVec3::Z).normalize();
    let up_ecef = right_ecef.cross(forward_ecef).normalize();
    let cam_q = DQuat::from_mat3(&glam::DMat3::from_cols(right_ecef, up_ecef, -forward_ecef));

    let cam = AirframeCamera {
        eye_ecef,
        orientation_ecef: cam_q,
        fov_y_rad: 50.0_f64.to_radians(),
        vehicle_ecef,
        vehicle_attitude: att,
        model_origin_from_cg_frd_m: model_offset_frd,
    };

    let ray = ray_from_screen(&cam, [640.0, 360.0], [1280, 720]).unwrap();
    assert_vec_close(ray.origin, eye_usd, 1e-8);
    assert_vec_close(ray.direction, (target_usd - eye_usd).normalize(), 1e-9);

    // And back: a point is seen in the pixel whose ray meets it, however far away it is.
    let close = |a: f64, b: f64| (a - b).abs() < 1e-5;
    for at in [[640.0, 360.0], [3.0, 5.0], [1275.5, 20.25], [100.0, 715.0]] {
        let ray = ray_from_screen(&cam, at, [1280, 720]).unwrap();
        for away_m in [0.3, 40.0] {
            let point = ray.origin + ray.direction * away_m;
            let seen = screen_from_point(&cam, point, [1280, 720]).unwrap();
            assert!(close(seen[0], at[0]) && close(seen[1], at[1]), "{seen:?}");
        }
        let behind = ray.origin - ray.direction;
        assert_eq!(screen_from_point(&cam, behind, [1280, 720]), None);
    }
    for beside in [
        [-2.0, 360.0],
        [1282.0, 360.0],
        [640.0, -2.0],
        [640.0, 722.0],
    ] {
        let ray = ray_from_screen(&cam, beside, [1280, 720]).unwrap();
        let point = ray.origin + ray.direction;
        assert_eq!(screen_from_point(&cam, point, [1280, 720]), None);
    }
    assert_eq!(screen_from_point(&cam, eye_usd, [1280, 720]), None);
    assert_eq!(screen_from_point(&cam, target_usd, [0, 720]), None);
}

#[test]
fn ray_from_screen_rejects_invalid_inputs() {
    let base = AirframeCamera {
        eye_ecef: DVec3::ZERO,
        orientation_ecef: DQuat::IDENTITY,
        fov_y_rad: 1.0,
        vehicle_ecef: DVec3::ZERO,
        vehicle_attitude: DQuat::IDENTITY,
        model_origin_from_cg_frd_m: DVec3::ZERO,
    };
    assert!(ray_from_screen(&base, [10.0, 10.0], [0, 100]).is_none());
    assert!(ray_from_screen(&base, [10.0, 10.0], [100, 0]).is_none());
    assert!(ray_from_screen(&base, [f64::NAN, 10.0], [100, 100]).is_none());
    assert!(
        ray_from_screen(
            &AirframeCamera {
                fov_y_rad: 0.0,
                ..base
            },
            [50.0, 50.0],
            [100, 100]
        )
        .is_none()
    );
    assert!(
        ray_from_screen(
            &AirframeCamera {
                fov_y_rad: PI,
                ..base
            },
            [50.0, 50.0],
            [100, 100]
        )
        .is_none()
    );
    assert!(
        ray_from_screen(
            &AirframeCamera {
                vehicle_attitude: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                ..base
            },
            [50.0, 50.0],
            [100, 100]
        )
        .is_none()
    );
}

#[test]
fn control_sign_formats_detents_ranges_and_guards() {
    let mut cockpit = sample_cockpit();
    cockpit.panels[0].controls.push(super::ctrl(
        "knob.med",
        sim_aircraft_systems::ControlKind::Knob,
        range_of(0.0, 5.0, "v", vec![mark("MID", 2.5, 0.1)]),
        None,
    ));
    cockpit.panels[0].controls.push(super::ctrl(
        "knob.unitless",
        sim_aircraft_systems::ControlKind::Knob,
        range_of(0.0, 0.5, "", vec![]),
        None,
    ));
    cockpit.panels[0].controls.push(super::ctrl(
        "fix.placard",
        sim_aircraft_systems::ControlKind::Button,
        Travel::Fixed,
        None,
    ));

    let mut pos = cockpit.at_rest();
    let sw = cockpit.find("sw.guarded").unwrap();
    let dim = cockpit.find("knob.dim").unwrap();
    let med = cockpit.find("knob.med").unwrap();
    let unitless = cockpit.find("knob.unitless").unwrap();
    let fixed = cockpit.find("fix.placard").unwrap();

    assert_eq!(
        control_sign(&cockpit, &pos, sw, HitTarget::Guard).as_deref(),
        Some("sw.guarded GUARD - SHUT")
    );
    assert_eq!(
        control_sign(&cockpit, &pos, sw, HitTarget::Control).as_deref(),
        Some("sw.guarded - OFF [GUARDED]")
    );
    cockpit
        .work(&mut pos, sw, ControlWork::Guard { open: true })
        .unwrap();
    assert_eq!(
        control_sign(&cockpit, &pos, sw, HitTarget::Guard).as_deref(),
        Some("sw.guarded GUARD - OPEN")
    );
    assert_eq!(
        control_sign(&cockpit, &pos, sw, HitTarget::Control).as_deref(),
        Some("sw.guarded - OFF")
    );

    cockpit.work(&mut pos, dim, ControlWork::To(42.4)).unwrap();
    assert_eq!(
        control_sign(&cockpit, &pos, dim, HitTarget::Control).as_deref(),
        Some("knob.dim - 42 pct")
    );
    cockpit.work(&mut pos, med, ControlWork::To(2.5)).unwrap();
    assert_eq!(
        control_sign(&cockpit, &pos, med, HitTarget::Control).as_deref(),
        Some("knob.med - 2.5 v")
    );
    cockpit
        .work(&mut pos, unitless, ControlWork::To(0.25))
        .unwrap();
    assert_eq!(
        control_sign(&cockpit, &pos, unitless, HitTarget::Control).as_deref(),
        Some("knob.unitless - 0.25")
    );
    assert_eq!(
        control_sign(&cockpit, &pos, fixed, HitTarget::Control).as_deref(),
        Some("fix.placard")
    );
}

#[test]
fn pointer_session_active_control_and_clear() {
    let cockpit = sample_cockpit();
    let scene = CockpitScene::from_json(sample_manifest(), &cockpit).unwrap();
    let pos = cockpit.at_rest();
    let mut poses = PoseBuffer::default();
    scene.evaluate(&pos, &Default::default(), &mut poses);
    let mut session = PointerSession::default();
    let hdl = cockpit.find("hdl.gear").unwrap();

    assert!(!session.is_holding_hand(1));
    assert_eq!(session.active_control(), None);

    let _ = session.handle(
        PointerEvent::GuardPress {
            hand: 1,
            ray: ray_to(1.0, 1.0, 0.0),
        },
        SimInstant::START,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert!(session.is_holding_hand(1));
    assert_eq!(session.active_control(), Some((hdl, HitTarget::Guard)));

    let _ = session.handle(
        PointerEvent::Press {
            hand: 2,
            ray: ray_to(1.0, 1.0, 0.0),
        },
        SimInstant::START,
        &cockpit,
        &scene,
        &pos,
        &poses,
    );
    assert!(session.is_holding_hand(2));
    assert_eq!(session.active_control(), Some((hdl, HitTarget::Control)));

    session.clear();
    assert!(!session.is_holding());
    assert!(!session.is_holding_hand(1));
    assert!(!session.has_held_guards());
    assert_eq!(session.active_control(), None);
}
