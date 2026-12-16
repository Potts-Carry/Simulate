//! Silhouettes for relief that cannot be expressed by the generic
//! pointer shapes. All coordinates are in face radii, Y down.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(in crate::dials) enum Blade {
    Diamond,
}

impl Blade {
    pub(super) fn outline(self) -> &'static [[f32; 2]] {
        match self {
            // The Weston-type luminous diamond sits just inboard of
            // the ticks. A fine index continues past the diamond.
            Self::Diamond => &[
                [-0.019, -0.135],
                [-0.019, -0.641],
                [-0.056, -0.714],
                [-0.008, -0.793],
                [0., -0.893],
                [0.008, -0.793],
                [0.056, -0.714],
                [0.019, -0.641],
                [0.019, -0.135],
            ],
        }
    }
}
