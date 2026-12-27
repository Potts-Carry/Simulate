//! The built-in Cessna Citation Longitude (`vehicles/longitude`).

use crate::{LoadedSyspack, MemoryPackageSource, PackError};

/// The Citation Longitude's package files, embedded in the binary.
#[cfg(not(feature = "web-lazy-hangar"))]
#[must_use]
pub fn builtin_longitude_source() -> MemoryPackageSource {
    MemoryPackageSource::from_embedded(embedded::MANIFEST, embedded::assets())
}

/// The Citation Longitude's package files, which the runtime store holds once fetched.
#[cfg(feature = "web-lazy-hangar")]
#[must_use]
pub fn builtin_longitude_source() -> MemoryPackageSource {
    MemoryPackageSource::new(Vec::new(), std::collections::BTreeMap::new())
}

/// The built-in Cessna Citation Longitude, loaded and SHA-256-verified.
pub fn builtin_longitude_package() -> Result<LoadedSyspack, PackError> {
    #[cfg(not(feature = "web-lazy-hangar"))]
    {
        LoadedSyspack::load(&builtin_longitude_source())
    }
    #[cfg(feature = "web-lazy-hangar")]
    {
        crate::runtime_loaded_package("longitude")
    }
}

#[cfg(not(feature = "web-lazy-hangar"))]
mod embedded {
    use std::sync::OnceLock;

    use crate::builtin::codec::inflate_cached;
    use crate::{
        AIRSPEED_ENVELOPE_ASSET, CALIBRATION_SUITE_ASSET, CAMERA_VIEWS_ASSET, LIVERY_CATALOG_ASSET,
        PITOT_STATIC_CALIBRATION_ASSET, STRUCTURAL_LANDMARKS_ASSET,
    };

    pub(super) const MANIFEST: &[u8] =
        include_bytes!("../../../../vehicles/longitude/syspack.json");

    static FLIGHT_MODEL: OnceLock<Vec<u8>> = OnceLock::new();
    static AIRFRAME: OnceLock<Vec<u8>> = OnceLock::new();

    pub(super) fn assets() -> &'static [(&'static str, &'static [u8])] {
        static ASSETS: OnceLock<Vec<(&'static str, &'static [u8])>> = OnceLock::new();
        ASSETS.get_or_init(|| {
            vec![
                (
                    "fdm/longitude.xml",
                    inflate_cached(
                        &FLIGHT_MODEL,
                        include_bytes!(concat!(env!("OUT_DIR"), "/longitude.xml.zlib")),
                    ),
                ),
                (
                    "usd/longitude_airframe.usda",
                    inflate_cached(
                        &AIRFRAME,
                        include_bytes!(concat!(env!("OUT_DIR"), "/longitude_airframe.usda.zlib")),
                    ),
                ),
                (
                    "usd/longitude.usda",
                    include_bytes!("../../../../vehicles/longitude/usd/longitude.usda"),
                ),
                (
                    AIRSPEED_ENVELOPE_ASSET,
                    include_bytes!(
                        "../../../../vehicles/longitude/performance/airspeed_envelope.json"
                    ),
                ),
                (
                    CALIBRATION_SUITE_ASSET,
                    include_bytes!(
                        "../../../../vehicles/longitude/performance/poh_benchmarks.json"
                    ),
                ),
                (
                    PITOT_STATIC_CALIBRATION_ASSET,
                    include_bytes!(
                        "../../../../vehicles/longitude/performance/pitot_static_calibration.json"
                    ),
                ),
                (
                    STRUCTURAL_LANDMARKS_ASSET,
                    include_bytes!("../../../../vehicles/longitude/geometry/landmarks.json"),
                ),
                (
                    CAMERA_VIEWS_ASSET,
                    include_bytes!("../../../../vehicles/longitude/views/cameras.json"),
                ),
                (
                    "cockpit/controls.json",
                    include_bytes!("../../../../vehicles/longitude/cockpit/controls.json"),
                ),
                (
                    "longitude-set.xml",
                    include_bytes!("../../../../vehicles/longitude/longitude-set.xml"),
                ),
                (
                    LIVERY_CATALOG_ASSET,
                    include_bytes!("../../../../vehicles/longitude/Liveries/catalog.json"),
                ),
                (
                    "Models/Liveries/demonstrator.xml",
                    include_bytes!(
                        "../../../../vehicles/longitude/Models/Liveries/demonstrator.xml"
                    ),
                ),
            ]
        })
    }
}
