use super::DialSource;

/// One real ball in a recessed inclinometer, sharing the calibrated
/// pointer law used by the flat panel. Distances refer to the dial plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inclinometer {
    /// Index of the moving pointer in this slot.
    pub hand: usize,
    /// Distance from the centre of curvature to the centre of the ball.
    pub arm_mm: f32,
    /// Physical radius of the ball.
    pub radius_mm: f32,
    /// Upper and lower limits of the recessed backing, down from centre.
    pub band_mm: [f32; 2],
}

impl DialSource {
    /// Ball and its backing, when the pack specifies a recess behind a
    /// curved tube. A flat dial continues to use the pointer outline.
    #[must_use]
    pub fn inclinometer(&self) -> Option<Inclinometer> {
        self.inclinometer
    }

    pub(in crate::dials) fn fit_inclinometer(&mut self, band: [f32; 2]) -> Option<()> {
        let (hand, pointer) = self
            .builtin?
            .pointers
            .iter()
            .enumerate()
            .find(|(_, p)| p.style.shape == indicate_instrument_analog::PointerShape::Ball)?;
        let [top, bottom] = band;
        let radius = pointer.style.width * 0.5;
        let arm = pointer.style.length;
        let centre = pointer.pivot[1] + arm;
        if !(-1. <= top && top < centre - radius && centre + radius < bottom && bottom <= 1.) {
            return None;
        }
        self.inclinometer = Some(Inclinometer {
            hand,
            arm_mm: arm * self.face_radius_mm,
            radius_mm: radius * self.face_radius_mm,
            band_mm: band.map(|d| d * self.face_radius_mm),
        });
        Some(())
    }
}
