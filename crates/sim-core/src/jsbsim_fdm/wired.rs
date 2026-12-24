//! Properties of a JSBSim aircraft that something outside the block reads and holds by
//! the names its own model file gives them: an aircraft's systems read what the flight
//! model works out (a spool speed, a gear leg's travel) and state what it is to take as
//! given (a starter's torque, a valve, a spool it does not turn itself yet).
//!
//! The names are resolved once. A value held is written before every step, after the
//! block's own writes, until it is replaced or let go; let go, the property is the flight
//! model's own again. What is held and what was read are part of the block's snapshot, so
//! a flight taken back holds and tells what it did then.

use jsbsim::{Fdm, NodeId};

use super::{BLOCK, JsbsimFdmBlock, fdm_error};
use crate::BlockError;

/// A property by its name and where it is in the loaded model.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wire {
    name: String,
    node: NodeId,
}

/// The wired properties of a block, resolved at [`JsbsimFdmBlock::wire`]. It does not
/// change afterwards and is not part of a snapshot.
#[derive(Debug, Clone, Default)]
pub(super) struct Wiring {
    read: Vec<Wire>,
    set: Vec<Wire>,
}

/// What is held for the wired properties and what was last read of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct WiredValues {
    /// For each property to set, in the wiring's order: the value held, or `None` while
    /// the property is the flight model's own.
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

impl Wiring {
    /// Finds every name in the loaded model. A name the model does not have, and a name
    /// that stands twice among those to set, are refused by name.
    fn resolve(fdm: &Fdm, read: &[String], set: &[String]) -> Result<Self, BlockError> {
        let find = |name: &String| -> Result<Wire, BlockError> {
            let node = fdm.node(name).map_err(fdm_error)?.ok_or_else(|| {
                out_of_range(
                    "wiring",
                    format!("the loaded aircraft has no property {name}"),
                )
            })?;
            Ok(Wire {
                name: name.clone(),
                node,
            })
        };
        let mut seen: Vec<&String> = Vec::with_capacity(set.len());
        for name in set {
            if seen.contains(&name) {
                return Err(out_of_range(
                    "wiring",
                    format!("the property {name} is to be set twice"),
                ));
            }
            seen.push(name);
        }
        Ok(Self {
            read: read.iter().map(find).collect::<Result<_, _>>()?,
            set: set.iter().map(find).collect::<Result<_, _>>()?,
        })
    }

    /// Writes every value held. A property the model does not let be written is refused
    /// by name.
    pub(super) fn write_held(&self, fdm: &mut Fdm, values: &WiredValues) -> Result<(), BlockError> {
        for (wire, held) in self.set.iter().zip(&values.held) {
            let Some(value) = *held else {
                continue;
            };
            if !fdm.write_node(wire.node, value).map_err(fdm_error)? {
                return Err(out_of_range(
                    "wiring",
                    format!("the property {} cannot be written", wire.name),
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
        for wire in &self.read {
            let value = fdm.read_node(wire.node).map_err(fdm_error)?;
            if !value.is_finite() {
                return Err(BlockError::NonFiniteState {
                    block: BLOCK,
                    detail: format!("the property {} reads {value}", wire.name),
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
    /// and those that can be held (`set`), replacing any wiring there was. Nothing is held
    /// at first, and [`Self::wired`] gives the properties as they are now.
    ///
    /// A block that is never wired steps exactly as it did before there was any wiring.
    ///
    /// # Errors
    ///
    /// [`BlockError::InputOutOfRange`] naming the property the aircraft does not have or
    /// that stands twice in `set`; [`BlockError::NonFiniteState`] naming one that does not
    /// read as a finite number; [`BlockError::Fdm`] for a name that is no property path.
    /// The block is unchanged then.
    pub fn wire(&mut self, read: &[String], set: &[String]) -> Result<(), BlockError> {
        let wiring = Wiring::resolve(&self.fdm, read, set)?;
        let mut values = WiredValues {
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
    /// after everything the block writes itself; `None` leaves the property to the flight
    /// model. The statement is whole: it replaces the one before.
    ///
    /// # Errors
    ///
    /// [`BlockError::InputOutOfRange`] when `values` is not as long as the properties to
    /// set, or names the property whose value is not finite. Nothing changes then.
    pub fn hold_wired(&mut self, values: &[Option<f64>]) -> Result<(), BlockError> {
        if values.len() != self.wiring.set.len() {
            return Err(out_of_range(
                "wired values",
                format!(
                    "{} values for {} properties to set",
                    values.len(),
                    self.wiring.set.len()
                ),
            ));
        }
        for (wire, value) in self.wiring.set.iter().zip(values) {
            if value.is_some_and(|value| !value.is_finite()) {
                return Err(out_of_range(
                    "wired values",
                    format!("the value for the property {} is not finite", wire.name),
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
