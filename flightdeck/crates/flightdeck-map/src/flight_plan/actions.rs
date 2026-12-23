//! Atomic state-machine actions and reduction result types for [`super::reducer`].

use serde::{Deserialize, Serialize};

use super::models::{
    ActiveHoldPattern, FlightPlanState, FlightPlanUndoSnapshot, FlightPlanWaypoint,
    LoadedProcedureSelection, WaypointAltitudeConstraint, WaypointKind, WaypointTurnDirection,
    WaypointTurnType,
};
use crate::cross_bearing::BearingReference;

/// Atomic state-machine mutations supported by [`super::reducer::reduce`].
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FlightPlanAction {
    /// Replaces full waypoint list with optional runway, active preference, and procedure reset.
    #[serde(rename_all = "camelCase")]
    SetWaypoints {
        /// Replacement waypoint list.
        waypoints: Vec<FlightPlanWaypoint>,
        /// Optional explicit destination runway override.
        #[serde(default)]
        destination_runway: Option<String>,
        /// Optional UUID of waypoint to keep active.
        #[serde(default)]
        preferred_active_id: Option<String>,
        /// Optional index of waypoint to activate.
        #[serde(default)]
        preferred_active_index: Option<usize>,
        /// True to clear SID/STAR/Approach selections before replacement.
        #[serde(default)]
        reset_procedures: bool,
    },
    /// Appends one waypoint to the end of the route.
    AppendWaypoint {
        /// Waypoint to append.
        waypoint: FlightPlanWaypoint,
    },
    /// Inserts one waypoint immediately before the waypoint matching `before_waypoint_id`.
    #[serde(rename_all = "camelCase")]
    InsertWaypoint {
        /// Waypoint to insert.
        waypoint: FlightPlanWaypoint,
        /// Target successor waypoint UUID.
        before_waypoint_id: String,
    },
    /// Inserts one waypoint at clamped `index`.
    InsertWaypointAtIndex {
        /// Waypoint to insert.
        waypoint: FlightPlanWaypoint,
        /// Insertion index.
        index: usize,
    },
    /// Replaces the waypoint matching `id` with `replacement`.
    ReplaceWaypoint {
        /// Target waypoint UUID.
        id: String,
        /// Replacement waypoint.
        replacement: FlightPlanWaypoint,
    },
    /// Updates altitude constraint, turn geometry, and optional custom ident/kind on `id`.
    #[serde(rename_all = "camelCase")]
    UpdateWaypointMetadata {
        /// Target waypoint UUID.
        id: String,
        /// Updated altitude constraint.
        altitude_constraint: WaypointAltitudeConstraint,
        /// Updated turn type.
        turn_type: WaypointTurnType,
        /// Updated turn direction.
        turn_direction: WaypointTurnDirection,
        /// Optional replacement ident string.
        #[serde(default)]
        custom_ident: Option<String>,
        /// Optional replacement waypoint kind.
        #[serde(default)]
        custom_kind: Option<WaypointKind>,
    },
    /// Crosses `target` on a bearing: puts an inbound point on the reciprocal bearing directly
    /// before it, adding `target` when the route does not have it.
    #[serde(rename_all = "camelCase")]
    CrossPointAtBearing {
        /// Point to cross. Its `id` selects the occurrence when the route has it more than once.
        target: FlightPlanWaypoint,
        /// UUID for the inbound point.
        inbound_id: String,
        /// Course over the point in degrees from `reference`.
        bearing_deg: f64,
        /// The north `bearing_deg` is measured from.
        reference: BearingReference,
        /// Length of the inbound leg in nautical miles.
        leg_length_nm: f64,
        /// Whether the route is on the Earth.
        is_earth: bool,
        /// True to fly to the inbound point from the present position now.
        #[serde(default)]
        direct_to: bool,
        /// Present position, where a direct leg starts.
        #[serde(default)]
        ownship_position: Option<FlightPlanWaypoint>,
    },
    /// Sets or clears the time to cross the waypoint matching `id`.
    #[serde(rename_all = "camelCase")]
    SetTimeOnTarget {
        /// Target waypoint UUID.
        id: String,
        /// Seconds since the Unix epoch, or `None` to clear.
        #[serde(default)]
        tot_utc_s: Option<i64>,
    },
    /// Removes the waypoint matching UUID `id`.
    RemoveWaypoint {
        /// Target waypoint UUID.
        id: String,
    },
    /// Removes the waypoint at `index`.
    RemoveWaypointAtIndex {
        /// Target index.
        index: usize,
    },
    /// Reverses waypoint order and clears directional procedures.
    ReverseRoute,
    /// Activates the leg ending at UUID `to_waypoint_id`.
    #[serde(rename_all = "camelCase")]
    ActivateLeg {
        /// Target TO waypoint UUID.
        to_waypoint_id: String,
    },
    /// Activates the leg ending at `index`.
    ActivateLegAtIndex {
        /// Target index.
        index: usize,
    },
    /// Advances the active leg to the next waypoint if available.
    AdvanceActiveWaypoint,
    /// Sets Direct-To `target`, inserting ahead or anchoring `ownship_position`.
    #[serde(rename_all = "camelCase")]
    DirectTo {
        /// Direct-To destination waypoint.
        target: FlightPlanWaypoint,
        /// Optional ownship synthetic origin.
        #[serde(default)]
        ownship_position: Option<FlightPlanWaypoint>,
        /// Optional inbound true intercept course in degrees (`[0, 360)`).
        #[serde(default)]
        intercept_course_true_deg: Option<f64>,
    },
    /// Suspends or resumes automatic waypoint sequencing.
    SetSequencingSuspended {
        /// True to suspend sequencing.
        suspended: bool,
    },
    /// Sets or clears the active holding pattern overlay.
    SetHoldPattern {
        /// Active hold pattern, or `None` to clear.
        hold: Option<ActiveHoldPattern>,
    },
    /// Sets the lateral parallel offset in nautical miles (clamped to `-20.0..=20.0`).
    #[serde(rename_all = "camelCase")]
    SetParallelOffset {
        /// Signed offset in NM (positive = right, negative = left, `0.0` = off).
        offset_nm: f64,
    },
    /// Jumps active leg to the first missed-approach waypoint and clears suspension/Direct-To.
    ActivateMissedApproach,
    /// Applies a loaded SID/STAR/Approach procedure and replaces route waypoints.
    #[serde(rename_all = "camelCase")]
    ApplyProcedure {
        /// Updated waypoints including procedure legs.
        waypoints: Vec<FlightPlanWaypoint>,
        /// Loaded procedure metadata.
        selection: LoadedProcedureSelection,
        /// Optional explicit runway transition designator.
        #[serde(default)]
        explicit_destination_runway: Option<String>,
    },
    /// Clears SID (`0`), STAR (`1`), or Approach (`2`) waypoints and selection.
    #[serde(rename_all = "camelCase")]
    ClearProcedure {
        /// Procedure family (`0 = SID`, `1 = STAR`, `2 = Approach`).
        proc_kind: u8,
    },
    /// Selects a destination runway string or `None`.
    SelectDestinationRunway {
        /// Runway designator or `None`.
        runway: Option<String>,
    },
    /// Restores a captured undo/redo snapshot.
    RestoreSnapshot {
        /// Snapshot to restore.
        snapshot: Box<FlightPlanUndoSnapshot>,
    },
    /// Updates planetary body radius in metres.
    #[serde(rename_all = "camelCase")]
    SetBodyRadiusMeters {
        /// Radius in metres.
        radius_meters: f64,
    },
    /// Clears all waypoints, runway, and procedures.
    ClearAll,
}

/// Output returned by [`super::reducer::reduce`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlightPlanReduceResult {
    /// Resulting normalized state.
    pub state: FlightPlanState,
    /// True when the state structurally or visibly changed.
    pub mutated: bool,
}
