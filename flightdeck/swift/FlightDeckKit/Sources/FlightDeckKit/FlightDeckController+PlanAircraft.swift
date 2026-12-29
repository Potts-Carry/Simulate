import Foundation

/// The aircraft that the open plan is flown with.
extension FlightDeckController {
    /// The aircraft of the open plan, or the chosen one when there is no plan or its aircraft is not saved.
    public var plannedAircraft: UserVehicle {
        authoritativePlanRecord.flatMap(savedAircraft(of:)) ?? selectedUserVehicle
    }

    /// Whether another aircraft can be chosen for the open plan.
    public var canChangePlannedAircraft: Bool {
        authoritativePlanRecord.map { $0.filing == .draft } ?? true
    }

    /// Plans with `aircraft` from now on. An open draft takes over everything that belongs to it, in one
    /// step that undo takes back. A filed plan stays with the aircraft it was filed for.
    public func planFlight(with aircraft: UserVehicle, nowUnix: Int64 = Int64(Date().timeIntervalSince1970)) {
        guard let record = authoritativePlanRecord else {
            if let id = UUID(uuidString: aircraft.id) { selectAircraft(id: id) }
            return
        }
        guard record.filing == .draft, record.aircraftId != aircraft.id,
              let state = try? planForm(of: record, nowUnix: nowUnix),
              var updated = try? planForm(state, after: .useAircraft(aircraft), nowUnix: nowUnix).record
        else { return }
        if let id = UUID(uuidString: aircraft.id) { selectAircraft(id: id) }
        applyCruisePerf(
            into: &updated, before: record.plan,
            distanceNm: computeTotalDistanceNm(waypoints: flightPlanWaypoints)
        )
        commitAuthoritativePlan(updated, precompiledActiveState: flightPlanState)
    }

    /// The saved aircraft of `record`, or nil when it was planned before any was saved.
    func savedAircraft(of record: FlightPlanRecord) -> UserVehicle? {
        userVehicles.first { $0.id == record.aircraftId }
    }

    /// Opening another plan, or undoing a change of aircraft, brings back the aircraft of that plan.
    func selectAircraft(of record: FlightPlanRecord) {
        guard let saved = savedAircraft(of: record), let id = UUID(uuidString: saved.id),
              id != selectedAircraftId, let profile = aircraftFleet.first(where: { $0.id == id }) else { return }
        selectedAircraftId = id
        plannedFuelFlowGph = profile.fuelFlowGph
    }
}
