//! Index strokes independent of the moving hands. The engraved stop
//! bracket spans both ends of the C-2 scale. Its arrows flank the zero.

use indicate_instrument_analog::{DialInput, Mark, Shape};
use serde::Deserialize;

use super::super::source::{FacePaint, Lane};
use super::DialSource;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(in crate::dials) enum Indices {
    D7,
    C2,
}

impl Indices {
    pub(super) fn fits(self, source: &DialSource) -> bool {
        let [hand] = source.pointers.as_slice() else {
            return false;
        };
        let Lane::State(channel) = hand.lane else {
            return false;
        };
        let expected = match self {
            Self::D7 => DialInput::IndicatedAirspeed,
            Self::C2 => DialInput::IndicatedVerticalSpeed,
        };
        channel.input == expected && source.rings.len() == 1
    }
}

impl DialSource {
    pub(in crate::dials) fn dial_indices(&self, mode: FacePaint) -> Vec<Mark<'static>> {
        let (Some(indices), Some(ring)) = (self.indices, self.rings.first()) else {
            return self.altimeter_indices(mode);
        };
        let paint = mode.paint(ring.paint);
        let mut marks = Vec::new();
        let mut add = |shape| marks.push(Mark { shape, paint });
        match indices {
            Indices::D7 => add(Shape::Polygon(&[
                [-0.011, -0.856],
                [-0.011, -0.913],
                [0., -0.982],
                [0.011, -0.913],
                [0.011, -0.856],
            ])),
            Indices::C2 => {
                add(Shape::Arc {
                    center: [0.; 2],
                    radius: 0.883,
                    from_deg: 79.6,
                    to_deg: 100.4,
                    width: 0.018,
                });
                add(Shape::Rect([-0.984, -0.03, 0.16, 0.06]));
                for sign in [-1., 1.] {
                    add(Shape::Line {
                        from: [-0.702, sign * 0.113],
                        to: [-0.681, sign * 0.218],
                        width: 0.023,
                    });
                }
                add(Shape::Polygon(&[
                    [-0.715, -0.205],
                    [-0.664, -0.282],
                    [-0.651, -0.194],
                ]));
                add(Shape::Polygon(&[
                    [-0.715, 0.205],
                    [-0.664, 0.282],
                    [-0.651, 0.194],
                ]));
            }
        }
        marks
    }
}
