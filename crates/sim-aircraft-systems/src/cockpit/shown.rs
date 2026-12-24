//! What a cockpit shows by itself: gauges, lamps, flags and rows of digits.

use sim_avionics_bay::SignalKind;

/// A gauge, a lamp, a flag or a row of digits of the aircraft's own. It shows one signal
/// of the installation. Without a value it shows nothing: a needle at rest, a dark lamp.
#[derive(Debug, Clone, PartialEq)]
pub struct Indicator {
    /// Its stable name, such as `elec.voltmeter`.
    pub id: String,
    /// What is written on it.
    pub label: String,
    /// How it shows the signal.
    pub kind: IndicatorKind,
    /// The name of the signal it shows.
    pub shows: String,
    /// Where the indicator and its place are known from.
    pub source: String,
}

/// How an indicator shows its signal.
#[derive(Debug, Clone, PartialEq)]
pub enum IndicatorKind {
    /// A needle over a scale, in the unit of the signal.
    Gauge {
        /// The value at the low end of the scale.
        least: f64,
        /// The value at the high end of the scale.
        most: f64,
    },
    /// The value in digits, in the unit of the signal.
    Digits,
    /// A lamp that is lit in certain states of the signal.
    Lamp {
        /// Its colour.
        colour: LampColour,
        /// The states in which it is lit, by name.
        lit_in: Vec<String>,
    },
    /// A flag that is in view in certain states of the signal.
    Flag {
        /// The states in which it is in view, by name.
        shown_in: Vec<String>,
    },
}

/// A lamp inside a control, such as one half of a lit legend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lamp {
    /// What is written on it.
    pub caption: String,
    /// Its colour.
    pub colour: LampColour,
    /// The name of the signal it shows.
    pub shows: String,
    /// The states of the signal in which it is lit, by name.
    pub lit_in: Vec<String>,
}

/// The colour of a lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampColour {
    /// Red.
    Red,
    /// Amber.
    Amber,
    /// Green.
    Green,
    /// White.
    White,
    /// Blue.
    Blue,
}

/// Whether a signal of the kind `kind` with the value `value` is in one of `states`.
/// Without a value it is in none.
fn in_states(kind: &SignalKind, value: Option<f64>, states: &[String]) -> bool {
    value
        .and_then(|value| kind.state_of(value))
        .is_some_and(|now| states.iter().any(|state| state == now))
}

impl Lamp {
    /// Whether the lamp is lit when its signal, of the kind `kind`, has the value
    /// `value`. A signal without a value leaves it dark.
    #[must_use]
    pub fn lit(&self, kind: &SignalKind, value: Option<f64>) -> bool {
        in_states(kind, value, &self.lit_in)
    }
}

impl IndicatorKind {
    /// Whether a lamp is lit, or a flag in view, when the signal of the kind `kind` has
    /// the value `value`. `false` for a gauge and for digits, and without a value.
    #[must_use]
    pub fn lit(&self, kind: &SignalKind, value: Option<f64>) -> bool {
        match self {
            Self::Lamp { lit_in, .. } => in_states(kind, value, lit_in),
            Self::Flag { shown_in } => in_states(kind, value, shown_in),
            Self::Gauge { .. } | Self::Digits => false,
        }
    }

    /// The states the indicator is lit or in view in; none for a gauge and for digits.
    #[must_use]
    pub fn states(&self) -> &[String] {
        match self {
            Self::Lamp { lit_in, .. } => lit_in,
            Self::Flag { shown_in } => shown_in,
            Self::Gauge { .. } | Self::Digits => &[],
        }
    }
}
