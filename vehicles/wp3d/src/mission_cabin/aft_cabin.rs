//! Aft cabin: the port dinette and galley, the starboard locker, table, and seat, and the
//! lavatory compartment.
//!
//! The floor plan gives the outlines. `csl_2010_coffee_break` (N43RF) looks aft over the table
//! under the port porthole to the galley: a pale top with a metal edge, a microwave oven, a
//! sloped light box, a drinks urn, a panel with two dials, and crew patches. No photograph shows
//! the starboard side or the lavatory door, which are estimates.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};
use crate::upholstery::pad;

use super::floor_plan::{
    DINETTE_SEAT_FS, DINETTE_TABLE_FS, GALLEY_FS, LAVATORY_FS, STARBOARD_REST_FS,
};
use super::galley_goods::galley_goods_prims;
use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, CABIN_FLUORESCENT, CABINET_CREAM, DESK_LAMINATE, FACEPLATE_GREY, JOINT_SHADOW,
    PAPER_WHITE, STAINLESS_STEEL, inches, station_cuboid, wall_half_width_in,
};
use super::racks::{RackKit, aft_face, fore_face};

/// Blue vinyl of the dinette seats.
const DINETTE_BLUE: Wp3dMaterial = mat([0.045, 0.145, 0.300], 0.0, 0.55);
/// Colours of the crew patches; their designs are not reproduced.
const PATCH_COLOURS: [Wp3dMaterial; 3] = [
    mat([0.030, 0.070, 0.260], 0.0, 0.80),
    mat([0.420, 0.040, 0.030], 0.0, 0.80),
    mat([0.480, 0.340, 0.060], 0.0, 0.80),
];
/// Height of the table and the galley counter above the deck, inches.
const TABLE_IN: f32 = 29.0;
/// Aisle side of the dinette and the galley.
const INNER_BL: f32 = -20.0;

#[derive(Default)]
struct Fittings {
    cream: MeshBuilder,
    top: MeshBuilder,
    steel: MeshBuilder,
    dark: MeshBuilder,
    shadow: MeshBuilder,
    blue: MeshBuilder,
    light: MeshBuilder,
    paper: MeshBuilder,
    patches: [MeshBuilder; 3],
    panel: PanelKit,
}

/// Builds the aft cabin fittings.
pub(super) fn aft_cabin_prims() -> Vec<Wp3dMeshPrim> {
    let mut m = Fittings {
        panel: PanelKit::coarse(),
        ..Fittings::default()
    };
    build_dinette(&mut m);
    build_galley(&mut m);
    build_counter_goods(&mut m);
    build_end_lockers(&mut m);
    build_starboard_rest(&mut m);
    build_lavatory(&mut m);
    let mut prims = m
        .panel
        .into_prims("/Wp3d/MissionCabin/Galley/Panel", FACEPLATE_GREY);
    let [a, b, c] = m.patches;
    let [blue, red, gold] = PATCH_COLOURS;
    prims.extend(
        [
            ("Cabinets", CABINET_CREAM, m.cream),
            ("TableTops", DESK_LAMINATE, m.top),
            ("Metalwork", STAINLESS_STEEL, m.steel),
            ("DarkTrim", BEZEL_CHARCOAL, m.dark),
            ("Gaps", JOINT_SHADOW, m.shadow),
            ("SeatCushions", DINETTE_BLUE, m.blue),
            ("CounterLight", CABIN_FLUORESCENT, m.light),
            ("Papers", PAPER_WHITE, m.paper),
            ("PatchesBlue", blue, a),
            ("PatchesRed", red, b),
            ("PatchesGold", gold, c),
        ]
        .map(|(name, material, mesh)| {
            fixed(
                &format!("/Wp3d/MissionCabin/Galley/{name}"),
                Wp3dPartRole::CabinInterior,
                material,
                mesh,
            )
        }),
    );
    prims.extend(galley_goods_prims(TABLE_IN, INNER_BL));
    prims
}

/// Buttock line of the lining at `(fs, wl)` on `side`, `gap` inches short of it.
fn wall_bl(fs: f32, wl: f32, side: f32, gap: f32) -> f32 {
    side * (wall_half_width_in(fs, wl, 3.0) - 5.0 - gap)
}

/// Gap round a door of `[w, h]` at `[x, y]`, with a paddle latch at one side.
fn door(m: &mut Fittings, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
    let (hw, hh) = (0.5 * w, 0.5 * h);
    for (at, size) in [
        ([x - hw, y], [0.12, h]),
        ([x + hw, y], [0.12, h]),
        ([x, y - hh], [w, 0.12]),
        ([x, y + hh], [w, 0.12]),
    ] {
        RackKit::mark(&mut m.shadow, f, at, size, 0.03);
    }
    let latch = [x + hw - 2.2, y + 0.1 * h];
    RackKit::block(&mut m.steel, f, latch, [1.8, 3.0, 0.25], 0.16, 0.6);
    RackKit::block(&mut m.shadow, f, latch, [1.0, 1.6, 0.1], 0.19, 0.3);
}

/// Double seat facing aft ahead of the table, on a cream locker with a blue back.
fn build_dinette(m: &mut Fittings) {
    let [fore, aft] = DINETTE_SEAT_FS;
    let floor = floor_wl(aft);
    let outer = wall_bl(aft, floor + 8.0, -1.0, 1.0);
    let (mid, half) = (0.5 * (outer + INNER_BL), 0.5 * (INNER_BL - outer));
    station_cuboid(
        &mut m.cream,
        [fore + 2.0, aft - 6.0],
        [outer, INNER_BL],
        [floor, floor + 13.0],
    );
    pad(
        &mut m.blue,
        station_to_m(aft - 5.0, mid, floor + 15.2),
        Vec3::Y * inches(18.0),
        Vec3::X * inches(half),
        Vec3::Z * inches(2.4),
        1,
    );
    pad(
        &mut m.blue,
        station_to_m(fore + 6.0, mid, floor + 16.0),
        Vec3::new(0.0, inches(3.4), inches(25.0)),
        Vec3::X * inches(half),
        Vec3::Y * inches(-2.0),
        1,
    );
    // Table under the porthole, from the wall to the aisle.
    let [t0, t1] = DINETTE_TABLE_FS;
    let wl = floor + TABLE_IN;
    let wall = |fs: f32| wall_bl(fs, wl, -1.0, -3.0);
    for (up, out) in [(0.0_f32, Vec3::Z), (-1.1, Vec3::NEG_Z)] {
        let rim = [
            station_to_m(t0, wall(t0), wl + up),
            station_to_m(t0, INNER_BL, wl + up),
            station_to_m(t1, INNER_BL, wl + up),
            station_to_m(t1, wall(t1), wl + up),
        ];
        m.top.polygon(&rim, out);
    }
    station_cuboid(
        &mut m.steel,
        [t0 - 0.3, t1],
        [INNER_BL, INNER_BL + 0.4],
        [wl - 1.4, wl + 0.12],
    );
    station_cuboid(
        &mut m.steel,
        [t0 - 0.4, t0],
        [wall(t0), INNER_BL + 0.4],
        [wl - 1.4, wl + 0.12],
    );
    let foot = station_to_m(t0 + 3.0, INNER_BL - 2.5, floor);
    m.steel.tube(
        foot,
        foot + Vec3::Z * inches(TABLE_IN - 1.2),
        0.016,
        0.016,
        14,
    );
}

/// Galley cabinet aft of the table: counter, side panel, light box, and the locker above.
fn build_galley(m: &mut Fittings) {
    let [fore, aft] = GALLEY_FS;
    let floor = floor_wl(aft);
    let counter = floor + TABLE_IN;
    let outer = wall_bl(aft, floor + 10.0, -1.0, 0.0);
    station_cuboid(
        &mut m.cream,
        [fore, aft],
        [outer, INNER_BL],
        [floor, counter - 1.0],
    );
    let high = wall_bl(aft, counter + 36.0, -1.0, 0.0);
    station_cuboid(
        &mut m.top,
        [fore - 0.5, aft],
        [wall_bl(aft, counter, -1.0, -2.0), INNER_BL + 0.3],
        [counter - 1.0, counter],
    );
    // Back wall and overhead locker.
    station_cuboid(
        &mut m.cream,
        [aft - 1.2, aft],
        [high, INNER_BL],
        [counter, counter + 40.0],
    );
    station_cuboid(
        &mut m.cream,
        [aft - 12.0, aft - 1.2],
        [high, INNER_BL],
        [counter + 25.0, counter + 38.0],
    );
    let front = Face::new(
        station_to_m(0.5 * (fore + aft), INNER_BL, floor),
        Vec3::Y,
        Vec3::Z,
    );
    door(
        m,
        front,
        [0.0, 0.5 * TABLE_IN],
        [aft - fore - 3.0, TABLE_IN - 5.0],
    );
    build_light_box(m, counter, [aft - 12.0, high]);
    // Panel with two dials above the counter.
    let panel = fore_face(aft - 1.3, INNER_BL - 6.0);
    let y = counter + 18.0 - (floor_wl(aft) + 4.6);
    m.panel.bank(panel, [0.0, y], [8.0, 9.0], Bank::Selectors);
}

/// Sloped light box under the overhead locker.
fn build_light_box(m: &mut Fittings, counter: f32, [fs, high]: [f32; 2]) {
    let (width, mid) = (INNER_BL - high - 8.0, 0.5 * (high + INNER_BL) - 2.0);
    let slope = Vec3::new(0.0, -0.55, 0.835);
    let f = Face::new(
        station_to_m(fs - 1.6, mid, counter + 26.5),
        Vec3::NEG_X,
        slope,
    );
    RackKit::block(&mut m.cream, f, [0.0, 3.4], [width, 8.0, 1.6], 0.0, 0.3);
    RackKit::block(
        &mut m.steel,
        f,
        [0.0, 3.4],
        [width - 1.0, 6.8, 0.2],
        0.12,
        0.2,
    );
    RackKit::block(
        &mut m.light,
        f,
        [0.0, 3.4],
        [width - 2.4, 5.4, 0.1],
        0.16,
        0.2,
    );
}

/// Drinks urn on the table, held by two straps, with its handles and tap.
fn build_urn(m: &mut Fittings) {
    let [_, t1] = DINETTE_TABLE_FS;
    let table = floor_wl(DINETTE_SEAT_FS[1]) + TABLE_IN;
    let urn_bl = wall_bl(t1 - 5.0, table + 8.0, -1.0, 4.0);
    let urn = station_to_m(t1 - 5.0, urn_bl, table);
    let profile = [
        [0.0, 4.2],
        [0.6, 4.2],
        [0.8, 3.9],
        [11.2, 3.9],
        [11.4, 4.2],
        [13.0, 4.2],
        [13.4, 3.6],
        [13.6, 0.0],
    ]
    .map(|[h, r]| [inches(h), inches(r)]);
    m.steel.revolve(urn, Vec3::Z, &profile, 32);
    // Lid knob, two side handles, and the tap towards the aisle.
    let up = |h: f32| urn + Vec3::Z * inches(h);
    m.dark
        .tube(up(13.6), up(14.7), inches(0.5), inches(0.8), 16);
    for side in [-1.0_f32, 1.0] {
        let out = Vec3::Y * side;
        let grip = [
            up(10.4) + out * inches(3.9),
            up(10.6) + out * inches(5.3),
            up(7.6) + out * inches(5.3),
            up(7.4) + out * inches(3.9),
        ];
        m.dark.conduit(&grip, inches(0.3), 8);
    }
    let spout = up(1.9) + Vec3::X * inches(3.8);
    m.steel
        .tube(spout, spout + Vec3::X * inches(1.8), 0.008, 0.007, 12);
    let nose = spout + Vec3::X * inches(1.6);
    m.steel
        .tube(nose, nose - Vec3::Z * inches(1.0), 0.007, 0.006, 12);
    m.dark
        .tube(nose, nose + Vec3::Z * inches(1.3), 0.006, 0.009, 12);
    for h in [3.4_f32, 9.0] {
        let at = urn + Vec3::Z * inches(h);
        let r = inches(4.05);
        m.cream.tube(at, at + Vec3::Z * inches(1.0), r, r, 32);
    }
}

/// Oven, urn, bottles, and patches seen on and over the counter.
fn build_counter_goods(m: &mut Fittings) {
    let [_, aft] = GALLEY_FS;
    let counter = floor_wl(aft) + TABLE_IN;
    let base = counter - (floor_wl(aft - 14.0) + 4.6);
    let oven = fore_face(aft - 14.0, INNER_BL - 10.5);
    RackKit::block(
        &mut m.dark,
        oven,
        [0.0, base + 5.8],
        [19.0, 11.0, 12.0],
        0.0,
        0.5,
    );
    RackKit::block(
        &mut m.shadow,
        oven,
        [-2.4, base + 5.8],
        [12.6, 8.4, 0.1],
        0.05,
        0.4,
    );
    // Door edge, the rim of its window, a vent along the top, feet.
    RackKit::mark(&mut m.shadow, oven, [5.0, base + 5.8], [0.08, 10.4], 0.02);
    for (x, y, size) in [
        (-2.4_f32, 10.15_f32, [12.9_f32, 0.14_f32]),
        (-2.4, 1.45, [12.9, 0.14]),
        (-8.8, 5.8, [0.14, 8.6]),
        (4.0, 5.8, [0.14, 8.6]),
    ] {
        RackKit::mark(&mut m.steel, oven, [x, base + y], size, 0.08);
    }
    for x in [-8.0_f32, 8.0] {
        RackKit::block(
            &mut m.shadow,
            oven,
            [x, base + 0.15],
            [1.2, 0.4, 1.2],
            -1.0,
            0.1,
        );
    }
    m.steel.conduit(
        &[[4.6, 1.8], [4.6, 9.8]]
            .map(|[x, y]| oven.at([x, base + y]) + oven.normal() * inches(0.9)),
        inches(0.25),
        8,
    );
    m.panel
        .bank(oven, [7.0, base + 5.8], [3.6, 9.0], Bank::Keys);
    build_urn(m);
    for k in 0..3_u32 {
        let foot = station_to_m(aft - 4.0, INNER_BL - 22.5 - 2.7 * k as f32, counter);
        let shoulder = foot + Vec3::Z * inches(5.6);
        m.dark.tube(foot, shoulder, inches(1.2), inches(1.2), 16);
        m.dark.tube(
            shoulder,
            shoulder + Vec3::Z * inches(1.6),
            inches(1.1),
            inches(0.5),
            16,
        );
    }
    build_patches(m, counter);
}

/// Crew patches stuck along the overhead locker, as plain coloured discs.
fn build_patches(m: &mut Fittings, counter: f32) {
    let fs = GALLEY_FS[1] - 12.0;
    let f = fore_face(fs, INNER_BL);
    let y = counter + 35.6 - (floor_wl(fs) + 4.6);
    let mut n = 0_usize;
    for x in [3.0_f32, 7.0, 11.2, 15.2] {
        let centre = f.at([x, y]);
        let r = inches(1.5 + 0.25 * (n % 3) as f32);
        let disc = |radius: f32, out: f32| -> Vec<Vec3> {
            (0..20)
                .map(|k| {
                    let (s, c) = (TAU * k as f32 / 20.0).sin_cos();
                    centre + (f.right_axis() * c + f.up_axis() * s) * radius + f.normal() * out
                })
                .collect()
        };
        if let Some(mesh) = m.patches.get_mut(n % 3) {
            mesh.polygon(&disc(r, 0.0010), f.normal());
        }
        m.paper.polygon(&disc(0.62 * r, 0.0016), f.normal());
        n = n.wrapping_add(1);
    }
}

/// Tall lockers aft of the galley.
fn build_end_lockers(m: &mut Fittings) {
    for [fore, aft] in [[1058.0_f32, 1085.5_f32], [1086.0, 1114.0]] {
        let floor = floor_wl(aft);
        let top = 196.0;
        let outer = wall_bl(aft, floor + 6.0, -1.0, 0.0).max(wall_bl(aft, top, -1.0, 0.0));
        station_cuboid(
            &mut m.cream,
            [fore, aft],
            [outer, INNER_BL - 2.0],
            [floor, top],
        );
        let f = Face::new(
            station_to_m(0.5 * (fore + aft), INNER_BL - 2.0, floor),
            Vec3::Y,
            Vec3::Z,
        );
        let tall = top - floor;
        door(m, f, [0.0, 0.5 * tall], [aft - fore - 3.0, tall - 4.0]);
        for k in 0..8_u32 {
            let at = [0.0, 5.0 + 0.9 * k as f32];
            RackKit::mark(&mut m.shadow, f, at, [14.0, 0.34], 0.03);
        }
    }
}

/// Starboard locker, folding table, and single seat aft of the bubble window.
fn build_starboard_rest(m: &mut Fittings) {
    let [locker, table, seat] = STARBOARD_REST_FS;
    let floor = floor_wl(locker[1]);
    station_cuboid(&mut m.cream, locker, [19.0, 44.0], [floor, floor + 40.0]);
    let f = aft_face(locker[1], 31.5);
    door(m, f, [0.0, 14.5], [22.0, 34.0]);
    let aisle = Face::new(
        station_to_m(0.5 * (locker[0] + locker[1]), 19.0, floor),
        Vec3::NEG_Y,
        Vec3::Z,
    );
    for x in [-8.4_f32, 8.4] {
        door(m, aisle, [x, 20.0], [15.6, 36.0]);
    }
    let level = floor_wl(table[1]) + TABLE_IN - 2.0;
    station_cuboid(&mut m.top, table, [21.0, 46.0], [level - 1.0, level]);
    station_cuboid(
        &mut m.steel,
        table,
        [20.6, 21.0],
        [level - 1.3, level + 0.1],
    );
    let floor = floor_wl(seat[1]);
    station_cuboid(
        &mut m.cream,
        [seat[0] + 1.0, seat[1]],
        [24.0, 46.0],
        [floor, floor + 13.0],
    );
    pad(
        &mut m.blue,
        station_to_m(seat[1] - 3.0, 35.0, floor + 15.2),
        Vec3::Y * inches(21.0),
        Vec3::X * inches(10.6),
        Vec3::Z * inches(2.4),
        0,
    );
    pad(
        &mut m.blue,
        station_to_m(seat[1] - 2.0, 35.0, floor + 17.0),
        Vec3::new(0.0, inches(-1.0), inches(23.0)),
        Vec3::X * inches(10.6),
        Vec3::Y * inches(2.0),
        0,
    );
}

/// Lavatory compartment to starboard: a partition across and a wall along the aisle.
fn build_lavatory(m: &mut Fittings) {
    let [fore, aft] = LAVATORY_FS;
    let floor = floor_wl(aft);
    let top = 199.0;
    let outer = wall_bl(fore, top, 1.0, 0.0).min(wall_bl(fore, floor, 1.0, 0.0));
    station_cuboid(
        &mut m.cream,
        [fore, fore + 1.4],
        [20.0, outer],
        [floor_wl(fore), top],
    );
    station_cuboid(&mut m.cream, [fore, aft], [20.0, 21.4], [floor, top]);
    let mid = fore + 38.0;
    let f = Face::new(station_to_m(mid, 20.0, floor_wl(mid)), Vec3::NEG_Y, Vec3::Z);
    let tall = top - floor_wl(aft);
    door(m, f, [0.0, 0.5 * tall], [25.0, tall - 5.0]);
}
