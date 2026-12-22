//! Blade-element-momentum (BEM) rotor model for the Holybro X500 V2 quadrotor,
//! backed by `mbd_aero::RotorBemAero` so thrust, induced inflow, H-force drag,
//! reaction torque, and airframe parasitic drag couple live to ambient air
//! density, viscosity, sound speed, wind, and body angular rate.

use aviate_xil_direct::DirectActuatorCmd;
use glam::DVec3;
use mbd_aero::{LinkFlow, RotorBemAero, RotorBemNumerics, RotorBemParams, RotorState};
use mbd_core::{AmbientGas, GasComposition};
use sim_core::ThrusterWrench;

use super::{
    Rotor, RotorLayout, RotorSpin, X500_MAX_SPEED_RAD_S, X500_MOMENT_CONSTANT_M,
    X500_MOTOR_CONSTANT,
};
use crate::AviateBridgeError;

/// Sourced Holybro X500 V2 10x4.5 in (1045) propeller outer radius, m.
pub const X500_PROP_RADIUS_M: f64 = 0.127;
/// Estimated spinner/hub cutout radius, m.
pub const X500_HUB_RADIUS_M: f64 = 0.015;
/// Mean blade chord of a 1045 multirotor propeller, m.
pub const X500_BLADE_CHORD_M: f64 = 0.022;
/// Geometric blade twist at the hub cutout, rad (~22 deg).
pub const X500_ROOT_PITCH_RAD: f64 = 0.384;
/// Geometric blade twist at the tip, rad (~10 deg).
pub const X500_TIP_PITCH_RAD: f64 = 0.175;
/// Representative flat-plate parasitic drag area `Cd * A` of X500 frame, battery, and gimbal, m^2.
pub const X500_BODY_CDA_M2: f64 = 0.08;
/// Nominal hover thrust fraction matching Aviate's `QuadXMixerX500`.
const X500_HOVER_NORM_THRUST: f64 = 0.5929;
/// Sea-level static pressure used to anchor the hover trim ratio, Pa.
const ISA_SEA_LEVEL_PA: f64 = 101_325.0;
/// Sea-level static temperature used to anchor the hover trim ratio, K.
const ISA_SEA_LEVEL_K: f64 = 288.15;
/// Maximum Cheeseman-Bennett ground-effect thrust multiplier.
const MAX_GROUND_EFFECT_MULT: f64 = 1.25;

/// Live aerodynamic environment sampled at the X500 airframe for one physics step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct X500AirState {
    /// Ambient gas density, pressure, temperature, viscosity, and sound speed.
    pub ambient: AmbientGas,
    /// Airframe velocity relative to the local air mass, in body FRD axes (m/s).
    pub velocity_air_body_m_s: DVec3,
    /// Airframe angular rate relative to the air mass, in body FRD axes (rad/s).
    pub angular_rate_body_rad_s: DVec3,
    /// Optional height of the rotor plane above ground for Cheeseman-Bennett ground effect, m.
    pub height_agl_m: Option<f64>,
}

impl X500AirState {
    /// Standard ICAO sea-level still air, out of ground effect.
    #[must_use]
    pub fn sea_level_still() -> Self {
        let ambient = AmbientGas::from_state_and_composition(
            ISA_SEA_LEVEL_PA,
            ISA_SEA_LEVEL_K,
            GasComposition::earth_dry_air(),
        )
        .unwrap_or(AmbientGas::VACUUM);
        Self {
            ambient,
            velocity_air_body_m_s: DVec3::ZERO,
            angular_rate_body_rad_s: DVec3::ZERO,
            height_agl_m: None,
        }
    }
}

/// Quadrotor propulsion plant pairing [`RotorLayout::x500`] geometry with four
/// `mbd_aero::RotorBemAero` disks calibrated to Aviate's sea-level hover trim.
#[derive(Debug, Clone, PartialEq)]
pub struct X500BemPlant {
    layout: RotorLayout,
    disks: [RotorBemAero; 4],
    thrust_scale: f64,
    torque_scale: f64,
    body_cda_m2: f64,
}

impl X500BemPlant {
    /// Constructs an X500 BEM rotor plant anchored so sea-level still-air hover
    /// matches `QuadXMixerX500`'s `motor_constant * omega^2` thrust and reaction
    /// torque while preserving full BEM inflow, density, H-force, and rate coupling.
    pub fn new() -> Result<Self, AviateBridgeError> {
        let layout = RotorLayout::x500();
        let rotors = layout.rotors();
        let disk_at = |idx: usize| -> Result<RotorBemAero, AviateBridgeError> {
            let rotor = rotors
                .get(idx)
                .copied()
                .ok_or(AviateBridgeError::RotorCountMismatch {
                    commanded: idx.wrapping_add(1),
                    fitted: rotors.len(),
                })?;
            build_bem_disk(&rotor).map_err(|_| AviateBridgeError::DirectNonFinite {
                field: "x500_bem_params",
            })
        };
        let disks = [disk_at(0)?, disk_at(1)?, disk_at(2)?, disk_at(3)?];
        let sea_level = X500AirState::sea_level_still();
        let hover_omega = X500_MAX_SPEED_RAD_S * X500_HOVER_NORM_THRUST.sqrt();
        let flow = LinkFlow {
            velocity_air_link_m_s: DVec3::ZERO,
            angular_rate_link_rad_s: DVec3::ZERO,
            ambient: sea_level.ambient,
            controls: &[],
        };
        let hover_state = RotorState {
            omega_rad_s: hover_omega,
            ..RotorState::default()
        };
        let [ref ref_disk_model, ..] = disks;
        let ref_disk = ref_disk_model
            .evaluate_state(&flow, &hover_state)
            .map_err(|_| AviateBridgeError::DirectNonFinite {
                field: "x500_bem_hover_ref",
            })?;
        let target_thrust = X500_MOTOR_CONSTANT * hover_omega * hover_omega;
        let target_torque = X500_MOMENT_CONSTANT_M * target_thrust;
        let ref_thrust = (-ref_disk.aero.force_link_n.z).max(1e-9);
        let ref_torque = ref_disk.aero.moment_ref_link_nm.z.abs().max(1e-9);
        Ok(Self {
            layout,
            disks,
            thrust_scale: target_thrust / ref_thrust,
            torque_scale: target_torque / ref_torque,
            body_cda_m2: X500_BODY_CDA_M2,
        })
    }

    /// Underlying rotor hub layout in Aviate lane order.
    #[must_use]
    pub const fn layout(&self) -> &RotorLayout {
        &self.layout
    }

    /// Last rotor shaft speeds implied by a force-normalised [`DirectActuatorCmd`], rad/s.
    #[must_use]
    pub fn rotor_speeds_rad_s(&self, command: &DirectActuatorCmd) -> [f64; 4] {
        if !command.armed {
            return [0.0; 4];
        }
        let mut speeds = [0.0; 4];
        for (idx, speed) in speeds.iter_mut().enumerate() {
            let norm = f64::from(command.outputs.get(idx).copied().unwrap_or(0.0)).clamp(0.0, 1.0);
            *speed = X500_MAX_SPEED_RAD_S * norm.sqrt();
        }
        speeds
    }

    /// Evaluates four rotor BEM wrenches plus one airframe parasitic drag wrench
    /// for `command` flying in `air`.
    pub fn evaluate_direct_wrenches(
        &self,
        command: &DirectActuatorCmd,
        air: &X500AirState,
    ) -> Result<Vec<ThrusterWrench>, AviateBridgeError> {
        let mut out = Vec::with_capacity(5);
        let ground_mult = cheeseman_bennett_factor(air.height_agl_m);
        if !command.armed {
            for rotor in self.layout.rotors() {
                out.push(rotor.wrench(0.0));
            }
        } else {
            let active = usize::from(command.count);
            if active != self.disks.len() {
                return Err(AviateBridgeError::RotorCountMismatch {
                    commanded: active,
                    fitted: self.disks.len(),
                });
            }
            let flow = LinkFlow {
                velocity_air_link_m_s: air.velocity_air_body_m_s,
                angular_rate_link_rad_s: air.angular_rate_body_rad_s,
                ambient: air.ambient,
                controls: &[],
            };
            for (idx, disk) in self.disks.iter().enumerate() {
                let norm =
                    f64::from(command.outputs.get(idx).copied().unwrap_or(0.0)).clamp(0.0, 1.0);
                let omega_rad_s = X500_MAX_SPEED_RAD_S * norm.sqrt();
                let res = disk
                    .evaluate_state(
                        &flow,
                        &RotorState {
                            omega_rad_s,
                            ..RotorState::default()
                        },
                    )
                    .map_err(|_| AviateBridgeError::DirectNonFinite {
                        field: "x500_bem_step",
                    })?;
                let force_body_n = DVec3::new(
                    res.aero.force_link_n.x * self.thrust_scale,
                    res.aero.force_link_n.y * self.thrust_scale,
                    res.aero.force_link_n.z * self.thrust_scale * ground_mult,
                );
                let moment_body_nm = res.aero.moment_ref_link_nm * self.torque_scale;
                out.push(ThrusterWrench {
                    application_point_body_m: disk.params().hub_position_body_m,
                    force_body_n,
                    moment_body_nm,
                });
            }
        }
        let speed = air.velocity_air_body_m_s.length();
        if air.ambient.density_kg_m3 > 0.0 && speed > 0.0 {
            let q_cda = 0.5 * air.ambient.density_kg_m3 * self.body_cda_m2 * speed;
            out.push(ThrusterWrench {
                application_point_body_m: DVec3::ZERO,
                force_body_n: -q_cda * air.velocity_air_body_m_s,
                moment_body_nm: DVec3::ZERO,
            });
        }
        Ok(out)
    }
}

/// Builds the `mbd_aero::RotorBemParams` corresponding to one X500 `Rotor`.
#[must_use]
pub fn x500_bem_params(rotor: &Rotor) -> RotorBemParams {
    RotorBemParams {
        radius_m: X500_PROP_RADIUS_M,
        hub_radius_m: X500_HUB_RADIUS_M,
        blade_count: 2,
        chord_m: X500_BLADE_CHORD_M,
        root_pitch_rad: X500_ROOT_PITCH_RAD,
        tip_pitch_rad: X500_TIP_PITCH_RAD,
        cl_alpha: 5.5,
        cl_max: 1.25,
        cd0_high_re: 0.022,
        low_re_drag_factor: 1.5,
        critical_tip_mach: 0.65,
        coaxial_interference_factor: 1.0,
        rotation_direction: match rotor.spin {
            RotorSpin::CounterClockwise => 1.0,
            RotorSpin::Clockwise => -1.0,
        },
        hub_position_body_m: rotor.position_body_m,
        shaft_axis_body: DVec3::NEG_Z,
        radial_stations: 12,
        omega_channel: 0,
        collective_channel: None,
        cyclic_lat_channel: None,
        cyclic_lon_channel: None,
        numerics: RotorBemNumerics::DEFAULT,
    }
}

fn build_bem_disk(rotor: &Rotor) -> Result<RotorBemAero, mbd_core::MbdError> {
    RotorBemAero::new(x500_bem_params(rotor))
}

fn cheeseman_bennett_factor(height_agl_m: Option<f64>) -> f64 {
    let Some(h) = height_agl_m else {
        return 1.0;
    };
    if !h.is_finite() || h <= 0.0 || h > 4.0 * X500_PROP_RADIUS_M {
        return 1.0;
    }
    let ratio = X500_PROP_RADIUS_M / (4.0 * h.max(0.5 * X500_PROP_RADIUS_M));
    let denom = (1.0 - ratio * ratio).max(1.0 / MAX_GROUND_EFFECT_MULT);
    (1.0 / denom).clamp(1.0, MAX_GROUND_EFFECT_MULT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed_uniform(norm: f32) -> DirectActuatorCmd {
        DirectActuatorCmd {
            armed: true,
            count: 4,
            outputs: [norm; 16],
            ..DirectActuatorCmd::default()
        }
    }

    #[test]
    fn bem_plant_matches_hover_trim_and_reacts_to_air_and_climb() {
        let plant = X500BemPlant::new().unwrap();
        let sea = X500AirState::sea_level_still();
        let hover = armed_uniform(X500_HOVER_NORM_THRUST as f32);
        let wrenches = plant.evaluate_direct_wrenches(&hover, &sea).unwrap();
        let total_f: DVec3 = wrenches.iter().map(|w| w.force_body_n).sum();
        let expected_n =
            4.0 * X500_MOTOR_CONSTANT * (X500_MAX_SPEED_RAD_S.powi(2)) * X500_HOVER_NORM_THRUST;
        assert!(
            (total_f.z + expected_n).abs() < 0.05,
            "hover thrust mismatch: {total_f:?} vs {expected_n}"
        );
        let total_m: DVec3 = wrenches
            .iter()
            .map(|w| w.application_point_body_m.cross(w.force_body_n) + w.moment_body_nm)
            .sum();
        assert!(
            total_m.length() < 1e-9,
            "equal hover unbalanced: {total_m:?}"
        );

        // High altitude thinner air reduces thrust at identical motor command.
        let mut thin = sea;
        thin.ambient.density_kg_m3 *= 0.7;
        let thin_f: DVec3 = plant
            .evaluate_direct_wrenches(&hover, &thin)
            .unwrap()
            .iter()
            .map(|w| w.force_body_n)
            .sum();
        assert!(thin_f.z > total_f.z, "thin air must reduce upward thrust");

        // Climbing upward (-Z velocity) reduces axial thrust via BEM inflow.
        let mut climb = sea;
        climb.velocity_air_body_m_s = DVec3::new(0.0, 0.0, -4.0);
        let climb_f: DVec3 = plant
            .evaluate_direct_wrenches(&hover, &climb)
            .unwrap()
            .iter()
            .map(|w| w.force_body_n)
            .sum();
        assert!(
            climb_f.z > total_f.z,
            "climb inflow must reduce upward thrust"
        );

        // Forward airspeed produces opposing drag (-X) from H-force + parasitic body drag.
        let mut fwd = sea;
        fwd.velocity_air_body_m_s = DVec3::new(10.0, 0.0, 0.0);
        let fwd_f: DVec3 = plant
            .evaluate_direct_wrenches(&hover, &fwd)
            .unwrap()
            .iter()
            .map(|w| w.force_body_n)
            .sum();
        assert!(
            fwd_f.x < -1.0,
            "expected opposing drag in forward flight: {fwd_f:?}"
        );

        // Ground effect near the surface boosts upward thrust gently.
        let mut ige = sea;
        ige.height_agl_m = Some(0.20);
        let ige_f: DVec3 = plant
            .evaluate_direct_wrenches(&hover, &ige)
            .unwrap()
            .iter()
            .map(|w| w.force_body_n)
            .sum();
        assert!(
            ige_f.z < total_f.z,
            "ground effect must boost upward thrust"
        );
    }
}
