//! Compose the cases declared on USD display surfaces. Identical compass
//! cards share one atlas cell even when different receivers turn them.

use glam::{DMat4, Vec2, Vec3};
use indicate_instrument_scene::{Cmd, PaintMode, Rgba8, SceneCmds};
use sim_indicate::analog::{Input, Plate, SIDE, Surface, profile};
use sim_indicate::{FaceTable, Shape};

use super::atlas::AtlasBuilder;
use super::card::{outline, plate_part};
use super::needle::Solid;
use crate::{MapAdapterError, PartRole, PartSurface, UsdMeshPart};

pub(in crate::usd_aircraft) struct Mount {
    pub(super) index: usize,
    input: Input,
    plates: &'static [Plate],
}

impl Mount {
    pub(in crate::usd_aircraft) fn radio_input(
        receiver: Option<&str>,
    ) -> Result<Input, MapAdapterError> {
        match receiver {
            Some("NAV1") => Ok(Input::Nav1),
            Some("NAV2") => Ok(Input::Nav2),
            _ => Err(MapAdapterError::OpenUsd {
                detail: format!("invalid NAV receiver {receiver:?}"),
            }),
        }
    }
    pub(in crate::usd_aircraft) fn new(
        index: usize,
        name: &str,
        receiver: Option<&str>,
    ) -> Result<Self, MapAdapterError> {
        let invalid = || MapAdapterError::OpenUsd {
            detail: format!("invalid instrument profile {name} with receiver {receiver:?}"),
        };
        let input = if receiver.is_some() {
            Self::radio_input(receiver)?
        } else {
            Input::None
        };
        let plates = profile(name, input).ok_or_else(invalid)?;
        Ok(Self {
            index,
            input,
            plates,
        })
    }
}

const _: () = assert!(SIDE == super::FACE_PX);
const WHITE: Rgba8 = Rgba8::rgb(255, 255, 255);
const SCALE: f32 = 2.0 / SIDE as f32;
const RELIEF_M: f32 = 0.00016;

#[derive(Default)]
pub(super) struct Artwork {
    prints: Vec<(&'static Plate, [f32; 4])>,
}

impl Artwork {
    pub(super) fn collect(mounts: &[Mount]) -> Self {
        let mut images = Self::default();
        for plate in mounts.iter().flat_map(|m| m.plates) {
            if plate.surface != Surface::Relief && images.surface(plate).is_none() {
                images.prints.push((plate, [0.; 4]));
            }
        }
        images
    }

    pub(super) fn count(&self) -> usize {
        self.prints.len()
    }

    fn surface(&self, plate: &Plate) -> Option<PartSurface> {
        let (_, rect) = self
            .prints
            .iter()
            .find(|(p, _)| p.scene() == plate.scene())?;
        Some(PartSurface::Display {
            uv_rect: *rect,
            glow_rgb: [0.39, 0.46, 0.31],
        })
    }

    pub(super) fn install(
        &mut self,
        parts: &mut Vec<UsdMeshPart>,
        mounts: &[Mount],
        lettering: &FaceTable<'_>,
        atlas: &mut AtlasBuilder,
        cells: impl Iterator<Item = u32>,
    ) -> Option<()> {
        for ((plate, rect), index) in self.prints.iter_mut().zip(cells) {
            let image = plate.bake(lettering).ok()?;
            *rect = atlas.place(index, [image.width, image.height], &image.rgba);
        }
        let mut moving = Vec::new();
        for mount in mounts {
            let face = parts.get_mut(mount.index)?;
            let (centre, radius) = super::face_geometry(face)?;
            for (i, plate) in mount.plates.iter().enumerate() {
                let lift = Vec3::NEG_Y * (plate.height_mm * 0.001);
                let rest =
                    face.rest_to_aircraft * DMat4::from_translation((centre + lift).as_dvec3());
                let name = format!("{}/Plate{i}", face.prim_path);
                let role = PartRole::InstrumentPlate(plate.bind(mount.input, radius));
                match plate.surface {
                    Surface::Face => face.surface = self.surface(plate)?,
                    Surface::Disc => {
                        let mut disc = printed_disc(name, role, rest, radius * plate.radius);
                        disc.surface = self.surface(plate)?;
                        moving.push(disc);
                    }
                    Surface::Relief => {
                        for (paint, (color, solid)) in
                            relief(plate.scene(), radius)?.into_iter().enumerate()
                        {
                            // The markings can overlap. Separate the paint layers
                            // slightly so a stripe stays on top of its shutter.
                            let offset = DMat4::from_translation(
                                glam::DVec3::NEG_Y * paint as f64 * 0.000025,
                            );
                            moving.push(plate_part(
                                format!("{name}/{paint}"),
                                role,
                                color,
                                solid,
                                rest * offset,
                            ));
                        }
                    }
                }
            }
        }
        parts.extend(moving);
        Some(())
    }
}

fn printed_disc(name: String, role: PartRole, rest: DMat4, radius: f32) -> UsdMeshPart {
    let mut disc = Solid::default();
    disc.cap(radius, 0.0002, 0.0, 96);
    for v in &mut disc.vertices {
        let [x, _, z] = v.position;
        v.uv = [0.5 + 0.5 * x / radius, 0.5 - 0.5 * z / radius];
    }
    plate_part(name, role, WHITE, disc, rest)
}

// Relief uses the subset of Indicate's scene vocabulary that can be cut
// directly from a sheet. Text and arcs stay on the baked scales.
fn relief(scene: &[u8], radius: f32) -> Option<Vec<(Rgba8, Solid)>> {
    let mut sheets: Vec<(Rgba8, Solid)> = Vec::new();
    let mut fill = WHITE;
    let mut pen = (WHITE, 1.0);
    let mut stack = Vec::new();
    for item in SceneCmds::new(scene).ok()? {
        let polygon;
        let (paint, shape) = match item.ok()? {
            Cmd::BeginLayer { .. } | Cmd::EndLayer { .. } => continue,
            Cmd::Save => {
                stack.push((fill, pen));
                continue;
            }
            Cmd::Restore => {
                (fill, pen) = stack.pop()?;
                continue;
            }
            Cmd::FillColor { color } => {
                fill = color;
                continue;
            }
            Cmd::Stroke { color, width } => {
                pen = (color, width);
                continue;
            }
            Cmd::Line { x1, y1, x2, y2 } => (
                pen.0,
                Shape::Line {
                    from: [x1, y1],
                    to: [x2, y2],
                    width: pen.1,
                },
            ),
            Cmd::Rect {
                mode: PaintMode::Fill,
                x,
                y,
                w,
                h,
            } => (fill, Shape::Rect([x, y, w, h])),
            Cmd::Circle {
                mode: PaintMode::Fill,
                cx,
                cy,
                r,
            } => (
                fill,
                Shape::Disc {
                    center: [cx, cy],
                    radius: r,
                },
            ),
            Cmd::Polygon {
                mode: PaintMode::Fill,
                points,
            } => {
                polygon = points.iter().collect::<Vec<_>>();
                (fill, Shape::Polygon(&polygon))
            }
            _ => return None,
        };
        let path: Vec<_> = outline(&shape)
            .into_iter()
            .map(|p| (p * SCALE - Vec2::new(1., -1.)) * radius)
            .collect();
        if sheets.last().is_none_or(|(color, _)| *color != paint) {
            sheets.push((paint, Solid::default()));
        }
        sheets.last_mut()?.1.prism(&path, 0., -RELIEF_M);
    }
    Some(sheets)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_relief_plate_has_physical_sheets() -> Result<(), String> {
        for (name, input) in [
            ("pictorial-attitude", Input::None),
            ("turn-coordinator", Input::None),
            ("slaved-hsi", Input::Nav1),
            ("vor-ils", Input::Nav1),
            ("vor-loc", Input::Nav2),
        ] {
            for p in profile(name, input).ok_or(name)? {
                if p.surface != Surface::Relief {
                    continue;
                }
                let sheets = relief(p.scene(), 0.034).ok_or_else(|| format!("{name} {p:?}"))?;
                assert!(!sheets.is_empty());
                assert!(sheets.iter().all(|(_, s)| !s.indices.is_empty()));
            }
        }
        Ok(())
    }
}
