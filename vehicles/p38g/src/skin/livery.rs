//! The markings of P-38G-13-LO 43-2264, White 147 of the 339th FS, as on
//! 18 April 1943.

use super::markings::{Art, Colour, Marking, Place};

const PORT: f32 = -1.0;
const STARBOARD: f32 = 1.0;

/// Insignia of the period: the white star in a blue disc, no bars and no
/// surround (red centre deleted 15 May 1942, bars from 28 June 1943), on
/// the upper port and lower starboard wing only, the Air Corps rule since
/// 26 February 1941 (as summarised by Wikipedia, "United States military
/// aircraft national insignia"). The form is Spec 24102-K Amendment 3,
/// in force 28 May 1942 to 29 June 1943, its star's points touching the
/// circle (secondary sources quoting the spec and T.O. 07-1-1 of 10 July
/// 1942; the documents themselves were not reached). The wing star's
/// centre, WS 266, is where photographs of P-38Gs and Hs put it, close to
/// the tip (p38-views' photo matches of 42-12842 and 42-67079: x of
/// −7.1 m and −6.4 m by two methods, averaged). No size rule in force
/// before July 1943 was found: 32 in, about three quarters of the
/// drawing's local chord there, is an assumption after the July 1943 rule
/// (T.O. 07-1-1C, as quoted by secondary sources).
const WING_STAR: Art = Art::Insignia {
    diameter_in: 32.0,
    red_centre: false,
};
/// The boom insignia measured on 41-7631 (USAAF, RAF Goxhill 1942) against
/// its 36 in main tyre: about 25 in, centred about 24 in aft of the wing's
/// trailing edge, and at WL 8.5: the mean of six back-projections of boom
/// stars from four resected photographs (41-7631, 42-12842, 42-13545,
/// 42-67079), which scatter 0.09 m either side of it.
const BOOM_STAR: Art = Art::Insignia {
    diameter_in: 25.0,
    red_centre: false,
};
/// Early-1942 Spec 24102-K star with red centre disc worn by restored
/// `"Glacier Girl"` (`41-7630` / `NX17630`, Wikimedia Commons `Valder137`
/// 2014-04-04 Sun 'n Fun and Chino ramp photographs).
const GLACIER_WING_STAR: Art = Art::Insignia {
    diameter_in: 32.0,
    red_centre: true,
};
const GLACIER_BOOM_STAR: Art = Art::Insignia {
    diameter_in: 25.0,
    red_centre: true,
};

/// White nose number, measured on 43-2242's "129" (USAAF 342-FH-3A43614):
/// about 11 in tall against the nose's section, its strokes about a
/// seventh of the height, starting just aft of the nose-cap break, on the
/// olive side. The feet of 43-2239's "138" sit just above the paint
/// break (USMC 127-GR-8-72001). WL 5 is an estimate to give that clearance
/// on our gondola at FS 48, where the gray starts near WL −2.
///
/// No anti-glare panel is painted: none shows on the noses or inner cowls
/// of 43-2239, 42-12842 or 42-67079 in the photo matches, where the olive
/// drab runs unbroken to the windscreen.
const NOSE_NUMBER: Art = Art::Numerals {
    text: "147",
    height_in: 11.0,
    stroke: 0.15,
    colour: Colour::White,
};

/// The radio call number, the serial less its first digit, on both sides
/// of the vertical tail in Identification Yellow No. 48 as block numerals
/// with open gaps like those of 42-13545 (photo 04) and 41-7631 (photo 08).
/// Centred at FS 425, WL 42 at 10 in height (`ADVANCE = 0.74`) so the
/// rudder hinge line at FS 428.4 falls cleanly inside the inter-digit gap
/// (`322|64` port, `32|264` starboard) with zero hinge pinching.
const CALL_NUMBER: Art = Art::Numerals {
    text: "32264",
    height_in: 10.0,
    stroke: 0.12,
    colour: Colour::Yellow,
};

/// Petit's two flags and the ship (see `victories`): placement and size
/// are assumptions, a row 3 in tall centred over the nose number, an inch and a half
/// clear of it.
const VICTORIES: Art = Art::Victories {
    flags: 2,
    ships: 1,
    height_in: 3.0,
};

/// Every marking of `"Miss Virginia"` (43-2264, White 147), in painting order.
pub(crate) const MARKINGS: &[Marking] = &[
    Marking {
        art: WING_STAR,
        place: Place::Wing {
            side: PORT,
            upper: true,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: WING_STAR,
        place: Place::Wing {
            side: STARBOARD,
            upper: false,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: BOOM_STAR,
        place: Place::Boom {
            side: PORT,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: BOOM_STAR,
        place: Place::Boom {
            side: STARBOARD,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: NOSE_NUMBER,
        place: Place::Nose {
            side: PORT,
            fs_in: 48.0,
            wl_in: 5.0,
        },
    },
    Marking {
        art: NOSE_NUMBER,
        place: Place::Nose {
            side: STARBOARD,
            fs_in: 48.0,
            wl_in: 5.0,
        },
    },
    Marking {
        art: VICTORIES,
        place: Place::Nose {
            side: PORT,
            fs_in: 48.0,
            wl_in: 13.5,
        },
    },
    Marking {
        art: VICTORIES,
        place: Place::Nose {
            side: STARBOARD,
            fs_in: 48.0,
            wl_in: 13.5,
        },
    },
    Marking {
        art: CALL_NUMBER,
        place: Place::Fin {
            side: PORT,
            outboard: true,
            fs_in: 425.0,
            wl_in: 42.0,
        },
    },
    Marking {
        art: CALL_NUMBER,
        place: Place::Fin {
            side: STARBOARD,
            outboard: true,
            fs_in: 425.0,
            wl_in: 42.0,
        },
    },
];

/// Factory delivery bare-metal markings (`s/n 42-67060`, tactical `23`).
pub(crate) const BARE_METAL_MARKINGS: &[Marking] = &[
    Marking {
        art: WING_STAR,
        place: Place::Wing {
            side: PORT,
            upper: true,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: WING_STAR,
        place: Place::Wing {
            side: STARBOARD,
            upper: false,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: BOOM_STAR,
        place: Place::Boom {
            side: PORT,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: BOOM_STAR,
        place: Place::Boom {
            side: STARBOARD,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "23",
            height_in: 11.0,
            stroke: 0.15,
            colour: Colour::Black,
        },
        place: Place::Nose {
            side: PORT,
            fs_in: 48.0,
            wl_in: 5.0,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "23",
            height_in: 11.0,
            stroke: 0.15,
            colour: Colour::Black,
        },
        place: Place::Nose {
            side: STARBOARD,
            fs_in: 48.0,
            wl_in: 5.0,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "267060",
            height_in: 9.5,
            stroke: 0.115,
            colour: Colour::Black,
        },
        place: Place::Fin {
            side: PORT,
            outboard: true,
            fs_in: 421.5,
            wl_in: 42.0,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "267060",
            height_in: 9.5,
            stroke: 0.115,
            colour: Colour::Black,
        },
        place: Place::Fin {
            side: STARBOARD,
            outboard: true,
            fs_in: 421.5,
            wl_in: 42.0,
        },
    },
];

/// `"Glacier Girl"` (`s/n 41-7630` / `NX17630`, 94th FS Operation Bolero restored
/// livery): pre-May 1942 red-centre national insignia, Lockheed construction number
/// `5757` on both nose-cap flanks (verified on `p38_10_glacier-girl-41-7630-headon.jpg`
/// and `P-38F_Lightning_Glacier_Girl.jpg`), and yellow `17630` cleanly straddling
/// the rudder hinge (`176|30` port, `17|630` starboard; verified on
/// `Lockheed_P-38F-1-LO_Lightning_Glacier_Girl_41-7630_NX17630_RSide_Dawn_SNF_04April2014`).
pub(crate) const GLACIER_GIRL_MARKINGS: &[Marking] = &[
    Marking {
        art: GLACIER_WING_STAR,
        place: Place::Wing {
            side: PORT,
            upper: true,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: GLACIER_WING_STAR,
        place: Place::Wing {
            side: STARBOARD,
            upper: false,
            ws_in: 266.0,
            chord: 0.45,
        },
    },
    Marking {
        art: GLACIER_BOOM_STAR,
        place: Place::Boom {
            side: PORT,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: GLACIER_BOOM_STAR,
        place: Place::Boom {
            side: STARBOARD,
            outboard: true,
            aft_of_te_in: 24.0,
            wl_in: 8.5,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "5757",
            height_in: 3.4,
            stroke: 0.14,
            colour: Colour::Yellow,
        },
        place: Place::Nose {
            side: PORT,
            fs_in: 13.5,
            wl_in: -1.5,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "5757",
            height_in: 3.4,
            stroke: 0.14,
            colour: Colour::Yellow,
        },
        place: Place::Nose {
            side: STARBOARD,
            fs_in: 13.5,
            wl_in: -1.5,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "17630",
            height_in: 10.0,
            stroke: 0.12,
            colour: Colour::Yellow,
        },
        place: Place::Fin {
            side: PORT,
            outboard: true,
            fs_in: 425.0,
            wl_in: 42.0,
        },
    },
    Marking {
        art: Art::Numerals {
            text: "17630",
            height_in: 10.0,
            stroke: 0.12,
            colour: Colour::Yellow,
        },
        place: Place::Fin {
            side: STARBOARD,
            outboard: true,
            fs_in: 425.0,
            wl_in: 42.0,
        },
    },
];
