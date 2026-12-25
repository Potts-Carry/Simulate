//! Headless UI ViewModels and deterministic reducers portable across SwiftUI, Kotlin, and WASM.

pub mod clearance_desk;
pub mod dc_frz;
pub mod pilot_editor;
pub mod plan_form;
pub mod plan_form_caps;
pub mod plan_list;
pub mod vehicle_editor;

pub use clearance_desk::{ClearanceDeskState, ClearanceRejection, VoiceAlternative};
pub use dc_frz::{
    DcFrzFilingView, DcFrzHeadline, DcFrzLink, DcFrzMail, DcFrzPhone, DcFrzStep, DcFrzUnitView,
};
pub use pilot_editor::{PilotProfileEditorAction, PilotProfileEditorState};
pub use plan_form::{ActionCapability, FlightPlanFormAction, FlightPlanFormState};
pub use plan_list::{FlightPlanListItemView, FlightPlanListView, PlanListStatusBadge};
pub use vehicle_editor::{VehicleEditorAction, VehicleEditorState, preview_vehicle_field18};
