//! The flown aircraft's instrument-pack gauges as mechanisms and dials: each
//! pack instrument's pressure capsules, aneroids, drag cups and second-order
//! needle (the pack's `NeedleSpec`) stepped on the readings it is plumbed to.
//! What each mechanism then shows is fed to Indicate as the panel's state, and
//! Indicate's analog dials pose the pointers the airframe model draws, so the
//! mechanism owns lag and instrument error and Indicate owns the scale.

use mbd_airdata::{DialUnit, impact_pressure_from_cas_pa};
use sim_core::{AirframeArticulation, InstrumentNeedles};
use sim_indicate::{AirDataSample, GaugeIndications, PanelDials};
use syspack::{InstrumentKindSpec, InstrumentMechanism, InstrumentPackDocument, SourceBinding};
use tracing::warn;

#[cfg(test)]
mod tests;

/// What the gauges read this step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaugeInputs {
    /// Pitot total and sensed static pressure `[total, static]`, Pa; `None`
    /// where there is no air to sense.
    pub pitot_static_pa: Option<[f64; 2]>,
    /// The altimeter setting dialled into the Kollsman window, hPa: the one
    /// the head-up display's altitude also uses.
    pub altimeter_setting_hpa: Option<f64>,
    /// Manifold pressure per engine, Pa.
    pub manifold_pressure_pa: [f64; 2],
    /// Crankshaft speed per engine, rpm.
    pub engine_rpm: [f64; 2],
}

impl GaugeInputs {
    /// Readings from the sensed air data and the plant's engines. The total head
    /// reads true while the static holes sense the position error, so the
    /// airspeed indicator shows the same indicated airspeed as the head-up display.
    pub fn sense(air: Option<&AirDataSample>, art: &AirframeArticulation) -> Self {
        let pitot_static_pa = air.and_then(|air| {
            let static_pa = air.static_pressure_pa?;
            let total_pa = static_pa + impact_pressure_from_cas_pa(air.calibrated_airspeed_m_s());
            let sensed = total_pa - impact_pressure_from_cas_pa(air.indicated_airspeed_m_s());
            Some([total_pa, sensed])
        });
        let right = art.engine_right_gauges;
        Self {
            pitot_static_pa,
            altimeter_setting_hpa: air.and_then(|air| air.altimeter_setting_hpa),
            manifold_pressure_pa: [art.manifold_pressure_pa, right.manifold_pressure_pa],
            engine_rpm: [art.engine_rpm, right.engine_rpm],
        }
    }
}

/// What a gauge is plumbed or wired to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    PitotStatic,
    ManifoldPressure(usize),
    Rpm(usize),
}

#[derive(Debug, Clone)]
struct Gauge {
    source: Source,
    unit: DialUnit,
    mechanism: InstrumentMechanism,
}

/// The panel's gauges, the dials Indicate draws them on, and their pointers.
#[derive(Debug, Clone, Default)]
pub struct PanelGauges {
    gauges: Vec<Gauge>,
    dials: PanelDials,
    needles: InstrumentNeedles,
}

fn source_of(binding: SourceBinding) -> Option<Source> {
    match binding {
        SourceBinding::PitotStatic { .. } => Some(Source::PitotStatic),
        SourceBinding::Engine { index, quantity } => {
            let engine = usize::from(index);
            match quantity.as_str() {
                "manifold_pressure" if engine < 2 => Some(Source::ManifoldPressure(engine)),
                "rpm" if engine < 2 => Some(Source::Rpm(engine)),
                _ => None,
            }
        }
        SourceBinding::System { .. } => None,
    }
}

fn dial_unit(kind: &InstrumentKindSpec) -> DialUnit {
    let units = match kind {
        InstrumentKindSpec::Airspeed { units, .. }
        | InstrumentKindSpec::Altimeter { units, .. }
        | InstrumentKindSpec::VerticalSpeed { units, .. }
        | InstrumentKindSpec::PressureGauge { units, .. }
        | InstrumentKindSpec::Tachometer { units, .. } => *units,
    };
    DialUnit::from(units)
}

impl PanelGauges {
    /// The gauges of `pack`'s layout; an instrument whose source the aircraft
    /// does not publish is left out and its dial shows no value.
    pub fn for_pack(pack: Option<&InstrumentPackDocument>) -> Self {
        let Some(pack) = pack else {
            return Self::default();
        };
        let mut gauges = Vec::new();
        for place in &pack.layout {
            let Some(spec) = pack.instrument(&place.instrument) else {
                continue;
            };
            let Some(source) = SourceBinding::parse(&spec.source).and_then(source_of) else {
                continue;
            };
            match spec.mechanism() {
                Ok(mechanism) => gauges.push(Gauge {
                    source,
                    unit: dial_unit(&spec.kind),
                    mechanism,
                }),
                Err(err) => warn!(instrument = %spec.id, error = %err, "gauge has no mechanism"),
            }
        }
        let (dials, refused) = PanelDials::from_pack(pack);
        for err in refused {
            warn!(error = %err, "instrument has no dial");
        }
        Self {
            gauges,
            dials,
            needles: InstrumentNeedles::default(),
        }
    }

    /// Settles every capsule and needle on `inputs`, as after a jump in time.
    pub fn settle(&mut self, inputs: &GaugeInputs) {
        for gauge in &mut self.gauges {
            gauge.settle(inputs);
        }
        self.step(0.0, inputs);
    }

    /// Advances every gauge `dt_s` on `inputs` and poses the dials on what
    /// the gauges then show.
    pub fn step(&mut self, dt_s: f64, inputs: &GaugeInputs) {
        let mut shown = GaugeIndications {
            engine_count: 2,
            ..GaugeIndications::default()
        };
        for gauge in &mut self.gauges {
            gauge.step(dt_s, inputs, &mut shown);
        }
        let state = shown.resolve();
        let mut needles = InstrumentNeedles::default();
        for (slot, _, pose) in self.dials.poses(&state) {
            for (hand, pointer) in pose.pointers.iter().enumerate() {
                needles.set(slot, hand, f64::from(pointer.angle_rad));
                needles.set_visible(slot, hand, pointer.visible);
            }
        }
        self.needles = needles;
    }

    /// The dials of the panel.
    #[cfg(test)]
    #[must_use]
    pub const fn dials(&self) -> &PanelDials {
        &self.dials
    }

    /// The pointer poses, by `(layout slot, hand)`.
    #[must_use]
    pub const fn needles(&self) -> InstrumentNeedles {
        self.needles
    }
}

impl Gauge {
    fn settle(&mut self, inputs: &GaugeInputs) {
        let at = |pair: [f64; 2], i: usize| pair.get(i).copied().unwrap_or(0.0);
        match (&mut self.mechanism, self.source) {
            (InstrumentMechanism::Airspeed(asi), Source::PitotStatic) => {
                if let Some([total, sensed]) = inputs.pitot_static_pa {
                    asi.reset(total, sensed);
                }
            }
            (InstrumentMechanism::Altimeter(alt), Source::PitotStatic) => {
                if let Some(hpa) = inputs.altimeter_setting_hpa {
                    alt.set_kollsman(hpa * 100.0);
                }
                if let Some([_, sensed]) = inputs.pitot_static_pa {
                    alt.reset(sensed);
                }
            }
            (InstrumentMechanism::VerticalSpeed(vsi), Source::PitotStatic) => {
                if let Some([_, sensed]) = inputs.pitot_static_pa {
                    vsi.reset(sensed);
                }
            }
            (InstrumentMechanism::PressureGauge(g), Source::ManifoldPressure(e)) => {
                g.reset(at(inputs.manifold_pressure_pa, e));
            }
            (InstrumentMechanism::Tachometer(t), Source::Rpm(e)) => {
                t.reset(at(inputs.engine_rpm, e));
            }
            _ => {}
        }
    }

    /// Steps the mechanism and records what it shows, in SI.
    fn step(&mut self, dt_s: f64, inputs: &GaugeInputs, shown: &mut GaugeIndications) {
        let at = |pair: [f64; 2], i: usize| pair.get(i).copied().unwrap_or(0.0);
        let unit = self.unit;
        let si = |value: f64| unit.to_si(value);
        match (&mut self.mechanism, self.source) {
            (InstrumentMechanism::Airspeed(asi), Source::PitotStatic) => {
                shown.airspeed_m_s = inputs
                    .pitot_static_pa
                    .map(|[total, sensed]| si(asi.step(dt_s, total, sensed).indicated));
            }
            (InstrumentMechanism::Altimeter(alt), Source::PitotStatic) => {
                if let Some(hpa) = inputs.altimeter_setting_hpa {
                    alt.set_kollsman(hpa * 100.0);
                }
                if let Some([_, sensed]) = inputs.pitot_static_pa {
                    let reading = alt.step(dt_s, sensed);
                    shown.altitude_m = Some(si(reading.indicated));
                    shown.altimeter_setting_hpa = Some(reading.kollsman_pa / 100.0);
                }
            }
            (InstrumentMechanism::VerticalSpeed(vsi), Source::PitotStatic) => {
                shown.vertical_speed_m_s = inputs
                    .pitot_static_pa
                    .map(|[_, sensed]| si(vsi.step(dt_s, sensed).indicated));
            }
            (InstrumentMechanism::PressureGauge(g), Source::ManifoldPressure(e)) => {
                let pa = si(g.step(dt_s, at(inputs.manifold_pressure_pa, e)).indicated);
                if let Some(engine) = shown.engines.get_mut(e) {
                    engine.manifold_pressure_pa = Some(pa);
                }
            }
            (InstrumentMechanism::Tachometer(t), Source::Rpm(e)) => {
                let rpm = si(t.step(dt_s, at(inputs.engine_rpm, e)).indicated);
                if let Some(engine) = shown.engines.get_mut(e) {
                    engine.rpm = Some(rpm);
                }
            }
            _ => {}
        }
    }
}
