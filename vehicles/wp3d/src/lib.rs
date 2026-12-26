//! Lockheed WP-3D Orion NOAA Hurricane Hunter vehicle crate (`vehicles/wp3d`).
//! Individual airframes (`N43RF` "Miss Piggy" primary, `N42RF` "Kermit" secondary) are
//! classic NOAA liveries in `Liveries/catalog.json` and [`Wp3dLivery`].
//!
//! Decoupled from rendering/map adapters (`sim-maplibre`):
//! - [`drawing`]: NASA `548-HDBK-0001` / Lockheed station callouts and exact `FS/BL/WL`
//!   (inches) to OpenUSD (`+X` right, `+Y` forward, `+Z` up, metres) datum transforms,
//! - [`stations`]: Parametric fuselage loft, `NACA 0014-1.10 -> 0012-1.10` wing, inverted
//!   `NACA 23011` horizontal tail, vertical fin + dorsal, four `T56-A-14` nacelle stations,
//!   asymmetric port/starboard cabin windows, and classic NOAA PBR material palette,
//! - [`cabin_contract`]: Reserved 3-crew flight deck and pressurized mission cabin station
//!   contract (eyepoints, panel frames, seat tracks, consoles, AVAPS dropsonde chutes),
//! - [`wp3d_usda`] / [`wp3d_package_source`]: Embedded `syspack.json` manifest and OpenUSD `.usda` stage export.

mod articulated;
pub mod cabin_contract;
mod calibration;
pub mod drawing;
mod faceplate;
mod flight_deck;
mod fuselage;
mod mesh;
mod mission_cabin;
mod package;
mod powerplant;
mod role;
mod skin;
pub mod stations;
#[cfg(test)]
mod tests;
mod upholstery;

pub use articulated::{FOWLER_TRAVEL_M, WP3D_BLADE_REST_DEG, Wp3dGearPose, lf_radome_offset_m};
pub use cabin_contract::{
    CabinWorkstationSpec, CrewStationSpec, PanelMountFrame, StationBulkheadSpec,
    Wp3dInteriorContract, wp3d_cockpit_contract,
};
pub use calibration::{Wp3dBlueprintCalibrationReport, verify_wp3d_three_view_and_stations};
pub use flight_deck::{Wp3dPlacard, wp3d_flood_lamp_m, wp3d_instrument_pack, wp3d_placards};
pub use fuselage::HF_WIRE_RADIUS_M;
pub use mesh::{Wp3dControlJoint, Wp3dMaterial, Wp3dMeshPrim, Wp3dMeshVertex, Wp3dPartRole};
pub use package::{
    Wp3dUsdError, wp3d_airframe_prims, wp3d_mesh_prims, wp3d_package_source, wp3d_usda,
};
pub use skin::{
    MarkingKind, MarkingSite, SkinPaint, SkinQuery, Wp3dLivery, Wp3dSkin, Wp3dSkinError,
};
pub use stations::{
    FUSELAGE_STATIONS, FuselageStation, NACELLE_SPECS, NacelleSpec, OVERALL_HEIGHT_M,
    OVERALL_LENGTH_M, OVERALL_SPAN_M, PORT_CABIN_WINDOWS, PROP_RADIUS_M, SEMI_SPAN_M,
    STARBOARD_CABIN_WINDOWS, WING_AREA_M2, WindowAperture, fuselage_point, htail_station,
    htail_surface_point, interpolate_fuselage, vtail_station, vtail_surface_point, wing_station,
    wing_surface_point,
};
