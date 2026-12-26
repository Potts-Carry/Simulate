//! Cream 19-inch instrument racks of the WP-3D cabin (`cabin_03`, `cabin_04`, `cabin_07`,
//! `cabin_08`): enamelled cabinets on coiled-wire shock mounts, their bays filled with grey and
//! black faceplates, keyboard drawers, and open wiring bays.

mod bays;
mod office;
mod sides;
mod units;

use std::f32::consts::TAU;

use glam::Vec3;

use crate::drawing::station_to_m;
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed, glowing};

use super::liner::floor_wl;
use super::materials::{
    BEZEL_CHARCOAL, CABINET_CREAM, FACEPLATE_GREY, JOINT_SHADOW, LED_GREEN_GLOW, OFFICE_GREY,
    PAPER_WHITE, SAFETY_YELLOW, STAINLESS_STEEL, TRACK_ALUMINUM, inches,
};

/// Width of the cabinet frame round each bay, inches.
const FRAME_IN: f32 = 1.1;
/// Height of the shock mounts, inches.
const MOUNT_IN: f32 = 4.6;

/// Finish of a rack faceplate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finish {
    /// Light grey anodised.
    Grey,
    /// Satin black.
    Black,
}

/// One item stacked in a rack bay.
#[derive(Clone, Copy, Debug)]
pub(super) enum Unit {
    /// Faceplate filled with controls.
    Panel(Finish, Bank),
    /// Plain painted closing plate.
    Blank,
    /// Row of four plug-in modules, each with a gauge, toggles, and knobs.
    Modules,
    /// Receiver with a loudspeaker grille and a few knobs.
    Receiver(Finish),
    /// Keyboard on a pulled-out drawer.
    Keyboard,
    /// Vented black chassis with handles.
    Chassis,
    /// Unlit tube or flat display.
    Screen,
    /// Oscilloscope with a green trace.
    Scope,
    /// Open bay with cable looms.
    Open,
    /// Patch panel with looped leads.
    Patch,
    /// Time displays over a row of knobs.
    Clocks,
    /// Light grey computer chassis with drive slots.
    Drives,
    /// Cream storage door.
    Door,
    /// Open shelf with a lashed instrument.
    Shelf,
    /// Space left for a display fitted by the workstation.
    Fitted,
}

/// A cabinet standing on the cabin deck with its front in the plane of `face`.
pub(super) struct Rack<'a> {
    /// Front face, its origin at the middle of the bottom edge of the cabinet.
    pub(super) face: Face,
    /// Overall `[width, height, depth]`, inches.
    pub(super) size: [f32; 3],
    /// Bays from the face's left to its right, each a stack of `(unit, height in inches)`, top first.
    pub(super) bays: &'a [&'a [(Unit, f32)]],
}

/// Face of a rack at `fs`, looking aft down the cabin, centred at `bl`.
pub(super) fn aft_face(fs: f32, bl: f32) -> Face {
    Face::new(
        station_to_m(fs, bl, floor_wl(fs) + MOUNT_IN),
        Vec3::X,
        Vec3::Z,
    )
}

/// Face of a rack at `fs`, looking forward up the cabin, centred at `bl`.
pub(super) fn fore_face(fs: f32, bl: f32) -> Face {
    Face::new(
        station_to_m(fs, bl, floor_wl(fs) + MOUNT_IN),
        Vec3::NEG_X,
        Vec3::Z,
    )
}

/// Meshes shared by all racks and workstations of one group.
#[derive(Default)]
pub(super) struct RackKit {
    pub(super) grey: PanelKit,
    pub(super) black: PanelKit,
    pub(super) cream: MeshBuilder,
    pub(super) shadow: MeshBuilder,
    pub(super) steel: MeshBuilder,
    pub(super) metal: MeshBuilder,
    pub(super) bezel: MeshBuilder,
    pub(super) office: MeshBuilder,
    pub(super) paper: MeshBuilder,
    /// Printed faces of the log sheets.
    pub(super) logs: MeshBuilder,
    pub(super) yellow: MeshBuilder,
    pub(super) green: MeshBuilder,
    screens: MeshBuilder,
}

const LAPTOP_SCREEN: crate::mesh::Wp3dMaterial = glowing([0.10, 0.15, 0.22], [0.10, 0.17, 0.28]);

/// Flat sheet `size` inches from the origin of `f`, in cells of about four inches.
pub(super) fn fine_sheet(mesh: &mut MeshBuilder, f: Face, out: Vec3, [w, h]: [f32; 2]) {
    let [nx, ny] = [w, h].map(|v| (v / 4.0).ceil().clamp(1.0, 64.0) as u32);
    let rows: Vec<Vec<u32>> = (0..=nx)
        .map(|i| {
            (0..=ny)
                .map(|j| {
                    let p = [w * i as f32 / nx as f32, h * j as f32 / ny as f32];
                    mesh.push_vertex(f.at(p), out, glam::Vec2::from(p) * 0.0254)
                })
                .collect()
        })
        .collect();
    for pair in rows.windows(2) {
        let [near, far] = pair else { continue };
        for (a, b) in near.windows(2).zip(far.windows(2)) {
            if let (&[a0, a1], &[b0, b1]) = (a, b) {
                let _ = mesh.push_oriented([a0, b0, b1], out);
                let _ = mesh.push_oriented([a0, b1, a1], out);
            }
        }
    }
}

impl RackKit {
    pub(super) fn new() -> Self {
        Self {
            grey: PanelKit::coarse(),
            black: PanelKit::coarse(),
            ..Self::default()
        }
    }

    /// Prims of the group under `prefix`.
    pub(super) fn into_prims(self, prefix: &str) -> Vec<Wp3dMeshPrim> {
        let mut prims = self
            .grey
            .into_prims(&format!("{prefix}/Grey"), FACEPLATE_GREY);
        prims.extend(
            self.black
                .into_prims(&format!("{prefix}/Black"), FACEPLATE_BLACK),
        );
        let own = [
            ("CreamCabinets", CABINET_CREAM, self.cream),
            ("BayShadow", JOINT_SHADOW, self.shadow),
            ("Handles", STAINLESS_STEEL, self.steel),
            ("Mounts", TRACK_ALUMINUM, self.metal),
            ("DarkBezels", BEZEL_CHARCOAL, self.bezel),
            ("OfficePlastic", OFFICE_GREY, self.office),
            ("Paper", PAPER_WHITE, self.paper),
            ("Bungees", SAFETY_YELLOW, self.yellow),
            ("GreenTraces", LED_GREEN_GLOW, self.green),
        ];
        prims.extend(own.into_iter().filter(|(_, _, m)| !m.is_empty()).map(
            |(name, material, mesh)| {
                fixed(
                    &format!("{prefix}/{name}"),
                    Wp3dPartRole::CabinInterior,
                    material,
                    mesh,
                )
            },
        ));
        let shown = [
            ("laptop_chart", LAPTOP_SCREEN, self.screens),
            ("flight_level_log", PAPER_WHITE, self.logs),
        ];
        prims.extend(shown.into_iter().filter(|(_, _, m)| !m.is_empty()).map(
            |(drawing, material, mesh)| {
                fixed(
                    &format!("{prefix}/{drawing}/print"),
                    Wp3dPartRole::DisplaySurface,
                    material,
                    mesh,
                )
            },
        ));
        prims
    }

    /// Solid block `size` inches centred at `[x, y]` on `f`, its front `proud` inches out.
    pub(super) fn block(
        mesh: &mut MeshBuilder,
        f: Face,
        xy: [f32; 2],
        [w, h, d]: [f32; 3],
        proud: f32,
        radius: f32,
    ) {
        mesh.casting(
            f.at(xy) + f.normal() * inches(proud - 0.5 * d),
            f.right_axis() * inches(0.5 * w),
            f.up_axis() * inches(0.5 * h),
            f.normal() * inches(0.5 * d),
            inches(radius),
        );
    }

    /// [`Self::block`] with its front meshed finely, for doors too broad to be lit from their
    /// corners alone.
    pub(super) fn leaf(
        mesh: &mut MeshBuilder,
        f: Face,
        [x, y]: [f32; 2],
        size: [f32; 3],
        proud: f32,
        radius: f32,
    ) {
        Self::block(mesh, f, [x, y], size, proud, radius);
        let [w, h, _] = size;
        let (w, h) = (w - 2.0 * radius, h - 2.0 * radius);
        let corner = f.at([x - 0.5 * w, y - 0.5 * h]) + f.normal() * inches(proud + 0.015);
        let sheet = Face::new(corner, f.right_axis(), f.up_axis());
        fine_sheet(mesh, sheet, f.normal(), [w, h]);
    }

    /// Flat mark of `[w, h]` inches at `[x, y]` on `f`, `proud` inches out: a slot, a gap, or a
    /// printed line.
    pub(super) fn mark(
        mesh: &mut MeshBuilder,
        f: Face,
        [x, y]: [f32; 2],
        [w, h]: [f32; 2],
        proud: f32,
    ) {
        let (hw, hh) = (0.5 * w, 0.5 * h);
        let corners = [
            [x - hw, y - hh],
            [x + hw, y - hh],
            [x + hw, y + hh],
            [x - hw, y + hh],
        ]
        .map(|p| f.at(p) + f.normal() * inches(proud));
        mesh.polygon(&corners, f.normal());
    }

    /// Builds `rack`, everything in its bays, and its louvred back.
    pub(super) fn rack(&mut self, rack: &Rack<'_>) {
        self.cabinet(rack);
        self.rear(rack.face, rack.size, rack.bays.len());
    }

    /// Builds `rack` with a plain back, for cabinets fitted out on both sides.
    pub(super) fn cabinet(&mut self, rack: &Rack<'_>) {
        let (f, [w, h, d]) = (rack.face, rack.size);
        // Carcass set back behind the frame, so the bays read as recesses.
        let middle = [0.0, 0.5 * h];
        Self::block(&mut self.cream, f, middle, [w, h, d - 1.6], -1.6, 0.35);
        self.front(f, [w, h], rack.bays);
        self.mounts(f, [w, d]);
        self.clad(f, [w, h, d]);
    }

    /// Frame, drilled rails, and filled bays of one side of a cabinet `[w, h]` inches.
    pub(super) fn front(&mut self, f: Face, [w, h]: [f32; 2], bays: &[&[(Unit, f32)]]) {
        let recess = [w - 2.0 * FRAME_IN, h - 2.0 * FRAME_IN, 0.4];
        Self::block(&mut self.shadow, f, [0.0, 0.5 * h], recess, -1.35, 0.05);
        let count = bays.len().max(1) as f32;
        let bay_w = (w - FRAME_IN) / count - FRAME_IN;
        for i in 0..=bays.len() {
            let x = -0.5 * w + 0.5 * FRAME_IN + i as f32 * (bay_w + FRAME_IN);
            let post = [FRAME_IN, h, 1.7];
            Self::block(&mut self.cream, f, [x, 0.5 * h], post, 0.0, 0.12);
        }
        for y in [0.5 * FRAME_IN, h - 0.5 * FRAME_IN] {
            Self::block(&mut self.cream, f, [0.0, y], [w, FRAME_IN, 1.7], 0.0, 0.12);
        }
        for (i, bay) in bays.iter().enumerate() {
            let x = -0.5 * w + FRAME_IN + 0.5 * bay_w + i as f32 * (bay_w + FRAME_IN);
            self.drilled_rails(f, x, bay_w, [FRAME_IN, h - FRAME_IN]);
            let mut top = h - FRAME_IN - 0.15;
            for &(unit, tall) in *bay {
                self.unit(f, [x, top - 0.5 * tall], [bay_w - 0.2, tall - 0.12], unit);
                top -= tall;
            }
        }
    }

    /// Screwed-on side and top sheets, meshed finely enough to carry contact shading.
    fn clad(&mut self, f: Face, [w, h, d]: [f32; 3]) {
        let (r, u, n) = (f.right_axis(), f.up_axis(), f.normal());
        let sheet = |out: Vec3, corner: Vec3, along: Vec3, up: Vec3, size: [f32; 2]| {
            (Face::new(corner + out * inches(0.06), along, up), out, size)
        };
        let back = -n * inches(d);
        let half = r * inches(0.5 * w);
        let foot = f.at([0.0, 0.0]);
        let deep = [d - 1.8, h];
        let set = -n * inches(1.8);
        let seed = (foot.y.abs() * 31.0) as u32;
        // Front edge of each side sheet; the top has none.
        let fronts = [Some(d - 1.8), Some(0.0), None];
        for ((face, out, [across, tall]), front) in [
            sheet(-r, foot - half + back, n, u, deep),
            sheet(r, foot + half + set, -n, u, deep),
            sheet(u, foot - half + u * inches(h) + set, r, -n, [w, d - 1.8]),
        ]
        .into_iter()
        .zip(fronts)
        {
            fine_sheet(&mut self.cream, face, out, [across, tall]);
            for i in 0..4_u32 {
                for y in [1.4, 0.5 * tall, tall - 1.4] {
                    let x = 1.2 + (across - 2.4) * i as f32 / 3.0;
                    self.metal.screw(face.at([x, y]), out, 0.0032, 0.0);
                }
            }
            if let Some(front) = front {
                let turn = u32::from(front < 1.0);
                self.dress_side(face, [across, tall], front, seed.wrapping_add(turn));
            }
        }
    }

    fn kit(&mut self, finish: Finish) -> &mut PanelKit {
        match finish {
            Finish::Grey => &mut self.grey,
            Finish::Black => &mut self.black,
        }
    }

    /// Base rails on coiled-wire isolators, bolted to the deck at the four corners.
    fn mounts(&mut self, f: Face, [w, d]: [f32; 2]) {
        let (r, u, n) = (f.right_axis(), f.up_axis(), f.normal());
        for sx in [-1.0_f32, 1.0] {
            for sd in [0.14_f32, 0.86] {
                let mid = f.at([sx * (0.5 * w - 4.5), 0.0]) - n * inches(sd * d);
                for (drop, half, thick) in [(0.25_f32, 4.0_f32, 0.25_f32), (4.35, 5.4, 0.25)] {
                    self.cream.slab(
                        mid - u * inches(drop),
                        r * inches(half),
                        n * inches(2.0),
                        u * inches(thick),
                    );
                }
                let coil: Vec<Vec3> = (0..=72_u32)
                    .map(|i| {
                        let t = i as f32 / 72.0;
                        let (s, c) = (t * 6.0 * TAU).sin_cos();
                        mid - u * inches(2.3)
                            + r * inches(7.0 * (t - 0.5))
                            + n * inches(1.55 * c)
                            + u * inches(1.75 * s)
                    })
                    .collect();
                self.metal.conduit(&coil, inches(0.15), 6);
            }
        }
    }
}
