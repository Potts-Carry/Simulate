//! The P-38G's skin, asked point by point: the factory paint, bare-metal Alclad
//! finish, markings, panel seams, rivets and wear for each catalog livery as a
//! renderer's bake needs them. Everything is placed in drawing units (fuselage
//! station, waterline, buttock line in inches) or against features measured from
//! the airframe's own meshes, so a re-shaped airframe re-bakes in place.

mod anchors;
mod bare_metal;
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
use anchors::{Anchors, M_PER_IN};
pub use markings::{MarkingKind, MarkingSite};
use seams::Seams;
use weathering::{Exposure, WearProfile};

/// Catalog livery variants supported by [`P38Skin`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum P38Livery {
    /// P-38G-13-LO `"Miss Virginia"` (`s/n 43-2264`, White 147, 339th FS, Guadalcanal).
    #[default]
    MissVirginia,
    /// Natural Alclad 24S-T bare aluminum heritage delivery finish (`s/n 42-67060`, `23`).
    BareMetal,
    /// P-38F/G `"Glacier Girl"` (`s/n 41-7630` / `NX17630`, 94th FS restored livery).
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
    /// of the gondola, booms, wing and tail, their moving surfaces, exterior
    /// canopy frames, turbo shroud housings, radiator and oil-cooler housings,
    /// cooling flaps, and spinners.
    #[must_use]
    pub fn paints(path: &str) -> bool {
        let Some(path) = path.strip_prefix("/P38g/") else {
            return false;
        };
        if path.ends_with("/BayInterior")
            || path.ends_with("/BayStructure")
            || path.ends_with("/BayHardware")
            || path.ends_with("/BayHydraulicLines")
            || path.ends_with("Liner")
            || path.ends_with("Actuator")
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
                    | "Wing/FuelCapCollars"
                    | "Wing/FuelCapWells"
                    | "Wing/FuelCaps"
                    | "Wing/WalkwayStrips"
                    | "Wing/ServiceDrains"
                    | "Wing/ServiceDrainBores"
                    | "Wing/JackingPads"
                    | "Wing/TieDowns"
                    | "Booms/CoolantFillerCaps"
                    | "Booms/ServiceWells"
                    | "Booms/ServiceDrains"
                    | "Booms/ServiceDrainBores"
                    | "Empennage/ControlHinges"
            )
        {
            return false;
        }
        matches!(
            path,
            "Gondola/UpperOlive"
                | "Gondola/LowerGray"
                | "Gondola/NoseUpperDeck"
                | "Gondola/AerialMasts"
                | "Gondola/ShellChuteLips"
                | "Powerplant/TurboHousings"
                | "Powerplant/IntercoolerLouvers"
                | "Powerplant/IntercoolerVanes"
                | "Powerplant/IntercoolerExitFlaps"
                | "Canopy/Frames"
                | "Canopy/Retainers"
                | "Canopy/QuarterPosts"
                | "Canopy/HatchFrames/Retainer"
                | "Canopy/SashLeft/Cap"
                | "Canopy/SashRight/Cap"
                | "Canopy/SashLeft/CrossStraps"
                | "Canopy/SashRight/CrossStraps"
        ) || path.starts_with("Gondola/NoseBay/GearDoor")
            || path.starts_with("Booms/")
            || path.starts_with("Powerplant/RadiatorScoops")
            || path.starts_with("Powerplant/ChinOilCooler")
            || path.starts_with("Cooling/")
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
            return bare_metal::sample(
                &self.anchors,
                self.livery.markings(),
                query,
                relief,
                footprint_in,
            );
        }
        let gray_blend = scheme::gray_blend(&self.anchors, query.part, query.position, n);
        let (mut albedo, roughness) = scheme::base(self.livery, gray_blend);
        for marking in self.livery.markings() {
            if let Some(paint) =
                marking.paint(&self.anchors, query.part, query.position, n, footprint_in)
            {
                albedo = albedo.lerp(paint.colour, paint.cover);
            }
        }
        let profile = match self.livery {
            P38Livery::GlacierGirl => WearProfile::Restored,
            P38Livery::MissVirginia | P38Livery::BareMetal => WearProfile::Field,
        };
        let exposure = Exposure {
            position: query.position,
            normal: n,
            sky: query.sky,
            gray_blend,
            touch_up: relief.touch_up,
            sheet_tone: relief.sheet_tone,
            on_nacelle: query.part.starts_with("/P38g/Booms/")
                || query.part == "/P38g/Powerplant/TurboHousings"
                || query.part.contains("ChinOilCooler"),
            on_nose: matches!(
                query.part,
                "/P38g/Gondola/UpperOlive"
                    | "/P38g/Gondola/LowerGray"
                    | "/P38g/Gondola/NoseUpperDeck"
            ),
            seam_in: relief.distance_in,
            on_wing: matches!(
                query.part,
                "/P38g/Wing/UpperOlive" | "/P38g/Wing/FuelBayPanels" | "/P38g/Wing/KarmanFillets"
            ),
            profile,
        };
        let worn = weathering::wear(&self.anchors, &exposure, albedo, roughness);
        let (seam_dark, rivet_dark) = if profile == WearProfile::Restored {
            (0.50, 0.16)
        } else {
            (0.68, 0.25)
        };
        let dirt = 1.0 - seam_dark * relief.seam - rivet_dark * relief.rivet;
        SkinPaint {
            albedo: (worn.albedo * dirt).clamp(Vec3::ZERO, Vec3::ONE),
            roughness: (worn.roughness + 0.15 * relief.seam - 0.08 * relief.rivet).min(1.0),
            metallic: worn.metallic * (1.0 - relief.seam),
            occlusion: 1.0 - 0.58 * relief.seam - 0.18 * relief.rivet,
            normal: (n - relief.gradient).normalize_or(n),
        }
    }
}
