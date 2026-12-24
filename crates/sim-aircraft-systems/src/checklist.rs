//! The checklists of an aircraft, as data. Who runs them and shows them is the
//! simulator's matter.

/// One checklist.
#[derive(Debug, Clone, PartialEq)]
pub struct Checklist {
    /// Its stable name, such as `before_start`.
    pub id: String,
    /// What is written at its head.
    pub title: String,
    /// When it is used.
    pub kind: ChecklistKind,
    /// Its items, in the order they are called.
    pub items: Vec<Item>,
}

/// When a checklist is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistKind {
    /// In every flight.
    Normal,
    /// When something has failed.
    Abnormal,
    /// When there is no time to lose.
    Emergency,
}

/// One line of a checklist.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What is called out.
    pub call: String,
    /// The answer that is expected.
    pub answer: String,
    /// What makes the item done.
    pub done_when: Condition,
    /// The control to point at, by its name, where there is one.
    pub control: Option<String>,
    /// Where the item is known from.
    pub source: String,
    /// No paper for this aircraft gives the item: it is the author's assumption, and is
    /// shown as one.
    pub assumed: bool,
}

/// What makes an item of a checklist done.
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// The control called `control` stands at its place called `at`.
    Stands {
        /// The control.
        control: String,
        /// The detent, or the mark of its range.
        at: String,
    },
    /// The value of the signal called `name`, or of the control of that name that has a
    /// range, lies between two bounds. A signal without a value lies nowhere.
    ///
    /// The name means one thing: an installation in which a signal that is a quantity and
    /// a control with a range share a name is refused. There is at least one bound, the
    /// bounds are finite, and the least is not above the most.
    Within {
        /// The signal or the control.
        name: String,
        /// The least value that will do, where there is one.
        least: Option<f64>,
        /// The greatest value that will do, where there is one.
        most: Option<f64>,
    },
    /// The signal called `name` is in the state called `state`.
    Is {
        /// The signal.
        name: String,
        /// The state.
        state: String,
    },
    /// The crew says so. `name` tells what, for what nothing in the cockpit shows.
    Said {
        /// What the crew confirms, by a stable name.
        name: String,
    },
    /// Every one of these. There is at least one.
    All(Vec<Condition>),
    /// At least one of these. There is at least one.
    Any(Vec<Condition>),
}

impl Condition {
    /// Every condition in this one that is not made of others, itself included.
    pub fn leaves(&self) -> Vec<&Condition> {
        let mut found = Vec::new();
        let mut open = vec![self];
        while let Some(condition) = open.pop() {
            match condition {
                Self::All(parts) | Self::Any(parts) => open.extend(parts.iter().rev()),
                leaf => found.push(leaf),
            }
        }
        found
    }

    /// What makes this condition, or one it is made of, no condition at all: one that is
    /// always or never met whatever the aircraft does. `None` for one that can be asked.
    /// Whether what it names is there is the installation's to check.
    #[must_use]
    pub fn fault(&self) -> Option<&'static str> {
        let mut open = vec![self];
        while let Some(condition) = open.pop() {
            let fault = match condition {
                Self::All(parts) | Self::Any(parts) => {
                    open.extend(parts.iter());
                    parts.is_empty().then_some("it is made of no conditions")
                }
                Self::Within { least, most, .. } => bounds_fault(*least, *most),
                Self::Said { name } => name.is_empty().then_some("it has no name"),
                Self::Stands { .. } | Self::Is { .. } => None,
            };
            if fault.is_some() {
                return fault;
            }
        }
        None
    }
}

fn bounds_fault(least: Option<f64>, most: Option<f64>) -> Option<&'static str> {
    if least.is_none() && most.is_none() {
        return Some("it has no bound");
    }
    if [least, most]
        .iter()
        .flatten()
        .any(|bound| !bound.is_finite())
    {
        return Some("a bound of it is not finite");
    }
    match (least, most) {
        (Some(least), Some(most)) if least > most => Some("its least is above its most"),
        _ => None,
    }
}
