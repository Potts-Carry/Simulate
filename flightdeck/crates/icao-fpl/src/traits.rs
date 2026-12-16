//! Reusable traits for open-source EFBs integrating user-bound aircraft, persistence, and filing.

use core::future::Future;

use crate::alerts::FlightPlanAlert;
use crate::error::{FplError, RemoveError};
use crate::icao::{CruisingLevel, CruisingSpeed, DurationHm, FlightRules, RouteField};
use crate::identity::{PilotProfile, UserId};
use crate::lifecycle::FiledPlanMeta;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan, PlanId};
use crate::vehicle::{
    AircraftTypeDesignator, ComNavEquipment, Field18Defaults, SurveillanceEquipment,
    SurvivalAndAppearance, UserVehicle, VehicleId, VehicleIdentity, WakeTurbulenceCategory,
};

/// Adapter trait allowing any EFB aircraft profile (or simulation model) to populate flight plans & briefings.
pub trait FlightPlanAircraft {
    /// Stable vehicle identifier.
    fn vehicle_id(&self) -> &VehicleId;
    /// Complete airframe identity block.
    fn vehicle_identity(&self) -> &VehicleIdentity;
    /// Aircraft registration / tail number.
    fn registration(&self) -> &str {
        &self.vehicle_identity().registration
    }
    /// Optional operational callsign.
    fn default_callsign(&self) -> Option<&str> {
        self.vehicle_identity().default_callsign.as_deref()
    }
    /// ICAO aircraft type or `ZZZZ` descriptor.
    fn aircraft_type(&self) -> &AircraftTypeDesignator {
        &self.vehicle_identity().aircraft_type
    }
    /// Wake turbulence category (`L`, `M`, `H`).
    fn wake_turbulence(&self) -> WakeTurbulenceCategory {
        self.vehicle_identity().wake_turbulence
    }
    /// Optional vehicle-specific home base overriding pilot contact home base.
    fn vehicle_home_base(&self) -> Option<&str> {
        self.vehicle_identity().home_base.as_deref()
    }
    /// Serviceable Field 10a Com/Nav equipment (with inoperative units omitted).
    fn equipment_10a(&self) -> ComNavEquipment;
    /// Serviceable Field 10b surveillance equipment (with inoperative units omitted).
    fn surveillance_10b(&self) -> SurveillanceEquipment;
    /// Default Field 18 aircraft attributes (`PBN/`, `NAV/`, `CODE/`, etc.).
    fn field18_defaults(&self) -> &Field18Defaults;
    /// Exterior color scheme and Item 19 SAR equipment.
    fn appearance_and_sar(&self) -> &SurvivalAndAppearance;
    /// Default cruising speed, cruising level, and flight rules.
    fn default_cruise(&self) -> (CruisingSpeed, CruisingLevel, FlightRules);
    /// Estimated usable fuel endurance (`HHMM`) for Item 19.
    fn estimated_endurance(&self, fuel_on_board_l: Option<f64>) -> Option<DurationHm>;
}

impl FlightPlanAircraft for UserVehicle {
    fn vehicle_id(&self) -> &VehicleId {
        &self.id
    }

    fn vehicle_identity(&self) -> &VehicleIdentity {
        &self.identity
    }

    fn equipment_10a(&self) -> ComNavEquipment {
        self.avionics.com_nav.clone()
    }

    fn surveillance_10b(&self) -> SurveillanceEquipment {
        self.avionics.surveillance.clone()
    }

    fn field18_defaults(&self) -> &Field18Defaults {
        &self.field18_defaults
    }

    fn appearance_and_sar(&self) -> &SurvivalAndAppearance {
        &self.sar
    }

    fn default_cruise(&self) -> (CruisingSpeed, CruisingLevel, FlightRules) {
        (
            self.performance.cruise_speed,
            self.performance.default_level,
            self.performance.default_flight_rules,
        )
    }

    fn estimated_endurance(&self, fuel_on_board_l: Option<f64>) -> Option<DurationHm> {
        self.performance.estimated_endurance(fuel_on_board_l)
    }
}

/// Persistent storage contract for user-bound pilot contact profiles (decoupled from auth sessions).
pub trait PilotProfileStore {
    /// Storage backend error type.
    type Error;
    /// Loads the [`PilotProfile`] belonging to `user_id`, or `None` if not yet created.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn load_pilot_profile(&self, user_id: &UserId) -> Result<Option<PilotProfile>, Self::Error>;
    /// Persists `profile` under `profile.user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn save_pilot_profile(&self, profile: &PilotProfile) -> Result<(), Self::Error>;
}

/// Persistent storage contract for user-owned aircraft profiles.
pub trait AircraftStore {
    /// Storage backend error type.
    type Error;
    /// Lists all aircraft profiles belonging to `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn list_vehicles(&self, user_id: &UserId) -> Result<Vec<UserVehicle>, Self::Error>;
    /// Inserts or updates an aircraft profile (maintaining the single-default-per-user invariant).
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn upsert_vehicle(&self, vehicle: UserVehicle) -> Result<Vec<UserVehicle>, Self::Error>;
    /// Marks `vehicle_id` as the default aircraft for `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn set_default_vehicle(
        &self,
        user_id: &UserId,
        vehicle_id: &VehicleId,
    ) -> Result<Vec<UserVehicle>, Self::Error>;
    /// Deletes an aircraft profile belonging to `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn delete_vehicle(
        &self,
        user_id: &UserId,
        vehicle_id: &VehicleId,
    ) -> Result<Vec<UserVehicle>, Self::Error>;
}

/// Persistent storage contract for user-owned flight plans with enforced F-03 / F-04 removal guard.
pub trait FlightPlanStore {
    /// Storage backend error type.
    type Error;
    /// Lists all flight plans belonging to `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn list_plans(&self, user_id: &UserId) -> Result<Vec<FlightPlanRecord>, Self::Error>;
    /// Retrieves one flight plan by `plan_id` for `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn get_plan(
        &self,
        user_id: &UserId,
        plan_id: &PlanId,
    ) -> Result<Option<FlightPlanRecord>, Self::Error>;
    /// Persists a flight plan record under `record.owner_user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn upsert_plan(&self, record: FlightPlanRecord) -> Result<(), Self::Error>;
    /// Low-level deletion primitive implemented by backends (prefer [`Self::remove_plan_guarded`]).
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn delete_plan_raw(&self, user_id: &UserId, plan_id: &PlanId) -> Result<bool, Self::Error>;

    /// Removes a plan from the list ONLY if its status is `Draft`, `CLOSED`, or `CANCELLED` (F-03, F-04).
    ///
    /// # Errors
    ///
    /// Returns [`RemoveError::ProtectedStatus`] if the plan is `PROPOSED`, `ACTIVE`, or `OVERDUE`.
    fn remove_plan_guarded(
        &self,
        user_id: &UserId,
        plan_id: &PlanId,
    ) -> Result<bool, RemoveError<Self::Error>> {
        if let Some(existing) = self.get_plan(user_id, plan_id)?
            && !existing.can_remove_from_list()
        {
            return Err(RemoveError::ProtectedStatus);
        }
        self.delete_plan_raw(user_id, plan_id)
            .map_err(RemoveError::Storage)
    }
}

/// Async transport contract implemented by native/Web relay clients and [`crate::mock::MockFilingService`].
///
/// Leaves `Send` bounds off the returned futures so single-threaded WASM `fetch` adapters
/// and native runtimes share one contract.
pub trait FilingProvider {
    /// Files a new flight plan and returns the assigned remote metadata.
    fn file_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        plan: &'a IcaoFlightPlan,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a;

    /// Amends an existing filed flight plan.
    fn amend_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        plan: &'a IcaoFlightPlan,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a;

    /// Activates a `PROPOSED` VFR flight plan with an actual or assumed departure time.
    fn activate_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        departure_utc_unix: i64,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a;

    /// Cancels a `PROPOSED` flight plan.
    fn cancel_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a;

    /// Closes an `ACTIVE` or `OVERDUE` VFR flight plan.
    fn close_plan<'a>(
        &'a mut self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        arrival_location: Option<String>,
        now_unix: i64,
    ) -> impl Future<Output = Result<FiledPlanMeta, FplError>> + 'a;

    /// Fetches the latest remote snapshot & metadata for external sync (`D-01`, `D-02`, `D-03`).
    fn fetch_plan<'a>(
        &'a self,
        user_id: &'a UserId,
        provider_plan_id: &'a str,
        now_unix: i64,
    ) -> impl Future<Output = Result<(IcaoFlightPlan, FiledPlanMeta), FplError>> + 'a;
}

/// Synchronous filing transport contract for in-memory mocks and blocking FFI/CLI harnesses.
pub trait SyncFilingProvider {
    /// Files a new flight plan and returns the assigned remote metadata.
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] when authentication, validation, or remote submission fails.
    fn file_plan(
        &mut self,
        user_id: &UserId,
        plan: &IcaoFlightPlan,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError>;

    /// Amends an existing filed flight plan.
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] when lifecycle or validation rules reject the amendment.
    fn amend_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        plan: &IcaoFlightPlan,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError>;

    /// Activates a `PROPOSED` VFR flight plan with an actual or assumed departure time.
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] when activation is disallowed.
    fn activate_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        departure_utc_unix: i64,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError>;

    /// Cancels a `PROPOSED` flight plan.
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] when cancellation is disallowed.
    fn cancel_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError>;

    /// Closes an `ACTIVE` or `OVERDUE` VFR flight plan.
    ///
    /// # Errors
    ///
    /// Returns [`FplError`] when closing is disallowed or overdue location is missing.
    fn close_plan(
        &mut self,
        user_id: &UserId,
        provider_plan_id: &str,
        arrival_location: Option<String>,
        now_unix: i64,
    ) -> Result<FiledPlanMeta, FplError>;

    /// Fetches the latest remote snapshot & metadata for external sync (`D-01`, `D-02`, `D-03`).
    ///
    /// # Errors
    ///
    /// Returns [`FplError::NotFound`] if the plan does not exist.
    fn fetch_plan(
        &self,
        user_id: &UserId,
        provider_plan_id: &str,
        now_unix: i64,
    ) -> Result<(IcaoFlightPlan, FiledPlanMeta), FplError>;
}

/// Optional bidirectional projection between an EFB's interactive waypoint route and ICAO Item 15.
pub trait RouteProjection {
    /// Host EFB waypoint type.
    type Waypoint;
    /// Formats host waypoints into an ICAO Item 15 [`RouteField`].
    fn project_to_icao_route(&self, waypoints: &[Self::Waypoint]) -> RouteField;
}

/// Consumer sink notified when push webhook alerts arrive for filed plans (`I-01`).
pub trait AlertSink {
    /// Handles a decoded [`FlightPlanAlert`].
    fn on_alert(&mut self, alert: FlightPlanAlert);
}
