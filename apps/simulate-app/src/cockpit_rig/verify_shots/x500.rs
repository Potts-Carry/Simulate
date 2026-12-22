//! Headless `1280×720` visual verification shots for the Holybro X500 V2:
//! Hangar selection, live Chase flight, Xbox gimbal Controls Hub, slewed
//! 3-axis gimbal Chase close-up, and zoomed stabilized Gimbal camera view.

use std::path::{Path, PathBuf};

use sim_core::ControlInputs;
use sim_input::{AxisSource, Control, GamepadAxis};
use sim_scenario::{OperatorViewportMode, SimTimeScale};

use super::VerifyHarness;
use crate::camera_view::x500_gimbal_camera;
use crate::controls::{ControlPreset, PadButton, VehicleClass, X500CameraMode};
use crate::error::AppSimError;
use crate::esc_menu::{HubTab, HubView, MenuInput, MenuStatus, OverlayContent};
use crate::flight::X500Command;
use crate::gallery::{ensure_capture_allowed, save_png};
use crate::sky_rig::SkyFrame;
use crate::vehicles::FreeFlightVehicle;

const LT: AxisSource = AxisSource::Gamepad(GamepadAxis::LeftTrigger);
const RSX: AxisSource = AxisSource::Gamepad(GamepadAxis::RightStickX);
const RSY: AxisSource = AxisSource::Gamepad(GamepadAxis::RightStickY);

#[test]
#[ignore = "writes 1280x720 X500 selection, flight, and gimbal PNGs into $SIMULATE_VERIFY_OUT"]
fn render_x500_selection_flight_and_gimbal_shots() -> Result<(), AppSimError> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| AppSimError::Screenshot {
        detail: e.to_string(),
    })?;
    let Some(mut h) = VerifyHarness::new()? else {
        return Ok(());
    };

    // 1. Hangar selection view with P-38G-standard X500 turntable preview.
    h.flight
        .select_vehicle(FreeFlightVehicle::AviateX500Direct)?;
    h.controls.set_vehicle_class(VehicleClass::Multirotor);
    assert_eq!(h.controls.preset(), ControlPreset::QuadCamDrone);
    h.menu
        .sync_vehicle(&h.catalog, FreeFlightVehicle::AviateX500Direct);
    h.draw_hub_tab(
        HubTab::Hangar,
        None,
        &dir.join("01_x500_selection_hangar.png"),
    )?;

    // 2. Live Chase flight on AviateX500Rig (takeoff climb + brief forward cruise).
    let sky = SkyFrame::fixed_sun(
        h.flight.world().body(),
        h.flight.world().sun_direction_ecef(),
    );
    fly_x500_for_chase(&mut h)?;
    h.settle_and_draw_flight_with_sky(&sky, 45, &dir.join("02_x500_flight_chase.png"))?;

    // 3. Controls Hub showing QuadCamDrone, Xbox Wireless Controller, and Remote Control ON.
    draw_x500_controls_hub(&mut h, &dir.join("03_x500_gimbal_controls_hub.png"))?;

    // 4. Drive real ControlScheme with LT quasimode + RS slew (~+38 deg pan, ~-25 deg tilt) + RB 2x zoom.
    slew_gimbal_via_xbox_quasimode(&mut h)?;
    let close_cam = close_gimbal_inspect_camera(&h);
    let slewed_out = dir.join("04_x500_gimbal_slewed_chase.png");
    render_custom_camera(&mut h, &close_cam, &sky, 30, &slewed_out)?;

    // 5. Stabilized zoomed Gimbal camera view at the slewed pan/tilt and 2x zoom detent.
    // Routes to the primary OTW viewport (`Cockpit` with `SlotCameraRole::HudForward`)
    // so live pan/tilt/zoom renders cleanly without touching the isolated `SensorAperture` slot.
    let gimbal_cam = enter_x500_gimbal_camera(&mut h);
    let gimbal_out = dir.join("05_x500_gimbal_camera_view.png");
    render_custom_camera(&mut h, &gimbal_cam, &sky, 45, &gimbal_out)?;

    h.gpu.check_device()?;
    Ok(())
}

fn draw_x500_controls_hub(h: &mut VerifyHarness, out: &Path) -> Result<(), AppSimError> {
    let mut status = h.menu_status();
    status.controls.remote_control_enabled = true;
    status.controls.remote_control_authority = "REMOTE".to_owned();
    status.controls.remote_control_addr = Some("127.0.0.1:45991".to_owned());
    status.controls.live = ControlInputs {
        roll: 0.0,
        pitch: 0.0,
        yaw: 0.15,
        throttle: 0.50,
    };
    draw_controls_hub_with_status(h, &status, out)
}

fn enter_x500_gimbal_camera(h: &mut VerifyHarness) -> sim_render::Camera {
    h.controls
        .gimbal_mut()
        .set_camera_mode(X500CameraMode::Gimbal);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    let [w, hh] = h.size_px;
    let aspect = f64::from(w) / f64::from(hh.max(1));
    x500_gimbal_camera(
        &h.flight.display_vehicle_state(),
        h.flight.model_origin_from_cg_frd_m(),
        h.controls.gimbal(),
        aspect,
    )
}

fn fly_x500_for_chase(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    let dummy = HubView::build(&h.menu, &h.catalog, &h.menu_status(), h.size_px);
    if h.menu.is_open() {
        let _ = h.menu.handle(MenuInput::Toggle, &dummy, &h.catalog);
    }
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Chase);
    h.flight
        .queue_x500_command(X500Command::Takeoff { alt_agl_m: 15.0 });
    let climb = ControlInputs {
        throttle: 0.65,
        pitch: -0.05,
        ..ControlInputs::default()
    };
    for _ in 0..35 {
        h.flight.advance_by(0.10, climb, SimTimeScale::RealTime)?;
    }
    let cruise = ControlInputs {
        throttle: 0.50,
        pitch: -0.15,
        ..ControlInputs::default()
    };
    for _ in 0..20 {
        h.flight.advance_by(0.10, cruise, SimTimeScale::RealTime)?;
    }
    Ok(())
}

fn slew_gimbal_via_xbox_quasimode(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    let pre_roll = h.controls.handle_axis(RSX, 0.75);
    assert!(
        pre_roll
            .iter()
            .any(|(c, v)| *c == Control::Roll && *v > 0.3)
    );
    let enter = h.controls.handle_axis(LT, 0.85);
    assert!(h.controls.gimbal().is_quasimode_held());
    assert!(enter.iter().any(|(c, v)| *c == Control::Roll && *v == 0.0));
    assert!(h.controls.handle_axis(RSX, 0.90).is_empty());
    assert!(h.controls.handle_axis(RSY, -0.75).is_empty());
    assert_eq!(h.controls.live().roll, 0.0);
    assert_eq!(h.controls.live().pitch, 0.0);
    h.controls.handle_button(PadButton::RightBumper, true);
    h.controls.handle_button(PadButton::RightBumper, false);
    assert_eq!(h.controls.gimbal().zoom_factor(), 2.0);
    let target_pan = 38.0_f64.to_radians();
    let target_tilt = -25.0_f64.to_radians();
    for _ in 0..90 {
        if h.controls.gimbal().pan_rad() >= target_pan
            && h.controls.gimbal().tilt_rad() <= target_tilt
        {
            break;
        }
        let _ = h.controls.gimbal_mut().step(1.0 / 30.0);
    }
    let _ = h
        .controls
        .gimbal_mut()
        .set_pointing(target_pan, target_tilt);
    let g = h.controls.gimbal();
    h.flight
        .set_gimbal_articulation(g.pan_rad(), g.tilt_rad(), 0.0, g.zoom_factor());
    h.flight
        .advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime)?;
    Ok(())
}

fn draw_controls_hub_with_status(
    h: &mut VerifyHarness,
    status: &MenuStatus,
    out: &Path,
) -> Result<(), AppSimError> {
    let dummy = HubView::build(&h.menu, &h.catalog, status, h.size_px);
    if !h.menu.is_open() {
        let _ = h.menu.handle(MenuInput::Toggle, &dummy, &h.catalog);
    }
    let _ = h
        .menu
        .handle(MenuInput::Tab(HubTab::Controls), &dummy, &h.catalog);
    let view = HubView::build(&h.menu, &h.catalog, status, h.size_px);
    h.overlay.render(
        &h.gpu.device,
        &h.gpu.queue,
        OverlayContent::Hub {
            view: &view,
            highlights: h.menu.highlights(),
        },
        h.size_px,
    )?;
    let mut quads = h.rig.overlay_quads(h.flight.world());
    if let Some(menu) = h.overlay.view() {
        quads.push(sim_render::OverlayQuad::vector_overlay(
            sim_render::ViewportRect::FULL,
            menu,
        ));
    }
    h.composite_to_png(&quads, out)
}

fn close_gimbal_inspect_camera(h: &VerifyHarness) -> sim_render::Camera {
    let state = h.flight.display_vehicle_state();
    let local = sim_geo::LocalFrame::at(
        &h.flight
            .world()
            .body()
            .fixed_to_geodetic(state.position_ecef),
    );
    let fwd = (state.attitude * glam::DVec3::X).normalize_or(local.north());
    let right = (state.attitude * glam::DVec3::Y).normalize_or(local.east());
    let up = local.up();
    let target = state.position_ecef - up * 0.04;
    let eye = target + fwd * 0.72 + right * 0.50 - up * 0.22;
    sim_render::Camera {
        pose: sim_render::CameraPose::looking(eye, (target - eye).normalize(), up),
        fov_y_rad: 42.0_f64.to_radians(),
        near_m: 0.05,
    }
}

fn render_custom_camera(
    h: &mut VerifyHarness,
    cam: &sim_render::Camera,
    sky: &SkyFrame<'_>,
    frames: usize,
    out: &Path,
) -> Result<(), AppSimError> {
    for _ in 0..frames {
        h.rig.invalidate_chart();
        let _globe = h
            .rig
            .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, cam, sky, &[])?;
        super::poll_gpu(&h.gpu)?;
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    ensure_capture_allowed(&h.rig)?;
    let rgba = h.draw_flight_overlay_rgba()?;
    save_png(out, h.size_px, rgba)
}
