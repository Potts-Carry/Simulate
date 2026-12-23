//! Semantic part roles cameras and articulation select WP-3D airframe parts by.

/// Semantic articulation role authored via `custom token sim:partRole` on each USD `Mesh`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wp3dPartRole {
    /// Main fuselage, radomes, empennage, nacelles, and exterior mission hardware.
    CabinExterior,
    /// Pressurized flight deck and scientific mission cabin interior structure and consoles.
    CabinInterior,
    /// Seated flight crew figure hidden from the active pilot's own eyepoint.
    PilotFigure,
    /// Forward upper nose deck and anti-glare panel visible ahead of the windshield.
    NoseCowling,
    /// Main low wing structure and fillets.
    WingStructure,
    /// Underwing cloud-physics pylons, SFMR pod, wingtip probe, and aerodynamic struts.
    WingStrut,
    /// Retractable dual-wheel tricycle landing-gear struts, actuators, and bay doors.
    GearStruts,
    /// Flashing red anti-collision dorsal/ventral beacons and wingtip strobes.
    BeaconLight,
    /// Landing and nose-gear taxi lights.
    LandingLight,
    /// Translucent windshield panes, eyebrow windows, observer bubbles, and cabin glazing.
    CabinGlass,
    /// Hamilton Standard 54H60-77 parabolic propeller spinner cones.
    PropellerSpinner,
    /// Individual four-blade propeller paddles and cuffs (`sim:hingeAxis = +X`).
    PropellerBlades,
    /// Translucent 4-blade motion-blur propeller disc (`PropDisc1..4`).
    PropellerDisc,
    /// Port Lockheed-Fowler flap segments.
    FlapLeft,
    /// Starboard Lockheed-Fowler flap segments.
    FlapRight,
    /// Port aileron and trim tab.
    AileronLeft,
    /// Starboard aileron and trim tab.
    AileronRight,
    /// Horizontal-tail elevators and trim tabs.
    Elevator,
    /// Vertical-fin rudder and trim tab.
    Rudder,
    /// Steerable dual nosewheel tires and hubs.
    NoseWheel,
    /// Port dual main-gear tires and hubs.
    WheelLeft,
    /// Starboard dual main-gear tires and hubs.
    WheelRight,
    /// Flat display or instrument dial face with `uv` in `0..1` (`u` right, `v` down).
    DisplaySurface,
    /// Articulated flight-deck control moving on [`crate::Wp3dControlJoint`]s.
    CockpitControl,
}

impl Wp3dPartRole {
    /// Returns the OpenUSD `sim:partRole` token string matching `sim-maplibre`.
    #[must_use]
    pub const fn as_token(self) -> &'static str {
        match self {
            Self::CabinExterior => "cabin_exterior",
            Self::CabinInterior => "cabin_interior",
            Self::PilotFigure => "pilot_figure",
            Self::NoseCowling => "nose_cowling",
            Self::WingStructure => "wing_structure",
            Self::WingStrut => "wing_strut",
            Self::GearStruts => "gear_struts",
            Self::BeaconLight => "beacon_light",
            Self::LandingLight => "landing_light",
            Self::CabinGlass => "cabin_glass",
            Self::PropellerSpinner => "propeller_spinner",
            Self::PropellerBlades => "propeller_blades",
            Self::PropellerDisc => "propeller_disc",
            Self::FlapLeft => "flap_left",
            Self::FlapRight => "flap_right",
            Self::AileronLeft => "aileron_left",
            Self::AileronRight => "aileron_right",
            Self::Elevator => "elevator",
            Self::Rudder => "rudder",
            Self::NoseWheel => "nose_wheel",
            Self::WheelLeft => "wheel_left",
            Self::WheelRight => "wheel_right",
            Self::DisplaySurface => "display_surface",
            Self::CockpitControl => "cockpit_control",
        }
    }
}
