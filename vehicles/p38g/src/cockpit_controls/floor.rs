//! Rudder pendulums. Z-4972 and the view across the port console
//! constrain the heel axes, the edges of both hangers and the first
//! two rows of holes. Z-4986 shows the left pedal farther aft.
//! T.O. 01-75FB-1 fig. 6 shows the outboard latch. Use the hanger
//! arrangement, 15° neutral and ±23½° of AN 01-75FF-2 fig. 75 as
//! proxies. The travel stops of the G are not established here.

mod deck;
pub(crate) mod fuel;
mod hangers;
mod liners;
pub(super) mod pedestal;
mod tread;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_WORN, WORN_STEEL, control, turn};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use glam::Vec3;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const CENTRE: f32 = 0.204;
const LEAN: f32 = 20_f32.to_radians();
const HALF_TRAVEL: f32 = 23.5_f32.to_radians();
const HALF_SPAN: f32 = 0.06985;
const HEEL_Z: f32 = -0.1954;

pub(super) const FOOTWAY_Z: f32 = deck::LEVEL;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = fuel::selectors();
    prims.extend(pedestal::prims());
    prims.extend(deck::prims());
    prims.extend(liners::prims());
    prims.push(hangers::centre());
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
        HEEL_Z + hangers::rise(),
    );
    let heel = mount - hangers::offset();
    let joint = [turn("yaw", mount, X, side * HALF_TRAVEL, 0.)];
    let mut frame = MeshBuilder::new();
    let mut pins = MeshBuilder::new();
    let mut bearings = MeshBuilder::new();
    let mut edge = MeshBuilder::new();
    let mut bead = MeshBuilder::new();
    let plate = tread::formed(heel, &mut edge, &mut bead);
    hangers::build(&mut frame, &mut pins, &mut bearings, heel, mount, side);
    let name = if side < 0. { "Left" } else { "Right" };
    let path = format!("/P38g/CockpitInterior/RudderPedal{name}");
    let plate_finish = mat([0.123, 0.123, 0.115], 0.72, 0.41);
    vec![
        control(&path, plate_finish, plate, &joint),
        control(&format!("{path}/Links"), ENAMEL_BLACK, frame, &joint),
        control(
            &format!("{path}/Outboard"),
            ENAMEL_BLACK,
            hangers::arm(heel, side, true),
            &joint,
        ),
        control(
            &format!("{path}/Inboard"),
            ENAMEL_BLACK,
            hangers::arm(heel, side, false),
            &joint,
        ),
        control(&format!("{path}/Bead"), WORN_STEEL, bead, &joint),
        control(&format!("{path}/Hinges"), WORN_STEEL, pins, &joint),
        control(
            &format!("{path}/Edges"),
            mat([0.081, 0.081, 0.077], 0.61, 0.38),
            edge,
            &joint,
        ),
        fixed(
            &format!("{path}/Bearings"),
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            bearings,
        ),
    ]
}
