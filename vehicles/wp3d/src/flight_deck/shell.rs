//! Flight-deck structural shell (`FS 166..295`): raised non-skid floor with toe boards and
//! flight engineer footrests, seat tracks, padded sidewalls, quilted vinyl headliner cut out
//! round the port escape window, canted forward pressure bulkhead, and the `FS 295` bulkhead
//! with its open doorway and step down into the mission cabin.

use glam::{Vec2, Vec3};

use super::{
    CONSOLE_SLATE, CURTAIN_GREY, DECK_GREY, DECK_WORN, HEADLINER_VINYL, LAMP_AMBER, MACHINED_ALU,
    SIDEWALL_PAD, interior,
};
use crate::cabin_contract::{
    CABIN_FLOOR_WL_IN, COCKPIT_AFT_BULKHEAD_FS_IN, FLIGHT_DECK_FLOOR_WL_IN,
    FWD_PRESSURE_BULKHEAD_FS_IN, SIDE_WINDOW_SILL_WL_IN, WINDSCREEN_SILL_WL_IN,
};
use crate::drawing::{INCH_M, station_to_m};
use crate::fuselage::{
    flight_deck_lining, fuselage_theta_for_wl, sculpted_fuselage_normal, sculpted_fuselage_point,
    windshield_pillar_ends,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim};
use crate::stations::{CABIN_QUILT_CREAM, PORT_CABIN_WINDOWS, interpolate_fuselage};
use crate::upholstery::{Opening, QuiltSpan, quilt};

/// Skin + structural frame radial inset from outer mould line to flight-deck lining, inches.
const LINING_INSET_IN: f32 = 3.2;
/// Depth of the painted lining round the windows, which the pads and headliner stand clear of.
const SURROUND_INSET_M: f32 = 0.030;
/// Nominal radius used to measure round the headliner arch in inches.
const LINING_RADIUS_IN: f32 = 64.0;

/// Inner fuselage half-width (inches) at station `fs_in` and waterline `wl_in`.
pub(super) fn inner_half_bl(fs_in: f32, wl_in: f32) -> f32 {
    let st = interpolate_fuselage(fs_in);
    let rz = if wl_in >= st.center_wl_in {
        (st.upper_wl_in - st.center_wl_in).max(1.0)
    } else {
        (st.center_wl_in - st.lower_wl_in).max(1.0)
    };
    let cos_t = ((wl_in - st.center_wl_in) / rz).clamp(-0.98, 0.98);
    let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
    ((st.half_width_in - LINING_INSET_IN) * sin_t).max(4.0)
}

/// Inner ceiling waterline (inches) at `fs_in` and lateral buttline `bl_in`.
fn inner_ceiling_wl(fs_in: f32, bl_in: f32) -> f32 {
    let st = interpolate_fuselage(fs_in);
    let rx = (st.half_width_in - LINING_INSET_IN).max(4.0);
    let sin_t = (bl_in.abs() / rx).clamp(0.0, 0.98);
    let cos_t = (1.0 - sin_t * sin_t).max(0.0).sqrt();
    let rz = (st.upper_wl_in - st.center_wl_in - LINING_INSET_IN).max(4.0);
    st.center_wl_in + rz * cos_t
}

/// Point and inward normal of the lining `inset_in` inside the skin at `(fs, theta)`.
pub(super) fn lining(fs: f32, theta: f32) -> (Vec3, Vec3) {
    let n = sculpted_fuselage_normal(fs, theta);
    (
        sculpted_fuselage_point(fs, theta) - n * (LINING_INSET_IN * INCH_M),
        -n,
    )
}

/// Builds the structural flight-deck floor, tracks, sidewalls, headliner, and bulkheads.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut floor = MeshBuilder::new();
    let mut tracks = MeshBuilder::new();
    let mut bulkhead = MeshBuilder::new();
    let mut pads = MeshBuilder::new();
    let mut liner = MeshBuilder::new();
    let mut posts = MeshBuilder::new();
    let mut trim = MeshBuilder::new();
    let mut ledge = MeshBuilder::new();
    let mut partition = MeshBuilder::new();
    let mut curtain = MeshBuilder::new();
    let mut sign_amber = MeshBuilder::new();

    build_floor_deck(&mut floor, &mut tracks);
    build_sidewall_pads(&mut pads);
    build_sill_ledge(&mut ledge, &mut trim);
    build_headliner(&mut liner, &mut trim);
    build_window_posts(&mut posts);
    build_fwd_bulkhead(&mut bulkhead);
    build_aft_bulkhead_doorway(&mut partition, &mut tracks, &mut curtain, &mut sign_amber);

    [
        ("Shell/Floor", DECK_WORN, floor),
        ("Shell/ForwardBulkhead", CONSOLE_SLATE, bulkhead),
        ("Shell/LowerSidewalls", SIDEWALL_PAD, pads),
        ("Shell/Headliner", HEADLINER_VINYL, liner),
        ("Shell/WindshieldPosts", DECK_GREY, posts),
        (
            "Shell/WindowSurrounds",
            CONSOLE_SLATE,
            flight_deck_lining(SURROUND_INSET_M),
        ),
        ("Shell/WindowTrim", CONSOLE_SLATE, trim),
        ("Shell/SillLedge", DECK_GREY, ledge),
        ("Shell/AftBulkhead", CABIN_QUILT_CREAM, partition),
        ("Shell/TracksAndFootrests", MACHINED_ALU, tracks),
        ("Shell/DoorwayCurtain", CURTAIN_GREY, curtain),
        ("Shell/FastenSeatBeltBox", LAMP_AMBER, sign_amber),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        let mut prim = interior(name, material, mesh);
        prim.double_sided = !name.ends_with("Footrests") && !name.ends_with("Box");
        prim
    })
    .collect()
}

fn build_floor_deck(floor: &mut MeshBuilder, tracks: &mut MeshBuilder) {
    let deck = FLIGHT_DECK_FLOOR_WL_IN;
    let rows: Vec<Vec<Vec3>> = [178.0_f32, 188.0, 200.0, 215.0, 240.0, 265.0, 295.0]
        .iter()
        .map(|&fs| {
            // The deck's edge runs on behind the sidewall pads.
            let hw = inner_half_bl(fs, deck) + 1.6;
            // The deck kicks up into toe boards ahead of the rudder pedals.
            let toe = (200.0 - fs).max(0.0) * 0.32;
            (0..=12)
                .map(|i| station_to_m(fs, -hw + 2.0 * hw * (i as f32 / 12.0), deck + toe))
                .collect()
        })
        .collect();
    floor.loft_open(&rows, Inside::Point(station_to_m(240.0, 0.0, 60.0)));
    let hw = inner_half_bl(295.0, CABIN_FLOOR_WL_IN).min(13.0);
    floor.polygon(
        &[
            station_to_m(295.2, -hw, CABIN_FLOOR_WL_IN - 2.0),
            station_to_m(295.2, hw, CABIN_FLOOR_WL_IN - 2.0),
            station_to_m(295.2, hw, deck),
            station_to_m(295.2, -hw, deck),
        ],
        Vec3::NEG_Y,
    );
    tracks.cuboid(
        station_to_m(295.6, -hw, deck - 0.6),
        station_to_m(294.0, hw, deck + 0.08),
    );

    // Pilot and co-pilot seat tracks, then the flight engineer's centre tracks.
    for (bl, fs0, fs1) in [
        (-31.5_f32, 226.0_f32, 262.0_f32),
        (-16.5, 226.0, 262.0),
        (16.5, 226.0, 262.0),
        (31.5, 226.0, 262.0),
        (-8.2, 238.0, 286.0),
        (8.2, 238.0, 286.0),
    ] {
        tracks.cuboid(
            station_to_m(fs1, bl - 0.7, deck),
            station_to_m(fs0, bl + 0.7, deck + 0.45),
        );
    }
    // Flight engineer ribbed footrests on the aft foot of the pedestal.
    for side in [-1.0_f32, 1.0] {
        let bl = side * 6.2;
        tracks.cuboid(
            station_to_m(235.0, bl - 5.0, deck),
            station_to_m(230.8, bl + 5.0, deck + 0.8),
        );
        for rib in -2..=2_i32 {
            let r_bl = bl + rib as f32 * 1.9;
            tracks.cuboid(
                station_to_m(234.4, r_bl - 0.25, deck + 0.8),
                station_to_m(231.4, r_bl + 0.25, deck + 1.1),
            );
        }
    }
}

/// Height of the sidewall pads at the aft bulkhead, inches.
const PAD_HEIGHT_IN: f32 = SIDE_WINDOW_SILL_WL_IN - 1.0 - FLIGHT_DECK_FLOOR_WL_IN;

/// Top of the sidewall pads: level aft of the side windows, then up along their sills, inches.
fn side_sill_wl(fs: f32) -> f32 {
    SIDE_WINDOW_SILL_WL_IN - 1.0 + 4.6 * ((240.0 - fs) / 39.0).clamp(0.0, 1.0)
}

/// How far the sidewall pads stand proud of the headliner, whose lower edge runs behind them.
const PAD_PROUD_M: f32 = 0.022;

/// Dark padded sidewalls below the side windows.
fn build_sidewall_pads(pads: &mut MeshBuilder) {
    for side in [-1.0_f32, 1.0] {
        quilt(
            pads,
            QuiltSpan {
                from: Vec2::new(186.0, FLIGHT_DECK_FLOOR_WL_IN),
                to: Vec2::new(295.0, FLIGHT_DECK_FLOOR_WL_IN + PAD_HEIGHT_IN),
                step: 1.6,
                pitch_m: 0.30,
                relief: 1.0,
            },
            &[],
            |p| {
                let rise = (p.y - FLIGHT_DECK_FLOOR_WL_IN) / PAD_HEIGHT_IN;
                let wl =
                    FLIGHT_DECK_FLOOR_WL_IN + rise * (side_sill_wl(p.x) - FLIGHT_DECK_FLOOR_WL_IN);
                let (at, inward) = lining(p.x, fuselage_theta_for_wl(p.x, wl, side));
                (at + inward * PAD_PROUD_M, inward)
            },
        );
    }
}

/// Ledge from the lining round the windows to the top of the sidewall pads, with a rounded
/// nosing over the pads' edge.
fn build_sill_ledge(ledge: &mut MeshBuilder, nosing: &mut MeshBuilder) {
    for side in [-1.0_f32, 1.0] {
        let (back, front): (Vec<Vec3>, Vec<Vec3>) = (0..=54_u32)
            .map(|i| {
                let fs = 186.0 + 109.0 * i as f32 / 54.0;
                let theta = fuselage_theta_for_wl(fs, side_sill_wl(fs), side);
                let out = sculpted_fuselage_normal(fs, theta);
                let (at, inward) = lining(fs, theta);
                (
                    sculpted_fuselage_point(fs, theta) - out * (SURROUND_INSET_M - 0.004),
                    at + inward * (PAD_PROUD_M + 0.006),
                )
            })
            .unzip();
        nosing.conduit(&front, 0.012, 10);
        ledge.loft_open(
            &[back, front],
            Inside::Point(station_to_m(240.0, 0.0, 120.0)),
        );
    }
}

/// How far the loose vinyl arch behind the overhead panel hangs below the frames, inches.
fn arch_sag_in(fs: f32, arch_in: f32) -> f32 {
    let along = ((258.0 - fs) / 26.0).clamp(0.0, 1.0);
    let across = 1.0 - (arch_in / 62.0).powi(2).min(1.0);
    let tuft = 0.8 * (arch_in * 0.21).cos() * (1.0 - along);
    (5.6 * along * along + 1.6 * (along * std::f32::consts::PI).sin() + tuft) * across
}

/// Grey vinyl headliner arching from the overhead panel to the aft bulkhead, with the port
/// escape window left clear (`cockpit_03`).
fn build_headliner(liner: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let openings: Vec<Opening> = PORT_CABIN_WINDOWS
        .iter()
        .filter(|w| w.fs_in < COCKPIT_AFT_BULKHEAD_FS_IN)
        .map(|w| Opening {
            centre: Vec2::new(
                w.fs_in,
                LINING_RADIUS_IN * fuselage_theta_for_wl(w.fs_in, w.wl_in, -1.0),
            ),
            half: Vec2::new(0.5 * w.width_in + 0.6, 0.5 * w.height_in + 0.8),
            oval: true,
        })
        .collect();
    let edge = arch_edge_in();
    let mut hang = |from: Vec2, to: Vec2, holes: &[Opening]| {
        let span = QuiltSpan {
            from,
            to,
            step: 1.2,
            pitch_m: 0.34,
            relief: 1.0,
        };
        quilt(liner, span, holes, headliner);
    };
    // Between the eyebrow windows, then the full arch aft of the side windows.
    hang(Vec2::new(232.0, -27.5), Vec2::new(241.5, 27.5), &[]);
    hang(Vec2::new(241.5, -edge), Vec2::new(295.0, edge), &openings);
    for hole in openings {
        let rim: Vec<Vec3> = (0..=40_u32)
            .map(|i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 40.0).sin_cos();
                let (p, n) = headliner(hole.centre + Vec2::new(c, s) * hole.half);
                p + n * 0.004
            })
            .collect();
        trim.conduit(&rim, 0.011, 10);
    }
    for side in [-1.0_f32, 1.0] {
        trim.conduit(&arch_moulding(side), 0.013, 10);
    }
}

/// Lower edge of the headliner round the arch, inches: it hides behind the sidewall pads.
fn arch_edge_in() -> f32 {
    LINING_RADIUS_IN * fuselage_theta_for_wl(262.0, SIDE_WINDOW_SILL_WL_IN - 5.0, 1.0)
}

/// Surface of the headliner at `(fs, inches round the arch)`: point and inward normal.
fn headliner(p: Vec2) -> (Vec3, Vec3) {
    let (at, inward) = lining(p.x, p.y / LINING_RADIUS_IN);
    (at + inward * (arch_sag_in(p.x, p.y) * INCH_M), inward)
}

/// Edge moulding of the headliner down the aft post of one side window, proud of its face.
fn arch_moulding(side: f32) -> Vec<Vec3> {
    let ends = windshield_pillar_ends();
    let post = if side < 0.0 {
        ends.first()
    } else {
        ends.last()
    };
    let face = post.map(|&(sill, header)| {
        let mid = (sill + header) * 0.5;
        let depth = post_inward(mid) * (POST_DEPTH_M + POST_HALF_THICK_M);
        // The post leans in with the hull, and so does its face.
        let along = (header - sill).normalize_or(Vec3::Z);
        let n = depth.reject_from_normalized(along).normalize_or(Vec3::X);
        (mid + depth, n)
    });
    (0..=24_u32)
        .map(|i| {
            let v = 27.5 + (arch_edge_in() - 27.5) * i as f32 / 24.0;
            let (p, n) = headliner(Vec2::new(241.5, side * v));
            let p = p + n * 0.006;
            face.map_or(p, |(at, n)| p + n * (0.004 - (p - at).dot(n)).max(0.0))
        })
        .collect()
}

/// Depth of the windshield's inner posts behind the glass line, metres.
const POST_DEPTH_M: f32 = 0.077;
/// Half the thickness of those posts, metres.
const POST_HALF_THICK_M: f32 = 0.010;

/// Direction from a windshield post towards the crew.
pub(super) fn post_inward(p: Vec3) -> Vec3 {
    (station_to_m(240.0, 0.0, 178.0) - p).normalize_or(Vec3::NEG_Y)
}

/// Grey inner posts, sill, and header rails of the five-pane windshield (`cockpit_01`).
fn build_window_posts(posts: &mut MeshBuilder) {
    let ends = windshield_pillar_ends();
    for (sill, header) in ends {
        let mid = (sill + header) * 0.5;
        let n = post_inward(mid);
        let along = (header - sill) * 0.5;
        let wide = along.cross(n).normalize_or(Vec3::X);
        posts.casting(
            mid + n * POST_DEPTH_M,
            wide * 0.064,
            along,
            n * POST_HALF_THICK_M,
            0.006,
        );
    }
    for pair in ends.windows(2) {
        let &[(s0, h0), (s1, h1)] = pair else {
            continue;
        };
        for (a, b, r) in [(s0, s1, 0.013_f32), (h0, h1, 0.017)] {
            let (na, nb) = (post_inward(a), post_inward(b));
            posts.tube(a + na * 0.070, b + nb * 0.070, r, r, 10);
        }
    }
}

fn build_fwd_bulkhead(walls: &mut MeshBuilder) {
    let (top_fs, bot_fs) = FWD_PRESSURE_BULKHEAD_FS_IN;
    let wls = [CABIN_FLOOR_WL_IN, 138.0, 150.0, WINDSCREEN_SILL_WL_IN - 1.6];
    let rows: Vec<Vec<Vec3>> = wls
        .iter()
        .map(|&wl| {
            let t = ((wl - CABIN_FLOOR_WL_IN) / (WINDSCREEN_SILL_WL_IN - CABIN_FLOOR_WL_IN))
                .clamp(0.0, 1.0);
            let fs = bot_fs + (top_fs - bot_fs) * t;
            let hw = inner_half_bl(fs, wl);
            [-hw, -0.5 * hw, 0.0, 0.5 * hw, hw]
                // The top edge follows the crown, which is lower here than the windshield sill.
                .map(|bl| station_to_m(fs, bl, wl.min(inner_ceiling_wl(fs, bl) - 4.0)))
                .to_vec()
        })
        .collect();
    walls.loft_open(&rows, Inside::Point(station_to_m(120.0, 0.0, 145.0)));
}

fn build_aft_bulkhead_doorway(
    liner: &mut MeshBuilder,
    tracks: &mut MeshBuilder,
    curtain: &mut MeshBuilder,
    sign_amber: &mut MeshBuilder,
) {
    let fs = COCKPIT_AFT_BULKHEAD_FS_IN;
    let door_hw = 13.0_f32;
    let door_top = 198.0_f32;
    // The rim runs on past the lining so that no light shows round it.
    let rim = |theta: f32| {
        sculpted_fuselage_point(fs, theta) - sculpted_fuselage_normal(fs, theta) * SURROUND_INSET_M
    };
    let jamb = (door_hw / interpolate_fuselage(fs).half_width_in).asin();
    let foot = CABIN_FLOOR_WL_IN - 2.0;
    for side in [-1.0_f32, 1.0] {
        let low = fuselage_theta_for_wl(fs, foot, side);
        let mut pts = vec![station_to_m(fs, side * door_hw, foot)];
        pts.extend((0..=16_u32).map(|i| rim(low + (side * jamb - low) * i as f32 / 16.0)));
        liner.polygon(&pts, Vec3::Y);
        liner.polygon(&pts, Vec3::NEG_Y);
    }
    let mut lintel = vec![
        station_to_m(fs, -door_hw, door_top),
        station_to_m(fs, door_hw, door_top),
    ];
    lintel.extend((0..=6_u32).map(|i| rim(jamb * (1.0 - i as f32 / 3.0))));
    liner.polygon(&lintel, Vec3::Y);
    liner.polygon(&lintel, Vec3::NEG_Y);
    add_doorway_hardware(fs, door_hw, door_top, tracks, curtain, sign_amber);
}

fn add_doorway_hardware(
    fs: f32,
    door_hw: f32,
    door_top: f32,
    tracks: &mut MeshBuilder,
    curtain: &mut MeshBuilder,
    sign_amber: &mut MeshBuilder,
) {
    for side in [-1.0_f32, 1.0] {
        tracks.cuboid(
            station_to_m(fs + 0.8, side * door_hw - 0.8, CABIN_FLOOR_WL_IN),
            station_to_m(fs - 0.8, side * door_hw + 0.8, door_top),
        );
        for fold in 0..3_u32 {
            let f_bl = side * (door_hw - 0.8 - fold as f32 * 0.65);
            curtain.tube(
                station_to_m(fs + 0.4, f_bl, CABIN_FLOOR_WL_IN + 2.0),
                station_to_m(fs + 0.4, f_bl, door_top - 1.0),
                0.016,
                0.014,
                10,
            );
        }
    }
    tracks.tube(
        station_to_m(fs + 0.6, -door_hw, door_top - 0.8),
        station_to_m(fs + 0.6, door_hw, door_top - 0.8),
        0.011,
        0.011,
        12,
    );
    tracks.cuboid(
        station_to_m(fs + 1.5, -8.5, door_top + 1.4),
        station_to_m(fs - 1.5, 8.5, door_top + 4.8),
    );
    sign_amber.cuboid(
        station_to_m(fs + 1.7, -7.6, door_top + 2.0),
        station_to_m(fs - 1.7, 7.6, door_top + 4.2),
    );
}
