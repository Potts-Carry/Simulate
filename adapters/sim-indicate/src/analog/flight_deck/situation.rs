//! The electronic horizontal situation display: a full compass rose under a
//! fixed aircraft, with the selected course and its deviation.

use super::paint::*;

const MAGENTA: Ink = Ink::rgb(240, 84, 214);
const CYAN: Ink = Ink::rgb(84, 214, 236);
const GREEN: Ink = Ink::rgb(70, 226, 96);
const DARK: Ink = Ink::rgb(3, 4, 6);
/// Size of the rose within the square window.
const ROSE: f32 = 0.80;

pub(super) const DISPLAY: &[Sheet] = &[
    Sheet::face(ground),
    Sheet::disc(Drive::Heading, 0.3, ROSE, rose),
    Sheet::raised(Drive::Fixed, 0.6, lubber),
    Sheet::raised(Drive::Course, 0.8, course),
    Sheet::raised(Drive::CourseBar, 1.0, deviation),
    Sheet::raised(Drive::CourseTo, 1.2, to),
    Sheet::raised(Drive::CourseFrom, 1.2, from),
    Sheet::raised(Drive::Bug, 1.4, bug),
    Sheet::raised(Drive::Fixed, 1.6, aircraft),
    Sheet::raised(Drive::GlideBugs, 1.6, glide),
    Sheet::raised(Drive::NavFlag, 1.9, nav_flag),
    Sheet::raised(Drive::HeadingFlag, 1.9, heading_flag),
];

/// Screen ground, its legends and the glide-slope dots at the right edge.
fn ground(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(DARK, [-100., -100.], [200., 200.])?;
    p.text(GREEN, [-82., -88.], 9., "HDG")?;
    p.text(WHITE, [82., -88.], 9., "MAG")?;
    p.text(GREEN, [-82., 88.], 9., "NAV")?;
    p.text(WHITE, [82., 88.], 9., "GS")?;
    for y in [-60., -30., 30., 60.] {
        p.disc(WHITE, [91., 0.5 * y], 1.8)?;
    }
    p.strip(WHITE, [86., 0.], [96., 0.], 1.6)
}

fn rose(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(DARK, [-100., -100.], [200., 200.])?;
    for step in 0..72_u8 {
        let long = step % 2 == 0;
        let from = if long { 87. } else { 92. };
        p.tick(WHITE, 5. * f32::from(step), [from, 98.], 1.6)?;
    }
    let names = [
        "N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33",
    ];
    let centre = super::super::SIDE as f32 * 0.5;
    for (hour, name) in (0_u8..).zip(names) {
        p.0.save()?;
        p.0.translate(centre, centre)?;
        p.0.rotate((30. * f32::from(hour)).to_radians())?;
        p.0.translate(-centre, -centre)?;
        let size = if hour % 3 == 0 { 17. } else { 14. };
        p.text(WHITE, [0., -76.], size, name)?;
        p.0.restore()?;
    }
    Ok(())
}

fn lubber(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[-5., -92.], [5., -92.], [0., -81.]])?;
    for deg in [45., 90., 135., 180., 225., 270., 315.] {
        p.tick(WHITE, deg, [82., 88.], 1.8)?;
    }
    Ok(())
}

fn course(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(MAGENTA, [-1.2, -58.], [2.4, 28.])?;
    p.rect(MAGENTA, [-1.2, 30.], [2.4, 28.])?;
    p.fill(MAGENTA, [[0., -66.], [6., -53.], [-6., -53.]])?;
    for x in [-28., -14., 14., 28.] {
        p.disc(WHITE, [x, 0.], 2.)?;
    }
    Ok(())
}

fn deviation(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(MAGENTA, [-1.2, -27.], [2.4, 54.])
}

fn to(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[11., -16.], [17., -27.], [23., -16.]])
}

fn from(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(WHITE, [[11., 16.], [23., 16.], [17., 27.]])
}

fn bug(p: &mut Brush<'_, '_>) -> Drawn {
    for side in [-1., 1.] {
        p.rect(CYAN, [side * 5.5 - 3.5, -86.], [7., 6.])?;
    }
    Ok(())
}

fn aircraft(p: &mut Brush<'_, '_>) -> Drawn {
    p.rect(WHITE, [-1.2, -9.], [2.4, 24.])?;
    p.rect(WHITE, [-12., -2.], [24., 2.4])?;
    p.rect(WHITE, [-5., 11.], [10., 2.4])
}

fn glide(p: &mut Brush<'_, '_>) -> Drawn {
    p.fill(MAGENTA, [[86., 0.], [91., -6.], [96., 0.], [91., 6.]])
}

/// A red box struck through beside the legend it cancels.
fn strike(p: &mut Brush<'_, '_>, [x, y]: [f32; 2]) -> Drawn {
    let ink = Ink::rgb(255, 60, 44);
    for (from, to) in [([-14., -8.], [14., 8.]), ([-14., 8.], [14., -8.])] {
        let ([a, b], [c, d]) = (from, to);
        p.strip(ink, [x + a, y + b], [x + c, y + d], 2.4)?;
    }
    Ok(())
}

fn nav_flag(p: &mut Brush<'_, '_>) -> Drawn {
    strike(p, [-82., 88.])
}

fn heading_flag(p: &mut Brush<'_, '_>) -> Drawn {
    strike(p, [-82., -88.])
}
