//! The inventory of a cockpit: every control and every indicator, panel by panel.

mod check;
mod positions;
mod shown;
mod work;

#[cfg(test)]
mod tests;

pub use check::CockpitError;
pub use positions::{CockpitEffect, ControlId, Place, Positions, Refused, Standing};
pub use shown::{Indicator, IndicatorKind, Lamp, LampColour};

/// The controls and indicators of a cockpit, panel by panel. It does not change in a
/// flight: where the controls stand is in [`Positions`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cockpit {
    /// The panels, in an order that is the aircraft's to choose and then to keep: a
    /// [`ControlId`] counts in it.
    pub panels: Vec<Panel>,
}

/// One panel of a cockpit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Panel {
    /// Its stable name, such as `overhead`.
    pub id: String,
    /// What a person calls it.
    pub title: String,
    /// Its controls, in an order that is kept.
    pub controls: Vec<Control>,
    /// Its gauges, lamps and rows of digits that belong to no control.
    pub indicators: Vec<Indicator>,
}

/// One switch, lever, knob, button, handle or breaker, or the place of something that is
/// installed by others.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Its stable name, such as `elec.battery`. Checklists and a drawn cockpit use it.
    pub id: String,
    /// What is written beside it.
    pub label: String,
    /// What kind of thing a hand finds there.
    pub kind: ControlKind,
    /// Where it can stand.
    pub travel: Travel,
    /// What keeps it from being moved by mistake.
    pub guard: Option<Guard>,
    /// The lamps it carries in itself, as a switch with a lit legend does.
    pub lamps: Vec<Lamp>,
    /// What the usual keys and axes call it, so that they reach it in any aircraft.
    pub role: Option<Role>,
    /// Where the control and its place are known from.
    pub source: String,
}

/// What kind of thing a control is to the hand. It decides how a control is drawn and
/// worked with a pointer, and nothing of what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKind {
    /// A switch with a bat that is thrown.
    Toggle,
    /// A switch that is turned from one place to the next.
    Rotary,
    /// A button that is pushed, lit or not.
    Button,
    /// A lever that slides along a quadrant.
    Lever,
    /// A knob that is turned through a range.
    Knob,
    /// A wheel that is rolled.
    Wheel,
    /// A handle that is pulled, pushed or turned.
    Handle,
    /// A circuit breaker.
    Breaker,
    /// A place for equipment that others install, or a blank plate. Nothing moves.
    Opening,
}

/// Where a control can stand.
#[derive(Debug, Clone, PartialEq)]
pub enum Travel {
    /// Nowhere else: nothing moves.
    Fixed,
    /// At one of the places named, in the order they lie along the control's travel.
    Detents {
        /// The places. [`Place::Detent`] counts in them from zero.
        places: Vec<Detent>,
        /// The place the control springs back to when a hand lets it go at a place that
        /// springs back. It does not spring back itself.
        rest: u8,
    },
    /// Anywhere between two values.
    Range {
        /// The least value.
        least: f64,
        /// The greatest value.
        most: f64,
        /// The unit of the values, such as `deg`.
        unit: String,
        /// Places along the range that have a name, from the least upwards.
        marks: Vec<Mark>,
    },
    /// Round and round in steps that a hand feels, without an end either way, as the knob
    /// that tunes a radio. It stands nowhere in particular: only how far it was turned,
    /// and which way, says anything ([`Place::Turned`]).
    ///
    /// Systems tell avionics of it with a
    /// [`Signal::steps_turned`](sim_avionics_bay::Signal::steps_turned).
    Endless,
}

/// One place of a control that has detents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detent {
    /// What is written at it.
    pub name: String,
    /// The control stays here only while a hand holds it.
    pub springs_back: bool,
}

/// A named place along a range, such as the idle stop of a thrust lever.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// What is written at it.
    pub name: String,
    /// Its value in the range.
    pub at: f64,
    /// How far from `at`, to either side, the control still stands at the mark. The
    /// catches of two marks do not meet: a control stands at one mark at most.
    pub catch: f64,
}

/// What keeps a control from being moved by mistake.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guard {
    /// What the hand has to do with it.
    pub kind: GuardKind,
    /// Which moves it keeps the control from while it is shut.
    pub keeps: Keeps,
    /// Shutting it puts a control with detents back to its rest, as a cover does that
    /// only shuts over a switch in its safe place.
    pub shuts_to_rest: bool,
}

/// A guard, by what the hand does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardKind {
    /// A cover that is lifted, and stays open until it is shut.
    Cover,
    /// A gate the control is moved around, against a spring.
    Gate,
    /// A latch that is lifted against a spring.
    Lift,
    /// The control is pulled out against a spring before it moves.
    Pull,
    /// A wire that breaks when the guard is opened. It is not shut again in the flight.
    Wire,
}

impl GuardKind {
    /// The guard shuts by itself when the hand lets the control go.
    #[must_use]
    pub const fn springs_shut(self) -> bool {
        matches!(self, Self::Gate | Self::Lift | Self::Pull)
    }
}

/// The moves a shut guard keeps a control from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Keeps {
    /// Every move.
    Every,
    /// A move from one side of this line to the other. The line is a value of the
    /// control's range, or lies between two detents counted from zero: `0.5` between the
    /// first and the second.
    Crossing(f64),
}

/// What the usual keys, buttons and axes of the simulator call a control, so that they
/// reach it in any aircraft that has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Role {
    /// The thrust or power lever of the engine of this number, counted from zero from
    /// the left.
    ThrustLever(u8),
    /// The control that starts the engine of this number.
    Starter(u8),
    /// The control that shuts the fuel of the engine of this number.
    FuelCutoff(u8),
    /// The landing gear lever.
    GearLever,
    /// The flap lever.
    FlapLever,
    /// The speed brake control.
    SpeedBrake,
    /// The parking brake.
    ParkingBrake,
    /// The wheel brake pedal or lever.
    WheelBrake,
    /// The pitch control of the steering column or stick.
    Pitch,
    /// The roll control of the steering column or wheel.
    Roll,
    /// The rudder pedals.
    Yaw,
    /// The pitch trim wheel.
    PitchTrim,
    /// The roll trim.
    RollTrim,
    /// The yaw trim.
    YawTrim,
    /// The landing lights.
    LandingLight,
    /// The heat of the pitot probes.
    PitotHeat,
    /// The ice protection of the wing and tail.
    AirframeDeice,
}

impl Cockpit {
    /// Every control with its place in the inventory, panel by panel.
    pub fn controls(&self) -> impl Iterator<Item = (ControlId, &Control)> {
        self.panels
            .iter()
            .zip(0..=u16::MAX)
            .flat_map(|(panel, panel_at)| {
                panel
                    .controls
                    .iter()
                    .zip(0..=u16::MAX)
                    .map(move |(control, control_at)| {
                        let id = ControlId {
                            panel: panel_at,
                            control: control_at,
                        };
                        (id, control)
                    })
            })
    }

    /// Every indicator that belongs to no control, panel by panel.
    pub fn indicators(&self) -> impl Iterator<Item = &Indicator> {
        self.panels.iter().flat_map(|panel| panel.indicators.iter())
    }

    /// The control called `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<ControlId> {
        self.controls()
            .find(|(_, control)| control.id == id)
            .map(|(at, _)| at)
    }

    /// The control at `id`.
    #[must_use]
    pub fn control(&self, id: ControlId) -> Option<&Control> {
        self.panels
            .get(usize::from(id.panel))?
            .controls
            .get(usize::from(id.control))
    }

    /// Every control that carries `role`, in panel order.
    pub fn by_role(&self, role: Role) -> impl Iterator<Item = (ControlId, &Control)> {
        self.controls()
            .filter(move |(_, control)| control.role == Some(role))
    }

    /// Every control that carries a [`Role`], in panel order.
    pub fn controls_with_role(&self) -> impl Iterator<Item = (ControlId, &Control, Role)> {
        self.controls()
            .filter_map(|(id, control)| Some((id, control, control.role?)))
    }
}

impl Control {
    /// The number of the place called `name`: a detent, or a mark of a range.
    #[must_use]
    pub fn place_called(&self, name: &str) -> Option<u8> {
        let found = match &self.travel {
            Travel::Fixed | Travel::Endless => None,
            Travel::Detents { places, .. } => places.iter().position(|place| place.name == name),
            Travel::Range { marks, .. } => marks.iter().position(|mark| mark.name == name),
        };
        found.and_then(|place| u8::try_from(place).ok())
    }

    /// Whether a control that stands at `at` stands at the place called `name`: at that
    /// detent, or within the catch of that mark. `None` when it has no place of the name.
    #[must_use]
    pub fn stands_at(&self, at: Place, name: &str) -> Option<bool> {
        let place = self.place_called(name)?;
        match (&self.travel, at) {
            (Travel::Detents { .. }, Place::Detent(now)) => Some(now == place),
            (Travel::Range { marks, .. }, Place::At(value)) => {
                let mark = marks.get(usize::from(place))?;
                Some((value - mark.at).abs() <= mark.catch)
            }
            _ => Some(false),
        }
    }
}
