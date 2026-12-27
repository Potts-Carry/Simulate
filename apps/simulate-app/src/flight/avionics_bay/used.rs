//! The controls of the avionics that a key of the keyboard works.

use sim_aircraft_systems::{ControlId, Travel};
use sim_avionics_bay::PanelUse;
use sim_core::{ControlWork, CrewAction};

use super::Desk;
use crate::flight::Flight;

impl Desk {
    /// The first control used as `used_as` that turns without an end, or is pressed, as the
    /// key wants to work it.
    fn used_as(&self, used_as: PanelUse, turns: bool) -> Option<ControlId> {
        let mut all = self.used().filter(|(_, other)| *other == used_as);
        all.find_map(|(id, _)| (self.is_key(id) != turns).then_some(id))
    }

    /// The softkey `number` of the unit the crew points at if that one has softkeys, else of
    /// the first unit that has it.
    fn softkey(&self, number: u8, pointed: Option<&str>) -> Option<ControlId> {
        let wanted = PanelUse::Softkey(number);
        if self
            .on(pointed)
            .any(|(_, used_as)| matches!(used_as, PanelUse::Softkey(_)))
        {
            self.key_on(wanted, pointed)
        } else {
            self.used_as(wanted, false)
        }
    }

    /// The key used as `used_as` of the unit the crew points at if that one has it, else of
    /// the first unit that does.
    fn key(&self, used_as: PanelUse, pointed: Option<&str>) -> Option<ControlId> {
        self.key_on(used_as, pointed)
            .or_else(|| self.used_as(used_as, false))
    }

    fn key_on(&self, used_as: PanelUse, unit: Option<&str>) -> Option<ControlId> {
        let mut there = self.on(unit);
        there.find_map(|(id, other)| (other == used_as && self.is_key(id)).then_some(id))
    }

    /// What the keyboard uses on `unit`.
    fn on(&self, unit: Option<&str>) -> impl Iterator<Item = (ControlId, PanelUse)> {
        let panels = &self.cockpit().panels;
        let name = |id: ControlId| {
            panels
                .get(usize::from(id.panel))
                .map(|panel| panel.id.as_str())
        };
        self.used()
            .filter(move |(id, _)| unit.is_some() && name(*id) == unit)
    }

    /// Whether the control `id` is pressed; the others turn without an end.
    fn is_key(&self, id: ControlId) -> bool {
        let control = self.cockpit().control(id);
        control.is_some_and(|control| !matches!(control.travel, Travel::Endless))
    }
}

impl Flight {
    /// Does with the control that the avionics installed use as `used_as` what a key of the
    /// keyboard asks: turns it by `clicks`, or presses it once without them. `false` when
    /// they have no such control.
    pub(crate) fn work_used(&mut self, used_as: PanelUse, clicks: Option<i32>) -> bool {
        let desk = self.bay.desk();
        let Some(id) = desk.and_then(|desk| desk.used_as(used_as, clicks.is_some())) else {
            return false;
        };
        match clicks {
            Some(clicks) => self.work_control(id, ControlWork::Turn(clicks)),
            None => {
                self.hold_key(id, true);
                self.hold_key(id, false);
            }
        }
        true
    }

    /// The key of the avionics installed that they use as `used_as`, of the unit `pointed` at
    /// if that has it. A unit with softkeys has no use for those of another.
    pub(crate) fn avionics_key(
        &self,
        used_as: PanelUse,
        pointed: Option<&str>,
    ) -> Option<ControlId> {
        let desk = self.bay.desk()?;
        match used_as {
            PanelUse::Softkey(number) => desk.softkey(number, pointed),
            _ => desk.key(used_as, pointed),
        }
    }

    /// Holds the key `id` of the avionics in, or lets go of it.
    pub(crate) fn hold_key(&mut self, id: ControlId, held: bool) {
        let work = if held {
            ControlWork::ToDetent(1)
        } else {
            ControlWork::Release
        };
        self.work_control(id, work);
    }

    fn work_control(&mut self, id: ControlId, work: ControlWork) {
        self.work(CrewAction::WorkControl {
            panel_id: id.panel,
            control_id: id.control,
            work,
        });
    }
}
