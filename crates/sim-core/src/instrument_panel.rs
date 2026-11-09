//! Cockpit-panel state the airframe model draws and its gauges read:
//! instrument pointer poses, and each engine's and fuel tank's readings.

/// Pointers one instrument-pack layout slot may carry: as many as one of
/// Indicate's analog dials holds, an altimeter's three hands and a spare.
pub const NEEDLE_HANDS_PER_SLOT: usize = 4;
/// Instrument-pack layout slots whose needles an airframe can draw.
pub const NEEDLE_SLOTS: usize = 24;

const CHANNELS: usize = NEEDLE_SLOTS * NEEDLE_HANDS_PER_SLOT;

/// Pointer poses of an instrument panel, keyed by `(layout slot, hand)` in
/// the order of the instrument pack's `layout`, a hand being the index of the
/// pointer in its dial. Each angle is rad clockwise from twelve o'clock as the
/// pilot sees the face, the whole rotation a drawn needle needs. A channel
/// nobody drives reads zero and is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstrumentNeedles {
    angle_rad: [f32; CHANNELS],
    /// One bit per channel whose pointer is not drawn.
    hidden: u128,
}

const _: () = assert!(CHANNELS <= u128::BITS as usize);

impl Default for InstrumentNeedles {
    fn default() -> Self {
        Self {
            angle_rad: [0.0; CHANNELS],
            hidden: 0,
        }
    }
}

impl InstrumentNeedles {
    /// The channel of `hand` on layout `slot`, or `None` beyond the panel's capacity.
    #[must_use]
    pub const fn channel(slot: usize, hand: usize) -> Option<usize> {
        if slot < NEEDLE_SLOTS && hand < NEEDLE_HANDS_PER_SLOT {
            Some(slot * NEEDLE_HANDS_PER_SLOT + hand)
        } else {
            None
        }
    }

    /// The angle of `channel`, rad; zero for a channel beyond capacity.
    #[must_use]
    pub fn angle_rad(&self, channel: usize) -> f64 {
        self.angle_rad.get(channel).copied().map_or(0.0, f64::from)
    }

    /// Sets `hand` on layout `slot` to `angle_rad`; ignored beyond capacity or
    /// when the angle is not finite.
    pub fn set(&mut self, slot: usize, hand: usize, angle_rad: f64) {
        if let Some(channel) = Self::channel(slot, hand)
            && let Some(cell) = self.angle_rad.get_mut(channel)
            && angle_rad.is_finite()
        {
            *cell = angle_rad as f32;
        }
    }

    /// Shows or hides `hand` on layout `slot`; ignored beyond capacity.
    pub fn set_visible(&mut self, slot: usize, hand: usize, visible: bool) {
        if let Some(channel) = Self::channel(slot, hand) {
            let bit = 1_u128 << channel;
            if visible {
                self.hidden &= !bit;
            } else {
                self.hidden |= bit;
            }
        }
    }

    /// Whether `channel`'s pointer is drawn; a channel beyond capacity is.
    #[must_use]
    pub const fn visible(&self, channel: usize) -> bool {
        channel >= CHANNELS || self.hidden & (1_u128 << channel) == 0
    }
}

/// Fuel tanks whose contents an airframe reports.
pub const FUEL_TANKS: usize = 4;

/// What one engine's gauges read from the plant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineReadout {
    /// Crankshaft speed, rpm.
    pub rpm: f64,
    /// Intake manifold absolute pressure, Pa.
    pub manifold_pressure_pa: f64,
    /// Fuel consumption, US gallons per hour.
    pub fuel_flow_gph: f64,
    /// Exhaust gas temperature, °F.
    pub egt_deg_f: f64,
    /// Cylinder head temperature, °F.
    pub cht_deg_f: f64,
    /// Oil temperature, °F.
    pub oil_temp_deg_f: f64,
    /// Oil pressure, psi.
    pub oil_pressure_psi: f64,
}

impl Default for EngineReadout {
    fn default() -> Self {
        Self {
            rpm: 0.0,
            manifold_pressure_pa: 101_325.0,
            fuel_flow_gph: 0.0,
            egt_deg_f: 70.0,
            cht_deg_f: 70.0,
            oil_temp_deg_f: 70.0,
            oil_pressure_psi: 0.0,
        }
    }
}

/// The engine and fuel readings a cockpit's gauges show, for up to a twin.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EngineGauges {
    /// The left, or only, engine first. A single engine's second entry
    /// mirrors its first gauges but burns no fuel.
    pub engines: [EngineReadout; 2],
    /// Contents of each fuel tank in the flight model's order, lb; `None`
    /// past the airframe's last tank.
    pub fuel_tanks_lbs: [Option<f64>; FUEL_TANKS],
}

impl EngineGauges {
    /// Fuel consumption of every engine together, US gallons per hour.
    #[must_use]
    pub fn total_fuel_flow_gph(&self) -> f64 {
        self.engines.iter().map(|e| e.fuel_flow_gph).sum()
    }
}

#[cfg(test)]
mod tests;
