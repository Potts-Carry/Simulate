//! The parts of the drawn cockpit that are lamps, and the lamp that each belongs to.

use std::collections::BTreeSet;

use crate::error::Cockpit3dError;
use crate::geometry::CockpitScene;
use crate::schema::LampSpec;

/// The parts that are lamps, in the order of the manifest.
#[derive(Debug, Clone, Default)]
pub(super) struct LampParts {
    /// The name of the lamp that each part belongs to.
    names: Vec<String>,
    prims: Vec<String>,
}

impl LampParts {
    /// The parts of `specs`.
    ///
    /// # Errors
    ///
    /// [`Cockpit3dError::DuplicateLamp`] when two entries have one name, and
    /// [`Cockpit3dError::SharedLampPart`] when they have one part.
    pub(super) fn compile(specs: Vec<LampSpec>) -> Result<Self, Cockpit3dError> {
        let mut seen = BTreeSet::new();
        let mut parts = Self::default();
        for LampSpec { id, prims } in specs {
            if !seen.insert(id.clone()) {
                return Err(Cockpit3dError::DuplicateLamp(id));
            }
            for prim in prims {
                if parts.prims.contains(&prim) {
                    return Err(Cockpit3dError::SharedLampPart { lamp: id, prim });
                }
                parts.names.push(id.clone());
                parts.prims.push(prim);
            }
        }
        Ok(parts)
    }
}

impl CockpitScene {
    /// The parts that are lamps, by their USD prim paths. Which of them is lit is not of the
    /// scene, which does not know what avionics are aboard.
    #[must_use]
    pub fn lamp_prims(&self) -> &[String] {
        &self.lamps.prims
    }

    /// The name of the lamp that each of [`lamp_prims`](Self::lamp_prims) belongs to.
    #[must_use]
    pub fn lamp_names(&self) -> &[String] {
        &self.lamps.names
    }
}
