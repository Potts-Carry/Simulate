//! Painted round gauges and the landing gear indicator. The laws in
//! [`law`] place every mark, so a scale and its hand cannot disagree.

use super::paint::*;

pub(super) const RADAR_ALTIMETER: &[Sheet] = &[
    Sheet::face(radar_face),
    Sheet::raised(Drive::Gauge(Gauge::RadarShutter), 0.4, radar_shutter),
    Sheet::raised(Drive::Gauge(Gauge::RadarHeight), 1.2, long_hand),
];
pub(super) const INCIDENCE: &[Sheet] = &[
    Sheet::face(incidence_face),
    Sheet::raised(Drive::Gauge(Gauge::Incidence), 1.2, long_hand),
];
pub(super) const FLAPS: &[Sheet] = &[
    Sheet::face(flap_face),
    Sheet::raised(Drive::Gauge(Gauge::Flaps), 1.2, short_hand),
];
pub(super) const AIR_TEMPERATURE: &[Sheet] = &[
    Sheet::face(air_face),
    Sheet::raised(Drive::Gauge(Gauge::AirTemperature), 1.2, long_hand),
];
/// The simulation has no brake accumulator: the hand is fixed at 3,000 psi.
pub(super) const BRAKE_PRESSURE: &[Sheet] = &[
    Sheet::face(brake_face),
    Sheet::raised(Drive::Fixed, 1.2, brake_hand),
];
pub(super) const GEAR: &[Sheet] = &[
    Sheet::face(gear_face),
    Sheet::raised(Drive::Gauge(Gauge::GearDown), 0.4, wheels_down),
    Sheet::raised(Drive::Gauge(Gauge::GearMoving), 0.4, wheels_moving),
    Sheet::raised(Drive::Gauge(Gauge::GearUp), 0.4, wheels_up),
];

fn long_hand(p: &mut Brush<'_, '_>) -> Drawn {
    p.hand(82., 20., 6.)
}

fn short_hand(p: &mut Brush<'_, '_>) -> Drawn {
    p.hand(60., 14., 8.)
}

fn radar_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    for step in 0..=50_u16 {
        let ft = f32::from(step) * 20.;
        let long = step % 5 == 0;
        let from = if long { 82. } else { 88. };
        p.tick(
            WHITE,
            law::RADAR_FT.at(ft),
            [from, 97.],
            if long { 2.6 } else { 1.5 },
        )?;
    }
    for step in 5..=25_u16 {
        let long = step % 5 == 0;
        let from = if long { 82. } else { 88. };
        p.tick(
            WHITE,
            law::RADAR_FT.at(f32::from(step) * 200.),
            [from, 97.],
            if long { 2.6 } else { 1.5 },
        )?;
    }
    for (ft, name) in [
        (0., "0"),
        (100., "100"),
        (200., "200"),
        (300., "300"),
        (400., "400"),
        (500., "500"),
        (700., "700"),
        (800., "800"),
        (900., "900"),
        (1_000., "1000"),
        (2_000., "2000"),
        (3_000., "3000"),
        (4_000., "4000"),
        (5_000., "5000"),
    ] {
        p.text(WHITE, polar(law::RADAR_FT.at(ft), 68.), 11., name)?;
    }
    p.text(WHITE, [0., -38.], 11., "RADAR")?;
    p.text(WHITE, [0., -25.], 11., "ALTITUDE")?;
    p.text(WHITE, [0., 21.], 8., "FEET")?;
    p.rect(WHITE, [-15., 30.], [30., 15.])?;
    p.text(BLACK, [0., 37.5], 11., "OFF")
}

fn radar_shutter(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(BLACK, [-16., 29.], [32., 17.])
}

fn incidence_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    let scale = law::INCIDENCE_DEG;
    for (from, to, ink) in [
        (17., 22., RED),
        (12., 17., YELLOW),
        (3., 12., Ink::rgb(40, 158, 84)),
    ] {
        p.band(ink, 91., [scale.at(to), scale.at(from)], 9.)?;
    }
    for deg in 0..=30_u8 {
        let long = deg % 5 == 0;
        let from = if long { 72. } else { 79. };
        p.tick(
            WHITE,
            scale.at(f32::from(deg)),
            [from, 86.],
            if long { 3.4 } else { 1.8 },
        )?;
    }
    for (deg, name) in [(0., "0"), (10., "10"), (20., "20"), (30., "30")] {
        p.text(WHITE, polar(scale.at(deg), 54.), 17., name)?;
    }
    p.text(WHITE, [-34., 26.], 10., "ANGLE")?;
    p.text(WHITE, [-34., 38.], 10., "OF ATTACK")
}

fn flap_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    let scale = law::FLAP_PERCENT;
    for step in 0..=10_u8 {
        let long = step % 2 == 0;
        let from = if long { 80. } else { 87. };
        p.tick(
            WHITE,
            scale.at(10. * f32::from(step)),
            [from, 96.],
            if long { 3.4 } else { 2. },
        )?;
    }
    for (percent, name) in [(0., "0"), (20., "20"), (60., "60")] {
        p.text(WHITE, polar(scale.at(percent), 66.), 16., name)?;
    }
    for percent in [39., 78., 100.] {
        p.tick(WHITE, scale.at(percent), [78., 97.], 13.)?;
    }
    p.text(WHITE, [52., 14.], 13., "MAN")?;
    p.text(WHITE, [-22., 32.], 11., "T.O. AND")?;
    p.text(WHITE, [-22., 45.], 11., "APPROACH")?;
    p.text(WHITE, [-52., -3.], 13., "LAND")?;
    p.text(WHITE, [-20., -48.], 11., "WING FLAPS")?;
    p.text(WHITE, [-24., -35.], 10., "PCT DOWN")
}

fn air_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    let scale = law::AIR_C;
    for step in 0..=20_u8 {
        let long = step % 4 == 2;
        let from = if long { 76. } else { 85. };
        p.tick(
            WHITE,
            scale.at(5. * f32::from(step) - 50.),
            [from, 96.],
            if long { 3.6 } else { 2. },
        )?;
    }
    for (deg, name) in [
        (-40., "40"),
        (-20., "20"),
        (0., "0"),
        (20., "20"),
        (40., "40"),
    ] {
        p.text(WHITE, polar(scale.at(deg), 58.), 17., name)?;
    }
    p.text(WHITE, [40., -14.], 13., "OUTSIDE")?;
    p.text(WHITE, [40., 1.], 13., "AIR TEMP")?;
    p.text(WHITE, [40., 18.], 13., "DEG C")
}

fn brake_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    let scale = law::BRAKE_KPSI;
    for step in 0..=20_u8 {
        let long = step % 5 == 0;
        let from = if long { 78. } else { 86. };
        p.tick(
            WHITE,
            scale.at(0.2 * f32::from(step)),
            [from, 96.],
            if long { 3.4 } else { 2. },
        )?;
    }
    for (value, name) in [(0., "0"), (1., "1"), (2., "2"), (3., "3"), (4., "4")] {
        p.text(WHITE, polar(scale.at(value), 62.), 19., name)?;
    }
    p.text(WHITE, [0., 32.], 12., "BRAKE PRESS")?;
    p.text(WHITE, [0., 46.], 10., "PSI X 1000")
}

fn brake_hand(p: &mut Brush<'_, '_>) -> Drawn {
    let deg = law::BRAKE_KPSI.at(3.);
    p.strip(WHITE, polar(deg + 180., 20.), polar(deg, 80.), 6.)?;
    p.disc(BLACK, [0., 0.], 9.)
}

/// Places of the left, nose and right wheel windows across the indicator.
const WHEELS: [f32; 3] = [-54., 0., 54.];

fn gear_face(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()?;
    p.text(WHITE, [0., -39.], 13., "LANDING GEAR POSITION")?;
    for (x, name) in WHEELS.into_iter().zip(["LEFT", "NOSE", "RIGHT"]) {
        p.text(WHITE, [x, 38.], 13., name)?;
        p.rect(Ink::rgb(4, 4, 5), [x - 20., -22.], [40., 44.])?;
    }
    Ok(())
}

/// A wheel on its leg in pale yellow, as the window shows it down and locked.
fn wheels_down(p: &mut Brush<'_, '_>) -> Drawn {
    let pale = Ink::rgb(236, 226, 150);
    for x in WHEELS {
        p.rect(pale, [x - 2.5, -19.], [5., 16.])?;
        p.disc(pale, [x, 5.], 13.)?;
        p.disc(BLACK, [x, 5.], 5.)?;
    }
    Ok(())
}

fn wheels_moving(p: &mut Brush<'_, '_>) -> Drawn {
    for x in WHEELS {
        p.rect(RED, [x - 18., -20.], [36., 40.])?;
        for y in [-16., -2., 12.] {
            p.fill(
                WHITE,
                [
                    [x - 18., y + 6.],
                    [x + 18., y - 4.],
                    [x + 18., y + 2.],
                    [x - 18., y + 12.],
                ],
            )?;
        }
    }
    Ok(())
}

fn wheels_up(p: &mut Brush<'_, '_>) -> Drawn {
    for x in WHEELS {
        p.strokes(WHITE, [x, 0.], 18., "UP")?;
    }
    Ok(())
}
