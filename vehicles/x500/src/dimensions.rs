//! Sourced Holybro X500 V2 dimensions and shared kinematic constants.
//!
//! Modeling / OpenUSD frame: `+X` right, `+Y` forward, `+Z` up, metres.
//! Datum `Z = 0.0` is the underside of the bottom carbon-fiber center plate.

use glam::Vec3;

/// Diagonal motor-to-motor wheelbase (500 mm, Holybro X500 V2 spec).
pub const WHEELBASE_DIAGONAL_M: f32 = 0.500;
/// Half wheelbase = arm center distance from origin on the 45° diagonal.
pub const ARM_RADIUS_M: f32 = WHEELBASE_DIAGONAL_M * 0.5;
/// Motor offset along each horizontal axis (`0.250 / sqrt(2)`).
pub const ARM_XY_M: f32 = 0.176_776_7;
/// Outer diameter of the 4 carbon-fiber arm tubes (16 mm).
pub const ARM_TUBE_OD_M: f32 = 0.016;
/// Arm tube centerline Z coordinate (centered inside the 28 mm inter-plate gap).
pub const ARM_CENTER_Z_M: f32 = 0.016;

/// Bottom carbon-fiber center plate half-width / half-length (`144 x 144 mm`).
pub const PLATE_HALF_M: f32 = 0.072;
/// Bottom carbon plate thickness (`2.0 mm`).
pub const BOTTOM_PLATE_THICKNESS_M: f32 = 0.002;
/// Gap between top of bottom plate and bottom of top plate (`28.0 mm`).
pub const INTER_PLATE_GAP_M: f32 = 0.028;
/// Bottom Z of top carbon plate.
pub const TOP_PLATE_BOTTOM_Z_M: f32 = BOTTOM_PLATE_THICKNESS_M + INTER_PLATE_GAP_M;
/// Top carbon plate thickness (`1.5 mm`).
pub const TOP_PLATE_THICKNESS_M: f32 = 0.001_5;
/// Upper face Z of top carbon plate.
pub const TOP_PLATE_TOP_Z_M: f32 = TOP_PLATE_BOTTOM_Z_M + TOP_PLATE_THICKNESS_M;

/// 1045 propeller radius (`10 in` diameter = `0.254 m`).
pub const PROP_RADIUS_M: f32 = 0.127;
/// Rotor hub plane height above datum (matches `X500_ROTOR_HEIGHT_M = 0.06`).
pub const ROTOR_HUB_Z_M: f32 = 0.060;

/// Sourced landing gear height below bottom plate (`215 mm`).
pub const LANDING_GEAR_HEIGHT_M: f32 = 0.215;
/// Ground contact plane Z coordinate.
pub const SKID_CONTACT_Z_M: f32 = -LANDING_GEAR_HEIGHT_M;
/// Skid lateral half-track.
pub const SKID_HALF_TRACK_M: f32 = 0.142;
/// Skid tube OD (`10 mm`).
pub const SKID_TUBE_OD_M: f32 = 0.010;
/// Rubber foot cap OD (`16 mm`, resting on `SKID_CONTACT_Z_M`).
pub const FOOT_CAP_OD_M: f32 = 0.016;
/// Skid tube center Z so rubber caps rest flush on `Z = -0.215 m`.
pub const SKID_CENTER_Z_M: f32 = SKID_CONTACT_Z_M + FOOT_CAP_OD_M * 0.5;
/// Skid front end Y coordinate (stops slightly aft of gimbal nose clear arc).
pub const SKID_FRONT_Y_M: f32 = 0.115;
/// Skid rear end Y coordinate.
pub const SKID_REAR_Y_M: f32 = -0.130;
/// Vertical landing leg attachment Y station.
pub const LEG_Y_M: f32 = -0.025;

/// Under-frame payload rail OD (`10 mm`).
pub const RAIL_OD_M: f32 = 0.010;
/// Under-frame payload rail lateral half-spacing.
pub const RAIL_HALF_X_M: f32 = 0.030;
/// Under-frame payload rail center Z.
pub const RAIL_CENTER_Z_M: f32 = -0.020;
/// Rail rear end Y.
pub const RAIL_REAR_Y_M: f32 = -0.118;
/// Rail front end Y.
pub const RAIL_FRONT_Y_M: f32 = 0.138;

/// Rear-center GPS folding mast X/Y mount position.
pub const GPS_MAST_Y_M: f32 = -0.056;
/// GPS mast top / puck base Z.
pub const GPS_MAST_APEX_Z_M: f32 = 0.165;
/// Holybro M9N V2 puck height (`18.5 mm`).
pub const GPS_PUCK_HEIGHT_M: f32 = 0.018_5;
/// Holybro M9N V2 puck diameter (`51 mm`).
pub const GPS_PUCK_RADIUS_M: f32 = 0.025_5;
/// Top face Z of M9N V2 GPS puck.
pub const GPS_PUCK_TOP_Z_M: f32 = GPS_MAST_APEX_Z_M + GPS_PUCK_HEIGHT_M;

/// 3-axis gimbal Yaw pivot center in aircraft frame (`+X` right, `+Y` fwd, `+Z` up).
pub const GIMBAL_YAW_PIVOT_M: Vec3 = Vec3::new(0.0, 0.105, -0.056);
/// 3-axis gimbal Roll pivot center in aircraft frame.
pub const GIMBAL_ROLL_PIVOT_M: Vec3 = Vec3::new(0.0, 0.105, -0.098);
/// 3-axis gimbal Pitch pivot center in aircraft frame.
pub const GIMBAL_PITCH_PIVOT_M: Vec3 = Vec3::new(0.0, 0.105, -0.098);
/// EO optical lens front vertex at neutral `(pan=0, roll=0, tilt=0)`.
pub const GIMBAL_OPTICAL_CENTER_M: Vec3 = Vec3::new(0.0, 0.132, -0.098);

/// Gimbal pan travel limits in degrees (`[min, max]`).
pub const GIMBAL_PAN_DEG: [f32; 2] = [-135.0, 135.0];
/// Gimbal tilt travel limits in degrees (`[min, max]`, `-90` = nadir).
pub const GIMBAL_TILT_DEG: [f32; 2] = [-90.0, 30.0];
/// Gimbal roll travel limits in degrees (`[min, max]`).
pub const GIMBAL_ROLL_DEG: [f32; 2] = [-45.0, 45.0];

/// Specification for one rotor lane in PX4 / Aviate Quad-X order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotorSpec {
    /// Lane index (`0..=3`), matching `RotorLayout::x500()`.
    pub index: usize,
    /// USD prim group name (`Rotor0..Rotor3`).
    pub name: &'static str,
    /// Sign on aircraft `+X` (`+1` right, `-1` left).
    pub sx: f32,
    /// Sign on aircraft `+Y` (`+1` forward, `-1` rear).
    pub sy: f32,
    /// `true` when turning counter-clockwise viewed from above (`+Z`).
    pub ccw: bool,
}

impl RotorSpec {
    /// Hub center in aircraft frame (`+X` right, `+Y` forward, `+Z` up).
    #[must_use]
    pub const fn hub(self) -> Vec3 {
        Vec3::new(self.sx * ARM_XY_M, self.sy * ARM_XY_M, ROTOR_HUB_Z_M)
    }

    /// Arm unit vector in horizontal XY plane.
    #[must_use]
    pub const fn arm_dir(self) -> Vec3 {
        let inv_sqrt2 = std::f32::consts::FRAC_1_SQRT_2;
        Vec3::new(self.sx * inv_sqrt2, self.sy * inv_sqrt2, 0.0)
    }
}

/// PX4 / Aviate Quad-X rotor numbering matching `adapters/sim-aviate/src/rotors.rs`.
pub const ROTOR_SPECS: [RotorSpec; 4] = [
    RotorSpec {
        index: 0,
        name: "Rotor0",
        sx: 1.0,
        sy: 1.0,
        ccw: true,
    },
    RotorSpec {
        index: 1,
        name: "Rotor1",
        sx: -1.0,
        sy: -1.0,
        ccw: true,
    },
    RotorSpec {
        index: 2,
        name: "Rotor2",
        sx: -1.0,
        sy: 1.0,
        ccw: false,
    },
    RotorSpec {
        index: 3,
        name: "Rotor3",
        sx: 1.0,
        sy: -1.0,
        ccw: false,
    },
];
