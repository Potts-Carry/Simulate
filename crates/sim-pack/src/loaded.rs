use std::ops::Deref;

#[cfg(feature = "jsbsim")]
use jsbsim::MemoryResolver;
use syspack::{InstrumentPackDocument, MountedDeviceSpec, PackageSource, VerifiedSyspack};

use crate::instruments::{pitot_static_device, resolve_pinned_pack};
#[cfg(feature = "jsbsim")]
use crate::parts::jsbsim_part_files;
use crate::parts::{BuiltinParts, InstalledPart, PartLibrary, resolve_parts};
use crate::{
    AIRSPEED_ENVELOPE_ASSET, AirspeedEnvelope, CALIBRATION_SUITE_ASSET, CAMERA_VIEWS_ASSET,
    CalibrationSuite, CameraViewSet, ExternalLiveryBundle, LIVERY_CATALOG_ASSET, LiveryCatalog,
    PITOT_STATIC_CALIBRATION_ASSET, PackError, PitotStaticCalibration, ResolvedAirspeedEnvelope,
    STRUCTURAL_LANDMARKS_ASSET, StructuralLandmarks, VehicleLivery, jsbsim_wingspan_m,
};

mod devices;
mod multibody;

pub use devices::{CotsDevice, MountedCotsDevice, PackageCamera};

#[cfg(test)]
#[cfg(feature = "jsbsim")]
mod tests;

/// A verified system package bound to this simulator: everything a
/// [`VerifiedSyspack`] holds, reached through `Deref`, plus the blocks built
/// from it. Holding one proves the devices, cameras, and any declared airspeed
/// envelope, pitot-static `PEC` table, or POH calibration suite are valid too.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedSyspack {
    verified: VerifiedSyspack,
    airspeed_envelope: Option<AirspeedEnvelope>,
    pitot_static_calibration: Option<PitotStaticCalibration>,
    calibration_suite: Option<CalibrationSuite>,
    livery_catalog: Option<LiveryCatalog>,
    structural_landmarks: Option<StructuralLandmarks>,
    camera_views: Option<CameraViewSet>,
    instrument_pack: Option<VerifiedSyspack>,
    parts: Vec<InstalledPart>,
}

impl Deref for LoadedSyspack {
    type Target = VerifiedSyspack;

    fn deref(&self) -> &VerifiedSyspack {
        &self.verified
    }
}

impl LoadedSyspack {
    /// Reads and verifies the package in `source`, then builds its devices and
    /// validates any declared airspeed, `PEC`, or POH calibration assets
    /// fail-closed. Pinned parts come from the parts shipped in the binary.
    pub fn load(source: &dyn PackageSource) -> Result<Self, PackError> {
        Self::load_with_parts(source, &BuiltinParts)
    }

    /// [`Self::load`], with pinned parts found in `library`.
    pub fn load_with_parts(
        source: &dyn PackageSource,
        library: &dyn PartLibrary,
    ) -> Result<Self, PackError> {
        let verified = VerifiedSyspack::load(source)?;
        let airspeed_envelope = match verified.asset(AIRSPEED_ENVELOPE_ASSET) {
            Some(bytes) => Some(AirspeedEnvelope::from_json_bytes(bytes)?),
            None => None,
        };
        let pitot_static_calibration = match verified.asset(PITOT_STATIC_CALIBRATION_ASSET) {
            Some(bytes) => Some(PitotStaticCalibration::from_json_bytes(bytes)?),
            None => None,
        };
        let calibration_suite = match calibration_suite_bytes(&verified)? {
            Some(bytes) => Some(CalibrationSuite::from_json_bytes(bytes)?),
            None => None,
        };
        let livery_catalog = match verified.asset(LIVERY_CATALOG_ASSET) {
            Some(bytes) => Some(LiveryCatalog::from_verified(&verified, bytes)?),
            None => None,
        };
        let camera_views = match verified.asset(CAMERA_VIEWS_ASSET) {
            Some(bytes) => Some(CameraViewSet::from_json_bytes(bytes)?),
            None => None,
        };
        let structural_landmarks = match verified.asset(STRUCTURAL_LANDMARKS_ASSET) {
            Some(bytes) => Some(StructuralLandmarks::from_json_bytes(bytes)?),
            None => None,
        };
        let instrument_pack = resolve_pinned_pack(&verified)?;
        let parts = resolve_parts(&verified, library)?;
        let package = Self {
            verified,
            airspeed_envelope,
            pitot_static_calibration,
            calibration_suite,
            livery_catalog,
            structural_landmarks,
            camera_views,
            instrument_pack,
            parts,
        };
        package.instantiate_cots_devices()?;
        package.camera_mounts()?;
        Ok(package)
    }

    /// Published airspeed limitations and V-speeds when this package declares
    /// [`AIRSPEED_ENVELOPE_ASSET`].
    #[must_use]
    pub const fn airspeed_envelope(&self) -> Option<&AirspeedEnvelope> {
        self.airspeed_envelope.as_ref()
    }

    /// Flap-indexed pitot-static position error (`KIAS` ↔ `KCAS`) curves when
    /// this package declares [`PITOT_STATIC_CALIBRATION_ASSET`].
    #[must_use]
    pub const fn pitot_static_calibration(&self) -> Option<&PitotStaticCalibration> {
        self.pitot_static_calibration.as_ref()
    }

    /// Declarative POH and empirical flight-test suite when this package declares
    /// [`CALIBRATION_SUITE_ASSET`], or the one `performance/<variant>/poh_benchmarks.json`
    /// a variant sharing its vehicle's directory declares.
    #[must_use]
    pub const fn calibration_suite(&self) -> Option<&CalibrationSuite> {
        self.calibration_suite.as_ref()
    }

    /// Multi-livery and FlightGear `<PropertyList>` catalog when this package declares
    /// [`LIVERY_CATALOG_ASSET`] or has had external liveries registered at runtime.
    #[must_use]
    pub const fn livery_catalog(&self) -> Option<&LiveryCatalog> {
        self.livery_catalog.as_ref()
    }

    /// Validates aircraft/family compatibility and registers `bundle` into this package's
    /// live [`LiveryCatalog`], synthesizing a catalog if the package did not ship one.
    pub fn register_external_livery(
        &mut self,
        bundle: &ExternalLiveryBundle,
    ) -> Result<VehicleLivery, PackError> {
        let id = self.manifest().id.clone();
        let catalog = self.livery_catalog.get_or_insert_with(|| LiveryCatalog {
            schema_version: 1,
            aircraft_id: id.clone(),
            family: None,
            family_name: None,
            flightgear_set_file: format!("{id}-set.xml"),
            default_livery: bundle.id.clone(),
            dlc_mount_point: "Liveries/DLC".to_owned(),
            liveries: Vec::new(),
        });
        catalog.register_external(bundle)
    }

    /// Sourced structural landmarks when this package declares
    /// [`STRUCTURAL_LANDMARKS_ASSET`].
    #[must_use]
    pub const fn structural_landmarks(&self) -> Option<&StructuralLandmarks> {
        self.structural_landmarks.as_ref()
    }

    /// The instruments of the pack this vehicle pins, verified against the pin.
    #[must_use]
    pub fn instrument_pack(&self) -> Option<&InstrumentPackDocument> {
        self.instrument_pack.as_ref()?.instrument_pack()
    }

    /// Optional artwork verified against the pinned instrument pack.
    #[must_use]
    pub fn instrument_artwork(&self) -> Option<&[u8]> {
        self.instrument_pack.as_ref()?.asset("artwork.json")
    }

    /// The vehicle's pitot-static device with `id`, which instruments bound to
    /// `pitot_static.<id>` read.
    #[must_use]
    pub fn pitot_static_device(&self, id: &str) -> Option<&MountedDeviceSpec> {
        pitot_static_device(&self.verified, id)
    }

    /// Resolves the package's [`AirspeedEnvelope`] at `mass_kg` (`kg`).
    #[must_use]
    pub fn airspeed_envelope_at_mass(&self, mass_kg: f64) -> Option<ResolvedAirspeedEnvelope> {
        self.airspeed_envelope
            .as_ref()
            .map(|env| env.resolve_at_mass(mass_kg))
    }

    /// Resolves the package's [`AirspeedEnvelope`] at the [`mbd_core::ComponentTree`]'s
    /// loaded gross mass.
    #[must_use]
    pub fn resolved_airspeed_envelope(&self) -> Option<ResolvedAirspeedEnvelope> {
        let env = self.airspeed_envelope.as_ref()?;
        let mass_kg = self
            .verified
            .tree()
            .mass_properties()
            .map_or(env.reference_mass_kg, |props| props.total_mass_kg);
        Some(env.resolve_at_mass(mass_kg))
    }

    /// The camera views this package declares in [`CAMERA_VIEWS_ASSET`], else
    /// [`CameraViewSet::derived`] from its JSBSim wingspan.
    #[must_use]
    pub fn camera_view_set(&self) -> CameraViewSet {
        self.camera_views
            .clone()
            .unwrap_or_else(|| CameraViewSet::derived(self.jsbsim_wingspan_m().unwrap_or(f64::NAN)))
    }

    /// The wingspan the package's JSBSim aircraft document declares, metres.
    #[must_use]
    pub fn jsbsim_wingspan_m(&self) -> Option<f64> {
        let syspack::DynamicsSpec::JsbsimXml { entry_asset, .. } = &self.manifest().dynamics else {
            return None;
        };
        let xml = std::str::from_utf8(self.verified.asset(entry_asset)?).ok()?;
        jsbsim_wingspan_m(xml)
    }

    /// Parked bogey ground clearance below CG in metres from JSBSim `<ground_reactions>`.
    #[must_use]
    pub fn jsbsim_parked_gear_height_m(&self) -> Option<f64> {
        let syspack::DynamicsSpec::JsbsimXml { entry_asset, .. } = &self.manifest().dynamics else {
            return None;
        };
        let xml = std::str::from_utf8(self.verified.asset(entry_asset)?).ok()?;
        crate::views::jsbsim_parked_gear_height_m(xml)
    }

    /// Pilot eyepoint in JSBSim structural inches `[x_aft, y_right, z_up]`.
    #[must_use]
    pub fn jsbsim_eyepoint_structural_in(&self) -> Option<[f64; 3]> {
        let syspack::DynamicsSpec::JsbsimXml { entry_asset, .. } = &self.manifest().dynamics else {
            return None;
        };
        let xml = std::str::from_utf8(self.verified.asset(entry_asset)?).ok()?;
        crate::views::jsbsim_eyepoint_structural_in(xml)
    }

    /// The aircraft directory and model name a `JsbsimFdmConfig`
    /// needs.
    pub fn jsbsim_model(&self) -> Result<(&str, &str), PackError> {
        Ok(self.verified.jsbsim_model()?)
    }

    /// The parts the vehicle pins, each verified against its pin.
    #[must_use]
    pub fn parts(&self) -> &[InstalledPart] {
        &self.parts
    }

    /// The part installed in `role`.
    #[must_use]
    pub fn part(&self, role: &str) -> Option<&VerifiedSyspack> {
        self.parts
            .iter()
            .find(|part| part.role == role)
            .map(|part| &part.package)
    }

    /// The verified aircraft files at their JSBSim virtual paths, with each
    /// installed part's documents where the aircraft's `file=` references find
    /// them, so a [`sim_core::JsbsimFdmBlock`] flies the package with no file
    /// system. A part may not shadow one of the aircraft's own files.
    #[cfg(feature = "jsbsim")]
    pub fn build_jsbsim_resolver(&self) -> Result<MemoryResolver, PackError> {
        let mut files = MemoryResolver::new();
        let own = self.jsbsim_files()?;
        for (path, bytes) in jsbsim_part_files(&self.parts)? {
            if own.iter().any(|(taken, _)| *taken == path) {
                return Err(PackError::Part {
                    role: path.clone(),
                    id: self.manifest().id.clone(),
                    detail: format!("{path} is already one of the aircraft's own files"),
                });
            }
            files.insert(path, bytes);
        }
        for (path, bytes) in own {
            files.insert(path, bytes);
        }
        Ok(files)
    }
}

/// The package's test card: [`CALIBRATION_SUITE_ASSET`], or, for one of several
/// variants sharing a vehicle directory, the one `performance/<variant>/poh_benchmarks.json`
/// its manifest declares. A manifest declaring more than one card is refused.
fn calibration_suite_bytes(verified: &VerifiedSyspack) -> Result<Option<&[u8]>, PackError> {
    let suffix = CALIBRATION_SUITE_ASSET
        .rsplit('/')
        .next()
        .unwrap_or(CALIBRATION_SUITE_ASSET);
    let cards: Vec<&String> = verified
        .manifest()
        .assets
        .keys()
        .filter(|path| {
            path.as_str() == CALIBRATION_SUITE_ASSET
                || (path.starts_with("performance/") && path.ends_with(&format!("/{suffix}")))
        })
        .collect();
    match cards.as_slice() {
        [] => Ok(None),
        [card] => Ok(verified.asset(card)),
        _ => Err(PackError::InvalidCalibration {
            path: CALIBRATION_SUITE_ASSET.to_owned(),
            detail: format!(
                "the manifest declares {} test cards: {cards:?}",
                cards.len()
            ),
        }),
    }
}
