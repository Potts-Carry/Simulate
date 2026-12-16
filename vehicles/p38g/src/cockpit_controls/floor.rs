//! Rudder slides on the frame at FS 95. The heel pins and first two
//! rows of perforations register in the wing views and Z-4986. The
//! rounded crown and its pair of holes use restored aircraft as a proxy.
//! T.O. 01-75FB-1 fig. 6 shows the bright return and the outboard lock.

mod deck;
mod fuel;
mod liners;
pub(super) mod pedestal;
mod runners;
mod tread;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_WORN, WORN_STEEL, control};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder, P38ControlJoint, P38MeshPrim, P38PartRole, fixed, mat};
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const CENTRE: f32 = 0.2049;
const LEAN: f32 = 0.450;
const HALF_TRAVEL: f32 = 0.075;
const HALF_SPAN: f32 = 0.06985;
const HEEL: Vec3 = Vec3::new(0., 0.7684, -0.1927);

pub(super) const FOOTWAY_Z: f32 = deck::LEVEL;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = fuel::selectors();
    prims.extend(pedestal::prims());
    prims.extend(deck::prims());
    prims.extend(liners::prims());
    for side in [-1., 1.] {
        prims.extend(pedal(side));
    }
    prims
}

fn pedal(side: f32) -> Vec<P38MeshPrim> {
    let contract = p38g_cockpit_contract();
    let mount = Vec3::new(
        side * CENTRE,
        contract.rudder_pedal_pivot_y_m,
        deck::LEVEL + 0.0165,
    );
    let heel = HEEL.with_x(mount.x);
    let joint = [P38ControlJoint {
        channel: "yaw",
        origin_m: mount.to_array(),
        axis: Y.to_array(),
        per_unit: side * HALF_TRAVEL,
        rest: 0.,
        slides: true,
    }];
    let mut frame = MeshBuilder::new();
    let mut pins = MeshBuilder::new();
    let mut guides = MeshBuilder::new();
    let mut edge = MeshBuilder::new();
    let plate = tread::formed(heel, &mut edge, &mut pins);
    runners::carriage(&mut frame, &mut pins, &mut guides, heel, mount, side);
    let name = if side < 0. { "Left" } else { "Right" };
    let path = format!("/P38g/CockpitInterior/RudderPedal{name}");
    let plate_finish = mat([0.123, 0.123, 0.115], 0.72, 0.41);
    vec![
        control(&path, plate_finish, plate, &joint),
        control(&format!("{path}/Carriage"), ENAMEL_BLACK, frame, &joint),
        control(&format!("{path}/Hinges"), WORN_STEEL, pins, &joint),
        control(
            &format!("{path}/Edges"),
            mat([0.081, 0.081, 0.077], 0.61, 0.38),
            edge,
            &joint,
        ),
        fixed(
            &format!("{path}/Rails"),
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            guides,
        ),
    ]
}
