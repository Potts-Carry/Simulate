//! X500 gimbal articulation, Xbox/keyboard camera mode cycling, and
//! Pilotage-style remote-control bridge integration for [`FlightApp`].

#[cfg(not(target_arch = "wasm32"))]
use std::net::SocketAddr;

use glam::DVec3;
use sim_geo::{BodyEllipsoid, LocalFrame};
use sim_scenario::OperatorViewportMode;
use tracing::info;
#[cfg(not(target_arch = "wasm32"))]
use tracing::warn;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::FlightApp;
use crate::controls::X500CameraMode;
use crate::flight::X500Command;
use crate::gamepad::PadAction;
use crate::remote_control::{
    AuthorityState, DEFAULT_LINK_LOSS_TIMEOUT, RemoteActionOutput, RemoteSafety,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::remote_control::{DEFAULT_REMOTE_CONTROL_PORT, RemoteControlServer, RemoteTelemetry};
use crate::vehicles::FreeFlightVehicle;
#[cfg(not(target_arch = "wasm32"))]
use sim_pilotage::video_bridge::{
    BridgeCameraCommand, BridgeCameraMode, BridgeNavSat, BridgeOdometry, SimVideoSidecar,
};

/// Gimbal angular step per keyboard nudge press, radians (`~4.6°`).
const KEY_GIMBAL_STEP_RAD: f64 = 0.08;
/// Shown while the drone's radio link is down.
const LINK_LOST_HINT: &str = "NO RADIO LINK - THE DRONE DOES NOT HEAR YOU";
/// Minimum interval between outbound remote-control telemetry frames (`20 Hz`).
const TELEMETRY_INTERVAL_S: f64 = 0.05;

/// App-local state for the X500 gimbal camera and optional remote-control bridge.
pub(super) struct RemoteX500State {
    pub(super) safety: RemoteSafety,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) server: Option<RemoteControlServer>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) bind_addr: SocketAddr,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) pilotage_sidecar: Option<SimVideoSidecar>,
    #[cfg(not(target_arch = "wasm32"))]
    last_bridge_cmd: Option<BridgeCameraCommand>,
    telemetry_age_s: f64,
}

impl Default for RemoteX500State {
    fn default() -> Self {
        Self {
            safety: RemoteSafety::new(DEFAULT_LINK_LOSS_TIMEOUT),
            #[cfg(not(target_arch = "wasm32"))]
            server: None,
            #[cfg(not(target_arch = "wasm32"))]
            bind_addr: SocketAddr::from(([127, 0, 0, 1], DEFAULT_REMOTE_CONTROL_PORT)),
            #[cfg(not(target_arch = "wasm32"))]
            pilotage_sidecar: None,
            #[cfg(not(target_arch = "wasm32"))]
            last_bridge_cmd: None,
            telemetry_age_s: TELEMETRY_INTERVAL_S,
        }
    }
}

/// Builds the initial X500 remote-control state from native CLI flags (disabled by default).
pub(super) fn initial_remote_state() -> RemoteX500State {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let opts = crate::platform::launch_options();
        RemoteX500State::from_cli(opts.remote_control, opts.pilotage_bridge)
    }
    #[cfg(target_arch = "wasm32")]
    {
        RemoteX500State::default()
    }
}

impl RemoteX500State {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn from_cli(
        remote_control: Option<SocketAddr>,
        pilotage_bridge: Option<SocketAddr>,
    ) -> Self {
        let mut state = Self::default();
        if let Some(addr) = pilotage_bridge {
            match SimVideoSidecar::connect(addr) {
                Ok(sidecar) => {
                    info!(%addr, "connected to Pilotage video bridge");
                    state.pilotage_sidecar = Some(sidecar);
                }
                Err(err) => {
                    warn!(%addr, %err, "Pilotage video bridge unavailable; continuing offline")
                }
            }
        }
        if let Some(addr) = remote_control {
            state.bind_addr = addr;
            match RemoteControlServer::bind(addr) {
                Ok(server) => state.server = Some(server),
                Err(err) => warn!(%addr, %err, "failed to bind remote-control bridge"),
            }
        }
        state
    }

    pub(super) fn enabled(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.server.is_some()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    pub(super) fn addr_label(&self) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.server.as_ref().map(|s| s.tcp_addr().to_string())
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }
}

impl FlightApp {
    /// What to tell the pilot of a drone that no longer hears them.
    pub(super) fn drone_hint(&self) -> Option<&'static str> {
        (self.flight.drone_hears_operator() == Some(false)).then_some(LINK_LOST_HINT)
    }

    /// Toggles the X500 remote-control TCP/UDP bridge from the Hub's Controls tab.
    pub(super) fn toggle_remote_control(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.remote.server.take().is_some() {
                let _ = self.remote.safety.release();
                info!("X500 remote-control bridge stopped");
            } else {
                let addr = self.remote.bind_addr;
                match RemoteControlServer::bind(addr) {
                    Ok(server) => {
                        info!(addr = %server.tcp_addr(), "X500 remote-control bridge started");
                        self.remote.server = Some(server);
                    }
                    Err(err) => warn!(%addr, %err, "could not start remote-control bridge"),
                }
            }
        }
    }

    /// Force-releases remote-control authority back to the local operator.
    pub(super) fn release_remote_control(&mut self) {
        let _neutral = self.remote.safety.release();
        self.controls.gimbal_mut().neutralize_rates();
        info!("remote-control authority released to local operator");
    }

    /// Handles discrete Xbox button actions emitted while the hub is closed.
    pub(super) fn handle_pad_actions(&mut self, actions: Vec<PadAction>) {
        for action in actions {
            match action {
                PadAction::CycleCameraMode => {
                    let mode = self.controls.gimbal_mut().cycle_camera_mode();
                    self.apply_x500_camera_mode(mode);
                }
                PadAction::ToggleArm => {
                    self.flight.queue_x500_command(X500Command::ToggleArm);
                    info!("Xbox X toggled X500 arm state");
                }
                PadAction::PositionHold => {
                    self.flight.queue_x500_command(X500Command::PositionHold);
                    info!("Xbox L3 commanded X500 position hold");
                }
            }
        }
    }

    /// Applies an [`X500CameraMode`] to the cockpit rig's viewport mode when flying the X500.
    pub(super) fn apply_x500_camera_mode(&mut self, mode: X500CameraMode) {
        if self.flight.free_vehicle() != Some(FreeFlightVehicle::AviateX500Direct) {
            return;
        }
        let target = match mode {
            X500CameraMode::Fpv | X500CameraMode::Gimbal => OperatorViewportMode::Cockpit,
            X500CameraMode::Chase => OperatorViewportMode::Chase,
        };
        if let Some(rig) = self.cockpit_rig.as_mut() {
            let prev = rig.supervisor().viewport_mode();
            if prev != target {
                rig.supervisor_mut().set_viewport_mode(target);
                rig.on_viewport_mode_changed(prev, target);
                self.look.reset();
                self.touch.clear_manual_look();
            }
        }
        info!(mode = mode.label(), "switched X500 camera mode");
    }

    /// Handles keyboard gimbal pan/tilt/zoom/recenter equivalents (`Shift+Arrows`,
    /// `Shift+=/-`, `Shift+R`, and `Numpad` alternatives) without colliding with flight keys.
    pub(super) fn handle_gimbal_keyboard(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        let shift = self.hub.shift;
        let handled = match code {
            KeyCode::ArrowLeft if shift => {
                self.controls.gimbal_mut().nudge(-KEY_GIMBAL_STEP_RAD, 0.0);
                true
            }
            KeyCode::ArrowRight if shift => {
                self.controls.gimbal_mut().nudge(KEY_GIMBAL_STEP_RAD, 0.0);
                true
            }
            KeyCode::ArrowUp if shift => {
                self.controls.gimbal_mut().nudge(0.0, KEY_GIMBAL_STEP_RAD);
                true
            }
            KeyCode::ArrowDown if shift => {
                self.controls.gimbal_mut().nudge(0.0, -KEY_GIMBAL_STEP_RAD);
                true
            }
            KeyCode::Numpad4 => {
                self.controls.gimbal_mut().nudge(-KEY_GIMBAL_STEP_RAD, 0.0);
                true
            }
            KeyCode::Numpad6 => {
                self.controls.gimbal_mut().nudge(KEY_GIMBAL_STEP_RAD, 0.0);
                true
            }
            KeyCode::Numpad8 => {
                self.controls.gimbal_mut().nudge(0.0, KEY_GIMBAL_STEP_RAD);
                true
            }
            KeyCode::Numpad2 => {
                self.controls.gimbal_mut().nudge(0.0, -KEY_GIMBAL_STEP_RAD);
                true
            }
            KeyCode::Equal if shift && !event.repeat => {
                let _ = self.controls.gimbal_mut().zoom_in();
                true
            }
            KeyCode::Minus if shift && !event.repeat => {
                let _ = self.controls.gimbal_mut().zoom_out();
                true
            }
            KeyCode::NumpadAdd if !event.repeat => {
                let _ = self.controls.gimbal_mut().zoom_in();
                true
            }
            KeyCode::NumpadSubtract if !event.repeat => {
                let _ = self.controls.gimbal_mut().zoom_out();
                true
            }
            KeyCode::KeyR if shift && !event.repeat => {
                self.controls.gimbal_mut().recenter();
                true
            }
            KeyCode::Numpad5 if !event.repeat => {
                self.controls.gimbal_mut().recenter();
                true
            }
            _ => false,
        };
        if handled {
            self.controls.note_operator_activity();
        }
        handled
    }

    /// Advances gimbal quasimode rates, remote-control authority/safety watchdog,
    /// airframe counter-roll stabilization, `AirframeArticulation`, and telemetry broadcast.
    pub(super) fn step_gimbal_and_remote(&mut self, wall_s: f64) {
        let now = web_time::Instant::now();
        let operator_active = self.controls.take_operator_activity();
        let sticks_neutral = self.controls.sticks_neutral();
        if operator_active {
            if let Some(action) = self.remote.safety.on_operator_input(sticks_neutral) {
                self.apply_remote_action(action);
            }
        } else {
            self.remote.safety.tick_operator_neutral(sticks_neutral);
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(server) = &self.remote.server {
            let cmds = server.drain_commands();
            for cmd in cmds {
                if let Some(action) = self.remote.safety.ingest(cmd, now) {
                    self.apply_remote_action(action);
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_pilotage_sidecar();
        if let Some(action) = self.remote.safety.poll_link_loss(now) {
            self.apply_remote_action(action);
        }

        let (remote_pitch_rate, remote_yaw_rate) = self.remote.safety.active_gimbal_rate();
        if self.remote.safety.state() == AuthorityState::Remote
            && (remote_pitch_rate != 0.0 || remote_yaw_rate != 0.0)
        {
            let _ = self.controls.gimbal_mut().integrate_rate(
                remote_pitch_rate,
                remote_yaw_rate,
                wall_s,
            );
        } else {
            let _plan = self.controls.gimbal_mut().step(wall_s);
        }

        let roll_comp = stabilized_counter_roll_rad(&self.flight.display_vehicle_state());
        self.controls.gimbal_mut().set_roll_rad(roll_comp);
        let g = self.controls.gimbal();
        self.flight.set_gimbal_articulation(
            g.pan_rad(),
            g.tilt_rad(),
            g.roll_rad(),
            g.zoom_factor(),
        );

        self.broadcast_remote_telemetry(wall_s);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_pilotage_sidecar(&mut self) {
        let Some(sidecar) = &self.remote.pilotage_sidecar else {
            return;
        };
        if !sidecar.is_connected() {
            return;
        }
        let latest = sidecar.latest_camera_command();
        if latest != self.remote.last_bridge_cmd {
            self.remote.last_bridge_cmd = latest;
            if let Some(cmd) = latest {
                let view = sidecar.effective_view_state();
                let mode = match view.mode {
                    BridgeCameraMode::Fpv => X500CameraMode::Fpv,
                    BridgeCameraMode::Gimbal => X500CameraMode::Gimbal,
                    BridgeCameraMode::Free => X500CameraMode::Chase,
                };
                if self.remote.safety.state() != AuthorityState::HandoverWaitNeutral {
                    let g = self.controls.gimbal_mut();
                    let _ = g.set_pointing(f64::from(cmd.pan_rad), f64::from(cmd.tilt_rad));
                    let _ = g.set_zoom_detent(cmd.zoom_detent as usize);
                    g.set_camera_mode(mode);
                    self.apply_x500_camera_mode(mode);
                }
            }
        }
    }

    fn apply_remote_action(&mut self, action: RemoteActionOutput) {
        match action {
            RemoteActionOutput::NeutralHover => {
                self.controls.gimbal_mut().neutralize_rates();
                self.flight.queue_x500_command(X500Command::ClearRemote);
            }
            RemoteActionOutput::GimbalRate { .. } => {}
            RemoteActionOutput::GimbalPoint { pan_rad, tilt_rad } => {
                let _ = self.controls.gimbal_mut().set_pointing(pan_rad, tilt_rad);
            }
            RemoteActionOutput::GimbalRecenter => {
                self.controls.gimbal_mut().recenter();
            }
            RemoteActionOutput::CameraZoomIn => {
                let _ = self.controls.gimbal_mut().zoom_in();
            }
            RemoteActionOutput::CameraZoomOut => {
                let _ = self.controls.gimbal_mut().zoom_out();
            }
            RemoteActionOutput::CameraZoomSet(detent) => {
                let _ = self.controls.gimbal_mut().set_zoom_detent(detent);
            }
            RemoteActionOutput::CameraMode(mode) => {
                self.controls.gimbal_mut().set_camera_mode(mode);
                self.apply_x500_camera_mode(mode);
            }
            RemoteActionOutput::VelocityNed {
                vel_ned_m_s,
                yaw_rate_rad_s,
            } => {
                self.flight.queue_x500_command(X500Command::VelocityNed {
                    vel_ned_m_s,
                    yaw_rate_rad_s,
                });
            }
            RemoteActionOutput::PositionHold => {
                self.flight.queue_x500_command(X500Command::PositionHold);
            }
            RemoteActionOutput::SetArmed(armed) => {
                self.flight.queue_x500_command(X500Command::SetArmed(armed));
            }
            RemoteActionOutput::Takeoff { alt_agl_m } => {
                self.flight
                    .queue_x500_command(X500Command::Takeoff { alt_agl_m });
            }
            RemoteActionOutput::Land => {
                self.flight.queue_x500_command(X500Command::Land);
            }
        }
    }

    fn broadcast_remote_telemetry(&mut self, wall_s: f64) {
        self.remote.telemetry_age_s += wall_s.max(0.0);
        if self.remote.telemetry_age_s < TELEMETRY_INTERVAL_S {
            return;
        }
        self.remote.telemetry_age_s = 0.0;
        if self.flight.drone_hears_operator() == Some(false) {
            // The radio that carries orders up carries the telemetry down.
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let has_tcp = self
                .remote
                .server
                .as_ref()
                .is_some_and(|s| s.client_count() > 0);
            let has_sidecar = self
                .remote
                .pilotage_sidecar
                .as_ref()
                .is_some_and(SimVideoSidecar::is_connected);
            if !has_tcp && !has_sidecar {
                return;
            }
            let state = self.flight.display_vehicle_state();
            let geo = BodyEllipsoid::WGS84.fixed_to_geodetic(state.position_ecef);
            let local = LocalFrame::at(&geo);
            let vel_ned = local.ecef_to_ned_vector(state.velocity_ecef);
            let fwd_ned = local.ecef_to_ned_vector(state.attitude * DVec3::X);
            let heading_rad = fwd_ned.y.atan2(fwd_ned.x);
            let sim_time_s = self.flight.now().as_seconds();
            if has_tcp && let Some(server) = &self.remote.server {
                let g = self.controls.gimbal();
                let frame = RemoteTelemetry {
                    sim_time_s,
                    armed: self.flight.aviate_armed().unwrap_or(false),
                    authority: self.remote.safety.state().label().to_owned(),
                    lat_deg: geo.lat_rad.to_degrees(),
                    lon_deg: geo.lon_rad.to_degrees(),
                    alt_m: geo.height_m,
                    vel_ned_m_s: [vel_ned.x, vel_ned.y, vel_ned.z],
                    heading_rad,
                    gimbal_pan_rad: g.pan_rad(),
                    gimbal_tilt_rad: g.tilt_rad(),
                    gimbal_zoom_detent: g.zoom_detent(),
                    gimbal_zoom_factor: g.zoom_factor(),
                    camera_mode: g.camera_mode().label().to_ascii_lowercase(),
                };
                server.broadcast_telemetry(&frame);
            }
            if has_sidecar && let Some(sidecar) = &self.remote.pilotage_sidecar {
                let sim_time_ns = (sim_time_s.max(0.0) * 1.0e9) as u64;
                sidecar.send_odometry(BridgeOdometry {
                    x: 0.0,
                    y: 0.0,
                    heading: heading_rad,
                    speed: vel_ned.x.hypot(vel_ned.y),
                    sim_time_ns,
                });
                sidecar.send_navsat(BridgeNavSat {
                    latitude_deg: geo.lat_rad.to_degrees(),
                    longitude_deg: geo.lon_rad.to_degrees(),
                    altitude_m: geo.height_m,
                    sim_time_ns,
                });
            }
        }
    }
}

/// Computes the opposite bank angle in radians so the 3-axis gimbal holds the horizon level.
fn stabilized_counter_roll_rad(state: &sim_core::VehicleState) -> f64 {
    let local = LocalFrame::at(&BodyEllipsoid::WGS84.fixed_to_geodetic(state.position_ecef));
    let right_ned = local.ecef_to_ned_vector(state.attitude * DVec3::Y);
    let down_ned = local.ecef_to_ned_vector(state.attitude * DVec3::Z);
    let roll = right_ned.z.atan2(down_ned.z);
    if roll.is_finite() { -roll } else { 0.0 }
}
