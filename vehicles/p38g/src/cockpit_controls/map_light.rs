//! Port reading lamp. The wing pair gives the depth and both ends
//! of the tube. In Z-4986 it is the end with the cord that faces
//! inboard. Fig. 7 of T.O. 01-75FB-1 shows the bracket from behind.
//! The ball-joint path and the profile inside the reflector are estimates.
//! The sliding shoe and thumbscrew use an analogous early C-4A as
//! a detail reference: <https://aafradio.org/flightdeck/Peripherals-lights.html>.

mod cable;
mod fittings;

use super::{CADMIUM, GRIP_BLACK, control, turn};
use crate::mesh::{
    MeshBuilder, P38ControlJoint, P38Material, P38MeshPrim, P38PartRole, fixed, mat,
};
use glam::Vec3;

const PIVOT: Vec3 = Vec3::new(-0.3315, 0.3199, 0.52766);
const END: Vec3 = Vec3::new(-0.29834, 0.31635, 0.46965);
const MOUTH: Vec3 = Vec3::new(-0.28550, 0.30195, 0.56304);
const SWING: Vec3 = Vec3::new(-1.73462, -0.22206, 1.8445);
const PATH: &str = "/P38g/CockpitInterior/MapLight";

fn joint(pivot: Vec3, sense: f32) -> P38ControlJoint {
    turn(
        "map_light_aim",
        pivot,
        SWING.normalize(),
        SWING.length() * sense,
        0.,
    )
}

struct Lamp {
    axis: Vec3,
    face: Vec3,
    right: Vec3,
    tube: MeshBuilder,
    rim: MeshBuilder,
    joint: MeshBuilder,
    glass: MeshBuilder,
    bowl: MeshBuilder,
    seat: MeshBuilder,
}

impl Lamp {
    fn at(&self, along: f32, face: f32, right: f32) -> Vec3 {
        END + (self.axis * along + self.face * face + self.right * right) * 0.001
    }

    fn housing(&mut self) {
        let span = END.distance(MOUTH);
        self.tube.revolve(
            END,
            self.axis,
            &[
                [0., 0.],
                [0., 0.0126],
                [0.0009, 0.0153],
                [0.0025, 0.0168],
                [0.0042, 0.0179],
                [0.0063, 0.0186],
                [0.0071, 0.0186],
                [0.0074, 0.01835],
                [0.0086, 0.01835],
                [0.009, 0.01885],
                [0.011, 0.0191],
                [span - 0.0051, 0.0193],
                [span - 0.0048, 0.01905],
                [span - 0.0039, 0.01905],
                [span - 0.0035, 0.01975],
                [span - 0.0009, 0.01975],
                [span - 0.0005, 0.0184],
                [span - 0.0005, 0.016],
                [span - 0.005, 0.0158],
                [span - 0.005, 0.0171],
                [0.011, 0.0171],
                [0.006, 0.0165],
                [0.003, 0.013],
                [0.003, 0.],
            ],
            64,
        );
        self.rim.revolve(
            MOUTH,
            self.axis,
            &[
                [-0.0016, 0.0197],
                [-0.0007, 0.01985],
                [0., 0.0193],
                [0., 0.01675],
                [-0.001, 0.0162],
                [-0.0031, 0.0161],
                [-0.0032, 0.0155],
                [-0.005, 0.0153],
                [-0.005, 0.0165],
                [-0.0016, 0.0178],
                [-0.0016, 0.0197],
            ],
            64,
        );
        self.rim.revolve(
            END,
            self.axis,
            &[
                [-0.006, 0.0028],
                [-0.006, 0.0037],
                [-0.0044, 0.0048],
                [-0.0008, 0.0052],
                [0.0001, 0.006],
                [0.0001, 0.0028],
                [-0.006, 0.0028],
            ],
            28,
        );
    }

    fn optics(&mut self) {
        self.bowl.revolve(
            MOUTH,
            self.axis,
            &[
                [-0.0193, 0.],
                [-0.0193, 0.0053],
                [-0.0179, 0.0085],
                [-0.0156, 0.0117],
                [-0.012, 0.0142],
                [-0.008, 0.0163],
                [-0.0058, 0.0165],
                [-0.0047, 0.0155],
                [-0.0065, 0.0154],
                [-0.0071, 0.0158],
                [-0.008, 0.0152],
                [-0.009, 0.0148],
                [-0.011, 0.0137],
                [-0.013, 0.0123],
                [-0.015, 0.0106],
                [-0.017, 0.0082],
                [-0.0185, 0.0051],
                [-0.0185, 0.],
            ],
            56,
        );
        self.joint.revolve(
            MOUTH,
            self.axis,
            &[
                [-0.020, 0.],
                [-0.020, 0.0041],
                [-0.0174, 0.0044],
                [-0.016, 0.0039],
                [-0.0155, 0.0034],
                [-0.0155, 0.],
            ],
            28,
        );
        self.bowl.revolve(
            MOUTH,
            self.axis,
            &[
                [-0.016, 0.],
                [-0.016, 0.0028],
                [-0.0135, 0.0033],
                [-0.011, 0.003],
                [-0.010, 0.0019],
                [-0.0096, 0.],
            ],
            32,
        );
        self.glass.revolve(
            MOUTH,
            self.axis,
            &[
                [-0.0045, 0.],
                [-0.0045, 0.0154],
                [-0.0038, 0.0157],
                [-0.0027, 0.013],
                [-0.0019, 0.0104],
                [-0.0013, 0.007],
                [-0.001, 0.0037],
                [-0.00091, 0.],
            ],
            64,
        );
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let axis = (MOUTH - END).normalize();
    let face = Vec3::new(-0.49031, -0.869, -0.06654)
        .reject_from_normalized(axis)
        .normalize();
    let mut lamp = Lamp {
        axis,
        face,
        right: axis.cross(face),
        tube: MeshBuilder::new(),
        rim: MeshBuilder::new(),
        joint: MeshBuilder::new(),
        glass: MeshBuilder::new(),
        bowl: MeshBuilder::new(),
        seat: MeshBuilder::new(),
    };
    lamp.housing();
    lamp.optics();
    fittings::build(&mut lamp);
    let lead = cable::prims(&mut lamp);
    let turn = [joint(PIVOT, 1.)];
    let glass = P38Material {
        opacity: 0.19,
        ..mat([0.48, 0.55, 0.57], 0.13, 0.09)
    };
    let mut parts = vec![
        fixed(
            &format!("{PATH}/Clamp"),
            P38PartRole::CabinInterior,
            CADMIUM,
            lamp.seat,
        ),
        control(
            PATH,
            mat([0.013, 0.012, 0.011], 0.29, 0.173),
            lamp.tube,
            &turn,
        ),
        control(
            &format!("{PATH}/Rim"),
            mat([0.53, 0.52, 0.48], 0.85, 0.235),
            lamp.rim,
            &turn,
        ),
        control(
            &format!("{PATH}/Fittings"),
            mat([0.085, 0.076, 0.063], 0.67, 0.32),
            lamp.joint,
            &turn,
        ),
        control(
            &format!("{PATH}/Reflector"),
            mat([0.53, 0.51, 0.45], 0.88, 0.193),
            lamp.bowl,
            &turn,
        ),
        control(&format!("{PATH}/Lens"), glass, lamp.glass, &turn),
    ];
    parts.extend(lead);
    parts
}
