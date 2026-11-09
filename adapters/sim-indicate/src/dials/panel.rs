//! A pack's whole panel of dials, and the state its mechanisms feed them.

use indicate_instrument_analog::{DialPose, DialReading};
use indicate_instrument_state::{
    AirData, AircraftState, AltitudeClass, AltitudeDeclaration, EngineGroup, EngineSample,
    EngineSamples, EstimateQuality, FreshnessPolicy, PanelData, Stamped, ValidFlags, resolve,
};
use syspack::InstrumentPackDocument;

use super::{DialError, DialSource};

/// Engines a panel's gauges can read: a twin's two and room for four.
pub const PANEL_ENGINES: usize = 4;

/// One engine's gauge readings.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EngineGauges {
    /// Manifold absolute pressure under the needle, Pa.
    pub manifold_pressure_pa: Option<f64>,
    /// Engine speed under the needle, rpm.
    pub rpm: Option<f64>,
}

/// What a panel's mechanisms show this instant, in SI: the values under
/// their needles after lag and instrument error, which the dials paint
/// without filtering again. `None` is an instrument with nothing to show.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GaugeIndications {
    /// The airspeed indicator, m/s.
    pub airspeed_m_s: Option<f64>,
    /// The rate-of-climb indicator, m/s.
    pub vertical_speed_m_s: Option<f64>,
    /// The altimeter, m above its setting's datum.
    pub altitude_m: Option<f64>,
    /// The altimeter's Kollsman setting, hPa.
    pub altimeter_setting_hpa: Option<f64>,
    /// Engine gauges in panel order, engine 1 first.
    pub engines: [EngineGauges; PANEL_ENGINES],
    /// How many entries of `engines` the aircraft has.
    pub engine_count: u8,
}

/// Indicate's state for a panel's gauges and the engine samples beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaugeState {
    /// The resolved state.
    pub data: PanelData,
    /// One sample per engine, in panel order.
    samples: [EngineSample; PANEL_ENGINES],
    count: usize,
}

impl GaugeState {
    /// The engine samples, as Indicate's dials read them.
    #[must_use]
    pub fn engines(&self) -> EngineSamples<'_> {
        EngineSamples::Slice(self.samples.get(..self.count).unwrap_or(&[]))
    }
}

impl GaugeIndications {
    /// The gauges as Indicate's input state: air data, a barometric
    /// indicated altitude and the engine group, each fresh this instant.
    #[must_use]
    pub fn state(&self) -> AircraftState {
        let fresh = |present: bool| if present { Some(0.0) } else { None };
        let air = AirData {
            ias_mps: self.airspeed_m_s.map(|v| v as f32),
            baro_setting_hpa: self.altimeter_setting_hpa.map(|v| v as f32),
            tas_mps: None,
            vsi_mps: self.vertical_speed_m_s.map(|v| v as f32),
        };
        let has_air =
            air.ias_mps.is_some() || air.vsi_mps.is_some() || air.baro_setting_hpa.is_some();
        let count = self.engine_count();
        AircraftState {
            air: Stamped {
                data: has_air.then_some(air),
                age_ms: fresh(has_air),
            },
            altitude: AltitudeDeclaration {
                reference_class: AltitudeClass::BaroIndicated,
                sample_m: self.altitude_m.map(|m| m as f32),
                ..AltitudeDeclaration::default()
            },
            engine: Stamped {
                data: (count > 0).then_some(EngineGroup {
                    count: u16::try_from(count).unwrap_or(0),
                    fault: None,
                }),
                age_ms: fresh(count > 0),
            },
            quality: EstimateQuality::Good,
            valid: ValidFlags::default(),
            ..AircraftState::default()
        }
    }

    fn engine_count(&self) -> usize {
        usize::from(self.engine_count).min(PANEL_ENGINES)
    }

    /// The engine samples the engine group's header counts.
    #[must_use]
    pub fn engine_samples(&self) -> [EngineSample; PANEL_ENGINES] {
        self.engines.map(|gauges| EngineSample {
            manifold_pressure_hpa: gauges.manifold_pressure_pa.map(|pa| (pa / 100.0) as f32),
            rpm: gauges.rpm.map(|rpm| rpm as f32),
        })
    }

    /// [`Self::state`] resolved as a panel reads it, with its engines.
    #[must_use]
    pub fn resolve(&self) -> GaugeState {
        GaugeState {
            data: resolve(&self.state(), &FreshnessPolicy::default()),
            samples: self.engine_samples(),
            count: self.engine_count(),
        }
    }
}

/// One layout slot's dial.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotDial {
    /// Index of the slot in the pack's `layout`.
    pub slot: usize,
    /// The slot's name, such as `flight_left`.
    pub name: String,
    /// The instrument's id.
    pub instrument: String,
    /// The dial.
    pub dial: DialSource,
}

/// Every layout slot of a pack that makes a dial.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PanelDials {
    slots: Vec<SlotDial>,
}

impl PanelDials {
    /// The dials of `pack`'s layout, and why any instrument made none.
    #[must_use]
    pub fn from_pack(pack: &InstrumentPackDocument) -> (Self, Vec<DialError>) {
        let mut slots = Vec::new();
        let mut refused = Vec::new();
        for (slot, place) in pack.layout.iter().enumerate() {
            let Some(spec) = pack.instrument(&place.instrument) else {
                continue;
            };
            match DialSource::from_instrument(spec) {
                Ok(dial) => slots.push(SlotDial {
                    slot,
                    name: place.slot.clone(),
                    instrument: place.instrument.clone(),
                    dial,
                }),
                Err(err) => refused.push(err),
            }
        }
        (Self { slots }, refused)
    }

    /// The dials, in layout order.
    #[must_use]
    pub fn slots(&self) -> &[SlotDial] {
        &self.slots
    }

    /// The dial at layout slot `slot`.
    #[must_use]
    pub fn slot(&self, slot: usize) -> Option<&SlotDial> {
        self.slots.iter().find(|s| s.slot == slot)
    }

    /// Each dial's reading and pose for `state`, by layout slot.
    pub fn poses<'a>(
        &'a self,
        state: &'a GaugeState,
    ) -> impl Iterator<Item = (usize, DialReading, DialPose)> + 'a {
        let engines = state.engines();
        self.slots.iter().map(move |slot| {
            let reading = slot.dial.reading(&state.data, &engines);
            (slot.slot, reading, slot.dial.pose(&reading))
        })
    }
}
