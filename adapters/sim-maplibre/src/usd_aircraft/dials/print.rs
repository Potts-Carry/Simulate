//! The printed faces and strips of a panel's dials, one of each however many
//! repeaters show it.

use std::collections::BTreeMap;

use sim_indicate::{DialSource, FaceBake, FaceTable, SlotDial, bake_face};
use tracing::warn;

use super::atlas::AtlasBuilder;
use super::{FACE_PX, drum, linear_rgb};
use crate::PartSurface;

/// A window's baked digit strip, or a tape's card with its rows.
type Strip = (FaceBake, Option<u32>);

/// Every distinct dial's bakes, by layout slot.
pub(super) struct Prints(BTreeMap<usize, (FaceBake, Option<Strip>)>);

/// Where one dial's print lies in the atlas.
pub(super) struct Place {
    face: [f32; 4],
    /// Where the strip lies, with the rows of a tape.
    pub(super) strip: Option<([f32; 4], Option<u32>)>,
}

impl Prints {
    pub(super) fn bake<'a>(
        dials: impl Iterator<Item = &'a SlotDial>,
        lettering: &FaceTable<'_>,
    ) -> Self {
        let mut prints = BTreeMap::new();
        for dial in dials {
            if prints.contains_key(&dial.slot) {
                continue;
            }
            match bake_face(&dial.dial, FACE_PX, lettering) {
                Ok(face) => {
                    prints.insert(dial.slot, (face, drum::bake_strip(dial, lettering)));
                }
                Err(err) => warn!(slot = %dial.name, error = %err, "dial face did not bake"),
            }
        }
        Self(prints)
    }

    /// Atlas cells the prints take.
    pub(super) fn count(&self) -> usize {
        let strips = self.0.values().filter(|(_, strip)| strip.is_some());
        self.0.len() + strips.count()
    }

    pub(super) fn place(
        self,
        atlas: &mut AtlasBuilder,
        cells: &mut impl Iterator<Item = u32>,
    ) -> Option<BTreeMap<usize, Place>> {
        let mut set = |bake: &FaceBake| {
            Some(atlas.place(cells.next()?, [bake.width, bake.height], &bake.rgba))
        };
        let mut places = BTreeMap::new();
        for (slot, (face, strip)) in &self.0 {
            let face = set(face)?;
            let strip = match strip {
                Some((bake, rows)) => Some((set(bake)?, *rows)),
                None => None,
            };
            places.insert(*slot, Place { face, strip });
        }
        Some(places)
    }
}

impl Place {
    /// The face's print. The bake spans the case and the quad the visible face.
    pub(super) fn surface(&self, dial: &DialSource) -> PartSurface {
        let [u, v, du, dv] = self.face;
        let share = dial.face_radius_mm() / (0.5 * dial.case_diameter_mm());
        let inset = 0.5 * (1.0 - share);
        PartSurface::Display {
            uv_rect: [u + du * inset, v + dv * inset, du * share, dv * share],
            glow_rgb: dial.glow().map_or([0.0; 3], linear_rgb),
        }
    }
}
