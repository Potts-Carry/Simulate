//! The lamps of the avionics installed, on the parts of the drawn cockpit that are theirs.

use sim_avionics_bay::{InstalledAvionics, LampLight, PanelLamp};
use tracing::warn;

use crate::flight::Flight;

/// The lamps that glow in the drawn cockpit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LitLamps<'a> {
    /// The parts that are lamps, by their prim paths.
    pub(crate) prims: &'a [String],
    /// The light of each, as a share of what its material gives off, in linear red, green and
    /// blue.
    pub(crate) light: Vec<[f32; 3]>,
}

impl Flight {
    /// Finds the lamps of the avionics installed in the drawn cockpit, and says in the log
    /// which of them it has no place for.
    pub(super) fn place_lamps(&mut self) {
        let names = self.lamp_names();
        let lamps = self.bay.lamps();
        let of_the_set = |name: &String| lamps.iter().position(|lamp| lamp.id() == *name);
        self.cockpit_3d.lamps = names.iter().map(of_the_set).collect();
        let unplaced = self.unplaced_lamps();
        if !unplaced.is_empty() {
            warn!(
                ?unplaced,
                "the aircraft's cockpit has no place for lamps of its avionics; nobody sees them"
            );
        }
    }

    /// The names of the lamps of the avionics installed that the drawn cockpit has no place
    /// for.
    #[must_use]
    pub(crate) fn unplaced_lamps(&self) -> Vec<String> {
        let placed = self.lamp_names();
        let lamps = self.bay.lamps().iter().map(PanelLamp::id);
        lamps.filter(|lamp| !placed.contains(lamp)).collect()
    }

    /// The name of the lamp that each lamp part of the drawn cockpit belongs to.
    pub(super) fn lamp_names(&self) -> &[String] {
        let scene = self.cockpit_3d.scene.as_ref();
        scene.map_or(&[], |scene| scene.lamp_names())
    }

    /// The lamps of the drawn cockpit as the avionics installed light them now.
    #[must_use]
    pub(crate) fn lit_lamps(&self) -> LitLamps<'_> {
        let Some(scene) = &self.cockpit_3d.scene else {
            return LitLamps::default();
        };
        let lamps = self.avionics().map_or(&[][..], InstalledAvionics::lamps);
        let light = |of_the_set: &Option<usize>| {
            let lit = of_the_set.and_then(|lamp| lamps.get(lamp));
            lit.map_or([0.0; 3], LampLight::emission)
        };
        LitLamps {
            prims: scene.lamp_prims(),
            light: self.cockpit_3d.lamps.iter().map(light).collect(),
        }
    }
}
