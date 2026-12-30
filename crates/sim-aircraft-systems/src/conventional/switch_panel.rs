//! The switches of a light single's buses and the dimmers of its lights as controls, for a hand
//! on the drawn cockpit.

use sim_core::ControlWork;
use sim_core::analog::auxiliary::Switches;

use crate::{
    Cockpit, Control, ControlId, ControlKind, Detent, Panel, Place, Positions, Refused, Standing,
    Travel,
};

/// The switches that feed the buses, by the names a drawn cockpit gives them: the two halves of
/// the split master, `elec.battery` and `elec.alternator`, and `elec.avionics`. Each stands
/// `off` or `on`. With them the dimmers of the lights in the avionics, `elec.lighting.radio`, and
/// in the instruments, `elec.lighting.panel`, each at the per cent of its turn, dark at 0.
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
        let dimmers = [
            ("elec.lighting.radio", "RADIO LT"),
            ("elec.lighting.panel", "PANEL LT"),
        ];
        let panel = Panel {
            id: Self::ID.to_owned(),
            title: "Electrics".to_owned(),
            controls: switches
                .map(|(id, label)| switch(id, label))
                .into_iter()
                .chain(dimmers.map(|(id, label)| dimmer(id, label)))
                .collect(),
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
        let turned = [switches.radio_light_percent, switches.panel_light_percent];
        let places = on
            .map(|on| Place::Detent(u8::from(on)))
            .into_iter()
            .chain(turned.map(Place::At));
        let standing = |at| Standing {
            at,
            guard_open: false,
        };
        Positions {
            panels: vec![places.map(standing).collect()],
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
        let at = |control| ControlId { panel: 0, control };
        let on = |control| positions.detent(at(control)) == Some(1);
        switches.throw_master(on(0), on(1));
        switches.avionics = on(2);
        for (control, percent) in [
            (3, &mut switches.radio_light_percent),
            (4, &mut switches.panel_light_percent),
        ] {
            *percent = positions.value(at(control)).unwrap_or(*percent);
        }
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

fn dimmer(id: &str, label: &str) -> Control {
    Control {
        id: id.to_owned(),
        label: label.to_owned(),
        kind: ControlKind::Knob,
        travel: Travel::Range {
            least: 0.,
            most: 100.,
            unit: "%".to_owned(),
            marks: Vec::new(),
        },
        guard: None,
        lamps: Vec::new(),
        role: None,
        source: "172SPHUS05 section 7, interior lighting".to_owned(),
    }
}
