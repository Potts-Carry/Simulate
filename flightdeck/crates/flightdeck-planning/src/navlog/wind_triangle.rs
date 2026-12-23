//! The wind triangle.

/// Heading correction and groundspeed for a course in a wind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindTriangle {
    /// Angle to add to the course to hold it, degrees, positive to the right.
    pub correction_deg: f64,
    /// Groundspeed along the course in knots.
    pub groundspeed_kt: f64,
    /// Headwind component in knots, negative for a tailwind.
    pub headwind_kt: f64,
}

/// Solves the wind triangle, or returns `None` when the course cannot be held with headway.
#[must_use]
pub fn solve_wind_triangle(
    course_true_deg: f64,
    true_airspeed_kt: f64,
    wind_east_kt: f64,
    wind_north_kt: f64,
) -> Option<WindTriangle> {
    let (sin, cos) = course_true_deg.to_radians().sin_cos();
    let along = wind_east_kt * sin + wind_north_kt * cos;
    // Positive when the air pushes the aircraft to the right of course.
    let across = wind_east_kt * cos - wind_north_kt * sin;
    let ratio = -across / true_airspeed_kt;
    if !ratio.is_finite() || ratio.abs() >= 1.0 {
        return None;
    }
    let correction = ratio.asin();
    let groundspeed_kt = true_airspeed_kt * correction.cos() + along;
    (groundspeed_kt >= 1.0).then_some(WindTriangle {
        correction_deg: correction.to_degrees(),
        groundspeed_kt,
        headwind_kt: -along,
    })
}
