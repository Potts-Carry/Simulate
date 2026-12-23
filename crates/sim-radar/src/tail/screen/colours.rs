//! What the console's colours stand for.

pub(super) const BACKGROUND: [u8; 3] = [3, 6, 8];
pub(super) const SCREEN_EDGE: [u8; 3] = [0, 0, 0];
pub(super) const INK: [u8; 3] = [198, 216, 226];
pub(super) const SWEEP: [u8; 3] = [186, 255, 210];

/// Echo colours from [`FAINTEST_DBZ`] up, one for every 5 dB.
const ECHO: [[u8; 3]; 10] = [
    [18, 44, 82],
    [22, 82, 124],
    [0, 116, 96],
    [0, 150, 60],
    [92, 200, 74],
    [238, 224, 70],
    [240, 158, 44],
    [222, 48, 40],
    [168, 22, 70],
    [214, 84, 214],
];
const FAINTEST_DBZ: f32 = 5.0;
const ECHO_STEP_DB: f32 = 5.0;
pub(super) const ECHO_MARKS: [(f64, &str); 3] = [(0.1, "10"), (0.5, "30"), (0.9, "50")];

/// Speeds toward the aircraft and away from it, one colour for every 10 m/s
/// from still air out.
const TOWARD: [[u8; 3]; 7] = [
    [58, 84, 92],
    [32, 96, 124],
    [22, 118, 164],
    [34, 146, 206],
    [84, 182, 238],
    [146, 214, 250],
    [210, 240, 255],
];
const AWAY: [[u8; 3]; 7] = [
    [98, 78, 62],
    [134, 74, 42],
    [172, 70, 32],
    [212, 72, 32],
    [240, 104, 44],
    [250, 156, 74],
    [255, 214, 140],
];
const SPEED_STEP_M_S: f32 = 10.0;
pub(super) const SPEED_MARKS: [(f64, &str); 3] =
    [(1.0 / 14.0, "-60"), (0.5, "0"), (13.0 / 14.0, "+60")];

/// Wind speed, one colour for every 10 m/s.
const WIND: [[u8; 3]; 8] = [
    [26, 40, 74],
    [30, 74, 122],
    [22, 116, 134],
    [28, 146, 96],
    [128, 176, 60],
    [226, 190, 58],
    [226, 110, 44],
    [198, 40, 62],
];
const WIND_STEP_M_S: f32 = 10.0;
pub(super) const WIND_MARKS: [(f64, &str); 3] = [(0.25, "20"), (0.5, "40"), (0.75, "60")];

/// The colour `step` places up `scale`, held to its ends.
fn step_of(scale: &[[u8; 3]], step: f32) -> [u8; 3] {
    let last = scale.len().saturating_sub(1);
    scale
        .get((step.max(0.0) as usize).min(last))
        .copied()
        .unwrap_or(BACKGROUND)
}

pub(super) fn echo_colour(dbz: f32) -> [u8; 3] {
    if dbz < FAINTEST_DBZ {
        return BACKGROUND;
    }
    step_of(&ECHO, (dbz - FAINTEST_DBZ) / ECHO_STEP_DB)
}

pub(super) fn speed_colour(away_m_s: f32) -> [u8; 3] {
    let scale = if away_m_s < 0.0 { &TOWARD } else { &AWAY };
    step_of(scale, away_m_s.abs() / SPEED_STEP_M_S)
}

pub(super) fn wind_colour(m_s: f32) -> [u8; 3] {
    step_of(&WIND, m_s / WIND_STEP_M_S)
}

/// Colour `up` the key of the echo, zero to one, and so for the others.
pub(super) fn echo_key(up: f64) -> [u8; 3] {
    step_of(&ECHO, up as f32 * ECHO.len() as f32)
}

pub(super) fn speed_key(up: f64) -> [u8; 3] {
    let span = (TOWARD.len() + AWAY.len()) as f32;
    speed_colour((up as f32 - 0.5) * span * SPEED_STEP_M_S)
}

pub(super) fn wind_key(up: f64) -> [u8; 3] {
    step_of(&WIND, up as f32 * WIND.len() as f32)
}
