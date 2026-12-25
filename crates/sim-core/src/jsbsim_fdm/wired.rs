//! Properties of a JSBSim aircraft that something outside the block reads and holds by
//! the names its own model file gives them: an aircraft's systems read what the flight
//! model works out (a spool speed, a gear leg's travel) and state what it is to take as
//! given (a starter's torque, a valve, a spool it does not turn itself yet).
//!
//! A block is wired once, and the names are resolved then. A value held is written
//! before every step, after the block's own writes, until it is replaced or let go.
//! That is all holding does, and the flight model then runs as it always does:
//!
//! - A property the model takes as given (a command, a torque from outside) is what was
//!   held. This is what holding is for.
//! - A property one of the model's own channels gives as its output has the channel's
//!   value after the step, whatever was held.
//! - A property that is a state of the model (where an actuator has got to) is taken as
//!   that state: the model runs on from what was held.
//! - Let go, a property is no longer written. One the model only takes as given keeps the
//!   last value written until something else writes it; it does not go back by itself.
//!
//! What is held and what was read are part of the block's snapshot, with the names they
//! belong to, so a flight taken back holds and tells what it did then, and a snapshot
//! taken under another wiring or before the block was wired is refused.

use std::sync::Arc;

use jsbsim::{Fdm, NodeId};

use super::{BLOCK, JsbsimFdmBlock, fdm_error};
use crate::BlockError;

/// Properties whose writing starts an action of the flight model each time: a reset, a
/// trim, a linearization, engines set running. Held, they would do it at every step.
const ACTIONS: [&str; 4] = [
    "simulation/reset",
    "simulation/do_simple_trim",
    "simulation/do_linearization",
    "propulsion/set-running",
];

/// The names of a wiring, in the order they were given. The block and the snapshots
/// taken under the wiring share them: they tell which wiring a snapshot's values are for.
#[derive(Debug, Default, PartialEq, Eq)]
struct Names {
    read: Vec<String>,
    set: Vec<String>,
}

/// The wired properties of a block, resolved at [`JsbsimFdmBlock::wire`]. It does not
/// change afterwards.
#[derive(Debug, Clone, Default)]
pub(super) struct Wiring {
    names: Arc<Names>,
    /// Where each property to read is in the loaded model, in the names' order.
    read: Vec<NodeId>,
    /// Where each property to set is, in the names' order. No place stands twice.
    set: Vec<NodeId>,
}

/// What is held for the wired properties and what was last read of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct WiredValues {
    /// The wiring these values are for.
    names: Arc<Names>,
    /// For each property to set, in the wiring's order: the value held, or `None` while
    /// nothing is written to the property.
    held: Vec<Option<f64>>,
    /// Each property to read, in the wiring's order, as the latest step left it.
    read: Vec<f64>,
}

fn out_of_range(input: &'static str, detail: String) -> BlockError {
    BlockError::InputOutOfRange {
        block: BLOCK,
        input,
        detail,
    }
}

fn find(fdm: &Fdm, name: &str) -> Result<NodeId, BlockError> {
    fdm.node(name).map_err(fdm_error)?.ok_or_else(|| {
        out_of_range(
            "wiring",
            format!("the loaded aircraft has no property {name}"),
        )
    })
}

impl Wiring {
    /// Finds every name in the loaded model. Refused by name: a property the model does
    /// not have, one of the [`ACTIONS`] among those to set, and a property that stands
    /// twice among those to set, under one name or under two.
    fn resolve(fdm: &Fdm, read: &[String], set: &[String]) -> Result<Self, BlockError> {
        let read_nodes = read
            .iter()
            .map(|name| find(fdm, name))
            .collect::<Result<Vec<_>, _>>()?;
        let actions: Vec<NodeId> = ACTIONS
            .iter()
            .filter_map(|name| fdm.node(name).ok().flatten())
            .collect();
        let mut set_nodes: Vec<NodeId> = Vec::with_capacity(set.len());
        for name in set {
            let node = find(fdm, name)?;
            if actions.contains(&node) {
                return Err(out_of_range(
                    "wiring",
                    format!("writing the property {name} starts an action; it cannot be held"),
                ));
            }
            let earlier = set_nodes.iter().position(|seen| *seen == node);
            if let Some(first) = earlier.and_then(|at| set.get(at)) {
                return Err(out_of_range(
                    "wiring",
                    format!("{first} and {name} are one property, to be set twice"),
                ));
            }
            set_nodes.push(node);
        }
        Ok(Self {
            names: Arc::new(Names {
                read: read.to_vec(),
                set: set.to_vec(),
            }),
            read: read_nodes,
            set: set_nodes,
        })
    }

    fn is_wired(&self) -> bool {
        !(self.read.is_empty() && self.set.is_empty())
    }

    /// Whether `values` were taken under this wiring.
    pub(super) fn fits(&self, values: &WiredValues) -> Result<(), BlockError> {
        if Arc::ptr_eq(&self.names, &values.names) || self.names == values.names {
            return Ok(());
        }
        Err(out_of_range(
            "snapshot",
            "the snapshot was taken under another wiring of properties, or before the block \
             was wired"
                .to_owned(),
        ))
    }

    /// Whether `node` is in the set list and currently has a held value.
    pub(super) fn is_held(&self, values: &WiredValues, node: NodeId) -> bool {
        self.set
            .iter()
            .zip(&values.held)
            .any(|(seen, held)| *seen == node && held.is_some())
    }

    /// Writes every value held, in the order of the properties to set. A property the
    /// model does not let be written is refused by name.
    pub(super) fn write_held(&self, fdm: &mut Fdm, values: &WiredValues) -> Result<(), BlockError> {
        let places = self.set.iter().zip(&self.names.set);
        for ((node, name), held) in places.zip(&values.held) {
            let Some(value) = *held else {
                continue;
            };
            if !fdm.write_node(*node, value).map_err(fdm_error)? {
                return Err(out_of_range(
                    "wired values",
                    format!("the flight model does not let the property {name} be written"),
                ));
            }
        }
        Ok(())
    }

    /// Reads every property to read into `values`. One that is not finite is refused by
    /// name, and `values` keeps what it had.
    pub(super) fn read_into(
        &self,
        fdm: &mut Fdm,
        values: &mut WiredValues,
    ) -> Result<(), BlockError> {
        if self.read.is_empty() {
            return Ok(());
        }
        let mut read = Vec::with_capacity(self.read.len());
        for (node, name) in self.read.iter().zip(&self.names.read) {
            let value = fdm.read_node(*node).map_err(fdm_error)?;
            if !value.is_finite() {
                return Err(BlockError::NonFiniteState {
                    block: BLOCK,
                    detail: format!("the property {name} reads {value}"),
                });
            }
            read.push(value);
        }
        values.read = read;
        Ok(())
    }
}

impl JsbsimFdmBlock {
    /// Names the properties of the loaded aircraft that are read after each step (`read`)
    /// and those that can be held (`set`). Nothing is held at first, and [`Self::wired`]
    /// gives the properties as they are now.
    ///
    /// A block is wired once: the names stay as they are for as long as it lives, and so
    /// does the meaning of every snapshot taken from then on. Wire it before the first
    /// snapshot that is to be restored: one from before is refused by
    /// [`Self::try_restore`], because it does not say what was held. A block that is
    /// never wired steps exactly as it did before there was any wiring.
    ///
    /// Whether the flight model lets a property be written shows only when it is
    /// written: see [`Self::hold_wired`].
    ///
    /// # Errors
    ///
    /// [`BlockError::InputOutOfRange`] when the block is wired already, or naming the
    /// property the aircraft does not have, the one in `set` whose writing starts an
    /// action (a reset, a trim, a linearization, engines set running), or the one that
    /// stands twice in `set`, under one name or under two (`engine/x` and `engine[0]/x`);
    /// [`BlockError::NonFiniteState`] naming one that does not read as a finite number;
    /// [`BlockError::Fdm`] for a name that is no property path. The block is unchanged
    /// then.
    pub fn wire(&mut self, read: &[String], set: &[String]) -> Result<(), BlockError> {
        if self.wiring.is_wired() {
            return Err(out_of_range(
                "wiring",
                "the block is wired already; a block is wired once".to_owned(),
            ));
        }
        let wiring = Wiring::resolve(&self.fdm, read, set)?;
        let mut values = WiredValues {
            names: Arc::clone(&wiring.names),
            held: vec![None; set.len()],
            read: Vec::new(),
        };
        wiring.read_into(&mut self.fdm, &mut values)?;
        self.wiring = wiring;
        self.latest.wired = values;
        Ok(())
    }

    /// States the wired properties to set, in the order they were given to
    /// [`Self::wire`]: `Some(value)` is written before every step from the next one on,
    /// after everything the block writes itself; `None` writes nothing. The statement is
    /// whole: it replaces the one before.
    ///
    /// The values are written one after another in that same order. Where the writing of
    /// one property decides what the next one acts on (a selector, then a command to
    /// what is selected), the order given to [`Self::wire`] is the order that counts.
    ///
    /// Hold what the flight model takes as given. Holding is a write before the step and
    /// nothing more: the output of one of the model's own channels has the channel's
    /// value again after the step, and a state of the model (where an actuator has got
    /// to) runs on from what was held. A property let go is no longer written: one the
    /// model only takes as given keeps the last value written until the model or the
    /// block writes it.
    ///
    /// A property the flight model does not let be written (one it only tells) is found
    /// at the first step that writes it: that step fails with
    /// [`BlockError::InputOutOfRange`] naming the property, the aircraft stays where it
    /// was, and every step fails so until the property is let go.
    ///
    /// # Errors
    ///
    /// [`BlockError::InputOutOfRange`] when `values` is not as long as the properties to
    /// set, or names the property whose value is not finite. Nothing changes then.
    pub fn hold_wired(&mut self, values: &[Option<f64>]) -> Result<(), BlockError> {
        let names = &self.wiring.names.set;
        if values.len() != names.len() {
            return Err(out_of_range(
                "wired values",
                format!(
                    "{} values for {} properties to set",
                    values.len(),
                    names.len()
                ),
            ));
        }
        for (name, value) in names.iter().zip(values) {
            if value.is_some_and(|value| !value.is_finite()) {
                return Err(out_of_range(
                    "wired values",
                    format!("the value for the property {name} is not finite"),
                ));
            }
        }
        self.latest.wired.held.clear();
        self.latest.wired.held.extend_from_slice(values);
        Ok(())
    }

    /// The wired properties to read, in the order they were given to [`Self::wire`], as
    /// the latest step left them. Empty in a block that is not wired.
    #[must_use]
    pub fn wired(&self) -> &[f64] {
        &self.latest.wired.read
    }

    /// What is held for the wired properties to set, in the order they were given to
    /// [`Self::wire`].
    #[must_use]
    pub fn held_wired(&self) -> &[Option<f64>] {
        &self.latest.wired.held
    }
}
