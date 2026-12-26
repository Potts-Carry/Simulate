//! The simulator's side of system packages. A built-in vehicle and a
//! downloaded one are the same thing: a `syspack.json` manifest plus
//! SHA-256-verified asset files, verified by [`syspack`] and bound here by
//! [`LoadedSyspack`] to the blocks that fly them.
//!
//! Loading fails closed: anything [`syspack`] refuses, or a device that cannot
//! be built, is a typed [`PackError`], and nothing of the package is usable.

mod archive;
mod builtin;
#[cfg(feature = "jsbsim")]
pub mod calibration;
mod envelope;
mod error;
mod instruments;
mod landmarks;
mod livery;
mod loaded;
mod parts;
mod pec;
mod runtime_store;
mod test_card;
mod typefaces;
mod variants;
mod views;

pub use archive::{ArchivePackageSource, SimpackArchive, SimpackEntry, SimpackHeader};
pub use builtin::codec::inflate_zlib;
pub use builtin::usd_layers as builtin_usd_layers;
pub use builtin::{
    builtin_c172_package, builtin_c172_source, builtin_c172p_package, builtin_c172p_source,
    builtin_c172s_package, builtin_c172s_source, builtin_g4m1_kasei15_package,
    builtin_g4m1_kasei15_source, builtin_g4m1_package, builtin_g4m1_source,
    builtin_longitude_package, builtin_longitude_source, builtin_p38g_package, builtin_p38g_source,
    builtin_wp3d_package, builtin_wp3d_source, builtin_x500_package, builtin_x500_source,
};
#[cfg(feature = "jsbsim")]
pub use calibration::{
    AceBridgeError, AceFeedbackReport, AceFeedbackRow, AceVehicleInputs, CalibrationReport,
    ClimbTimeResult, DescentResult, DesignClimbPoint, DesignCruisePoint, DesignPerformanceReport,
    DesignTradeCandidateResult, DesignTradeSpec, DesignTradeStudyReport, GlideSample,
    LandingResult, MissionProfileResult, MissionSegmentResult, PayloadRangePoint,
    ReferenceGeometry, SensitivityReport, StaticThrustResult, TakeoffResult, apply_design_trade,
    build_ace_feedback_report, default_design_trades, default_manual_mission_profiles,
    estimate_design_performance, evaluate_mission_profile, evaluate_package,
    evaluate_package_against, identify_package_sensitivities, run_design_trade_study,
    write_design_performance_vtp, write_syspack_with_manual_assets,
};
pub use envelope::{AIRSPEED_ENVELOPE_ASSET, AirspeedEnvelope, ResolvedAirspeedEnvelope};
pub use error::PackError;
pub use instruments::{BUILTIN_INSTRUMENT_PACKS, builtin_instrument_pack_source};
pub use landmarks::{
    HeightReference, MeshFeature, STRUCTURAL_LANDMARKS_ASSET, StructuralLandmark,
    StructuralLandmarks,
};
pub use livery::{
    ExternalLiveryBundle, LIVERY_CATALOG_ASSET, LiveryCatalog, LiveryGlyphSpec, LiveryMaterialSpec,
    LiveryPhotoAnchor, LiveryPhotoSpec, LiveryRegistrationSpec, LiverySpec, LiveryStripeSpec,
    VehicleLivery,
};
pub use loaded::{CotsDevice, LoadedSyspack, MountedCotsDevice, PackageCamera};
pub use mbd_design::{DesignAuditReport, DesignFinding, FindingSeverity};
pub use mbd_provenance::{Basis, SourceTable, Sourced};
pub use parts::{BuiltinParts, InstalledPart, PartLibrary, builtin_part_ids, builtin_part_source};
pub use pec::{
    AirspeedCalibrationPoint, PITOT_STATIC_CALIBRATION_ASSET, PitotStaticCalibration,
    PitotStaticCurve,
};
pub use runtime_store::{
    install_runtime_pack, is_runtime_pack_installed, runtime_loaded_package, runtime_pack_entry,
    runtime_package_source,
};
#[cfg(not(target_arch = "wasm32"))]
pub use syspack::DirectoryPackageSource;
pub use syspack::{
    AssetDigest, ComponentRecord, ControlsSpec, DeviceKindSpec, DynamicsSpec,
    INITIAL_COMPONENT_TEMPERATURE_K, InstrumentPackDocument, MANIFEST_FILE, MemoryPackageSource,
    MountedDeviceSpec, PackageSource, PartRef, SCHEMA_VERSION, SyspackError, SyspackManifest,
    SystemKind, VerifiedSyspack,
};
pub use test_card::{
    BrakeReleaseStart, CALIBRATION_SUITE_ASSET, CalibrationSuite, CalibrationTolerances,
    ClimbBenchmark, ClimbTimeBenchmark, CruiseBenchmark, DescentBenchmark, EmpiricalFlightSegment,
    EmpiricalSegmentMode, HandbookProperty, LandingBenchmark, MissionProfileSpec,
    MissionSegmentKind, MissionSegmentSpec, StallBenchmark, StaticRunupBenchmark,
    StaticThrustBenchmark, TailProfile, TakeoffBenchmark,
};
pub use typefaces::{BUILTIN_TYPEFACES, builtin_typeface_source, resolve_typefaces};
pub use variants::{
    VariantDescriptor, VariantFamilySummary, VariantRegistry, resolve_variant_alias,
};
pub use views::{
    CAMERA_VIEWS_ASSET, CameraView, CameraViewSet, ViewAirframe, ViewPlacement,
    jsbsim_eyepoint_structural_in, jsbsim_parked_gear_height_m, jsbsim_wingspan_m,
};
