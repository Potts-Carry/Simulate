//! The scenes of the hurricane mission film, in the order the aircraft reaches them.

/// Where a scene is filmed from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Viewpoint {
    /// The pilot's eyes, turning from the first pan angle to the second (degrees right).
    Cockpit {
        /// Head turn at the start and end of the scene.
        pan_deg: [f64; 2],
    },
    /// A camera flying in formation, moving from the first value of each pair to the second.
    Outside {
        /// Bearing of the camera from the aircraft, degrees clockwise from the course.
        azimuth_deg: [f64; 2],
        /// Height angle of the camera above the aircraft, degrees.
        elevation_deg: [f64; 2],
        /// Distance in multiples of the aircraft's own chase distance.
        distance: [f64; 2],
        /// How far above the aircraft the camera aims, in chase distances.
        lift: f64,
    },
}

/// One uncut stretch of the flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Scene {
    /// Short name used in the mission log.
    pub(super) name: &'static str,
    /// Distance past the eye where the scene starts, metres. Negative while inbound.
    pub(super) start_along_m: f64,
    /// Length on film, seconds.
    pub(super) seconds: u32,
    /// Simulated seconds per film second.
    pub(super) pace: f64,
    /// Camera position.
    pub(super) view: Viewpoint,
}

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "approach",
        start_along_m: -92_000.0,
        seconds: 7,
        pace: 1.0,
        view: Viewpoint::Outside {
            azimuth_deg: [214.0, 196.0],
            elevation_deg: [7.0, 4.0],
            distance: [1.5, 1.25],
            lift: 0.10,
        },
    },
    Scene {
        name: "first-band",
        start_along_m: -80_500.0,
        seconds: 7,
        pace: 1.0,
        view: Viewpoint::Cockpit {
            pan_deg: [0.0, 0.0],
        },
    },
    Scene {
        name: "between-bands",
        start_along_m: -52_500.0,
        seconds: 6,
        pace: 1.0,
        view: Viewpoint::Outside {
            azimuth_deg: [118.0, 146.0],
            elevation_deg: [5.0, 3.0],
            distance: [1.3, 1.1],
            lift: 0.08,
        },
    },
    Scene {
        name: "eyewall",
        start_along_m: -23_500.0,
        seconds: 10,
        pace: 1.0,
        view: Viewpoint::Cockpit {
            pan_deg: [0.0, 0.0],
        },
    },
    Scene {
        name: "eyewall-outside",
        start_along_m: -20_500.0,
        seconds: 5,
        pace: 1.0,
        view: Viewpoint::Outside {
            azimuth_deg: [148.0, 160.0],
            elevation_deg: [5.0, 4.0],
            distance: [0.85, 0.80],
            lift: 0.05,
        },
    },
    Scene {
        name: "breakout",
        start_along_m: -15_900.0,
        seconds: 14,
        pace: 2.5,
        view: Viewpoint::Cockpit {
            pan_deg: [0.0, 0.0],
        },
    },
    Scene {
        name: "stadium",
        start_along_m: -9_000.0,
        seconds: 14,
        pace: 1.0,
        view: Viewpoint::Outside {
            azimuth_deg: [150.0, 262.0],
            elevation_deg: [6.0, 9.0],
            distance: [1.3, 1.9],
            lift: 0.16,
        },
    },
    Scene {
        name: "eye-centre",
        start_along_m: -1_500.0,
        seconds: 7,
        pace: 1.0,
        view: Viewpoint::Cockpit {
            pan_deg: [-50.0, 35.0],
        },
    },
    Scene {
        name: "far-wall",
        start_along_m: 10_300.0,
        seconds: 10,
        pace: 3.0,
        view: Viewpoint::Cockpit {
            pan_deg: [0.0, 0.0],
        },
    },
    Scene {
        name: "departure",
        start_along_m: 97_000.0,
        seconds: 8,
        pace: 1.0,
        view: Viewpoint::Outside {
            azimuth_deg: [28.0, 8.0],
            elevation_deg: [6.0, 12.0],
            distance: [1.3, 2.2],
            lift: 0.10,
        },
    },
];
