//! The P-38G's skin, asked point by point: the factory paint, bare-metal Alclad
//! finish, markings, panel seams, rivets and wear for each catalog livery as a
//! renderer's bake needs them. Everything is placed in drawing units (fuselage
//! station, waterline, buttock line in inches) or against features measured from
//! the airframe's own meshes, so a re-shaped airframe re-bakes in place.

mod anchors;
mod glyphs;
mod livery;
mod markings;
mod noise;
mod panel_lines;
mod panels;
mod scheme;
mod seams;
#[cfg(test)]
mod tests;
mod victories;
mod weathering;

use glam::Vec3;

use crate::mesh::P38MeshPrim;
use crate::stations::{BOOM_X, OLIVE_DRAB};
use anchors::{Anchors, M_PER_IN};
pub use markings::{MarkingKind, MarkingSite};
use seams::Seams;
use weathering::Exposure;

/// Catalog livery variants supported by [`P38Skin`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum P38Livery {
    /// P-38G-13-LO `"Miss Virginia"` (`s/n 43-2264`, White 147, 339th FS, Guadalcanal).
    #[default]
    MissVirginia,
    /// Natural Alclad 24S-T bare aluminum heritage delivery finish (`s/n 42-67060`, `23`).
    BareMetal,
    /// P-38F/G `"Glacier Girl"` (`s/n 41-7630`, 94th FS Operation Bolero, yellow `94`).
    GlacierGirl,
}

impl P38Livery {
    /// Resolves a catalog livery id (`"miss-virginia"`, `"bare-metal"`, `"glacier-girl"`).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "miss-virginia" => Some(Self::MissVirginia),
            "bare-metal" => Some(Self::BareMetal),
            "glacier-girl" => Some(Self::GlacierGirl),
            _ => None,
        }
    }

    fn markings(self) -> &'static [markings::Marking] {
        match self {
            Self::MissVirginia => livery::MARKINGS,
            Self::BareMetal => livery::BARE_METAL_MARKINGS,
            Self::GlacierGirl => livery::GLACIER_GIRL_MARKINGS,
        }
    }
}

/// One point of the skin a bake asks about, in the aircraft frame at rest
/// (`+X` right, `+Y` forward, `+Z` up, metres).
#[derive(Clone, Copy, Debug)]
pub struct SkinQuery<'a> {
    /// USD prim path of the part the point is on.
    pub part: &'a str,
    /// Where the point is.
    pub position: Vec3,
    /// Unit outward normal.
    pub normal: Vec3,
    /// Unit directions of increasing texture `u` and `v` in the surface.
    pub tangent: Vec3,
    /// See [`Self::tangent`].
    pub bitangent: Vec3,
    /// Vertex-baked share of open sky, `1` fully open.
    pub sky: f32,
    /// Width of skin the bake's texel covers, metres.
    pub footprint_m: f32,
}

/// The skin at a point.
#[derive(Clone, Copy, Debug)]
pub struct SkinPaint {
    /// Linear base colour.
    pub albedo: Vec3,
    /// Perceptual roughness.
    pub roughness: f32,
    /// Metallic factor (bare aluminium where paint is worn through).
    pub metallic: f32,
    /// Occlusion of seams and rivet edges, `1` open.
    pub occlusion: f32,
    /// Shading normal, aircraft frame.
    pub normal: Vec3,
}

/// Why a skin could not be measured against an airframe.
#[derive(Debug, thiserror::Error)]
pub enum P38SkinError {
    /// A prim the skin places its paint against is missing or empty.
    #[error("P-38G skin anchor prim {prim} is missing or has no vertices on the side it needs")]
    MissingAnchor {
        /// USD path of the prim.
        prim: &'static str,
    },
}

/// The P-38G's skin, measured against one build of its geometry.
#[derive(Clone, Debug)]
pub struct P38Skin {
    anchors: Anchors,
    seams: Seams,
    livery: P38Livery,
}

impl P38Skin {
    /// The default (`"Miss Virginia"`) skin of the airframe built as `prims`.
    ///
    /// # Errors
    /// [`P38SkinError::MissingAnchor`] when `prims` lacks a prim the skin
    /// is placed against.
    pub fn new(prims: &[P38MeshPrim]) -> Result<Self, P38SkinError> {
        Self::for_livery(prims, P38Livery::MissVirginia)
    }

    /// The skin of `livery` for the airframe built as `prims`.
    ///
    /// # Errors
    /// [`P38SkinError::MissingAnchor`] when `prims` lacks a prim the skin
    /// is placed against.
    pub fn for_livery(prims: &[P38MeshPrim], livery: P38Livery) -> Result<Self, P38SkinError> {
        let anchors = Anchors::measure(prims)?;
        Ok(Self {
            seams: Seams::new(&anchors),
            anchors,
            livery,
        })
    }

    /// Returns the livery baked by this skin.
    #[must_use]
    pub const fn livery(&self) -> P38Livery {
        self.livery
    }

    /// Whether the part at `path` is painted by the skin: the stressed skin
    /// of the gondola, booms, wing and tail, their moving surfaces, the
    /// radiator and oil-cooler housings faired into them, and the
    /// spinners (painted, not bare, on the 339th's G-13s: USMC
    /// 127-GR-8-72001).
    #[must_use]
    pub fn paints(path: &str) -> bool {
        let Some(path) = path.strip_prefix("/P38g/") else {
            return false;
        };
        if path.ends_with("/BayInterior")
            || path.ends_with("/BayStructure")
            || path.ends_with("/BayHardware")
            || path.ends_with("/BayHydraulicLines")
            || (path.contains("/GearDoor") && path.ends_with("Liner"))
            || path.starts_with("Wing/FowlerRail")
            || path.ends_with("Hardware")
            || matches!(
                path,
                "Wing/PitotMast"
                    | "Wing/PitotFlange"
                    | "Wing/InnerPylonShackles"
                    | "Wing/LandingLightWell"
                    | "Wing/LandingLightCavity"
                    | "Wing/AileronHinges"
                    | "Empennage/ControlHinges"
            )
        {
            return false;
        }
        matches!(
            path,
            "Gondola/UpperOlive" | "Gondola/LowerGray" | "Gondola/NoseUpperDeck"
        ) || path.starts_with("Gondola/NoseBay/GearDoor")
            || path.starts_with("Booms/")
            || path.starts_with("Powerplant/RadiatorScoops")
            || path.starts_with("Powerplant/ChinOilCooler")
            || path.starts_with("Wing/")
            || path.starts_with("Empennage/")
            || path.ends_with("/SpinnerBase")
            || path.ends_with("/SpinnerNose")
    }

    /// Where each of the skin's markings is painted, in painting order.
    #[must_use]
    pub fn marking_sites(&self) -> Vec<MarkingSite> {
        self.livery
            .markings()
            .iter()
            .filter_map(|marking| marking.site(&self.anchors))
            .collect()
    }

    /// The skin at `query`.
    #[must_use]
    pub fn sample(&self, query: &SkinQuery<'_>) -> SkinPaint {
        let n = query.normal;
        let footprint_in = query.footprint_m / M_PER_IN;
        let relief = self
            .seams
            .relief(&self.anchors, query.part, query.position, n, footprint_in);
        if self.livery == P38Livery::BareMetal {
            return self.sample_bare_metal(query, relief, footprint_in);
        }
        let coat = scheme::coat(query.part, n);
        let (mut albedo, roughness) = scheme::base(coat);
        for marking in self.livery.markings() {
            if let Some(paint) =
                marking.paint(&self.anchors, query.part, query.position, n, footprint_in)
            {
                albedo = albedo.lerp(paint.colour, paint.cover);
            }
        }
        let exposure = Exposure {
            position: query.position,
            normal: n,
            sky: query.sky,
            coat,
            touch_up: relief.touch_up,
            on_nacelle: query.part.starts_with("/P38g/Booms/")
                || query.part.contains("ChinOilCooler"),
            seam_in: relief.distance_in,
            on_wing: matches!(
                query.part,
                "/P38g/Wing/UpperOlive" | "/P38g/Wing/FuelBayPanels" | "/P38g/Wing/KarmanFillets"
            ),
        };
        let worn = weathering::wear(&self.anchors, &exposure, albedo, roughness);
        let dirt = 1.0 - 0.7 * relief.seam - 0.27 * relief.rivet;
        SkinPaint {
            albedo: (worn.albedo * dirt).clamp(Vec3::ZERO, Vec3::ONE),
            roughness: (worn.roughness + 0.15 * relief.seam - 0.09 * relief.rivet).min(1.0),
            metallic: worn.metallic * (1.0 - relief.seam),
            occlusion: 1.0 - 0.6 * relief.seam - 0.2 * relief.rivet,
            normal: (n - relief.gradient).normalize_or(n),
        }
    }

    fn sample_bare_metal(
        &self,
        query: &SkinQuery<'_>,
        relief: seams::Relief,
        footprint_in: f32,
    ) -> SkinPaint {
        let p = query.position;
        let n = query.normal;
        // Per-panel Alclad 24S-T clad aluminum tone & satin brushed grain variation.
        let grain = noise::fractal(p * Vec3::new(1.0, 2.5, 1.0), 18.0) - 0.5;
        let panel_shift = (relief.touch_up - 0.5) * 0.14;
        let mut albedo = Vec3::new(0.66, 0.68, 0.71) * (1.0 + panel_shift + 0.06 * grain);
        let mut roughness = (0.25 - 0.06 * relief.touch_up + 0.05 * grain).clamp(0.18, 0.42);
        let mut metallic = 0.88_f32;

        // Smooth anti-aliased Olive Drab anti-glare panel ahead of the windscreen and
        // on the inboard faces of the engine nacelles (identical mask on NoseUpperDeck
        // and UpperOlive so their shared overlap has zero colour boundary artifacts).
        let nose_glare = if matches!(
            query.part,
            "/P38g/Gondola/NoseUpperDeck" | "/P38g/Gondola/UpperOlive"
        ) {
            weathering::smooth(0.28, 0.23, p.x.abs())
                * weathering::smooth(0.72, 0.86, p.y)
                * weathering::smooth(0.46, 0.58, n.z)
        } else {
            0.0
        };
        let cowl_glare = if query.part == "/P38g/Booms/UpperOlive" {
            weathering::smooth(-0.22, -0.10, p.y)
                * weathering::smooth(1.70, 1.58, p.y)
                * weathering::smooth(BOOM_X + 0.08, BOOM_X - 0.04, p.x.abs())
                * weathering::smooth(-0.10, -0.26, p.x.signum() * n.x)
                * weathering::smooth(0.02, 0.14, n.z)
        } else {
            0.0
        };
        let glare = nose_glare.max(cowl_glare);
        if glare > 0.0 {
            let od = Vec3::from(OLIVE_DRAB.diffuse_rgb) * (0.94 + 0.10 * grain);
            albedo = albedo.lerp(od, glare);
            roughness += (0.72 - roughness) * glare;
            metallic *= 1.0 - glare;
        }

        for marking in self.livery.markings() {
            if let Some(paint) = marking.paint(&self.anchors, query.part, p, n, footprint_in) {
                albedo = albedo.lerp(paint.colour, paint.cover);
                roughness = roughness + (0.46 - roughness) * paint.cover;
                metallic *= 1.0 - paint.cover;
            }
        }
        let dirt = 1.0 - 0.65 * relief.seam - 0.22 * relief.rivet;
        SkinPaint {
            albedo: (albedo * dirt).clamp(Vec3::ZERO, Vec3::ONE),
            roughness: (roughness + 0.22 * relief.seam - 0.06 * relief.rivet).clamp(0.14, 1.0),
            metallic: metallic * (1.0 - relief.seam),
            occlusion: 1.0 - 0.6 * relief.seam - 0.2 * relief.rivet,
            normal: (n - relief.gradient).normalize_or(n),
        }
    }
}
