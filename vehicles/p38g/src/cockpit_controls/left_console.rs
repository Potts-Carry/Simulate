//! Two independent sectors on the port wall. T.O. 01-75FB-1, fig. 6,
//! locates the governor pair beside the throttles, with separate mixture
//! and shutter slots forward of the automatic/manual selectors. The knob
//! centres come from the two wing views. Travel between the photographed
//! settings and the shape of the hidden mechanism are estimates.

mod adjust;
mod cheek;
mod gear;
pub(crate) mod legends;
mod oxygen;
mod plate;
mod sector;
mod stand;
mod tab;

use glam::Vec3;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, KNOB_IVORY, WORN_STEEL, control, turn};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::INSIGNIA_RED;

const AFT_R: f32 = 0.064;
const FORE_R: f32 = 0.057;
const AFT: Vec3 = Vec3::new(-0.309, 0.404, 0.178);
const FORE: Vec3 = Vec3::new(-0.309, 0.653, 0.166);
const TRIM: Vec3 = Vec3::new(-0.285, 0.533, 0.047);
const SELECTORS: Vec3 = Vec3::new(-0.347, 0.536, 0.192);
const TAB_PLATE: Vec3 = Vec3::new(-0.3051, 0.5343, 0.1482);
const ALONG: Vec3 = Vec3::new(0., 0.9972, -0.07479);
const VERTICAL: Vec3 = Vec3::new(0., 0.07479, 0.9972);
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

struct Housing {
    shell: MeshBuilder,
    enamel: MeshBuilder,
    plated: MeshBuilder,
    rubber: MeshBuilder,
    ivory: MeshBuilder,
    red: MeshBuilder,
}

impl Housing {
    fn new() -> Self {
        Self {
            shell: MeshBuilder::new(),
            enamel: MeshBuilder::new(),
            plated: MeshBuilder::new(),
            rubber: MeshBuilder::new(),
            ivory: MeshBuilder::new(),
            red: MeshBuilder::new(),
        }
    }

    fn prims(self) -> Vec<P38MeshPrim> {
        let cast = mat([0.097, 0.091, 0.077], 0.47, 0.39);
        [
            ("EngineQuadrant", cast, self.shell),
            ("EngineQuadrant/Guides", CADMIUM, self.plated),
            ("EngineQuadrant/Cladding", ENAMEL_BLACK, self.enamel),
            ("EngineQuadrant/Knobs", GRIP_BLACK, self.rubber),
            ("EngineQuadrant/Indicators", KNOB_IVORY, self.ivory),
            ("FeatherSwitches", INSIGNIA_RED, self.red),
        ]
        .into_iter()
        .map(|(name, material, mesh)| {
            fixed(
                &format!("/P38g/CockpitInterior/{name}"),
                P38PartRole::CabinInterior,
                material,
                mesh,
            )
        })
        .collect()
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut body = Housing::new();
    plate::console(&mut body);
    sector::sectors(&mut body);
    gear::bearings(&mut body);
    let mut prims = body.prims();
    prims.extend(oxygen::indicator());
    prims.extend(stand::prims());
    prims.extend(sector::levers());
    prims.extend(tab::wheel());
    prims.extend(gear::parts());
    prims
}
