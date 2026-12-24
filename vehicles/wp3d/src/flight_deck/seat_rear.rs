//! What hangs behind the crew seats and what carries them, off `cockpit_01`: the shoulder straps
//! with their adjusters and hooks, the canvas kit pouch and its printed card, the orange seat
//! shell, and the grey carriage. Sizes are judged against the 0.44 m wide backrest (+/-10%).

use glam::Vec3;

use super::seats::{SeatFrame, crew_headrest};
use super::{
    BRUSHED_STEEL, COAMING_VINYL, DECK_GREY, HARNESS_SLATE, HAZARD_YELLOW, MACHINED_ALU,
    POUCH_OLIVE, interior,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, fair_curve, mat};
use crate::upholstery::pad;

/// Orange primer of the seat shell where the upholstery leaves it bare.
const SHELL_ORANGE: Wp3dMaterial = mat([0.40, 0.078, 0.030], 0.0, 0.56);
/// Printed card on the kit pouch.
const KIT_CARD: Wp3dMaterial = mat([0.56, 0.56, 0.53], 0.0, 0.74);
/// Half the width of the 2 in webbing, metres.
const WEBBING_HALF_M: f32 = 0.0245;

#[derive(Default)]
struct Rear {
    webbing: MeshBuilder,
    metal: MeshBuilder,
    canvas: MeshBuilder,
    card: MeshBuilder,
    ink: MeshBuilder,
    tab: MeshBuilder,
    shell: MeshBuilder,
    carriage: MeshBuilder,
    plate: MeshBuilder,
}

/// Builds the back and underside of the seat called `tag`, standing on `floor_z`.
pub(super) fn prims(seat: SeatFrame, floor_z: f32, tag: &str) -> Vec<Wp3dMeshPrim> {
    let mut m = Rear::default();
    for side in [-1.0_f32, 1.0] {
        hang_strap(&mut m, seat, side);
    }
    hang_pouch(&mut m, seat);
    build_shell(&mut m, seat);
    if !seat.engineer {
        build_carriage(&mut m, seat, floor_z);
    }
    [
        ("RearStraps", HARNESS_SLATE, m.webbing),
        ("StrapFittings", BRUSHED_STEEL, m.metal),
        ("SurvivalPouch", POUCH_OLIVE, m.canvas),
        ("KitCard", KIT_CARD, m.card),
        ("KitCardInk", COAMING_VINYL, m.ink),
        ("KitTab", HAZARD_YELLOW, m.tab),
        ("Shell", SHELL_ORANGE, m.shell),
        ("Carriage", DECK_GREY, m.carriage),
        ("DataPlate", MACHINED_ALU, m.plate),
    ]
    .into_iter()
    .filter(|(_, _, mesh)| !mesh.is_empty())
    .map(|(name, material, mesh)| interior(&format!("Seats/{tag}{name}"), material, mesh))
    .collect()
}

/// One loose shoulder strap: over the headrest on the pilots' seats, then down the back through
/// an adjuster to a hook that swings above the pouch.
fn hang_strap(m: &mut Rear, seat: SeatFrame, side: f32) {
    let top = seat.height;
    let at = |x: f32, up: f32, behind: f32| seat.behind(side * x, up, behind);
    // No two straps hang alike.
    let sway = 0.010 * (seat.srp.x * 9.0 + side * 1.9).sin();
    // The engineer's low back leaves no room above the pouch, so the hook lies on its flap.
    let [grip, hook] = if seat.engineer {
        [[0.264, 0.106], [0.168, 0.152]]
    } else {
        [[top * 0.72, 0.066], [0.272, 0.094]]
    };
    let adjuster = at(0.084 + 0.3 * sway, grip[0], grip[1]);
    let end = at(0.112 + sway, hook[0], hook[1]);
    let down = [
        at(0.084, top - 0.01, 0.063),
        adjuster,
        at(
            0.098 + sway,
            grip[0].midpoint(hook[0]),
            grip[1].midpoint(hook[1]) + 0.004,
        ),
        end,
    ];
    // Either edge follows the headrest by itself, so the webbing lies flat on its curve.
    let edge = |half: f32| {
        let mut path = Vec::new();
        if !seat.engineer {
            let headrest = crew_headrest(seat);
            let x = side * 0.086 + half;
            path.push(at(0.090, top - 0.05, -0.064) + Vec3::X * half);
            path.extend(headrest.over(x / headrest.across.x));
        }
        path.extend(down.map(|p| p + Vec3::X * half));
        path
    };
    webbing(
        &mut m.webbing,
        &edge(-WEBBING_HALF_M),
        &edge(WEBBING_HALF_M),
    );
    add_fittings(&mut m.metal, seat, adjuster, end);
}

/// Sliding adjuster round the strap at `adjuster` and the open hook sewn into its `end`.
fn add_fittings(metal: &mut MeshBuilder, seat: SeatFrame, adjuster: Vec3, end: Vec3) {
    let wire = |centre: Vec3, half: &[[f32; 2]]| -> Vec<Vec3> {
        let point = |x: f32, up: f32| centre + Vec3::X * x + seat.up * up;
        let right = half.iter().map(|&[x, up]| point(x, up));
        let left = half.iter().rev().map(|&[x, up]| point(-x, up));
        let first = half.first().map(|&[x, up]| point(x, up));
        right.chain(left).chain(first).collect()
    };
    let out = adjuster - seat.fwd * 0.004;
    let frame = [
        [0.027, 0.015],
        [0.031, 0.011],
        [0.031, -0.011],
        [0.027, -0.015],
    ];
    metal.conduit(&wire(out, &frame), 0.0030, 8);
    let bar = Vec3::X * 0.031;
    metal.tube(out - bar, out + bar, 0.0034, 0.0034, 8);
    let hook = [
        [0.022, 0.004],
        [0.024, -0.004],
        [0.012, -0.016],
        [0.020, -0.034],
        [0.013, -0.050],
    ];
    metal.conduit(&wire(end, &hook), 0.0034, 8);
}

/// Flat webbing between its `left` and `right` edges.
fn webbing(mesh: &mut MeshBuilder, left: &[Vec3], right: &[Vec3]) {
    const HALF_THICKNESS_M: f32 = 0.0013;
    let edges: Vec<[Vec3; 2]> = fair_curve(left, 4)
        .into_iter()
        .zip(fair_curve(right, 4))
        .map(|(l, r)| [l, r])
        .collect();
    let mid = |i: usize| edges.get(i).map(|[l, r]| l.midpoint(*r));
    let rings: Vec<Vec<Vec3>> = edges
        .iter()
        .enumerate()
        .map(|(i, &[l, r])| {
            let here = l.midpoint(r);
            let before = i.checked_sub(1).and_then(mid).unwrap_or(here);
            let after = mid(i.wrapping_add(1)).unwrap_or(here);
            let face = (after - before).cross(r - l).normalize_or(Vec3::Y) * HALF_THICKNESS_M;
            // Doubled corners keep the edges crisp.
            [l - face, l + face, r + face, r - face]
                .into_iter()
                .flat_map(|corner| [corner; 2])
                .collect()
        })
        .collect();
    mesh.loft(&rings, true, Inside::Axis);
}

/// Folded canvas kit pouch hanging slightly askew, with its picture card and yellow tab.
fn hang_pouch(m: &mut Rear, seat: SeatFrame) {
    let (sin, cos) = (0.085 * (seat.srp.x * 5.0 + 0.7).sin()).sin_cos();
    let across = Vec3::X * cos + seat.up * sin;
    let up = seat.up * cos - Vec3::X * sin;
    let centre = seat.behind(0.0, 0.135, 0.100);
    let back = -seat.fwd;
    pad(
        &mut m.canvas,
        centre - across * 0.158,
        across * 0.316,
        up * 0.092,
        back * 0.032,
        0,
    );
    // The flap folds over the top and stands off a little.
    pad(
        &mut m.canvas,
        centre - across * 0.163 + up * 0.050 + back * 0.009,
        across * 0.326,
        up * 0.052,
        back * 0.031,
        0,
    );
    let card = centre - up * 0.036 + back * 0.0335;
    m.card
        .slab(card, across * 0.118, up * 0.0195, back * 0.0012);
    m.card.slab(
        centre - up * 0.074 + back * 0.0285,
        across * 0.055,
        up * 0.0075,
        back * 0.0012,
    );
    m.tab.slab(
        card - across * 0.130 - up * 0.002,
        across * 0.0125,
        up * 0.026,
        back * 0.0016,
    );
    // Three small pictures of how to open it, too small to make out from any seat.
    for picture in [-0.072_f32, 0.0, 0.072] {
        for (x, z, half) in [
            (-0.008_f32, 0.009_f32, 0.012_f32),
            (0.004, 0.002, 0.018),
            (-0.004, -0.005, 0.014),
            (0.002, -0.012, 0.020),
        ] {
            m.ink.slab(
                card + across * (picture + x) + up * z + back * 0.0014,
                across * half,
                up * 0.0011,
                back * 0.0002,
            );
        }
    }
}

/// Bare orange shell below the upholstery, held by a row of screws.
fn build_shell(m: &mut Rear, seat: SeatFrame) {
    m.shell.slab(
        seat.behind(0.0, -0.036, 0.0),
        Vec3::X * 0.200,
        seat.up * 0.042,
        seat.fwd * 0.044,
    );
    for i in 0..4_u32 {
        let x = -0.165 + 0.110 * i as f32;
        m.metal
            .screw(seat.behind(x, -0.050, 0.044), -seat.fwd, 0.0045, x * 31.0);
    }
}

/// Grey side frames and the riveted beam across the back, with the maker's plate.
fn build_carriage(m: &mut Rear, seat: SeatFrame, floor_z: f32) {
    let srp = seat.srp;
    let (foot, top) = (floor_z + 0.040, srp.z - 0.050);
    let mid = 0.5 * (foot + top);
    for side in [-1.0_f32, 1.0] {
        m.carriage.casting(
            Vec3::new(srp.x + side * 0.236, srp.y - 0.040, mid),
            Vec3::Y * 0.165,
            Vec3::Z * (0.5 * (top - foot)),
            Vec3::X * 0.009,
            0.030,
        );
    }
    let beam = Vec3::new(srp.x, srp.y - 0.222, floor_z + 0.092);
    m.carriage.casting(
        beam,
        Vec3::X * 0.244,
        Vec3::Z * 0.050,
        Vec3::Y * 0.012,
        0.004,
    );
    for side in [-1.0_f32, 1.0] {
        for z in [-0.034_f32, 0.0, 0.034] {
            let at = beam + Vec3::new(side * 0.229, -0.012, z);
            m.metal.screw(at, Vec3::NEG_Y, 0.0042, side + z * 40.0);
        }
    }
    let plate = beam + Vec3::new(0.025, -0.0128, 0.004);
    m.plate
        .slab(plate, Vec3::X * 0.050, Vec3::Z * 0.026, Vec3::Y * 0.0008);
    for i in 0..5_u32 {
        m.ink.slab(
            plate + Vec3::new(-0.004, -0.0010, 0.016 - 0.008 * i as f32),
            Vec3::X * (0.040 - 0.005 * (i % 3) as f32),
            Vec3::Z * 0.0010,
            Vec3::Y * 0.0002,
        );
    }
}
