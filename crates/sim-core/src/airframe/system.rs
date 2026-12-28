use super::CanopyOpening;
use crate::instrument_panel::MAX_ENGINES;

/// The ignition switch of a piston engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagnetoSwitch {
    /// Neither magneto: no spark.
    Off = 0,
    /// Left magneto only.
    Left = 1,
    /// Right magneto only.
    Right = 2,
    /// Both magnetos.
    Both = 3,
    /// Both magnetos with the starter engaged, as the key held past `Both`.
    Start,
}

/// How the engine sits when the block first runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineStartMode {
    /// Shut down, under [`SystemControls::cold_and_dark`]: a piston engine
    /// starts at 0 RPM and has to be started.
    ColdAndDark,
    /// Already running, under [`SystemControls::running_defaults`].
    Running,
}

/// What the block reads of an engine after each step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EngineStatus {
    /// Whether the engine is making power.
    pub running: bool,
    /// Speed of its propeller, RPM; zero for an aircraft with none.
    pub propeller_rpm: f64,
}

/// The operator controls beyond the flight controls, latched by the block and
/// applied on every step. A control the loaded aircraft lacks does nothing, so
/// one set of controls fits a piston aeroplane and an electric trainer alike.
///
/// Broadcast commands reach every engine when the corresponding per-engine
/// override (`starter_engines`, `fuel_cutoff_engines`) is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemControls {
    /// The ignition switch.
    pub magnetos: MagnetoSwitch,
    /// Engages the starter independently of the ignition switch.
    pub starter: bool,
    /// Optional per-engine starter flags `[engine_0..engine_3]`. When `None`, every engine
    /// follows `starter` (or [`MagnetoSwitch::Start`]).
    pub starter_engines: Option<[bool; MAX_ENGINES]>,
    /// Mixture lever, 0 (idle cutoff) to 1 (full rich).
    pub mixture_norm: f64,
    /// Propeller lever, 0 (coarse) to 1 (fine).
    pub prop_pitch_norm: f64,
    /// Shuts the fuel off. JSBSim has a cutoff property only for turbines, so
    /// on a piston engine this acts as the mixture at idle cutoff.
    pub fuel_cutoff: bool,
    /// Optional per-engine fuel cutoff flags `[engine_0..engine_3]`. When `None`, every engine
    /// follows `fuel_cutoff`. On piston engines without a cutoff property, a `true` entry forces
    /// that engine's mixture command to `0.0`.
    pub fuel_cutoff_engines: Option<[bool; MAX_ENGINES]>,
    /// Flap lever, 0 (up) to 1 (full).
    pub flaps_norm: f64,
    /// Closes the hydraulic flap selector valve (`CLOSED` detent), holding
    /// the flaps at their current extension regardless of `flaps_norm`.
    pub flap_valve_closed: bool,
    /// Three-axis cockpit trim tabs `[aileron_trim, elevator_trim, rudder_trim]` in `-1..=1`.
    pub trim_norm: [f64; 3],
    /// Optional independent left/right throttle overrides `[left, right]` in `0..=1`.
    /// When `None`, both engines track the primary throttle input.
    pub throttle_split: Option<[f64; 2]>,
    /// Optional independent left/right mixture overrides `[left, right]` in `0..=1`.
    pub mixture_split: Option<[f64; 2]>,
    /// Optional independent left/right propeller governor overrides `[left, right]` in `0..=1`.
    pub prop_pitch_split: Option<[f64; 2]>,
    /// Propeller full-feathering switches `[engine_0, engine_1]`, engines counted from port.
    pub prop_feather: [bool; 2],
    /// Extra propeller full-feathering switches `[engine_2, engine_3]` on 3- and 4-engine aircraft.
    pub prop_feather_extra: [bool; 2],
    /// Left and right hydraulic coolant-radiator exit flap openings `[left, right]` in `0..=1`.
    pub coolant_flap_norm: [f64; 2],
    /// Left and right electric oil-cooler shutter openings `[left, right]` in `0..=1`.
    pub oil_shutter_norm: [f64; 2],
    /// Gear lever.
    pub gear_down: bool,
    /// Landing light switch (`true` on, `false` off).
    pub landing_light: bool,
    /// Both wheel brakes, 0 (off) to 1 (full).
    pub wheel_brake_norm: f64,
    /// Pitot-tube electric heater switch.
    pub pitot_heat: bool,
    /// Carburetor / induction hot air selector.
    pub carb_heat: bool,
    /// Airframe & propeller de-ice system switch.
    pub deice_active: bool,
    /// Engages the yaw damper, on aircraft whose flight controls have one.
    pub yaw_damper: bool,
    /// Normalized glove box opening, shut at zero.
    pub glove_box_norm: f64,
    /// Auxiliary instrument controls, independent of ignition.
    pub auxiliary: crate::analog::auxiliary::Switches,
    /// The canopy's hatch and side windows. The flight model takes no drag or
    /// noise from an open canopy; this is what the airframe is drawn with.
    pub canopy: CanopyOpening,
}

impl SystemControls {
    /// Feathers or unfeathers the outermost propeller on one side of an aircraft with `engines`.
    pub const fn toggle_outer_feather(&mut self, starboard: bool, engines: usize) {
        let ([e0, e1], [e2, e3]) = (self.prop_feather, self.prop_feather_extra);
        match (starboard, engines) {
            (false, _) => self.prop_feather = [!e0, e1],
            (true, 0..=2) => self.prop_feather = [e0, !e1],
            (true, 3) => self.prop_feather_extra = [!e2, e3],
            (true, _) => self.prop_feather_extra = [e2, !e3],
        }
    }

    /// Everything set for flight: both magnetos, full rich, fine pitch, gear
    /// down, landing light on, brakes and flaps off, normal automatic cooling flaps.
    pub const fn running_defaults() -> Self {
        Self {
            magnetos: MagnetoSwitch::Both,
            starter: false,
            starter_engines: None,
            mixture_norm: 1.0,
            prop_pitch_norm: 1.0,
            fuel_cutoff: false,
            fuel_cutoff_engines: None,
            flaps_norm: 0.0,
            flap_valve_closed: false,
            trim_norm: [0.0; 3],
            throttle_split: None,
            mixture_split: None,
            prop_pitch_split: None,
            prop_feather: [false; 2],
            prop_feather_extra: [false; 2],
            coolant_flap_norm: [0.20; 2],
            oil_shutter_norm: [0.20; 2],
            gear_down: true,
            landing_light: true,
            wheel_brake_norm: 0.0,
            pitot_heat: false,
            carb_heat: false,
            deice_active: false,
            yaw_damper: true,
            glove_box_norm: 0.0,
            auxiliary: crate::analog::auxiliary::Switches::new(true),
            canopy: CanopyOpening {
                hatch: 0.0,
                side_windows: [0.0; 2],
            },
        }
    }

    /// An aircraft parked and shut down: ignition off, idle cutoff, fuel off,
    /// landing light off, cooling flaps closed, brakes set.
    pub const fn cold_and_dark() -> Self {
        Self {
            magnetos: MagnetoSwitch::Off,
            mixture_norm: 0.0,
            fuel_cutoff: true,
            coolant_flap_norm: [0.0; 2],
            oil_shutter_norm: [0.0; 2],
            landing_light: false,
            wheel_brake_norm: 1.0,
            yaw_damper: false,
            auxiliary: crate::analog::auxiliary::Switches::new(false),
            canopy: CanopyOpening {
                hatch: 0.0,
                side_windows: [0.0; 2],
            },
            ..Self::running_defaults()
        }
    }

    /// The same controls limited to their valid ranges; NaN becomes the
    /// lever's lower stop.
    #[must_use]
    pub fn clamped(self) -> Self {
        let lever = |v: f64| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        let sym = |v: f64| if v.is_nan() { 0.0 } else { v.clamp(-1.0, 1.0) };
        Self {
            glove_box_norm: lever(self.glove_box_norm),
            mixture_norm: lever(self.mixture_norm),
            prop_pitch_norm: lever(self.prop_pitch_norm),
            flaps_norm: lever(self.flaps_norm),
            trim_norm: self.trim_norm.map(sym),
            throttle_split: self.throttle_split.map(|pair| pair.map(lever)),
            mixture_split: self.mixture_split.map(|pair| pair.map(lever)),
            prop_pitch_split: self.prop_pitch_split.map(|pair| pair.map(lever)),
            coolant_flap_norm: self.coolant_flap_norm.map(lever),
            oil_shutter_norm: self.oil_shutter_norm.map(lever),
            wheel_brake_norm: lever(self.wheel_brake_norm),
            canopy: CanopyOpening {
                hatch: lever(self.canopy.hatch),
                side_windows: self.canopy.side_windows.map(lever),
            },
            ..self
        }
    }
}

#[cfg(test)]
mod tests;
