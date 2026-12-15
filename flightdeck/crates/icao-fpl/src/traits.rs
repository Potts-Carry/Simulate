//! Reusable traits for open-source EFBs integrating user-bound aircraft, persistence, and filing.

use crate::alerts::FlightPlanAlert;
use crate::error::{FplError, RemoveError};
use crate::icao::{CruisingLevel, CruisingSpeed, DurationHm, FlightRules, RouteField};
use crate::identity::{PilotContact, PilotProfile, UserId};
use crate::lifecycle::FiledPlanMeta;
use crate::plan::{FlightPlanRecord, IcaoFlightPlan, PlanId};
use crate::vehicle::{
    AircraftTypeDesignator, ComNavEquipment, Field18Defaults, SurveillanceEquipment,
    SurvivalAndAppearance, UserVehicle, VehicleId, VehicleIdentity, WakeTurbulenceCategory,
};

/// Adapter trait allowing any EFB aircraft model (or simulation profile) to populate ICAO plans.
pub trait AircraftFilingSource {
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

impl AircraftFilingSource for UserVehicle {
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

/// Authenticated user and pilot-contact source enforcing H-01 and H-03.
pub trait PilotIdentitySource {
    /// Returns the currently signed-in user, or `None` when signed out (blocks briefing/filing).
    fn authenticated_user(&self, now_unix: i64) -> Option<&UserId>;
    /// Loads the [`PilotProfile`] for `user_id`, if present.
    fn pilot_profile(&self, user_id: &UserId) -> Option<PilotProfile>;
    /// Extracts [`PilotContact`] for `user_id` when available.
    fn pilot_contact(&self, user_id: &UserId) -> Option<PilotContact> {
        self.pilot_profile(user_id).map(|p| p.contact)
    }
}

/// Persistent storage contract for user-owned aircraft profiles.
pub trait VehicleRepository {
    /// Storage backend error type.
    type Error;
    /// Lists all vehicles belonging to `user_id`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn list_vehicles(&self, user_id: &UserId) -> Result<Vec<UserVehicle>, Self::Error>;
    /// Inserts or updates a vehicle (maintaining the single-default-per-user invariant).
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` on storage failure.
    fn upsert_vehicle(&self, vehicle: UserVehicle) -> Result<Vec<UserVehicle>, Self::Error>;
    /// Deletes a vehicle belonging to `user_id`.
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
pub trait FlightPlanRepository {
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

/// Backend filing transport contract (implemented by Flight Service relay clients and [`crate::mock::MockFilingService`]).
pub trait FilingService {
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
pub trait AlertWebhookSink {
    /// Handles a decoded [`FlightPlanAlert`].
    fn on_alert(&mut self, alert: FlightPlanAlert);
}
