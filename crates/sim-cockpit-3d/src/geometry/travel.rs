//! Validated oriented bounding boxes, motion axes, and travel interpolation maps.

use glam::DVec3;
use sim_aircraft_systems::{Control, Place, Travel};

use crate::error::Cockpit3dError;
use crate::schema::{MotionSpec, TouchBoxSpec};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Obb {
    pub(crate) centre: DVec3,
    pub(crate) axes: [DVec3; 3],
    pub(crate) half: DVec3,
    pub(crate) volume: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum MotionAxis {
    Turn { origin: DVec3, axis: DVec3 },
    Slide { origin: DVec3, axis: DVec3 },
}

impl MotionAxis {
    pub(crate) fn origin(self) -> DVec3 {
        match self {
            Self::Turn { origin, .. } | Self::Slide { origin, .. } => origin,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum TravelMap {
    Fixed,
    Detents(Vec<f64>),
    RangeLinear {
        least: f64,
        most: f64,
        travel_least: f64,
        travel_most: f64,
    },
    RangeMarks(Vec<(f64, f64)>),
}

impl TravelMap {
    pub(crate) fn eval(&self, at: Place) -> f64 {
        match (self, at) {
            (Self::Detents(values), Place::Detent(idx)) => {
                values.get(usize::from(idx)).copied().unwrap_or(0.0)
            }
            (
                Self::RangeLinear {
                    least,
                    most,
                    travel_least,
                    travel_most,
                },
                Place::At(val),
            ) => {
                let span = most - least;
                if span.abs() <= f64::EPSILON {
                    *travel_least
                } else {
                    let t = ((val - least) / span).clamp(0.0, 1.0);
                    travel_least + t * (travel_most - travel_least)
                }
            }
            (Self::RangeMarks(points), Place::At(val)) => lerp_points(points, val),
            _ => 0.0,
        }
    }
}

fn lerp_points(points: &[(f64, f64)], x: f64) -> f64 {
    let Some(&(x0, y0)) = points.first() else {
        return 0.0;
    };
    if x <= x0 {
        return y0;
    }
    let mut prev = (x0, y0);
    for &(px, py) in points.iter().skip(1) {
        if x <= px {
            let span = px - prev.0;
            if span.abs() <= f64::EPSILON {
                return py;
            }
            let t = (x - prev.0) / span;
            return prev.1 + t * (py - prev.1);
        }
        prev = (px, py);
    }
    prev.1
}

pub(crate) fn validate_obb(ctrl_id: &str, ts: &TouchBoxSpec) -> Result<Obb, Cockpit3dError> {
    let bad = |detail| Cockpit3dError::InvalidGeometry {
        control: ctrl_id.to_owned(),
        detail,
    };
    let centre = DVec3::from_array(ts.centre);
    let half = DVec3::from_array(ts.half);
    if !centre.is_finite() || !half.is_finite() || half.min_element() <= 0.0 {
        return Err(bad(
            "touch box requires finite centre and positive half extents",
        ));
    }
    let [a0, a1, a2] = ts.axes.map(DVec3::from_array);
    let axes = [a0, a1, a2];
    let mut norm = [DVec3::X, DVec3::Y, DVec3::Z];
    for (out, v) in norm.iter_mut().zip(axes) {
        if !v.is_finite() || v.length_squared() <= 1e-12 {
            return Err(bad("touch box axis must be finite and non-zero"));
        }
        *out = v.normalize();
    }
    let volume = 8.0 * half.x * half.y * half.z;
    Ok(Obb {
        centre,
        axes: norm,
        half,
        volume,
    })
}

pub(crate) fn parse_motion_axis(
    ctrl_id: &str,
    ms: &MotionSpec,
) -> Result<MotionAxis, Cockpit3dError> {
    let bad = |detail| Cockpit3dError::InvalidGeometry {
        control: ctrl_id.to_owned(),
        detail,
    };
    let origin = DVec3::from_array(ms.origin);
    let raw_axis = DVec3::from_array(ms.axis);
    if !origin.is_finite() || !raw_axis.is_finite() || raw_axis.length_squared() <= 1e-12 {
        return Err(bad(
            "motion origin and axis must be finite with non-zero axis",
        ));
    }
    let axis = raw_axis.normalize();
    match ms.kind.as_str() {
        "turn" => Ok(MotionAxis::Turn { origin, axis }),
        "slide" => Ok(MotionAxis::Slide { origin, axis }),
        _ => Err(bad("motion type must be `turn` or `slide`")),
    }
}

pub(crate) fn compile_travel(
    ctrl_id: &str,
    inv: &Control,
    ms: &MotionSpec,
) -> Result<TravelMap, Cockpit3dError> {
    let miss = |expected: String| Cockpit3dError::MissingTravel {
        control: ctrl_id.to_owned(),
        expected,
    };
    match &inv.travel {
        Travel::Fixed => Ok(TravelMap::Fixed),
        Travel::Detents { places, .. } => {
            let mut values = Vec::with_capacity(places.len());
            for place in places {
                let v = ms
                    .travel
                    .get(&place.name)
                    .copied()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| miss(place.name.clone()))?;
                values.push(v);
            }
            Ok(TravelMap::Detents(values))
        }
        Travel::Range {
            least, most, marks, ..
        } => {
            if let (Some(&tl), Some(&tm)) = (ms.travel.get("least"), ms.travel.get("most")) {
                if !tl.is_finite() || !tm.is_finite() {
                    return Err(miss("least/most (non-finite)".to_owned()));
                }
                return Ok(TravelMap::RangeLinear {
                    least: *least,
                    most: *most,
                    travel_least: tl,
                    travel_most: tm,
                });
            }
            if !marks.is_empty() {
                let mut pts = Vec::with_capacity(marks.len());
                for mark in marks {
                    let v = ms
                        .travel
                        .get(&mark.name)
                        .copied()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| miss(mark.name.clone()))?;
                    pts.push((mark.at, v));
                }
                pts.sort_by(|a, b| a.0.total_cmp(&b.0));
                return Ok(TravelMap::RangeMarks(pts));
            }
            Err(miss("least/most".to_owned()))
        }
    }
}
