//! The checklists as they are run: which is open, what is done and what comes next.
//!
//! The rules, and why:
//!
//! - **In turn.** The first item that is not done is the present one. It is done at the
//!   moment its condition holds, and then the next has its turn at the same moment: items
//!   that are so already are passed at once.
//! - **Out of turn.** What a later item asks may be so before its turn comes. The item is
//!   shown as [`ItemState::Ahead`] for as long as it is so, and is not yet done: what was
//!   so once can have changed again by the time the item is called, as the voltage of a
//!   battery does when the next load goes on it.
//! - **Done stays done.** A list never goes back by itself. Many items ask for what ends
//!   by itself or by a later item: a button that is held, a starter that runs. An item
//!   that was done and is no longer so is shown as [`ItemState::Lapsed`], for the crew to
//!   judge.
//! - **Finished.** A list whose last item is done keeps the instant of that. Opened again
//!   later, it shows its items as done, and those that have lapsed since as lapsed; it
//!   begins anew only when it is asked to.
//! - **By hand.** What the crew says is ticked by hand, in or out of turn, and the tick
//!   can be taken back. Nothing else can be ticked: the cockpit answers for it.
//! - **One at a time.** Only the open list goes on. One that was closed keeps its place.

use std::collections::BTreeSet;
use std::sync::Arc;

use sim_aircraft_systems::{Checklist, Condition, Item};
use sim_core::SimInstant;

use crate::view::CockpitView;

/// How an item of the open list stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemState {
    /// It is neither its turn yet nor so already.
    Later,
    /// Its turn has not come, and what it asks is so already.
    Ahead,
    /// It is the one to do.
    Present,
    /// It was done in its turn and is still so.
    Done,
    /// It was done in its turn and is no longer so.
    Lapsed,
}

/// How far one list has come.
#[derive(Debug, Clone, Default)]
struct Run {
    /// When each item was done, from the first on. The next one is the present item.
    done: Vec<SimInstant>,
    /// The items that are ticked by hand.
    ticked: BTreeSet<usize>,
}

/// The names of what the crew says for `item`.
fn sayings(item: &Item) -> BTreeSet<String> {
    let leaves = item.done_when.leaves().into_iter();
    leaves
        .filter_map(|leaf| match leaf {
            Condition::Said { name } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the crew has to say something for `item`, so that it can be ticked by hand.
#[must_use]
pub fn is_said(item: &Item) -> bool {
    let leaves = item.done_when.leaves();
    leaves
        .iter()
        .any(|leaf| matches!(leaf, Condition::Said { .. }))
}

impl Run {
    fn holds(&self, view: &CockpitView<'_>, at: usize, item: &Item) -> bool {
        let said = if self.ticked.contains(&at) {
            sayings(item)
        } else {
            BTreeSet::new()
        };
        view.holds(&item.done_when, &said)
    }
}

/// Runs the checklists of an aircraft. It reads the cockpit and never touches it.
#[derive(Debug, Clone)]
pub struct ChecklistRunner {
    lists: Arc<[Checklist]>,
    /// One for each of the lists.
    runs: Vec<Run>,
    open: Option<usize>,
}

impl ChecklistRunner {
    /// Nothing done yet of any of `lists`, and none open.
    #[must_use]
    pub fn new(lists: Arc<[Checklist]>) -> Self {
        Self {
            runs: vec![Run::default(); lists.len()],
            lists,
            open: None,
        }
    }

    /// Every list.
    #[must_use]
    pub fn lists(&self) -> &[Checklist] {
        &self.lists
    }

    /// Opens the list of the number `list`, where it was left. `false` when there is none.
    pub fn open(&mut self, list: usize) -> bool {
        let known = list < self.lists.len();
        if known {
            self.open = Some(list);
        }
        known
    }

    /// Closes the open list. It keeps its place.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// The number of the open list.
    #[must_use]
    pub fn opened(&self) -> Option<usize> {
        self.open
    }

    /// The open list.
    #[must_use]
    pub fn open_list(&self) -> Option<&Checklist> {
        self.lists.get(self.open?)
    }

    fn run(&self) -> Option<(&Checklist, &Run)> {
        let open = self.open?;
        Some((self.lists.get(open)?, self.runs.get(open)?))
    }

    /// Begins the open list anew: nothing of it is done, and nothing ticked.
    pub fn restart(&mut self) {
        if let Some(run) = self.open.and_then(|open| self.runs.get_mut(open)) {
            *run = Run::default();
        }
    }

    /// Ticks the item `item` of the open list by hand, or takes the tick back. `false`, and
    /// nothing changed, for an item the crew has nothing to say to.
    pub fn tick(&mut self, item: usize) -> bool {
        let sayable = self
            .open_list()
            .and_then(|list| list.items.get(item))
            .is_some_and(is_said);
        let run = self.open.and_then(|open| self.runs.get_mut(open));
        match run {
            Some(run) if sayable => {
                if !run.ticked.remove(&item) {
                    run.ticked.insert(item);
                }
                true
            }
            _ => false,
        }
    }

    /// Goes on with the open list as far as `view` allows at the instant `now`: the present
    /// item is done if its condition holds, and so on with the next. Returns how many items
    /// that were.
    pub fn update(&mut self, view: &CockpitView<'_>, now: SimInstant) -> usize {
        let Some(open) = self.open else { return 0 };
        let (Some(list), Some(run)) = (self.lists.get(open), self.runs.get_mut(open)) else {
            return 0;
        };
        let before = run.done.len();
        while let Some(item) = list.items.get(run.done.len()) {
            if !run.holds(view, run.done.len(), item) {
                break;
            }
            run.done.push(now);
        }
        run.done.len() - before
    }

    /// The number of the item of the open list that is to be done now; none when no list is
    /// open and when all of it is done.
    #[must_use]
    pub fn present(&self) -> Option<usize> {
        let (list, run) = self.run()?;
        let next = run.done.len();
        (next < list.items.len()).then_some(next)
    }

    /// How the item `item` of the open list stands.
    #[must_use]
    pub fn state(&self, view: &CockpitView<'_>, item: usize) -> Option<ItemState> {
        let (list, run) = self.run()?;
        let holds = run.holds(view, item, list.items.get(item)?);
        let next = run.done.len();
        Some(match (item.cmp(&next), holds) {
            (std::cmp::Ordering::Less, true) => ItemState::Done,
            (std::cmp::Ordering::Less, false) => ItemState::Lapsed,
            (std::cmp::Ordering::Equal, _) => ItemState::Present,
            (std::cmp::Ordering::Greater, true) => ItemState::Ahead,
            (std::cmp::Ordering::Greater, false) => ItemState::Later,
        })
    }

    /// When the item `item` of the open list was done.
    #[must_use]
    pub fn done_at(&self, item: usize) -> Option<SimInstant> {
        self.run()?.1.done.get(item).copied()
    }

    /// How many items of the list of the number `list` are done.
    #[must_use]
    pub fn done(&self, list: usize) -> usize {
        self.runs.get(list).map_or(0, |run| run.done.len())
    }

    /// When the list of the number `list` was finished; none while an item is left.
    #[must_use]
    pub fn finished_at(&self, list: usize) -> Option<SimInstant> {
        let items = self.lists.get(list)?.items.len();
        let run = self.runs.get(list)?;
        if run.done.len() < items {
            return None;
        }
        run.done.last().copied()
    }
}

#[cfg(test)]
mod tests;
