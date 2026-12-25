//! Classic NOAA WP-3D Orion procedural PBR skin (`N43RF` "Miss Piggy" primary,
//! `N42RF` "Kermit" secondary): gloss-white upper hull & fin, light gull-grey
//! belly/wings/H-tail/nacelles, 5-layer cerulean & navy cheatline, gloss-black
//! nose radome + matte anti-glare panel, two-tone LF belly radar radome,
//! barber-pole gust probes, `"UNITED STATES DEPT. OF COMMERCE"` titles,
//! union-forward US flags, circular NOAA meatball emblem, character door art,
//! aft port mission flags & hurricane tally, Lockheed panel seams, flush rivets,
//! nacelle Dzus fasteners, and 4x Allison `T56-A-14` overwing exhaust soot.

mod anchors;
mod emblems;
mod glyphs;
mod markings;
mod noise;
mod panel_lines;
mod panels;
mod scheme;
mod seams;
#[cfg(test)]
mod tests;
mod weathering;

use glam::Vec3;

use crate::mesh::Wp3dMeshPrim;
use anchors::{Anchors, M_PER_IN};
use markings::MarkingCatalog;
use seams::Seams;
use weathering::Exposure;

/// Catalog classic-era NOAA WP-3D liveries supported by [`Wp3dSkin`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wp3dLivery {
    /// NOAA 43 `N43RF` "Miss Piggy" — classic `"UNITED STATES DEPT. OF COMMERCE"` livery (primary).
    #[default]
    N43rf,
    /// NOAA 42 `N42RF` "Kermit" — classic `"UNITED STATES DEPT. OF COMMERCE"` livery (secondary).
    N42rf,
}

/// Path prefixes of the parts fitted to `N42RF` alone.
const N42RF_ONLY: [&str; 4] = [
    "/Wp3d/Probes/NoseGustProbeN42rf",
    "/Wp3d/MissionPods/PortCloudPhysics",
    "/Wp3d/MissionPods/PortPms",
    "/Wp3d/MissionPods/Sfmr",
];

/// Path prefixes of the parts fitted to `N43RF` alone.
const N43RF_ONLY: [&str; 3] = [
    "/Wp3d/Probes/NoseGustProbeN43rf",
    "/Wp3d/Probes/NoseGustProbeTip",
    "/Wp3d/MissionPods/PortRootPod",
];

impl Wp3dLivery {
    /// Whether this airframe carries the prim at `prim_path`. The two aircraft are fitted
    /// differently: `N42RF` has the shorter nose boom, the cloud-physics pylon and the starboard
    /// radiometer pod (`ext_02`, `ext_03`, `ext_06`); `N43RF` has the longer boom and the box pod
    /// under the port wing root, and clear wing where the other pod would hang (`ext_05`, NOAA
    /// 2019 take-off, `7943727`).
    #[must_use]
    pub fn carries(self, prim_path: &str) -> bool {
        let among = |own: &[&str]| own.iter().any(|start| prim_path.starts_with(start));
        match self {
            Self::N43rf => !among(&N42RF_ONLY),
            Self::N42rf => !among(&N43RF_ONLY),
        }
    }

    /// Resolves a catalog livery id (`"n43rf"`, `"n42rf"`).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "n43rf" => Some(Self::N43rf),
            "n42rf" => Some(Self::N42rf),
            _ => None,
        }
    }

    /// Returns the tail registration string for this livery.
    #[must_use]
    pub const fn registration(self) -> &'static str {
        match self {
            Self::N43rf => "N43RF",
            Self::N42rf => "N42RF",
        }
    }
}

/// Which exterior marking a [`MarkingSite`] identifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkingKind {
    /// Classic `"UNITED STATES DEPT. OF COMMERCE"` fuselage title.
    FuselageTitle,
    /// 50-star US flag (always union-forward on both port and starboard sides).
    NationalFlag,
    /// Circular NOAA meatball emblem on the vertical fin.
    NoaaEmblem,
    /// Tail registration (`N43RF` or `N42RF`) on the vertical fin.
    TailRegistration,
    /// Door/nose character emblem ("Miss Piggy" or "Kermit").
    CharacterArt,
    /// Visited-country flags and red hurricane penetration tally below port aft cheatline.
    MissionMarks,
}

/// Location of one exterior marking in aircraft metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkingSite {
    /// Marking category.
    pub kind: MarkingKind,
    /// Point on the marking's centreline, aircraft frame, metres.
    pub on_axis: Vec3,
    /// Outward surface normal the marking faces.
    pub facing: Vec3,
}

/// One surface point queried during CPU skin baking (`+X` right, `+Y` fwd, `+Z` up, metres).
#[derive(Clone, Copy, Debug)]
pub struct SkinQuery<'a> {
    /// USD prim path of the part being baked.
    pub part: &'a str,
    /// Point position in aircraft metres.
    pub position: Vec3,
    /// Unit outward surface normal.
    pub normal: Vec3,
    /// Unit tangent along increasing texture `u`.
    pub tangent: Vec3,
    /// Unit bitangent along increasing texture `v`.
    pub bitangent: Vec3,
    /// Vertex-baked sky visibility in `[0, 1]`.
    pub sky: f32,
    /// Texel footprint width on the skin, metres.
    pub footprint_m: f32,
}

/// Evaluated PBR skin sample at a queried surface point.
#[derive(Clone, Copy, Debug)]
pub struct SkinPaint {
    /// Linear base colour RGB.
    pub albedo: Vec3,
    /// Perceptual roughness in `[0, 1]`.
    pub roughness: f32,
    /// Metallic factor in `[0, 1]`.
    pub metallic: f32,
    /// Seam and rivet micro-occlusion in `[0, 1]`.
    pub occlusion: f32,
    /// Perturbed shading normal in aircraft frame.
    pub normal: Vec3,
}

/// Error returned when a skin anchor prim cannot be resolved on the airframe mesh.
#[derive(Debug, thiserror::Error)]
pub enum Wp3dSkinError {
    /// Required anchor prim is absent or empty.
    #[error("WP-3D skin anchor prim {prim} is missing or empty")]
    MissingAnchor {
        /// USD path of the missing prim.
        prim: &'static str,
    },
}

/// Procedural PBR skin evaluator for the NOAA WP-3D Orion.
#[derive(Clone, Debug)]
pub struct Wp3dSkin {
    anchors: Anchors,
    seams: Seams,
    markings: MarkingCatalog,
    livery: Wp3dLivery,
}

impl Wp3dSkin {
    /// Builds the default (`N43RF` "Miss Piggy") skin against `prims`.
    ///
    /// # Errors
    /// Returns [`Wp3dSkinError::MissingAnchor`] if `prims` is non-empty yet lacks
    /// recognizable exterior airframe anchor prims.
    pub fn new(prims: &[Wp3dMeshPrim]) -> Result<Self, Wp3dSkinError> {
        Self::for_livery(prims, Wp3dLivery::N43rf)
    }

    /// Builds the skin for `livery` against `prims`.
    ///
    /// # Errors
    /// Returns [`Wp3dSkinError::MissingAnchor`] if `prims` is non-empty yet lacks
    /// recognizable exterior airframe anchor prims.
    pub fn for_livery(prims: &[Wp3dMeshPrim], livery: Wp3dLivery) -> Result<Self, Wp3dSkinError> {
        let anchors = Anchors::measure(prims)?;
        let seams = Seams::new(&anchors);
        let markings = MarkingCatalog::new(livery);
        Ok(Self {
            anchors,
            seams,
            markings,
            livery,
        })
    }

    /// Returns the livery baked by this skin.
    #[must_use]
    pub const fn livery(&self) -> Wp3dLivery {
        self.livery
    }

    /// Returns whether the USD prim at `path` uses the baked PBR skin atlas.
    #[must_use]
    pub fn paints(path: &str) -> bool {
        let Some(rel) = path.strip_prefix("/Wp3d/") else {
            return false;
        };
        if is_excluded_prim(rel) {
            return false;
        }
        rel.starts_with("Fuselage/")
            || rel.starts_with("Wing/")
            || rel.starts_with("Empennage/")
            || rel.starts_with("Tail/")
            || rel.starts_with("Nacelles/")
            || rel.starts_with("Powerplant/Nacelle")
            || rel.starts_with("Radome/")
            || rel.starts_with("MissionPods/")
            || rel.starts_with("Probes/")
            || rel.starts_with("Gear/Doors/")
            || rel.starts_with("Articulated/")
            || rel.starts_with("ControlSurfaces/")
    }

    /// Returns all marking sites for this livery in painting order.
    #[must_use]
    pub fn marking_sites(&self) -> Vec<MarkingSite> {
        self.markings.sites(&self.anchors)
    }

    /// Evaluates the classic NOAA PBR skin at `query`.
    #[must_use]
    pub fn sample(&self, query: &SkinQuery<'_>) -> SkinPaint {
        let n = query.normal;
        let footprint_in = (query.footprint_m / M_PER_IN).max(0.01);
        let relief = self
            .seams
            .relief(&self.anchors, query.part, query.position, n, footprint_in);
        let mut base = scheme::evaluate(
            &self.anchors,
            self.livery,
            query.part,
            query.position,
            n,
            footprint_in,
        );
        self.markings.apply_all(
            &self.anchors,
            query.part,
            query.position,
            n,
            footprint_in,
            &mut base.albedo,
        );
        let exposure = Exposure {
            livery: self.livery,
            part: query.part,
            position: query.position,
            normal: n,
            sky: query.sky,
            seam_in: relief.distance_in,
            sheet_tone: relief.sheet_tone,
            is_special_zone: base.is_special_zone,
        };
        let worn = weathering::wear(
            &self.anchors,
            &exposure,
            base.albedo,
            base.roughness,
            base.metallic,
        );
        let (seam_dark, rivet_dark) = match self.livery {
            Wp3dLivery::N43rf => (0.24, 0.07),
            Wp3dLivery::N42rf => (0.30, 0.09),
        };
        // A door gap is a slot into shadow, so it stays dark whatever the paint.
        let slot = 1.0 - 0.78 * relief.gap;
        let dirt = (1.0 - seam_dark * relief.seam - rivet_dark * relief.rivet) * slot;
        SkinPaint {
            albedo: (worn.albedo * dirt).clamp(Vec3::ZERO, Vec3::ONE),
            roughness: (worn.roughness + 0.16 * relief.seam - 0.06 * relief.rivet).clamp(0.12, 1.0),
            metallic: worn.metallic * (1.0 - relief.seam),
            occlusion: (1.0 - 0.30 * relief.seam - 0.08 * relief.rivet).clamp(0.0, 1.0),
            normal: (n - relief.gradient).normalize_or(n),
        }
    }
}

fn is_excluded_prim(rel: &str) -> bool {
    rel.starts_with("FlightDeck/")
        || rel.starts_with("MissionCabin/")
        || rel.starts_with("Interior/")
        || rel.starts_with("Glass/")
        || rel.starts_with("Wipers/")
        || rel.starts_with("Wing/FowlerRail")
        || rel.contains("Glass")
        || rel.contains("Lens")
        || rel.contains("Beacon")
        || rel.contains("NavLight")
        || rel.contains("Strobe")
        || rel.contains("Prop")
        || rel.contains("Blade")
        || rel.contains("Spinner")
        || rel.contains("Exhaust")
        || rel.contains("RadiatorCore")
        || rel.contains("GuideVane")
        || rel.contains("Wire")
        || rel.contains("Wiper")
        || rel.contains("Strut")
        || rel.contains("Oleo")
        || rel.contains("Tyre")
        || rel.contains("Tire")
        || rel.contains("Wheel")
        || rel.contains("Brake")
        || rel.contains("Canister")
        || rel.ends_with("ProbeTip")
        || rel.ends_with("BayInterior")
        || rel.ends_with("BayStructure")
        || rel.ends_with("BayHardware")
        || rel.ends_with("Hardware")
        || rel.ends_with("Hinge")
        || rel.ends_with("Hinges")
        || rel.ends_with("Track")
        || rel.ends_with("Tracks")
        || rel.ends_with("Actuator")
        || rel.ends_with("SensorTip")
}
