//! The electronic attitude display and the small standby gyro horizon. Both
//! turn against bank and slide 2.1 hundredths of the face per degree of pitch.

use super::paint::*;

/// Travel of the horizon per degree of pitch, as [`Drive::Horizon`] has it.
const PER_DEG: f32 = 2.1;
/// Size of the horizon behind the display's square window: its half diagonal
/// and the travel at 20 degrees of pitch.
const SPREAD: f32 = 1.80;
const SKY: Ink = Ink::rgb(20, 118, 214);
const EARTH: Ink = Ink::rgb(188, 84, 34);

pub(super) const DISPLAY: &[Sheet] = &[
    Sheet::face(dark),
    Sheet::disc(Drive::Horizon, 0.5, SPREAD, horizon),
    Sheet::raised(Drive::Horizon, 0.7, ladder),
    Sheet::raised(Drive::Fixed, 0.95, bank_scale),
    Sheet::raised(Drive::Bank, 1.15, bank_pointer),
    Sheet::raised(Drive::Fixed, 1.4, slip_marks),
    Sheet::raised(Drive::Ball, 1.4, slip_ball),
    Sheet::raised(Drive::Fixed, 1.7, aircraft),
    Sheet::raised(Drive::AttitudeFlag, 2.0, failed),
];

pub(super) const STANDBY: &[Sheet] = &[
    Sheet::face(blank),
    Sheet::disc(Drive::Horizon, 0.3, 1.19, standby_card),
    Sheet::raised(Drive::Bank, 0.7, standby_pointer),
    Sheet::raised(Drive::Fixed, 0.95, standby_mask),
    Sheet::raised(Drive::Fixed, 1.35, standby_aircraft),
    Sheet::raised(Drive::AttitudeFlag, 1.7, failed),
];

fn dark(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(Ink::rgb(3, 4, 6), [-100., -100.], [200., 200.])
}

fn blank(p: &mut Brush<'_, '_>) -> Drawn {
    p.ground()
}

fn horizon(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(SKY, [-100., -100.], [200., 100.])?;
    p.rect(EARTH, [-100., 0.], [200., 100.])?;
    p.rect(WHITE, [-100., -0.5], [200., 1.])
}

fn ladder(p: &mut Brush<'_, '_>) -> Drawn {
    for step in 1..=6_u8 {
        let deg = 5. * f32::from(step);
        let tens = step % 2 == 0;
        let half = if tens { 20. } else { 9. };
        for y in [-PER_DEG * deg, PER_DEG * deg] {
            p.strip(WHITE, [-half, y], [half, y], 1.5)?;
            if tens {
                let label = match step {
                    2 => "10",
                    4 => "20",
                    _ => "30",
                };
                p.strokes(WHITE, [-31., y], 7., label)?;
                p.strokes(WHITE, [31., y], 7., label)?;
            }
        }
    }
    Ok(())
}

fn bank_scale(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[-5., -96.], [5., -96.], [0., -87.]])?;
    for side in [-1., 1.] {
        for (deg, size) in [(10., 1.6), (20., 1.6), (30., 2.6), (45., 1.6), (60., 2.6)] {
            p.disc(WHITE, polar(side * deg, 88.), size)?;
        }
    }
    Ok(())
}

fn bank_pointer(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[0., -85.], [5.5, -74.], [-5.5, -74.]])
}

fn slip_marks(p: &mut Brush<'_, '_>) -> Drawn {
    for side in [-1., 1.] {
        p.strip(WHITE, [side * 9., 80.], [side * 9., 94.], 1.8)?;
    }
    Ok(())
}

fn slip_ball(p: &mut Brush<'_, '_>) -> Drawn {
    p.disc(WHITE, [0., 87.], 6.)
}

/// Black symbol with a white edge, which reads against sky and ground.
fn aircraft(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(WHITE, [-4.4, -4.4], [8.8, 8.8])?;
    for side in [-1., 1.] {
        p.rect(WHITE, [side * 46. - 20., -4.4], [40., 8.8])?;
        p.rect(WHITE, [side * 30.4 - 4.4, -4.4], [8.8, 17.])?;
    }
    p.rect(BLACK, [-2.4, -2.4], [4.8, 4.8])?;
    for side in [-1., 1.] {
        p.rect(BLACK, [side * 46. - 18., -2.4], [36., 4.8])?;
        p.rect(BLACK, [side * 30.4 - 2.4, -2.4], [4.8, 13.])?;
    }
    Ok(())
}

fn failed(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(RED, [-26., -58.], [52., 16.])?;
    for x in [-20., -6., 8.] {
        p.strip(WHITE, [x, -44.], [x + 12., -56.], 4.)?;
    }
    Ok(())
}

/// Pale blue over brown, as both photographs show it.
fn standby_card(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(Ink::rgb(118, 172, 196), [-100., -100.], [200., 100.])?;
    p.rect(Ink::rgb(106, 66, 50), [-100., 0.], [200., 100.])?;
    p.rect(WHITE, [-100., -1.], [200., 2.])?;
    for step in 1..=4_u8 {
        let y = PER_DEG / 1.19 * 5. * f32::from(step);
        let half = if step % 2 == 0 { 17. } else { 8. };
        p.strip(BLACK, [-half, -y], [half, -y], 1.6)?;
        p.strip(WHITE, [-half, y], [half, y], 1.6)?;
    }
    Ok(())
}

fn standby_pointer(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[0., -74.], [6., -60.], [-6., -60.]])
}

/// The black ring that frames the card, with the bank marks on it.
fn standby_mask(p: &mut Brush<'_, '_>) -> Drawn {
    p.band(BLACK, 91., [-90., 90.], 28.)?;
    p.band(BLACK, 91., [90., 270.], 28.)?;
    for side in [-1., 1.] {
        for deg in [10., 20., 30., 60., 90.] {
            let long = deg >= 30.;
            let to = if long { 94. } else { 87. };
            p.tick(WHITE, side * deg, [79., to], if long { 3. } else { 2. })?;
        }
    }
    p.fill(WHITE, [[-5., -95.], [5., -95.], [0., -79.]])
}

fn standby_aircraft(p: &mut Brush<'_, '_>) -> Drawn {
    let orange = Ink::rgb(246, 128, 30);
    p.disc(orange, [0., 0.], 4.)?;
    for side in [-1., 1.] {
        p.rect(orange, [side * 38. - 20., -2.4], [40., 4.8])?;
    }
    Ok(())
}
