//! Zero-copy `FBCIFP01` (`cifp_procedures.bin`) binary parser, enroute airway expansion/GeoJSON,
//! terminal procedure assembly (`SID`/`STAR`/`IAP`), and flight-plan procedure splicing.

pub mod airways;
mod approach_name;
pub mod assemble;
pub mod models;
pub mod parser;
mod procedure_chart;
mod procedure_points;
pub mod procedures;
pub mod route_procedure;
pub mod splice;

pub use models::{
    AssembleProcedureRequest, CifpAirwaySummary, CifpAltitudeConstraint, CifpAssembledProcedure,
    CifpLegSummary, CifpMetadata, CifpProcedureSummary, CifpTransitionSummary,
    SpliceProcedureRequest, SpliceProcedureResult,
};
pub use parser::CifpDatabase;
pub use procedure_chart::{ChartListing, CodedProcedure, chart_of_procedure, procedure_of_chart};
pub use route_procedure::{RouteProcedure, RouteProcedureRequest};
pub use splice::{splice_procedure_waypoints, tokenize_route_tokens};
