//! Painting-order list of every WP-3D marking at its measured station.
//!
//! Stations were back-projected onto the calibrated fuselage and fin from `user_01`,
//! `ext_01`, `ext_08`, and `ext_14`; repeat measurements agree within 4 in.

use std::f32::consts::{FRAC_PI_2, PI};

use super::super::emblems::{INK_BLACK_RGB, RESCUE_YELLOW_RGB};
use super::super::glyphs::Lettering;
use super::super::scheme::{INSIGNIA_RED_RGB, WHITE_RGB};
use super::super::{MarkingKind, Wp3dLivery};
use super::{Art, Placed, Surface};

/// Cabin title lettering: `449 in` long and `16.1 in` tall over its `2.75 in` strokes, all
/// measured in the `ext_09` close-up.
const TITLE_LETTERING: Lettering = Lettering {
    x_scale: 1.491,
    gap: 0.398,
    space: 0.663,
};
/// Fin registration lettering: `50 in` long and `11.2 in` tall over its strokes on both aircraft
/// (`ext_01`, `ext_03`; heights also `ext_02` and `ext_04`; `+-2 in`).
const REGISTRATION_LETTERING: Lettering = Lettering {
    x_scale: 1.45,
    gap: 0.31,
    space: 0.42,
};

fn placed(
    kind: Option<MarkingKind>,
    surface: Surface,
    side: f32,
    [fs_in, wl_in]: [f32; 2],
    art: Art,
) -> Placed {
    Placed {
        kind,
        surface,
        side,
        fs_in,
        wl_in,
        angle_rad: 0.0,
        art,
    }
}

/// Builds the complete marking list for `livery` in painting order.
pub(super) fn build(livery: Wp3dLivery) -> Vec<Placed> {
    let mut list = Vec::with_capacity(36);
    append_titles_and_flags(&mut list, livery);
    append_crew_and_mission_marks(&mut list, livery);
    append_rescue_arrows(&mut list);
    append_exit_and_hazard_stencils(&mut list);
    list
}

fn append_titles_and_flags(list: &mut Vec<Placed>, livery: Wp3dLivery) {
    let title = Art::Text {
        text: "UNITED STATES DEPT. OF COMMERCE",
        height_in: 13.4,
        lettering: TITLE_LETTERING,
        stroke: 0.205,
        colour: INK_BLACK_RGB,
    };
    let registration = Art::Text {
        text: livery.registration(),
        height_in: 9.6,
        lettering: REGISTRATION_LETTERING,
        stroke: 0.17,
        colour: INK_BLACK_RGB,
    };
    // Mean of five fuselage and four fin measurements (`ext_01` to `ext_05`), `+-2 in`.
    let flag = Art::UsFlag {
        width_in: 36.5,
        height_in: 19.2,
    };
    let emblem = Art::NoaaEmblem { diameter_in: 36.0 };
    for side in [-1.0_f32, 1.0] {
        for (kind, surface, at, art) in [
            (
                MarkingKind::FuselageTitle,
                Surface::Fuselage,
                [654.5, 189.0],
                title,
            ),
            (
                MarkingKind::NationalFlag,
                Surface::Fuselage,
                [366.0, 189.5],
                flag,
            ),
            (
                MarkingKind::NationalFlag,
                Surface::Fin,
                [1182.0, 311.0],
                flag,
            ),
            (
                MarkingKind::NoaaEmblem,
                Surface::Fin,
                [1182.0, 276.0],
                emblem,
            ),
            (
                MarkingKind::TailRegistration,
                Surface::Fin,
                [1175.0, 243.0],
                registration,
            ),
        ] {
            list.push(placed(Some(kind), surface, side, at, art));
        }
    }
}

fn append_crew_and_mission_marks(list: &mut Vec<Placed>, livery: Wp3dLivery) {
    list.push(placed(
        Some(MarkingKind::CharacterArt),
        Surface::Fuselage,
        -1.0,
        [809.0, 161.0],
        Art::CharacterBadge {
            diameter_in: 17.0,
            livery,
        },
    ));
    list.push(placed(
        Some(MarkingKind::MissionMarks),
        Surface::Fuselage,
        -1.0,
        [932.5, 121.0],
        Art::MissionGrid {
            width_in: 85.0,
            height_in: 31.0,
            livery,
        },
    ));
}

/// `RESCUE` arrows `(side, [fs, wl], angle)`, where the angle is measured in the reading frame.
fn append_rescue_arrows(list: &mut Vec<Placed>) {
    let arrow = Art::RescueArrow {
        length_in: 24.0,
        width_in: 5.6,
    };
    for (side, at, angle_rad) in [
        (-1.0_f32, [280.0_f32, 176.0_f32], PI),
        (-1.0, [321.0, 197.0], FRAC_PI_2),
        (-1.0, [738.0, 172.5], PI + 0.42),
        (-1.0, [870.5, 155.5], PI - 0.62),
        (1.0, [262.5, 191.5], FRAC_PI_2),
        (1.0, [649.5, 175.0], 0.0),
    ] {
        let mut mark = placed(None, Surface::Fuselage, side, at, arrow);
        mark.angle_rad = angle_rad;
        list.push(mark);
    }
}

fn append_exit_and_hazard_stencils(list: &mut Vec<Placed>) {
    let cut_box = Art::CutBox {
        width_in: 21.0,
        height_in: 19.0,
    };
    let stencil = |text: &'static str, height_in: f32| Art::Text {
        text,
        height_in,
        lettering: Lettering::STENCIL,
        stroke: 0.16,
        colour: INSIGNIA_RED_RGB,
    };
    let danger_plate = Art::Plate {
        width_in: 16.0,
        height_in: 5.2,
        colour: WHITE_RGB,
    };
    for side in [-1.0_f32, 1.0] {
        list.push(placed(
            None,
            Surface::Fuselage,
            side,
            [317.0, 104.0],
            cut_box,
        ));
        list.push(placed(
            None,
            Surface::Fuselage,
            side,
            [425.0, 113.0],
            Art::PropStripe { height_in: 46.0 },
        ));
        for fs in [413.0_f32, 437.0] {
            list.push(placed(
                None,
                Surface::Fuselage,
                side,
                [fs, 113.0],
                danger_plate,
            ));
            list.push(placed(
                None,
                Surface::Fuselage,
                side,
                [fs, 113.0],
                stencil("DANGER", 3.0),
            ));
        }
        for bl in [125.0_f32, 280.0] {
            list.push(placed(
                None,
                Surface::WingUpper,
                side,
                [706.0, bl],
                stencil("NO STEP", 5.0),
            ));
        }
    }
    for (side, at) in [(-1.0_f32, [718.0_f32, 160.0_f32]), (1.0, [623.0, 160.0])] {
        list.push(placed(
            None,
            Surface::Fuselage,
            side,
            at,
            Art::Outline {
                width_in: 22.0,
                height_in: 38.0,
                stroke_in: 0.45,
                colour: RESCUE_YELLOW_RGB,
            },
        ));
    }
}
