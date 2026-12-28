//! The switches of a light single's buses as controls, for a hand on the drawn cockpit.

use sim_core::ControlWork;
use sim_core::analog::auxiliary::Switches;

use crate::{
    Cockpit, Control, ControlId, ControlKind, Detent, Panel, Place, Positions, Refused, Standing,
    Travel,
};

/// The switches that feed the buses, by the names a drawn cockpit gives them: the two halves of
/// the split master, `elec.battery` and `elec.alternator`, and `elec.avionics`. Each stands
/// `off` or `on`.
///
/// It has no state. Where they stand is in [`Switches`] alone.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchPanel {
    cockpit: Cockpit,
}

impl Default for SwitchPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl SwitchPanel {
    /// The name of the panel in the cockpit and in a manifest that places its controls.
    pub const ID: &'static str = "electrics";

    /// The panel, which is the same in every aircraft that has it.
    #[must_use]
    pub fn new() -> Self {
        let switches = [
            ("elec.battery", "BAT"),
            ("elec.alternator", "ALT"),
            ("elec.avionics", "AVIONICS MASTER"),
        ];
        let panel = Panel {
            id: Self::ID.to_owned(),
            title: "Electrics".to_owned(),
            controls: switches.map(|(id, label)| switch(id, label)).into(),
            indicators: Vec::new(),
        };
        Self {
            cockpit: Cockpit {
                panels: vec![panel],
            },
        }
    }

    /// The controls.
    #[must_use]
    pub const fn cockpit(&self) -> &Cockpit {
        &self.cockpit
    }

    /// Where the controls stand with `switches` as they are.
    #[must_use]
    pub fn positions(&self, switches: &Switches) -> Positions {
        let on = [switches.battery, switches.alternator, switches.avionics];
        let standing = |on| Standing {
            at: Place::Detent(u8::from(on)),
            guard_open: false,
        };
        Positions {
            panels: vec![on.map(standing).into()],
        }
    }

    /// What a hand does with the control at `id`. What is refused changes nothing.
    pub fn work(
        &self,
        switches: &mut Switches,
        id: ControlId,
        work: ControlWork,
    ) -> Result<(), Refused> {
        let mut positions = self.positions(switches);
        self.cockpit.work(&mut positions, id, work)?;
        let on = |control| positions.detent(ControlId { panel: 0, control }) == Some(1);
        switches.throw_master(on(0), on(1));
        switches.avionics = on(2);
        Ok(())
    }
}

fn switch(id: &str, label: &str) -> Control {
    let place = |name: &str| Detent {
        name: name.to_owned(),
        springs_back: false,
    };
    Control {
        id: id.to_owned(),
        label: label.to_owned(),
        kind: ControlKind::Toggle,
        travel: Travel::Detents {
            places: vec![place("off"), place("on")],
            // As a running aircraft has it, and as the model is drawn.
            rest: 1,
        },
        guard: None,
        lamps: Vec::new(),
        role: None,
        source: "172SPHUS05 section 7, electrical system".to_owned(),
    }
}
