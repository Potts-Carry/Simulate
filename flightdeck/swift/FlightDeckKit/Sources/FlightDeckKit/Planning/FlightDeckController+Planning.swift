import Foundation
import flightdeck_ffiFFI

extension FlightDeckController {
    private static let metresToFeet = 3.280_84

    /// The plan evaluated for a slot, or `nil` until it can be.
    public func planEvaluation(for slot: PlanSlotId = .active) -> PlanEvaluation? {
        planning.evaluations[slot]
    }

    /// Every slot with a flyable route, as it is planned now. Views observe this to know when to
    /// call ``refreshPlan(forceWeather:)``.
    public var planRequests: [PlanSlotId: PlanRequest] {
        guard primaryBody == .earth else { return [:] }
        var requests: [PlanSlotId: PlanRequest] = [:]
        for slot in PlanSlotId.allCases {
            requests[slot] = planRequest(for: slot)
        }
        return requests
    }

    /// Evaluates the plan again and downloads weather when it is due.
    public func refreshPlan(forceWeather: Bool = false) async {
        let settings = briefingSettingsStore.loadSettings()
        let authorizer = try? briefingSettingsStore.makeAuthorizer(for: settings)
        let origin = await WeatherRelayProbe.shared.origin(for: authorizer == nil ? nil : settings.normalizedBaseURL)
        guard !Task.isCancelled else { return }
        evaluatePlans(origin: origin, authorizer: authorizer, forceWeather: forceWeather)
    }

    func evaluatePlans(
        origin: WeatherOrigin, authorizer: (any RelayAuthorizationProvider)?, forceWeather: Bool = false
    ) {
        syncAirspacePmTilesPathIfNeeded()
        planning.update(planRequests, origin: origin, authorizer: authorizer, forceWeather: forceWeather)
    }

    /// Fuel on board in gallons, from the endurance of Item 19 at the planned burn.
    public var plannedFuelOnBoardGal: Double? {
        guard let minutes = authoritativePlanRecord?.plan.supplementary.fuelEndurance?.totalMinutes,
              minutes > 0, plannedFuelFlowGph > 0.1 else { return nil }
        return Double(minutes) / 60 * plannedFuelFlowGph
    }

    /// Files fuel on board as endurance, so that the plan and the filed form cannot differ.
    public func setPlannedFuelOnBoard(gallons: Double) {
        guard gallons >= 0, plannedFuelFlowGph > 0.1 else { return }
        let minutes = UInt16(clamping: Int((gallons / plannedFuelFlowGph * 60).rounded()))
        _ = applyFormAction(.setFuelEndurance(DurationHm(totalMinutes: minutes).hhmmString))
    }

    /// Usable fuel of the selected aircraft in gallons, when its profile has it.
    public var usableFuelGal: Double? {
        selectedUserVehicle.performance.usableFuelL.map { $0 / 3.785_411_784 }
    }

    /// The most serious airspace or flight restriction over a place, graded as the plan would grade
    /// it, or `nil` where there is nothing to act on.
    public func spotAirspace(latitudeDeg: Double, longitudeDeg: Double) -> SpotAirspace? {
        guard primaryBody == .earth else { return nil }
        syncAirspacePmTilesPathIfNeeded()
        let now = noticeReferenceUnixS
        let isIfr = planRules == .ifr
        let data = takeSessionData { session in
            flightdeck_session_spot_airspace_json(session, now, latitudeDeg, longitudeDeg, isIfr)
        }
        return data.flatMap { try? JSONDecoder().decode(SpotAirspace?.self, from: $0) }
    }

    private var planRules: PlanInput.Rules {
        authoritativePlanRecord?.plan.flightRules == .ifr ? .ifr : .vfr
    }

    private func planRequest(for slot: PlanSlotId) -> PlanRequest? {
        let points = (slot == .active ? flightPlanWaypoints : waypoints(for: slot)).prefix { !$0.isMissedApproach }
        guard points.count >= 2, let first = points.first, let last = points.last else { return nil }
        let plan = authoritativePlanRecord?.plan
        let isDiversion = slot == .alternate1 || slot == .alternate2
        return PlanRequest(
            fixes: points.map { PlanFix(ident: $0.ident, latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg) },
            departureElevationFt: first.altitudeDatumM * Self.metresToFeet,
            destinationElevationFt: last.altitudeDatumM * Self.metresToFeet,
            cruiseAltitudeFt: Double(plannedCruiseAltitudeFt),
            // A diversion starts where the flight would have ended.
            departureUnix: isDiversion
                ? planning.evaluations[.active]?.log.arrivalUnix
                : plan?.departureSchedule.departureUtcUnix,
            rules: planRules,
            cruiseTasKt: plannedCruiseKtas,
            cruiseBurnGph: plannedFuelFlowGph,
            fuelOnBoardGal: isDiversion ? nil : plannedFuelOnBoardGal,
            alternate: isDiversion ? nil : plannedAlternate,
            corridorWidthNm: planCorridorWidthNm,
            airspaceFile: airspacePmTilesPath
        )
    }

    private var plannedAlternate: PlanFix? {
        waypoints(for: .alternate1).last.map {
            PlanFix(ident: $0.ident, latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg)
        }
    }
}
