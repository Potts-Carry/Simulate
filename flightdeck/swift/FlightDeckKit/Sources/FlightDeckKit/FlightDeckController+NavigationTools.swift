import Foundation
import QuartzCore

/// Coordinates, crossing a point on a bearing, time on target, and leg sequencing. The rules are in
/// Rust; this holds their state and passes on the position.
extension FlightDeckController {
    // MARK: - Coordinates and bearings

    /// Every format of a position on the current body.
    public func coordinateOptions(latDeg: Double, lonDeg: Double) -> [CoordinateOption] {
        let isEarth = primaryBody == .earth
        let key = CoordinateKey(latDeg: latDeg, lonDeg: lonDeg, isEarth: isEarth)
        if let known = coordinateOptionsCache[key] { return known }
        let options = FlightPlanRustBridge.coordinateOptions(latDeg: latDeg, lonDeg: lonDeg, isEarth: isEarth)
        // A list on screen asks for the same positions again and again; the map asks for ever new ones.
        if coordinateOptionsCache.count >= 512 { coordinateOptionsCache.removeAll(keepingCapacity: true) }
        coordinateOptionsCache[key] = options
        return options
    }

    struct CoordinateKey: Hashable {
        let latDeg: Double
        let lonDeg: Double
        let isEarth: Bool
    }

    /// Nil where there is no magnetic north to fly by.
    public func magneticPlace(latitudeDeg: Double, longitudeDeg: Double) -> MagneticPlace? {
        guard primaryBody == .earth else { return nil }
        return MagneticPlace(latitudeDeg: latitudeDeg, longitudeDeg: longitudeDeg)
    }

    // MARK: - Points of the route

    /// The visit of the active route to a point that is still to come, or else the last one.
    ///
    /// The point a leg starts at is behind the aircraft, so a round trip gives its arrival, also
    /// before it takes off.
    public func routeVisit(to point: NavigationPoint) -> FlightPlanWaypoint? {
        let visits = flightPlanWaypoints.prefix { !$0.isMissedApproach }.enumerated()
            .filter { $0.element.isVisit(to: point) }
        return (visits.first { $0.offset >= activeWaypointIndex } ?? visits.last)?.element
    }

    // MARK: - Crossing a point on a bearing

    /// Describes a crossing of `target`, ready to preview or to add.
    public func crossPointEdit(
        target: FlightPlanWaypoint,
        inboundId: UUID,
        bearingDeg: Double,
        reference: BearingReference,
        legLengthNm: Double,
        isDirectTo: Bool = false
    ) -> CrossPointEdit {
        CrossPointEdit(
            target: target,
            inboundId: inboundId,
            bearingDeg: bearingDeg,
            reference: reference,
            legLengthNm: legLengthNm,
            isEarth: primaryBody == .earth,
            isDirectTo: isDirectTo,
            ownshipPosition: isDirectTo ? presentPositionWaypoint() : nil
        )
    }

    /// Shows the inbound leg of `edit` on the map, or returns the reason there is none.
    @discardableResult
    public func previewCrossing(_ edit: CrossPointEdit) -> Result<CrossBearingLeg, NavigationToolError> {
        let result = FlightPlanRustBridge.crossBearingLeg(
            for: edit,
            bodyRadiusMeters: bodyParameters.renderRadiusMeters
        )
        let leg = try? result.get()
        if crossingPreview != leg { crossingPreview = leg }
        return result
    }

    /// The view that puts `target` right of and below the middle of the map, with a leg to it drawn
    /// `legPoints` long. Nil when the map cannot show that.
    public func mapView(
        of target: FlightPlanWaypoint,
        legNm: Double,
        legPoints: Double,
        rightPoints: Double,
        downPoints: Double,
        mapBearingDeg: Double
    ) -> MapViewpoint? {
        FlightPlanRustBridge.mapView(
            for: LegFraming(
                latitudeDeg: target.latitudeDeg,
                longitudeDeg: target.longitudeDeg,
                legLengthNm: legNm,
                legLengthPoints: legPoints,
                rightPoints: rightPoints,
                downPoints: downPoints,
                mapBearingDeg: mapBearingDeg,
                bodyRadiusM: bodyParameters.renderRadiusMeters
            )
        )
    }

    /// Takes the leg being set up off the map.
    public func endCrossingPreview() {
        if crossingPreview != nil { crossingPreview = nil }
    }

    /// Puts the crossing into the route as one edit.
    @discardableResult
    public func addCrossing(_ edit: CrossPointEdit) -> Bool {
        guard applyFlightPlanAction(.crossPointAtBearing(edit)) else { return false }
        endCrossingPreview()
        if edit.isDirectTo {
            activeDirectToWaypointId = flightPlanState.activeWaypoint?.id
            if let ident = flightPlanState.activeWaypoint?.ident {
                gcsState.activeGuidanceMode = "DTO \(ident)"
            }
        }
        return true
    }

    /// The present position as the start of a direct leg.
    func presentPositionWaypoint() -> FlightPlanWaypoint? {
        guard let ownship = latestFrame?.ownship,
              let latDeg = ownship.latitudeDeg,
              let lonDeg = ownship.longitudeDeg else {
            return nil
        }
        return FlightPlanWaypoint(
            point: NavigationPoint(
                key: String(format: "ppos:%.5f,%.5f", latDeg, lonDeg),
                identifier: "PPOS",
                kind: .coordinate,
                name: "Present Position",
                region: "GPS",
                latitudeDeg: latDeg,
                longitudeDeg: lonDeg,
                elevationDatumM: ownship.altitudeMslM ?? 0.0
            )
        )
    }

    // MARK: - Time on target

    /// Sets or clears the time to cross a waypoint of the route.
    @discardableResult
    public func setTimeOnTarget(waypointId: UUID, utcS: Int64?) -> Bool {
        applyFlightPlanAction(.setTimeOnTarget(id: waypointId, totUtcS: utcS))
    }

    /// Reads a time of day as the pilot's clock or Zulu, whichever `isLocal` says.
    public static func timeOnTarget(
        from entry: String,
        isLocal: Bool,
        now: Date = Date(),
        timeZone: TimeZone = .current
    ) -> Result<Int64, NavigationToolError> {
        func read(offsetAt date: Date) -> Result<Int64, NavigationToolError> {
            FlightPlanRustBridge.parseTimeOnTarget(
                entry,
                utcOffsetS: isLocal ? timeZone.secondsFromGMT(for: date) : 0,
                notBeforeUtcS: Int64(now.timeIntervalSince1970.rounded(.up))
            )
        }
        let first = read(offsetAt: now)
        guard isLocal, case let .success(utcS) = first else { return first }
        // The clocks may change before that time.
        return read(offsetAt: Date(timeIntervalSince1970: TimeInterval(utcS)))
    }

    /// Writes a time as the pilot's clock or Zulu shows it, with `Z` for Zulu.
    nonisolated public static func clock(utcS: Int64, isLocal: Bool, timeZone: TimeZone = .current) -> String {
        let date = Date(timeIntervalSince1970: TimeInterval(utcS))
        return FlightPlanRustBridge.clock(utcS: utcS, utcOffsetS: isLocal ? timeZone.secondsFromGMT(for: date) : 0)
    }

    /// Solves the guidance again. A pilot reads whole seconds, so twice a second is enough.
    func refreshTimeOnTarget(
        ownship: OwnshipSnapshot?,
        nowUtcS: Double = Date().timeIntervalSince1970,
        isForced: Bool = false
    ) {
        guard flightPlanWaypoints.contains(where: { $0.totUtcS != nil }) || totCrossing != nil else {
            if timeOnTarget != .none { timeOnTarget = .none }
            return
        }
        let mediaTime = CACurrentMediaTime()
        guard isForced || mediaTime - lastTimeOnTargetMediaTime >= 0.5 else { return }
        lastTimeOnTargetMediaTime = mediaTime
        // A recorded track replays another time, so it says nothing about being early or late now.
        let isReplay = isPreviewingTrack
        var solution = FlightPlanRustBridge.solveTimeOnTarget(
            waypoints: flightPlanWaypoints,
            activeIndex: activeWaypointIndex,
            ownship: isReplay ? nil : ownship,
            nowUtcS: nowUtcS,
            crossing: totCrossing,
            bodyRadiusMeters: bodyParameters.renderRadiusMeters
        )
        if isReplay { solution = TimeOnTargetSolution(guidance: nil, points: solution.points) }
        if timeOnTarget != solution { timeOnTarget = solution }
    }

    // MARK: - Leg sequencing

    /// Makes the next leg active once the aircraft has passed the active point, and notes when it
    /// crossed a point that has a time.
    func advanceWaypointSequencingIfNeeded(
        ownship: OwnshipSnapshot,
        nowUtcS: Double = Date().timeIntervalSince1970
    ) {
        guard flightPlanWaypoints.indices.contains(activeWaypointIndex) else { return }
        let active = flightPlanWaypoints[activeWaypointIndex]
        let nextIndex = activeWaypointIndex + 1
        let previousIndex = activeWaypointIndex - 1
        let decision = FlightPlanRustBridge.decideSequencing(
            ownship: ownship,
            legStart: flightPlanState.directToOrigin
                ?? (flightPlanWaypoints.indices.contains(previousIndex) ? flightPlanWaypoints[previousIndex] : nil),
            active: active,
            next: flightPlanWaypoints.indices.contains(nextIndex) ? flightPlanWaypoints[nextIndex] : nil,
            isSuspended: flightPlanState.sequencingSuspended,
            bodyRadiusMeters: bodyParameters.renderRadiusMeters
        )
        // Ask only at a potential crossing. The panel may have changed since
        // the last UI refresh, and the active EFB point lives on the host.
        if decision.action != .hold || decision.crossedAgoS != nil,
           panelDecision(local: [], history: [], manual: false, automatic: false, sequenceAt: active)?.paused == true {
            return
        }
        if let agoS = decision.crossedAgoS, let totUtcS = active.totUtcS, !isPreviewingTrack {
            let isKnown = totCrossing?.waypointId == active.id.uuidString && totCrossing?.totUtcS == totUtcS
            // The last point stays active after it is crossed, and must not be crossed again.
            if !isKnown {
                totCrossing = TimeOnTargetCrossing(
                    waypointId: active.id.uuidString,
                    ident: active.ident,
                    totUtcS: totUtcS,
                    crossedUtcS: nowUtcS - agoS
                )
            }
        }
        switch decision.action {
        case .hold: break
        case .advance: _ = applyFlightPlanAction(.advanceActiveWaypoint, recordUndo: false)
        case .suspend: setSequencingSuspended(true)
        }
    }
}

extension FlightPlanWaypoint {
    /// Whether the route visits `point` here. Identifiers repeat around the world, so the place has to
    /// agree as well.
    public func isVisit(to point: NavigationPoint) -> Bool {
        (pointKey == point.key || ident == point.identifier)
            && abs(latitudeDeg - point.latitudeDeg) < 0.05
            && abs(longitudeDeg - point.longitudeDeg) < 0.05
    }
}
