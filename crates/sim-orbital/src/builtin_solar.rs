//! Embedded SHA-256-verified `2026-01-01 .. 2028-01-01 TDB` NAIF solar-system package.
//!
//! Combines unaltered Type-2 Chebyshev granules extracted from NASA NAIF `de440s.bsp`,
//! `mar099s.bsp` (`499 -> 4`), `moon_pa_de440_200625.bpc`, and `earth_1962_260806_2126_combined.bpc`
//! with `gm_de440.tpc`, `pck00011.tpc`, `moon_de440_250416.tf`, and `naif0012.tls`.

mod kernel_pack;

use std::{
    collections::BTreeMap,
    io::Read,
    sync::{Arc, OnceLock},
};

use flate2::read::ZlibDecoder;
use sim_bodies::{BodyCatalog, RotationSource};

pub use kernel_pack::{SolarSystemKernelPack, apollo_1969_spk_bytes};

use crate::{
    constants::{ConstantsError, GravityConstantsCatalog},
    daf::{BpcFile, DafError, SpkFile},
    ephemeris::{EphemerisError, MarsCenterApproximation, SpkEphemerisCatalog},
    hash::{ContentHash, HashParseError},
    ids::NaifId,
    orientation::{
        IauPckCatalog, LunarTargetFrame, OrientationError, OrientationPolicy,
        StackedOrientationCatalog,
    },
    time::{TdbEpoch, TimeError, TimeScaleCatalog},
};

fn inflate_kernel(cell: &'static OnceLock<Vec<u8>>, compressed: &[u8]) -> &'static [u8] {
    cell.get_or_init(|| {
        let mut decoder = ZlibDecoder::new(compressed);
        let mut out = Vec::with_capacity(compressed.len().saturating_mul(2));
        if decoder.read_to_end(&mut out).is_err() {
            out.clear();
        }
        out
    })
    .as_slice()
}

/// Embedded `de440s + mar099s` `2026..2028` binary SPK subset (`819,200 B`).
#[must_use]
pub fn solar_spk_2026_2028_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(
            env!("OUT_DIR"),
            "/solar_de440s_mar099s_2026_2028.bsp.zlib"
        )),
    )
}
/// Expected SHA-256 hex of [`solar_spk_2026_2028_bytes`].
pub const SOLAR_SPK_2026_2028_SHA256: &str =
    "d1757d81d79a9c037d73f3e77d328008004a348205b1ec010ba71c76cab71067";

/// Embedded `moon_pa_de440` `2026..2028` binary PCK subset (`27,648 B`).
#[must_use]
pub fn moon_pa_bpc_2026_2028_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(
            env!("OUT_DIR"),
            "/moon_pa_de440_2026_2028.bpc.zlib"
        )),
    )
}
/// Expected SHA-256 hex of [`moon_pa_bpc_2026_2028_bytes`].
pub const MOON_PA_BPC_2026_2028_SHA256: &str =
    "a18f1e17650555c45cce902bf72dd3a3c506c1dce5f0853dc0a4535d3a5baf30";

/// Embedded `earth_itrf93` `2026..2028` binary PCK subset (`384,000 B`).
#[must_use]
pub fn earth_itrf93_bpc_2026_2028_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(env!("OUT_DIR"), "/earth_itrf93_2026_2028.bpc.zlib")),
    )
}
/// Expected SHA-256 hex of [`earth_itrf93_bpc_2026_2028_bytes`].
pub const EARTH_ITRF93_BPC_2026_2028_SHA256: &str =
    "008083d9c977704dacf467c05b9ff54e5c57613678ba44215822f3386a44df20";

/// Embedded NASA NAIF `gm_de440.tpc` gravitational parameters (`12,406 B`).
#[must_use]
pub fn gm_de440_tpc_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(env!("OUT_DIR"), "/gm_de440.tpc.zlib")),
    )
}
/// Expected SHA-256 hex of [`gm_de440_tpc_bytes`].
pub const GM_DE440_TPC_SHA256: &str =
    "924ddf4fb9ead9fe8a1aa55780bcabde40b09d00065d58226e24b68d8092f140";

/// Embedded NASA NAIF `pck00011.tpc` IAU rotational & radii constants (`131,226 B`).
#[must_use]
pub fn pck00011_tpc_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(env!("OUT_DIR"), "/pck00011.tpc.zlib")),
    )
}
/// Expected SHA-256 hex of [`pck00011_tpc_bytes`].
pub const PCK00011_TPC_SHA256: &str =
    "3dff7b1dbeceaa01f25467767d3fa25816051c85d162d1edf04acb310ee28bb1";

/// Embedded NASA NAIF `moon_de440_250416.tf` lunar PA/ME frame kernel (`19,478 B`).
#[must_use]
pub fn moon_de440_fk_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    inflate_kernel(
        &BYTES,
        include_bytes!(concat!(env!("OUT_DIR"), "/moon_de440_250416.tf.zlib")),
    )
}
/// Expected SHA-256 hex of [`moon_de440_fk_bytes`].
pub const MOON_DE440_FK_SHA256: &str =
    "a47c71e9c9f33796bdafb2c9d69a7ee447b6016ecad80f71cd6f3e479f9cf768";

/// Embedded NASA NAIF `naif0012.tls` leap-second kernel (`5,257 B`), shared
/// with every flight through [`TimeScaleCatalog::builtin`].
pub const NAIF0012_TLS_BYTES: &[u8] = sim_spacetime::BUILTIN_LSK_BYTES;
/// Expected SHA-256 hex of [`NAIF0012_TLS_BYTES`].
pub const NAIF0012_TLS_SHA256: &str = sim_spacetime::BUILTIN_LSK_SHA256;

/// Why loading or verifying [`BuiltinSolarSystem2026_2028`] failed.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum BuiltinSolarError {
    /// Hex digest constant failed to parse.
    #[error("invalid expected SHA-256 constant: {0}")]
    InvalidHex(#[from] HashParseError),
    /// Embedded asset SHA-256 did not match its pinned constant.
    #[error("SHA-256 mismatch on `{asset}`: expected {expected}, got {actual}")]
    ChecksumMismatch {
        /// Asset label.
        asset: &'static str,
        /// Pinned SHA-256 digest.
        expected: ContentHash,
        /// Actual SHA-256 digest.
        actual: ContentHash,
    },
    /// DAF container failed to parse.
    #[error("DAF error: {0}")]
    Daf(#[from] DafError),
    /// Ephemeris catalog failed to initialize.
    #[error("ephemeris error: {0}")]
    Ephemeris(#[from] EphemerisError),
    /// Gravity constants failed to initialize.
    #[error("constants error: {0}")]
    Constants(#[from] ConstantsError),
    /// Orientation catalog failed to initialize.
    #[error("orientation error: {0}")]
    Orientation(#[from] OrientationError),
    /// Time-scale catalog failed to initialize.
    #[error("time-scale error: {0}")]
    Time(#[from] TimeError),
    /// A body's fields could not be built from their data.
    #[error("body catalog error")]
    Bodies(#[from] sim_bodies::FieldBuildError),
}

/// How each described body's orientation is found: `precision` for one that names a
/// precision kernel, the IAU model for the rest.
pub(crate) fn orientation_policies(
    bodies: &BodyCatalog,
    precision: OrientationPolicy,
) -> BTreeMap<NaifId, OrientationPolicy> {
    bodies
        .iter()
        .map(|body| {
            let policy = match body.rotation {
                RotationSource::PrecisionKernel => precision,
                RotationSource::IauModel => OrientationPolicy::AllowApproximateIau,
            };
            (body.naif, policy)
        })
        .collect()
}

/// Ready-to-use `2026-01-01 .. 2028-01-01 TDB` solar-system catalogs verified by SHA-256.
#[derive(Clone, Debug)]
pub struct BuiltinSolarSystem2026_2028 {
    /// SPK ephemeris catalog (`StrictRequire499`, covering Sun, Mercury, Venus, Earth, Moon, Mars `499`, Jupiter `5`, Saturn `6`).
    pub ephemeris: SpkEphemerisCatalog,
    /// DE440 gravitational constants + WGS84 / Moon / Mars $J_2$ harmonics.
    pub constants: GravityConstantsCatalog,
    /// Stacked precision orientation catalog (`ITRF93` for Earth, `MOON_ME` for Moon, `IAU_MARS` for Mars).
    pub orientation: StackedOrientationCatalog,
    /// Time-scale catalog (`naif0012.tls` with explicit `FreezeLastTaiOffset` through `2028`).
    pub time_scales: TimeScaleCatalog,
}

impl BuiltinSolarSystem2026_2028 {
    /// Inclusive lower coverage bound (`2026-01-01T00:00:00 TDB`).
    pub const START_TDB: TdbEpoch = TdbEpoch::JAN_1_2026_00Z_TDB;
    /// Inclusive upper coverage bound (`2028-01-01T00:00:00 TDB`).
    pub const END_TDB: TdbEpoch = TdbEpoch::JAN_1_2028_00Z_TDB;
    /// Inflated `de440s + mar099s` `2026..2028` binary SPK subset (`819,200 B`).
    #[must_use]
    pub fn solar_spk_bytes() -> &'static [u8] {
        solar_spk_2026_2028_bytes()
    }
    /// Inflated NASA NAIF `pck00011.tpc` IAU rotational & radii constants (`131,226 B`).
    #[must_use]
    pub fn pck00011_tpc_bytes() -> &'static [u8] {
        pck00011_tpc_bytes()
    }
    /// Inflated NASA NAIF `moon_de440_250416.tf` lunar PA/ME frame kernel (`19,478 B`).
    #[must_use]
    pub fn moon_de440_fk_bytes() -> &'static [u8] {
        moon_de440_fk_bytes()
    }
    /// Embedded NASA NAIF `naif0012.tls` leap-second kernel (`5,257 B`).
    pub const NAIF0012_TLS_BYTES: &'static [u8] = NAIF0012_TLS_BYTES;

    /// Total inflated binary + text kernel byte footprint (`1,399,215 B` = `1.33 MiB`).
    #[must_use]
    pub fn total_embedded_bytes() -> usize {
        solar_spk_2026_2028_bytes().len()
            + moon_pa_bpc_2026_2028_bytes().len()
            + earth_itrf93_bpc_2026_2028_bytes().len()
            + gm_de440_tpc_bytes().len()
            + pck00011_tpc_bytes().len()
            + moon_de440_fk_bytes().len()
            + NAIF0012_TLS_BYTES.len()
    }

    /// Verifies all 7 embedded SHA-256 digests and constructs the complete catalog bundle
    /// for the Earth, the Moon and Mars as [`BodyCatalog::standard_solar_system`]
    /// describes them.
    pub fn load_verified() -> Result<Self, BuiltinSolarError> {
        Self::load_verified_with_bodies(Arc::new(BodyCatalog::standard_solar_system()?))
    }

    /// As [`Self::load_verified`], for the bodies `bodies` describes: their gravity
    /// fields, where their orientation comes from, and everything else a tier reads of
    /// them.
    pub fn load_verified_with_bodies(bodies: Arc<BodyCatalog>) -> Result<Self, BuiltinSolarError> {
        let solar_spk = solar_spk_2026_2028_bytes();
        let moon_bpc_bytes = moon_pa_bpc_2026_2028_bytes();
        let earth_bpc_bytes = earth_itrf93_bpc_2026_2028_bytes();
        let gm_tpc = gm_de440_tpc_bytes();
        let pck_tpc = pck00011_tpc_bytes();
        let moon_fk = moon_de440_fk_bytes();
        verify_asset("solar_spk", solar_spk, SOLAR_SPK_2026_2028_SHA256)?;
        verify_asset("moon_bpc", moon_bpc_bytes, MOON_PA_BPC_2028_HEX_ALIAS)?;
        verify_asset(
            "earth_bpc",
            earth_bpc_bytes,
            EARTH_ITRF93_BPC_2026_2028_SHA256,
        )?;
        verify_asset("gm_de440", gm_tpc, GM_DE440_TPC_SHA256)?;
        verify_asset("pck00011", pck_tpc, PCK00011_TPC_SHA256)?;
        verify_asset("moon_fk", moon_fk, MOON_DE440_FK_SHA256)?;
        verify_asset("naif0012", NAIF0012_TLS_BYTES, NAIF0012_TLS_SHA256)?;

        let spk_file = SpkFile::from_bytes(solar_spk)?;
        let ephemeris = SpkEphemerisCatalog::from_files(
            vec![spk_file],
            MarsCenterApproximation::StrictRequire499,
        );
        let constants =
            GravityConstantsCatalog::from_naif_gm_and_pck_bytes(gm_tpc, pck_tpc, &bodies)?;

        let iau = IauPckCatalog::from_pck_bytes(pck_tpc)?;
        let earth_bpc = BpcFile::from_bytes(earth_bpc_bytes)?;
        let moon_bpc = BpcFile::from_bytes(moon_bpc_bytes)?;
        let policies = orientation_policies(&bodies, OrientationPolicy::RequirePrecision);
        let orientation = StackedOrientationCatalog::build(
            iau,
            vec![earth_bpc],
            vec![moon_bpc],
            Some(moon_fk),
            LunarTargetFrame::MeanEarth,
            policies,
            OrientationPolicy::AllowApproximateIau,
        )?;

        let time_scales = TimeScaleCatalog::builtin()?;

        Ok(Self {
            ephemeris,
            constants,
            orientation,
            time_scales,
        })
    }
}

const MOON_PA_BPC_2028_HEX_ALIAS: &str = MOON_PA_BPC_2026_2028_SHA256;

fn verify_asset(
    asset: &'static str,
    bytes: &[u8],
    expected_hex: &str,
) -> Result<(), BuiltinSolarError> {
    let expected = ContentHash::from_hex(expected_hex)?;
    let actual = ContentHash::of_bytes(bytes);
    if actual != expected {
        return Err(BuiltinSolarError::ChecksumMismatch {
            asset,
            expected,
            actual,
        });
    }
    Ok(())
}
