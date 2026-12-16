//! The lip joins two perforated plates at different rakes. The rear
//! shell sits inside their footprints so it cannot cut the visible
//! dial rims or the adjacent upright.

use glam::Quat;

use super::{
    BOX_BLACK, BoxParts, Face, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed, lower,
    meters, upper,
};
use crate::mesh::plate::punched_plate;

const LEFT: f32 = -0.1397;
const RIGHT: f32 = 0.3683;
const HALF: f32 = (RIGHT - LEFT) * 0.5;
const MID: f32 = (LEFT + RIGHT) * 0.5;
pub(super) const IGNITION: [f32; 2] = [-0.0806, 0.05715];
pub(super) const SWITCHES: [f32; 7] = [0.069, 0.089, 0.109, 0.129, 0.149, 0.169, 0.189];
pub(super) const ROW: f32 = 0.0795;
pub(super) const PAIR: [f32; 2] = [0.037, 0.0575];
pub(super) const FRONT: [f32; 7] = [0.0175, 0.0525, 0.0805, 0.1005, 0.1205, 0.1405, 0.1605];
pub(super) const AXIS: f32 = -0.0325;
pub(super) const RHEOSTATS: [f32; 2] = [0.262, 0.321];
pub(super) const DIMMER: f32 = -0.036;

pub(super) fn prims(p: &mut BoxParts) -> [P38MeshPrim; 2] {
    let mut holes = vec![(IGNITION, 0.03545)];
    for (x, r) in meters::METERS {
        holes.push(([x, meters::HEIGHT], r - 0.0042));
    }
    for x in SWITCHES {
        holes.push(([x, ROW], 0.0048));
    }
    let [h, k] = PAIR;
    for x in [h - 0.010, h + 0.010] {
        holes.push(([x, k], 0.0045));
    }
    let mut under = Vec::new();
    for x in FRONT {
        under.push(([x, AXIS], 0.00475));
    }
    for x in RHEOSTATS {
        under.push(([x, DIMMER], 0.009));
    }
    enclosure(p);
    [
        plate("Lid", &upper(), [0.0026, 0.127], &holes),
        plate("Apron", &lower(), [-0.070, -0.0026], &under),
    ]
}

fn plate(name: &str, face: &Face, [a, b]: [f32; 2], holes: &[([f32; 2], f32)]) -> P38MeshPrim {
    let rim = [[LEFT, a], [LEFT, b], [RIGHT, b], [RIGHT, a]];
    let rot = Quat::from_rotation_arc(Z, face.up);
    let sheet = punched_plate(&rim, 0.0011, holes).placed(super::FOLD - face.normal * 0.0011, rot);
    fixed(
        &format!("/P38g/CockpitInterior/SwitchBoxes/{name}"),
        P38PartRole::CabinInterior,
        BOX_BLACK,
        sheet,
    )
}

fn enclosure(p: &mut BoxParts) {
    let lid = upper();
    let front = lower();
    let arc = lid.up - front.up;
    // Rolled edge at the fold and a narrow return at the board.
    p.tin.tube(
        super::FOLD + X * LEFT + arc * 0.0019,
        super::FOLD + X * RIGHT + arc * 0.0019,
        0.00265,
        0.00265,
        28,
    );
    p.black.casting(
        lid.at(MID, 0.124) - lid.normal * 0.007,
        X * (HALF - 0.001),
        lid.up * 0.0029,
        lid.normal * 0.0048,
        0.001,
    );
    // The left and right cheek plates close the folded ends.
    for x in [LEFT + 0.0016, RIGHT - 0.0016] {
        cheek(&mut p.black, x, &lid, &front);
    }
    p.black.casting(
        Vec3::new(MID, 0.775, 0.105),
        X * (HALF - 0.003),
        Y * 0.037,
        Z * 0.034,
        0.003,
    );
    p.black.casting(
        Vec3::new(MID, 0.735, 0.072),
        X * (HALF - 0.003),
        Y * 0.0455,
        Z * 0.0032,
        0.002,
    );
    for (i, x) in [-0.131, -0.055, 0.049, 0.139, 0.243, 0.337]
        .into_iter()
        .enumerate()
    {
        for h in [0.008, 0.117] {
            p.tin
                .screw(lid.at(x, h), lid.normal, 0.00245, 0.32 + i as f32 * 0.71);
        }
        p.tin
            .screw(front.at(x, -0.062), front.normal, 0.0031, x * 73.);
    }
}

fn cheek(shell: &mut MeshBuilder, x: f32, lid: &Face, front: &Face) {
    let rows = [-0.001, 0.001].map(|d| {
        let x = x + d;
        vec![
            lid.at(x, 0.0026) - lid.normal * 0.0022,
            lid.at(x, 0.126) - lid.normal * 0.0022,
            Vec3::new(x, 0.822, 0.079),
            Vec3::new(x, 0.811, 0.069),
            front.at(x, -0.069) - front.normal * 0.0022,
            front.at(x, -0.0026) - front.normal * 0.0022,
        ]
    });
    shell.loft(&rows, true, crate::mesh::Inside::Axis);
}
