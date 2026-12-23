//! What a set of avionics asks of the autopilot's servos, and what they tell it.

/// What the servos are to do until the next step. The default leaves the controls to the
/// pilot.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ServoDemand {
    /// The roll servo; released when `None`.
    pub roll: Option<AxisDemand>,
    /// The pitch servo; released when `None`.
    pub pitch: Option<AxisDemand>,
    /// The trim motor takes the load off the pitch servo.
    pub auto_trim: bool,
    /// The buttons the crew holds on the yoke.
    pub yoke: YokeButtons,
}

/// One servo at work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisDemand {
    /// The attitude to fly, degrees: bank to the right, or the nose up.
    pub attitude_deg: f64,
    /// The servo's share of the control, from zero, released, to one, clutched in. Between
    /// the two it pushes against the pilot's hand, which can overcome it. The clutch of one
    /// that is clutched in slips under a hand that holds the control far from its centre.
    pub share: f64,
}

/// The buttons on the yoke that are wired to the servos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct YokeButtons {
    /// The autopilot disconnect button is held, which keeps the power from the servos and
    /// the trim motor, whatever is asked of them.
    pub disconnect: bool,
    /// Where the electric trim switch is held.
    pub trim: TrimSwitch,
}

/// The electric trim switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrimSwitch {
    /// Let go.
    #[default]
    Released,
    /// Held nose up.
    NoseUp,
    /// Held nose down.
    NoseDown,
}

/// What the servos tell the avionics.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ServoReport {
    /// They are fitted, powered and able to engage.
    pub ready: bool,
    /// Steady effort of the pitch servo as a share of its limit, nose up positive.
    pub pitch_effort: f64,
    /// The pitch trim has failed.
    pub trim_failed: bool,
}
