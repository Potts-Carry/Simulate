//! The built-in Mitsubishi G4M1 packages: one airframe, one manifest per engine.

use crate::{LoadedSyspack, MemoryPackageSource, PackError};

const G4M1_MANIFEST: &[u8] = include_bytes!("../../../../vehicles/g4m1/syspack.json");
const G4M1_KASEI15_MANIFEST: &[u8] =
    include_bytes!("../../../../vehicles/g4m1/variants/kasei15.json");
/// The assets every G4M1 variant shares; each variant manifest declares the
/// ones it uses, and the loader verifies only those.
const G4M1_ASSETS: &[(&str, &[u8])] = &[
    (
        "fdm/g4m1.xml",
        include_bytes!("../../../../vehicles/g4m1/fdm/g4m1.xml"),
    ),
    (
        "design/airframes.json",
        include_bytes!("../../../../vehicles/g4m1/design/airframes.json"),
    ),
    (
        "design/configuration/kasei11.json",
        include_bytes!("../../../../vehicles/g4m1/design/configuration/kasei11.json"),
    ),
    (
        "design/configuration/kasei15.json",
        include_bytes!("../../../../vehicles/g4m1/design/configuration/kasei15.json"),
    ),
    (
        "performance/kasei11/poh_benchmarks.json",
        include_bytes!("../../../../vehicles/g4m1/performance/kasei11/poh_benchmarks.json"),
    ),
    (
        "performance/kasei15/poh_benchmarks.json",
        include_bytes!("../../../../vehicles/g4m1/performance/kasei15/poh_benchmarks.json"),
    ),
    (
        "design/sources.json",
        include_bytes!("../../../../vehicles/g4m1/design/sources.json"),
    ),
    (
        "performance/kasei11/validation.json",
        include_bytes!("../../../../vehicles/g4m1/performance/kasei11/validation.json"),
    ),
    (
        "performance/kasei15/validation.json",
        include_bytes!("../../../../vehicles/g4m1/performance/kasei15/validation.json"),
    ),
    (
        "Liveries/catalog.json",
        include_bytes!("../../../../vehicles/g4m1/Liveries/catalog.json"),
    ),
    (
        "Models/Liveries/k-324.xml",
        include_bytes!("../../../../vehicles/g4m1/Models/Liveries/k-324.xml"),
    ),
    (
        "design/livery-k324.json",
        include_bytes!("../../../../vehicles/g4m1/design/livery-k324.json"),
    ),
    (
        "design/outline.json",
        include_bytes!("../../../../vehicles/g4m1/design/outline.json"),
    ),
    (
        "design/photo-match.json",
        include_bytes!("../../../../vehicles/g4m1/design/photo-match.json"),
    ),
    (
        "design/shape.json",
        include_bytes!("../../../../vehicles/g4m1/design/shape.json"),
    ),
    (
        "g4m1-set.xml",
        include_bytes!("../../../../vehicles/g4m1/g4m1-set.xml"),
    ),
    (
        "geometry/landmarks.json",
        include_bytes!("../../../../vehicles/g4m1/geometry/landmarks.json"),
    ),
    (
        "usd/g4m1_airframe.usda",
        include_bytes!("../../../../vehicles/g4m1/usd/g4m1_airframe.usda"),
    ),
    (
        "usd/g4m1_k324.usda",
        include_bytes!("../../../../vehicles/g4m1/usd/g4m1_k324.usda"),
    ),
    (
        "views/cameras.json",
        include_bytes!("../../../../vehicles/g4m1/views/cameras.json"),
    ),
];

/// The Mitsubishi G4M1 Model 11 with Kasei 11 engines (the calibrated reference
/// variant), as package files: its manifest and the airframe's shared assets.
#[must_use]
pub fn builtin_g4m1_source() -> MemoryPackageSource {
    MemoryPackageSource::from_embedded(G4M1_MANIFEST, G4M1_ASSETS)
}

/// The built-in G4M1 Model 11 with Kasei 11 engines, graded against the Navy
/// test of aircraft No. 1.
pub fn builtin_g4m1_package() -> Result<LoadedSyspack, PackError> {
    LoadedSyspack::load(&builtin_g4m1_source())
}

/// The G4M1 Model 11 with Kasei 15 engines: the same airframe pinning the
/// Kasei 15 engine part, as package files.
#[must_use]
pub fn builtin_g4m1_kasei15_source() -> MemoryPackageSource {
    MemoryPackageSource::from_embedded(G4M1_KASEI15_MANIFEST, G4M1_ASSETS)
}

/// The built-in G4M1 Model 11 with Kasei 15 engines. Its performance is the
/// Kasei 11 airframe's model flown with the other engine, checked against the
/// Navy test of Kasei 15 aircraft No. 241, to which nothing was fitted.
pub fn builtin_g4m1_kasei15_package() -> Result<LoadedSyspack, PackError> {
    LoadedSyspack::load(&builtin_g4m1_kasei15_source())
}
