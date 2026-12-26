//! What stands about the galley in `csl_2010_coffee_break`: a cardboard coffee carton, paper
//! cups, a paper bag, a squeeze bottle, jars, a shelf of crockery over the oven, stickers, and a
//! holdall under the table. Places are read off the photograph by eye; the makers' print and the
//! stickers' designs are left out.

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::Face;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, mat};
use crate::upholstery::pad;

use super::floor_plan::{DINETTE_TABLE_FS, GALLEY_FS};
use super::liner::floor_wl;
use super::materials::{BEZEL_CHARCOAL, CABINET_CREAM, PAPER_WHITE, inches};
use super::racks::{RackKit, fore_face};

const CARTON_BROWN: Wp3dMaterial = mat([0.175, 0.090, 0.042], 0.0, 0.80);
const CUP_GREEN: Wp3dMaterial = mat([0.075, 0.250, 0.205], 0.0, 0.62);
const LID_ORANGE: Wp3dMaterial = mat([0.560, 0.180, 0.050], 0.0, 0.60);
const STICKER_BLUE: Wp3dMaterial = mat([0.035, 0.090, 0.330], 0.0, 0.50);

#[derive(Default)]
struct Goods {
    carton: MeshBuilder,
    green: MeshBuilder,
    orange: MeshBuilder,
    white: MeshBuilder,
    dark: MeshBuilder,
    cream: MeshBuilder,
    blue: MeshBuilder,
}

/// Builds the galley's loose goods for a table and counter `top_in` inches above the deck,
/// whose aisle edge lies at buttock line `inner_bl`.
pub(super) fn galley_goods_prims(top_in: f32, inner_bl: f32) -> Vec<Wp3dMeshPrim> {
    let mut g = Goods::default();
    stand_on_table(&mut g, top_in, inner_bl);
    fill_shelf(&mut g, top_in, inner_bl);
    stick_labels(&mut g, top_in, inner_bl);
    [
        ("Cardboard", CARTON_BROWN, g.carton),
        ("GreenCups", CUP_GREEN, g.green),
        ("OrangeCup", LID_ORANGE, g.orange),
        ("Crockery", PAPER_WHITE, g.white),
        ("Holdall", BEZEL_CHARCOAL, g.dark),
        ("Shelves", CABINET_CREAM, g.cream),
        ("Stickers", STICKER_BLUE, g.blue),
    ]
    .map(|(name, material, mesh)| {
        fixed(
            &format!("/Wp3d/MissionCabin/GalleyGoods/{name}"),
            Wp3dPartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .into()
}

/// Tapered paper cup, or one of a stack, with its foot at `foot`.
fn cup(mesh: &mut MeshBuilder, foot: Vec3, tall: f32) {
    let profile = [
        [0.0, 0.0],
        [0.0, 1.1],
        [tall, 1.55],
        [tall, 1.4],
        [0.3, 1.0],
        [0.3, 0.0],
    ]
    .map(|[h, r]| [inches(h), inches(r)]);
    mesh.revolve(foot, Vec3::Z, &profile, 20);
}

fn stand_on_table(g: &mut Goods, top_in: f32, inner_bl: f32) {
    let [fore, _] = DINETTE_TABLE_FS;
    let deck = floor_wl(fore);
    let at =
        |fs: f32, out: f32, up: f32| station_to_m(fore + fs, inner_bl - out, deck + top_in + up);
    // Carton with its gable and handle, turned a little to the table.
    let (along, across) = (Vec3::new(0.35, 0.94, 0.0), Vec3::new(0.94, -0.35, 0.0));
    let mid = at(4.6, 10.0, 3.9);
    g.carton.slab(
        mid,
        along * inches(3.0),
        across * inches(4.8),
        Vec3::Z * inches(3.8),
    );
    for side in [-1.0_f32, 1.0] {
        g.carton.slab(
            mid + along * inches(1.5 * side) + Vec3::Z * inches(4.9),
            along * inches(1.6) - Vec3::Z * inches(1.2 * side),
            across * inches(4.8),
            Vec3::Z * inches(0.06),
        );
    }
    g.carton.slab(
        mid + Vec3::Z * inches(6.9),
        across * inches(2.2),
        Vec3::Z * inches(1.0),
        along * inches(0.08),
    );
    let tap = mid - along * inches(3.0) - across * inches(3.0) + Vec3::Z * inches(2.0);
    g.dark
        .tube(tap, tap - along * inches(1.0), inches(0.8), inches(0.7), 14);
    // Stack of paper cups, one beside it, and a lidded one.
    for k in 0..5_u32 {
        cup(&mut g.green, at(12.6, 7.0, 0.45 * k as f32), 3.6);
    }
    cup(&mut g.green, at(10.4, 3.4, 0.0), 3.6);
    cup(&mut g.orange, at(12.4, 11.2, 0.0), 4.0);
    let lid = at(12.4, 11.2, 4.0);
    g.white.tube(
        lid,
        lid + Vec3::Z * inches(0.4),
        inches(1.65),
        inches(1.5),
        20,
    );
    // Squeeze bottle against the wall.
    let bottle = at(6.0, 30.0, 0.0);
    let neck = bottle + Vec3::Z * inches(6.2);
    g.white.tube(bottle, neck, inches(1.5), inches(1.4), 20);
    g.green.tube(
        neck,
        neck + Vec3::Z * inches(1.0),
        inches(1.0),
        inches(0.7),
        16,
    );
    // Holdall on the deck under the table.
    pad(
        &mut g.dark,
        station_to_m(fore + 16.0, inner_bl - 12.0, deck + 6.2),
        Vec3::X * inches(-17.0),
        Vec3::Y * inches(5.6),
        Vec3::Z * inches(5.8),
        1,
    );
}

/// Crockery shelves over the oven, jars and a paper bag beside it.
fn fill_shelf(g: &mut Goods, top_in: f32, inner_bl: f32) {
    let [fore, aft] = GALLEY_FS;
    let counter = floor_wl(aft) + top_in;
    let f = fore_face(aft - 1.3, inner_bl - 18.0);
    let base = counter - (floor_wl(aft - 1.3) + 4.6);
    for y in [13.4_f32, 18.2] {
        RackKit::block(&mut g.cream, f, [0.0, base + y], [15.0, 0.5, 7.0], 7.0, 0.1);
    }
    for (x, y, count) in [
        (-4.6_f32, 13.7_f32, 3_u32),
        (0.4, 13.7, 4),
        (4.8, 13.7, 2),
        (-2.0, 18.5, 3),
    ] {
        for k in 0..count {
            let foot = f.at([x, base + y + 0.55 * k as f32]) + f.normal() * inches(3.4);
            cup(&mut g.white, foot, 1.9);
        }
    }
    let on = |fs: f32, out: f32| station_to_m(fs, inner_bl - out, counter);
    for (fs, out, tall) in [(1039.0_f32, 24.0_f32, 4.2_f32), (1036.0, 20.4, 3.4)] {
        let foot = on(fs, out);
        let shoulder = foot + Vec3::Z * inches(tall);
        g.white.tube(foot, shoulder, inches(1.7), inches(1.7), 20);
        let cap = shoulder + Vec3::Z * inches(0.7);
        g.green.tube(shoulder, cap, inches(1.75), inches(1.7), 20);
    }
    g.carton.casting(
        on(fore + 3.6, 13.0) + Vec3::Z * inches(3.6),
        Vec3::X * inches(3.8),
        Vec3::Y * inches(2.4),
        Vec3::Z * inches(3.5),
        inches(0.4),
    );
}

/// Plain rectangles where the photograph has stickers on the lockers.
fn stick_labels(g: &mut Goods, top_in: f32, inner_bl: f32) {
    let aft = GALLEY_FS[1];
    let f = Face::new(
        station_to_m(aft - 6.6, inner_bl, floor_wl(aft) + top_in),
        Vec3::Y,
        Vec3::Z,
    );
    for (x, y, size, blue) in [
        (-2.4_f32, 35.4_f32, [4.6_f32, 1.8_f32], true),
        (2.8, 35.0, [2.0, 2.6], false),
        (3.0, 31.0, [2.2, 2.2], true),
        (-2.6, 31.6, [2.8, 2.0], false),
        (-0.2, 28.0, [2.0, 2.6], true),
    ] {
        let mesh = if blue { &mut g.blue } else { &mut g.white };
        RackKit::mark(mesh, f, [x, y], size, 0.03);
    }
}
