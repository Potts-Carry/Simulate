//! Whether an inventory can be a cockpit at all.

use std::collections::BTreeSet;

use super::{Cockpit, Control, Indicator, IndicatorKind, Keeps, Mark, Travel};

/// Why an inventory is no cockpit.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CockpitError {
    /// Two panels, two controls or two indicators have one name, or a control and an
    /// indicator share one.
    #[error("the name {id} stands twice in the cockpit")]
    Twice {
        /// The name.
        id: String,
    },
    /// A panel, a control or an indicator has no name.
    #[error("something on the panel {panel} has no name")]
    Nameless {
        /// The panel, or nothing for a panel without a name.
        panel: String,
    },
    /// A control cannot stand as its travel or its guard says.
    #[error("the control {id}: {fault}")]
    Control {
        /// The control.
        id: String,
        /// What is wrong with it.
        fault: &'static str,
    },
    /// An indicator cannot show as it says.
    #[error("the indicator {id}: {fault}")]
    Indicator {
        /// The indicator.
        id: String,
        /// What is wrong with it.
        fault: &'static str,
    },
    /// There are more panels, or more controls on one panel, than a control's place can
    /// count.
    #[error("more panels, or more controls on a panel, than can be counted")]
    TooMany,
}

/// The most places a control with detents, or marks a range, can have.
const MOST_PLACES: usize = 256;
/// The most panels of a cockpit and the most controls of a panel.
const MOST_COUNTED: usize = 65_536;

/// Whether the names in `names` are all different and none is empty.
fn all_different<'a>(mut names: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    names.all(|name| !name.is_empty() && seen.insert(name))
}

fn marks_fault(least: f64, most: f64, marks: &[Mark]) -> Option<&'static str> {
    if marks.len() > MOST_PLACES {
        return Some("it has more marks than can be counted");
    }
    if !all_different(marks.iter().map(|mark| mark.name.as_str())) {
        return Some("two of its marks have one name, or one has none");
    }
    let in_range = marks.iter().all(|mark| {
        mark.at.is_finite()
            && least <= mark.at
            && mark.at <= most
            && mark.catch.is_finite()
            && mark.catch >= 0.0
    });
    if !in_range {
        return Some("a mark lies outside its range, or its catch is no distance");
    }
    let neighbours = || marks.iter().zip(marks.iter().skip(1));
    if !neighbours().all(|(lower, upper)| lower.at < upper.at) {
        return Some("its marks do not lie from the least upwards");
    }
    // A control stands at one mark at most: between two catches there is room.
    let apart = neighbours().all(|(lower, upper)| lower.at + lower.catch < upper.at - upper.catch);
    (!apart).then_some("the catches of two of its marks meet, so it could stand at both")
}

fn travel_fault(travel: &Travel) -> Option<&'static str> {
    match travel {
        Travel::Fixed | Travel::Endless => None,
        Travel::Detents { places, rest } => {
            if places.is_empty() || places.len() > MOST_PLACES {
                return Some("it has no places, or more than can be counted");
            }
            if !all_different(places.iter().map(|place| place.name.as_str())) {
                return Some("two of its places have one name, or one has none");
            }
            match places.get(usize::from(*rest)) {
                None => Some("its rest is none of its places"),
                Some(place) if place.springs_back => Some("its rest springs back"),
                Some(_) => None,
            }
        }
        Travel::Range {
            least, most, marks, ..
        } => {
            let has_extent = least.is_finite() && most.is_finite() && least < most;
            if !has_extent {
                return Some("its range has no extent");
            }
            marks_fault(*least, *most, marks)
        }
    }
}

fn control_fault(control: &Control) -> Option<&'static str> {
    if let Some(fault) = travel_fault(&control.travel) {
        return Some(fault);
    }
    let guard = control.guard.as_ref()?;
    if matches!(control.travel, Travel::Fixed) {
        return Some("it has a guard and does not move");
    }
    if let Keeps::Crossing(line) = guard.keeps
        && !line.is_finite()
    {
        return Some("the line its guard keeps is not finite");
    }
    if matches!(guard.keeps, Keeps::Crossing(_)) && matches!(control.travel, Travel::Endless) {
        return Some("its guard keeps a line and it turns without an end");
    }
    if guard.shuts_to_rest && !matches!(control.travel, Travel::Detents { .. }) {
        return Some("its guard shuts to a rest and it has no detents");
    }
    None
}

fn indicator_fault(indicator: &Indicator) -> Option<&'static str> {
    if indicator.shows.is_empty() {
        return Some("it shows no signal");
    }
    match &indicator.kind {
        IndicatorKind::Gauge { least, most } => {
            let has_extent = least.is_finite() && most.is_finite() && least < most;
            (!has_extent).then_some("its scale has no extent")
        }
        IndicatorKind::Digits => None,
        IndicatorKind::Lamp { lit_in, .. } => lit_in.is_empty().then_some("it is lit in no state"),
        IndicatorKind::Flag { shown_in } => {
            shown_in.is_empty().then_some("it is in view in no state")
        }
    }
}

impl Cockpit {
    /// Whether the inventory can be a cockpit: every panel, control and indicator has a
    /// name of its own, every control can stand as its travel and its guard say, every
    /// lamp and indicator shows a signal, and everything can be counted.
    pub fn check(&self) -> Result<(), CockpitError> {
        if self.panels.len() > MOST_COUNTED
            || self
                .panels
                .iter()
                .any(|panel| panel.controls.len() > MOST_COUNTED)
        {
            return Err(CockpitError::TooMany);
        }
        self.check_names()?;
        for (_, control) in self.controls() {
            let lampless = control
                .lamps
                .iter()
                .any(|lamp| lamp.shows.is_empty() || lamp.lit_in.is_empty());
            let fault = control_fault(control)
                .or(lampless.then_some("a lamp of it shows no signal, or is lit in no state"));
            if let Some(fault) = fault {
                return Err(CockpitError::Control {
                    id: control.id.clone(),
                    fault,
                });
            }
        }
        for indicator in self.indicators() {
            if let Some(fault) = indicator_fault(indicator) {
                return Err(CockpitError::Indicator {
                    id: indicator.id.clone(),
                    fault,
                });
            }
        }
        Ok(())
    }

    /// Every panel has a name of its own, and so has everything on the panels.
    fn check_names(&self) -> Result<(), CockpitError> {
        let mut panels = BTreeSet::new();
        let mut things = BTreeSet::new();
        for panel in &self.panels {
            if panel.id.is_empty() {
                return Err(CockpitError::Nameless {
                    panel: String::new(),
                });
            }
            if !panels.insert(panel.id.as_str()) {
                return Err(CockpitError::Twice {
                    id: panel.id.clone(),
                });
            }
            let controls = panel.controls.iter().map(|control| control.id.as_str());
            let indicators = panel.indicators.iter().map(|shown| shown.id.as_str());
            for id in controls.chain(indicators) {
                if id.is_empty() {
                    return Err(CockpitError::Nameless {
                        panel: panel.id.clone(),
                    });
                }
                if !things.insert(id) {
                    return Err(CockpitError::Twice { id: id.to_owned() });
                }
            }
        }
        Ok(())
    }
}
