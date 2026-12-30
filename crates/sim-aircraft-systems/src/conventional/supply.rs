//! Early split master and common suction manifold. No integration or display filtering.

use sim_avionics_bay::Signal;
use sim_core::{EngineGauges, MagnetoSwitch, SystemControls};

/// What the electrics of a light single are at one moment, told to installed avionics by name.
///
/// These are the two buses, the battery and the two lines that light the panel. The supply of a
/// single unit is not among them: which unit hangs on which breaker, or is lit by which line, has
/// to come from a source of the wiring.
///
/// Figure 7-7 of 172SPHUS05 feeds the instrument lights from both main buses, ahead of the
/// avionics switch. Assumed are that the dimmer of the avionics' lights hangs there as well, and
/// that the volts behind a dimmer go with its turn. Section 7, interior lighting, has the test
/// switch of the annunciators keep lights of the avionics off by day. That is not in the volts
/// told here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supply {
    /// The main bus, V: none while the battery switch is off, `None` where the engine does not
    /// say how fast the alternator turns.
    pub main_v: Option<f64>,
    /// The bus behind the avionics switch, V: that of the main bus, and none while the switch
    /// is off.
    pub avionics_v: Option<f64>,
    /// The line of the lights in the avionics behind the dimmer marked RADIO LT, V: none while
    /// that is turned down.
    pub radio_light_v: Option<f64>,
    /// The line of the lights in the instruments behind the dimmer marked PANEL LT, V: none
    /// while that is turned down.
    pub panel_light_v: Option<f64>,
    /// The current into the battery, A, negative on discharge. The load behind it is the one
    /// the maintenance manual lists for this model. What the installed avionics draw instead of
    /// its radios is not in it.
    pub battery_a: Option<f64>,
}

impl Supply {
    /// The electrics with the engine and the switches as they are.
    #[must_use]
    pub fn of(gauges: &EngineGauges, sys: &SystemControls) -> Self {
        let switches = sys.auxiliary;
        let dead = Some(0.);
        if !switches.battery {
            return Self {
                main_v: dead,
                avionics_v: dead,
                radio_light_v: dead,
                panel_light_v: dead,
                battery_a: dead,
            };
        }
        let senders = Senders::of(gauges);
        let fed = electrical(sys, senders.rpm, senders.oil_switch());
        let main_v = fed.map(|(volts, _)| volts);
        let behind_dimmer = |percent: f64| {
            if percent > 0. {
                main_v.map(|volts| volts * (percent / 100.))
            } else {
                dead
            }
        };
        Self {
            main_v,
            avionics_v: if switches.avionics { main_v } else { dead },
            radio_light_v: behind_dimmer(switches.radio_light_percent),
            panel_light_v: behind_dimmer(switches.panel_light_percent),
            battery_a: fed.map(|(_, amps)| amps),
        }
    }

    /// The names under which avionics find the values of [`told`](Self::told), in their order.
    #[must_use]
    pub fn signals() -> [Signal; 5] {
        [
            Signal::quantity("elec.bus.main.voltage", "V"),
            Signal::quantity("elec.bus.avionics.voltage", "V"),
            Signal::quantity("elec.battery.current", "A"),
            Signal::quantity("elec.lighting.radio.voltage", "V"),
            Signal::quantity("elec.lighting.panel.voltage", "V"),
        ]
    }

    /// The values of [`signals`](Self::signals).
    #[must_use]
    pub const fn told(&self) -> [Option<f64>; 5] {
        [
            self.main_v,
            self.avionics_v,
            self.battery_a,
            self.radio_light_v,
            self.panel_light_v,
        ]
    }
}

/// What of the engine the electrics and the bank go by, where it has a sender for it.
pub(super) struct Senders {
    /// Crankshaft speed, rpm.
    pub(super) rpm: Option<f64>,
    /// Oil pressure, psi.
    pub(super) oil_psi: Option<f64>,
}

impl Senders {
    pub(super) fn of(gauges: &EngineGauges) -> Self {
        let [engine, ..] = gauges.engines;
        let source = engine.sources;
        let valid = gauges.engine_count > 0;
        Self {
            rpm: super::present(engine.rpm, valid && source.rpm).filter(|n| *n >= 0.),
            oil_psi: super::present(engine.oil_pressure_psi, valid && source.pressure),
        }
    }

    /// The switch in the oil line that runs the hour meter.
    pub(super) fn oil_switch(&self) -> bool {
        self.oil_psi.is_some_and(|psi| psi > 20.)
    }
}

/// MM 37-10-00 pp 209–210 specifies 4.5–5.5 inHg from 1200 rpm through full
/// throttle. Assume linear displacement until the regulator holds mid-band.
/// Each pump can carry the system alone (§7-43, 45). Upstream switches are
/// isolated by check valves, so pressures never add at the tee.
pub(super) fn suction(rpm: Option<f64>, failed: [bool; 2]) -> [Option<f64>; 2] {
    failed.map(|broken| {
        if broken {
            Some(0.)
        } else {
            rpm.map(|n| 5. * (n / 1200.).clamp(0., 1.))
        }
    })
}

/// MM 24-70-00 Tables 1–2, 24 V column. Fixed loads are the battery relay,
/// bus sense, turn coordinator and engine gauges. Assume the higher-power
/// landing lamp, maximum field load, both radios receiving and a powered
/// fan, audio panel, encoder and transponder. Omit unmodelled accessories.
pub(super) fn load(sys: &SystemControls, metering: bool) -> f64 {
    let switches = sys.auxiliary;
    let mut amps = 0.29 + 0.02 + 0.38;
    if !switches.failed_turn_feed {
        amps += 0.27;
    }
    if switches.alternator {
        amps += 0.29 + 1.63;
    }
    if switches.avionics {
        amps += 0.43 + 1.5 + 0.2 + 0.6 + 2. * 0.8;
    }
    if sys.landing_light {
        amps += 7.65;
    }
    if sys.pitot_heat {
        amps += 3.33;
    }
    if sys.starter || sys.magnetos == MagnetoSwitch::Start {
        amps += 86. + 0.85;
    }
    if metering {
        amps += 0.015; // Table note M
    }
    if switches.test {
        amps += 0.35;
    }
    amps
}

/// Available current, not the ammeter reading. §7-29 rates the alternator
/// at 60 A. Interpolate from no useful output at 600 rpm (pack idle) to
/// rated at 1500 rpm, an assumed curve through the §4 charging check.
fn capacity(rpm: f64) -> f64 {
    60. * ((rpm - 600.) / 900.).clamp(0., 1.)
}

/// Bus volts and battery shunt amps, positive into the battery. MM 24-00-00
/// interlocks ALT with BAT. §7-29,34–35 and MM 24-60-01 p 201 give the
/// 24 V battery and 28.5 V regulator. Quasi-static approximation: assume
/// 30 milliohms discharge resistance and 2 A charge acceptance, blending
/// to regulation as that current is reached. No battery depletion model.
pub(super) fn electrical(
    sys: &SystemControls,
    rpm: Option<f64>,
    metering: bool,
) -> Option<(f64, f64)> {
    let switches = sys.auxiliary;
    if !switches.battery {
        return None;
    }
    let available = if switches.alternator {
        capacity(rpm?)
    } else {
        0.
    };
    let current = (available - load(sys, metering)).min(2.);
    let voltage = 24. + current.min(0.) * 0.03 + current.max(0.) * (28.5 - 24.) / 2.;
    Some((voltage, current))
}
