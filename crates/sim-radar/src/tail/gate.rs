//! What the tail radar keeps of each range gate.

/// A reading in hundredths of its unit, as a recorder would keep it: a long
/// flight holds millions of gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reading(i16);

impl Reading {
    const NONE: Self = Self(i16::MIN);

    fn of(value: Option<f64>) -> Self {
        let hundredths =
            |value: f64| Self((value * 100.0).round().clamp(-32_767.0, 32_767.0) as i16);
        value
            .filter(|value| value.is_finite())
            .map_or(Self::NONE, hundredths)
    }

    fn get(self) -> Option<f32> {
        (self != Self::NONE).then(|| f32::from(self.0) * 0.01)
    }
}

/// What the receiver made of one gate, to a hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailGate {
    dbz: Reading,
    wrapped: Reading,
    speed: Reading,
}

impl Default for TailGate {
    fn default() -> Self {
        Self {
            dbz: Reading::NONE,
            wrapped: Reading::NONE,
            speed: Reading::NONE,
        }
    }
}

impl TailGate {
    pub(super) fn heard(dbz: f64, wrapped_m_s: Option<f64>) -> Self {
        Self {
            dbz: Reading::of(Some(dbz)),
            wrapped: Reading::of(wrapped_m_s),
            speed: Reading::NONE,
        }
    }

    pub(super) fn unwrapped(self, speed_m_s: Option<f64>) -> Self {
        Self {
            speed: Reading::of(speed_m_s),
            ..self
        }
    }

    /// Reflectivity inferred from the echo, dBZ, or `None` where nothing stood
    /// clear of the noise. Loss in the rain in front stays in the figure.
    #[must_use]
    pub fn dbz(&self) -> Option<f32> {
        self.dbz.get()
    }

    /// Speed away from the aircraft over the ground, m/s, as it comes out of
    /// the receiver: wrapped into the span the pulse rate can tell apart.
    #[must_use]
    pub fn wrapped_m_s(&self) -> Option<f32> {
        self.wrapped.get()
    }

    /// The same speed unwrapped, or `None` where the wrap could not be told or
    /// the beam passes too close to the ground.
    #[must_use]
    pub fn speed_m_s(&self) -> Option<f32> {
        self.speed.get()
    }
}
