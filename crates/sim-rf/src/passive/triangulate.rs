//! Bearing-only geolocation via linear seed and angular-residual Levenberg-Marquardt MLE.

use core::f64::consts::{PI, TAU};

use glam::{DMat2, DVec2, DVec3};
use sim_geo::{LocalFrame, ecef_to_geodetic, geodetic_to_ecef};

use super::{BearingLine, EmitterFix, MIN_SPAN_DEG};

/// Minimum slant range clamp during Jacobian evaluation, metres.
const MIN_RANGE_M: f64 = 50.0;
/// Maximum horizontal 95% error radius reported as a valid fix, metres.
const MAX_ACCURACY_M: f64 = 50_000.0;
/// From one standard deviation to 95% horizontal radius.
const NINETY_FIVE_ACROSS: f64 = 1.73;
/// Maximum Levenberg-Marquardt iterations after the linear WLS seed.
const MAX_ITERATIONS: usize = 12;
/// Initial damping factor for Levenberg-Marquardt.
const INITIAL_LAMBDA: f64 = 1.0e-6;
/// Step norm stopping threshold, metres.
const CONVERGED_M: f64 = 0.05;
/// Minimum determinant for a well-conditioned 2x2 normal matrix.
const MIN_DETERMINANT: f64 = 1.0e-12;
/// Minimum angular uncertainty used when weighting bearing lines, radians.
const MIN_SIGMA_RAD: f64 = 1.0e-4;

#[derive(Debug, Clone, Copy)]
struct ProjectedLine {
    origin: DVec2,
    azimuth_rad: f64,
    dir: DVec2,
    normal: DVec2,
    sigma_rad: f64,
}

/// Fuses two or more bearing lines into a horizontal position fix, if parallax suffices.
#[must_use]
pub fn triangulate(lines: &[BearingLine]) -> Option<EmitterFix> {
    if lines.len() < 2 {
        return None;
    }
    let reference = lines.last()?;
    let frame = LocalFrame::at(&reference.origin);
    let ref_ecef = geodetic_to_ecef(&reference.origin);
    let projected: Vec<ProjectedLine> = lines
        .iter()
        .map(|line| {
            let delta = geodetic_to_ecef(&line.origin) - ref_ecef;
            let origin = frame.ecef_to_ned_vector(delta).truncate();
            let (sin_az, cos_az) = libm::sincos(line.azimuth_rad);
            ProjectedLine {
                origin,
                azimuth_rad: line.azimuth_rad,
                dir: DVec2::new(cos_az, sin_az),
                normal: DVec2::new(-sin_az, cos_az),
                sigma_rad: line.sigma_rad.max(MIN_SIGMA_RAD),
            }
        })
        .collect();
    let seed = solve_linear_seed(&projected)?;
    let (estimate, covariance) = refine_mle(&projected, seed)?;
    let span_deg = geometric_span_deg(&projected, estimate);
    if !has_cross_baseline(&projected, estimate) || span_deg < MIN_SPAN_DEG {
        return None;
    }
    let forward = projected
        .iter()
        .filter(|line| (estimate - line.origin).dot(line.dir) > 0.0)
        .count();
    if forward.saturating_mul(2) <= projected.len() {
        return None;
    }
    let trace = covariance.x_axis.x + covariance.y_axis.y;
    let valid_cov = covariance.x_axis.x.is_finite()
        && covariance.y_axis.y.is_finite()
        && covariance.x_axis.x > 0.0
        && covariance.y_axis.y > 0.0
        && trace.is_finite()
        && trace > 0.0;
    if !valid_cov {
        return None;
    }
    let accuracy_m = NINETY_FIVE_ACROSS * libm::sqrt(trace);
    if !accuracy_m.is_finite() || accuracy_m > MAX_ACCURACY_M {
        return None;
    }
    let ecef = ref_ecef + frame.ned_to_ecef() * DVec3::new(estimate.x, estimate.y, 0.0);
    let mut position = ecef_to_geodetic(ecef);
    position.height_m = reference.origin.height_m;
    Some(EmitterFix {
        position,
        accuracy_m,
        samples: projected.len(),
        span_deg,
    })
}

/// Unweighted orthogonal-line WLS used purely as an initial guess.
fn solve_linear_seed(lines: &[ProjectedLine]) -> Option<DVec2> {
    let mut normal = DMat2::ZERO;
    let mut rhs = DVec2::ZERO;
    for line in lines {
        let weight = 1.0 / (line.sigma_rad * line.sigma_rad);
        let n = line.normal;
        normal += DMat2::from_cols(n * (weight * n.x), n * (weight * n.y));
        rhs += n * (weight * n.dot(line.origin));
    }
    let det = normal.determinant();
    if !det.is_finite() || det.abs() < MIN_DETERMINANT {
        return None;
    }
    let estimate = normal.inverse() * rhs;
    estimate.is_finite().then_some(estimate)
}

/// Levenberg-Marquardt refinement minimizing squared angular bearing residuals.
fn refine_mle(lines: &[ProjectedLine], seed: DVec2) -> Option<(DVec2, DMat2)> {
    let mut estimate = seed;
    let mut lambda = INITIAL_LAMBDA;
    let mut cost = angular_system(lines, estimate).0;
    for _ in 0..MAX_ITERATIONS {
        let (_, fisher, grad) = angular_system(lines, estimate);
        let damped = fisher + DMat2::from_diagonal(DVec2::splat(lambda));
        let det = damped.determinant();
        if !det.is_finite() || det.abs() < MIN_DETERMINANT {
            lambda *= 10.0;
            continue;
        }
        let step = damped.inverse() * grad;
        if !step.is_finite() {
            return None;
        }
        if step.length() < CONVERGED_M {
            break;
        }
        let candidate = estimate + step;
        let next_cost = angular_system(lines, candidate).0;
        if next_cost.is_finite() && next_cost < cost {
            estimate = candidate;
            cost = next_cost;
            lambda = (lambda * 0.1).max(1.0e-12);
        } else {
            lambda = (lambda * 10.0).min(1.0e12);
        }
    }
    let (_, fisher, _) = angular_system(lines, estimate);
    let det = fisher.determinant();
    if !det.is_finite() || det.abs() < MIN_DETERMINANT {
        return None;
    }
    let cov = fisher.inverse();
    (estimate.is_finite() && cov.is_finite()).then_some((estimate, cov))
}

/// Returns `(cost, fisher_information, gradient)` for angular bearing residuals at `est`.
fn angular_system(lines: &[ProjectedLine], est: DVec2) -> (f64, DMat2, DVec2) {
    let min_r_sq = MIN_RANGE_M * MIN_RANGE_M;
    let mut cost = 0.0_f64;
    let mut fisher = DMat2::ZERO;
    let mut grad = DVec2::ZERO;
    for line in lines {
        let d = est - line.origin;
        let r_sq = d.length_squared().max(min_r_sq);
        let pred_az = libm::atan2(d.y, d.x);
        let residual = wrap_pi(line.azimuth_rad - pred_az);
        let g = DVec2::new(-d.y / r_sq, d.x / r_sq);
        let inv_var = 1.0 / (line.sigma_rad * line.sigma_rad);
        cost += residual * residual * inv_var;
        fisher += DMat2::from_cols(g * (inv_var * g.x), g * (inv_var * g.y));
        grad += g * (inv_var * residual);
    }
    (cost, fisher, grad)
}

fn wrap_pi(angle_rad: f64) -> f64 {
    (angle_rad + PI).rem_euclid(TAU) - PI
}

fn has_cross_baseline(lines: &[ProjectedLine], estimate: DVec2) -> bool {
    let mean_dir: DVec2 = lines.iter().map(|line| line.dir).sum();
    let unit = mean_dir.normalize_or_zero();
    if unit.length_squared() == 0.0 {
        return false;
    }
    let normal = DVec2::new(-unit.y, unit.x);
    let mut min_perp = f64::INFINITY;
    let mut max_perp = f64::NEG_INFINITY;
    let mut range_sum = 0.0_f64;
    for line in lines {
        let perp = line.origin.dot(normal);
        min_perp = min_perp.min(perp);
        max_perp = max_perp.max(perp);
        range_sum += (estimate - line.origin).length();
    }
    let mean_range = (range_sum / lines.len() as f64).max(MIN_RANGE_M);
    let cross_m = max_perp - min_perp;
    libm::atan2(cross_m, mean_range).to_degrees() >= MIN_SPAN_DEG
}

fn geometric_span_deg(lines: &[ProjectedLine], estimate: DVec2) -> f64 {
    let mut best = 0.0_f64;
    for (idx, a) in lines.iter().enumerate() {
        let va = (estimate - a.origin).normalize_or_zero();
        if va.length_squared() == 0.0 {
            continue;
        }
        for b in lines.iter().skip(idx.wrapping_add(1)) {
            let vb = (estimate - b.origin).normalize_or_zero();
            if vb.length_squared() == 0.0 {
                continue;
            }
            let angle = libm::acos(va.dot(vb).clamp(-1.0, 1.0)).to_degrees();
            if angle > best {
                best = angle;
            }
        }
    }
    best
}
