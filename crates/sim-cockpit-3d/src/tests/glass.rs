//! Rays on the glass of a screen.

use glam::DVec3;

use crate::{Glass, Ray};

/// A screen 0.4 m wide and 0.2 m high, a metre ahead of the eye, whose top leans away.
const LEANING: Glass = Glass {
    top_left: DVec3::new(-0.2, 1.1, 0.1),
    top_right: DVec3::new(0.2, 1.1, 0.1),
    bottom_left: DVec3::new(-0.2, 1.0, -0.1),
};

fn towards(place: DVec3) -> Ray {
    let origin = DVec3::new(0.3, -0.5, 0.4);
    Ray {
        origin,
        direction: (place - origin) * 3.0,
    }
}

/// The point at these parts of the picture's width and height.
fn place(at: [f64; 2]) -> DVec3 {
    let [x, y] = at;
    LEANING.top_left
        + (LEANING.top_right - LEANING.top_left) * x
        + (LEANING.bottom_left - LEANING.top_left) * y
}

#[test]
fn a_ray_tells_the_place_on_the_picture() {
    for at in [
        [0.0, 0.0],
        [0.25, 0.75],
        [0.9, 0.1],
        [-0.5, 0.5],
        [0.5, 1.5],
    ] {
        let ray = towards(place(at));
        let hit = LEANING.met_by(ray).unwrap();
        for (found, wanted) in hit.at.iter().zip(at) {
            assert!((found - wanted).abs() < 1e-9, "{hit:?} at {at:?}");
        }
        let away = ray.origin.distance(place(at));
        assert!((hit.distance_m - away).abs() < 1e-9);
    }
}

#[test]
fn a_place_beside_the_picture_is_not_on_it() {
    let on = |at| LEANING.met_by(towards(place(at))).unwrap().on_picture();
    assert!(on([0.01, 0.01]) && on([0.99, 0.99]));
    assert!(!on([-0.01, 0.5]) && !on([1.01, 0.5]));
    assert!(!on([0.5, -0.01]) && !on([0.5, 1.01]));
}

#[test]
fn a_ray_that_does_not_come_from_the_front_meets_nothing() {
    let ahead = towards(place([0.5, 0.5]));
    let away = Ray {
        direction: -ahead.direction,
        ..ahead
    };
    assert!(LEANING.met_by(away).is_none());
    let behind = Ray {
        origin: ahead.origin + ahead.direction,
        ..away
    };
    assert!(LEANING.met_by(behind).is_none(), "from behind the panel");
    let along = Ray {
        direction: LEANING.top_right - LEANING.top_left,
        ..ahead
    };
    assert!(LEANING.met_by(along).is_none());
    let nowhere = Ray {
        direction: DVec3::ZERO,
        ..ahead
    };
    assert!(LEANING.met_by(nowhere).is_none());
}
