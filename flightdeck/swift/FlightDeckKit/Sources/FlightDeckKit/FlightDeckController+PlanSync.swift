import Foundation

extension FlightDeckController {
    // MARK: - Pure Single-Source-of-Truth Compiler

    /// Purely compiles every route slot (`active`, `standby`, `alternate1`, `alternate2`) from `record`.
    public func compileFlightPlan(record: FlightPlanRecord) -> CompiledFlightPlan {
        let active = compileSlot(.active, from: record) ?? CompiledRoute(slot: .active, waypoints: [])
        let standby = compileSlot(.standby, from: record)
        let alt1 = compileSlot(.alternate1, from: record)
        let alt2 = compileSlot(.alternate2, from: record)
        return CompiledFlightPlan(
            recordId: record.id,
            active: active,
            standby: standby,
            alternate1: alt1,
            alternate2: alt2
        )
    }

    /// Purely compiles one `PlanSlotId` from `record` without mutating controller state.
    public func compileSlot(_ slot: PlanSlotId, from record: FlightPlanRecord) -> CompiledRoute? {
        let dep: String?
        let routeRaw: String
        let dest: String?
        let speed: CruisingSpeed
        let level: CruisingLevel

        switch slot {
        case .active:
            dep = record.plan.departure?.icaoString
            routeRaw = record.plan.routeRaw
            dest = record.plan.destination?.icaoString
            speed = record.plan.cruisingSpeed
            level = record.plan.cruisingLevel
        case .standby:
            guard let s = record.standby else { return nil }
            dep = s.plan.departure?.icaoString
            routeRaw = s.plan.routeRaw
            dest = s.plan.destination?.icaoString
            speed = s.plan.cruisingSpeed
            level = s.plan.cruisingLevel
        case .alternate1:
            if let alt = record.alternate1Route {
                dep = record.plan.destination?.icaoString
                let trimmed = alt.routeRaw.trimmingCharacters(in: .whitespacesAndNewlines)
                routeRaw = trimmed.isEmpty ? "DCT" : trimmed
                dest = alt.destination.icaoString
                speed = alt.cruisingSpeed ?? record.plan.cruisingSpeed
                level = alt.cruisingLevel ?? record.plan.cruisingLevel
            } else if let fallbackDest = record.plan.alternate1 {
                dep = record.plan.destination?.icaoString
                routeRaw = "DCT"
                dest = fallbackDest.icaoString
                speed = record.plan.cruisingSpeed
                level = record.plan.cruisingLevel
            } else {
                return nil
            }
        case .alternate2:
            if let alt = record.alternate2Route {
                dep = record.plan.destination?.icaoString
                let trimmed = alt.routeRaw.trimmingCharacters(in: .whitespacesAndNewlines)
                routeRaw = trimmed.isEmpty ? "DCT" : trimmed
                dest = alt.destination.icaoString
                speed = alt.cruisingSpeed ?? record.plan.cruisingSpeed
                level = alt.cruisingLevel ?? record.plan.cruisingLevel
            } else if let fallbackDest = record.plan.alternate2 {
                dep = record.plan.destination?.icaoString
                routeRaw = "DCT"
                dest = fallbackDest.icaoString
                speed = record.plan.cruisingSpeed
                level = record.plan.cruisingLevel
            } else {
                return nil
            }
        }

        let reading = readRoute(.flightPlan(departure: dep, route: routeRaw, destination: dest))
        var route = FlightPlanState(
            route: reading.waypoints, unread: reading.unread, bodyRadiusMeters: bodyParameters.renderRadiusMeters
        )
        var depProc: LoadedProcedureSelection?
        var arrProc: LoadedProcedureSelection?
        var appProc: LoadedProcedureSelection?
        // The route text names the departure and the arrival, but never the approach.
        var approachNote: String?

        if slot == .active {
            let ext = record.navExtensions
            if let db = activeCifpDatabase {
                depProc = ext.sid.flatMap { spliceProcedureIntent($0, kind: .sid, into: &route, using: db)?.loaded }
                arrProc = ext.star.flatMap { spliceProcedureIntent($0, kind: .star, into: &route, using: db)?.loaded }
                let approach = ext.approach.flatMap {
                    spliceProcedureIntent($0, kind: .approach, into: &route, using: db)
                }
                appProc = approach?.loaded
                approachNote = approach?.missingPointsNote
            }
            if !ext.waypointOverrides.isEmpty {
                route.waypoints = FlightPlanRustBridge.applyWaypointOverrides(
                    ext.waypointOverrides, onto: route.waypoints
                )
            }
        }

        let distanceNm = computeTotalDistanceNm(waypoints: route.waypoints)
        let ktas = max(PlannedCruise(speed: speed, level: level)?.knots ?? plannedCruiseKtas, 1.0)
        let eteMins: Int? = distanceNm > 0.01 ? max(Int((distanceNm / ktas * 60.0).rounded()), 1) : nil
        let fuelGal: Double? = (eteMins != nil && plannedFuelFlowGph > 0.0)
            ? (Double(eteMins ?? 0) / 60.0) * plannedFuelFlowGph
            : nil

        let missing = [reading.missingPointsNote, approachNote].compactMap { $0 }
        return CompiledRoute(
            slot: slot,
            waypoints: route.waypoints,
            unread: route.unread,
            expandedNote: reading.note,
            missingPointsNote: missing.isEmpty ? nil : missing.joined(separator: " "),
            totalDistanceNm: distanceNm,
            estimatedEteMinutes: eteMins,
            estimatedFuelGal: fuelGal,
            departureProcedure: depProc,
            arrivalProcedure: arrProc,
            approachProcedure: appProc
        )
    }

    /// Returns compiled waypoints for `slot` (`[]` when absent).
    public func waypoints(for slot: PlanSlotId) -> [FlightPlanWaypoint] {
        compiledRoute(for: slot)?.waypoints ?? []
    }

    /// Returns the compiled route projection for `slot`, compiling lazily if needed.
    public func compiledRoute(for slot: PlanSlotId) -> CompiledRoute? {
        if let compiled = compiledFlightPlan {
            return compiled.route(for: slot)
        }
        guard let record = activeFlightPlanRecord else {
            return slot == .active ? CompiledRoute(slot: .active, waypoints: flightPlanWaypoints) : nil
        }
        return compileSlot(slot, from: record)
    }

    // MARK: - Single Mutation Funnel

    /// Single authoritative commit path for ALL Earth flight-plan mutations (ICAO form, map/FPL, procedures,
    /// standby, alternates, diversion, relay sync). Recompiles `compiledFlightPlan` purely from `updated`
    /// unless a direct reduced `precompiledActiveState` is supplied by `applyFlightPlanAction` to preserve
    /// sub-minute coordinates, user-defined waypoint labels, UUIDs, and partial CIFP metadata.
    public func commitAuthoritativePlan(
        _ updated: FlightPlanRecord,
        recordUndo: Bool = true,
        preserveRuntimeActiveId: Bool = true,
        precompiledActiveState: FlightPlanState? = nil
    ) {
        if recordUndo, !isApplyingFlightPlanUndoRedo, let prev = authoritativePlanRecord, prev != updated {
            panelTransfer.clear = nil
            authoritativeUndoStack.append(prev)
            if authoritativeUndoStack.count > 50 {
                authoritativeUndoStack.removeFirst(authoritativeUndoStack.count - 50)
            }
            authoritativeRedoStack.removeAll()
        }

        // Changes that come from the panel, from another device or from planning have no undo step.
        let routesBefore = recordUndo || isApplyingFlightPlanUndoRedo ? editableRoutes : nil
        let previousRecord = authoritativePlanRecord
        let isSameRecord = previousRecord?.id == updated.id
        if !isSameRecord, previousRecord != nil { endPanelPlan() }
        let previousRouteSummary = flightPlanRouteSummary

        authoritativePlanRecord = updated
        activeFlightPlanRecordId = updated.id
        if previousRecord == nil, !updated.isFlightOver { restoreSetAside(for: updated.id) }
        if updated.isFlightOver, previousRecord?.isFlightOver != true { endPanelPlan() }
        try? saveFlightPlanRecord(updated)
        if !isSameRecord { rememberOpenPlan(id: updated.id) }
        if previousRecord?.aircraftId != updated.aircraftId { selectAircraft(of: updated) }

        let compiledRaw = compileFlightPlan(record: updated)
        let activeRoute: CompiledRoute
        let nextState: FlightPlanState

        if let pre = precompiledActiveState {
            let activeDistance = computeTotalDistanceNm(waypoints: pre.waypoints)
            let ktas = max(PlannedCruise(writtenIn: updated.plan)?.knots ?? plannedCruiseKtas, 1.0)
            let eteMins: Int? = activeDistance > 0.01 ? max(Int((activeDistance / ktas * 60.0).rounded()), 1) : nil
            let fuelGal: Double? = (eteMins != nil && plannedFuelFlowGph > 0.0)
                ? (Double(eteMins ?? 0) / 60.0) * plannedFuelFlowGph
                : nil
            activeRoute = CompiledRoute(
                slot: .active,
                waypoints: pre.waypoints,
                unread: pre.unread,
                expandedNote: nil,
                missingPointsNote: compiledRaw.active.missingPointsNote,
                totalDistanceNm: activeDistance,
                estimatedEteMinutes: eteMins,
                estimatedFuelGal: fuelGal,
                departureProcedure: pre.activeDepartureProcedure,
                arrivalProcedure: pre.activeArrivalProcedure,
                approachProcedure: pre.activeApproachProcedure
            )
            nextState = pre
        } else {
            activeRoute = compiledRaw.active
            let keepRuntime = preserveRuntimeActiveId && isSameRecord
            var activeWps = activeRoute.waypoints
            let preferredIdx: Int
            let hasActiveDto = flightPlanState.directToOrigin != nil
                || flightPlanState.directToInterceptDeg != nil
                || (activeDirectToWaypointId != nil && flightPlanState.activeWaypoint?.id == activeDirectToWaypointId)
            if !keepRuntime {
                activeDirectToWaypointId = nil
            }
            // Flying direct to a point the plan never had goes on when the plan changes. Undoing the
            // edit that put the point into the plan takes the direct leg back with it.
            let isDirectToUndone = keepRuntime && hasActiveDto && isApplyingFlightPlanUndoRedo
                && previousRecord.map { hasActiveTarget(in: $0, but: activeWps) } == true
            if isDirectToUndone {
                activeDirectToWaypointId = nil
            }
            let keepDirectTo = keepRuntime && !isDirectToUndone
            if keepDirectTo,
               hasActiveDto,
               let dtoTarget = flightPlanState.activeWaypoint {
                let targetKey = dtoTarget.icaoDefinition ?? dtoTarget.ident
                if let matchedIdx = activeWps.firstIndex(where: {
                    $0.id == dtoTarget.id || ($0.icaoDefinition ?? $0.ident) == targetKey
                }) {
                    preferredIdx = matchedIdx
                } else {
                    let insertAt = min(max(flightPlanState.activeWaypointIndex, 0), activeWps.count)
                    activeWps.insert(dtoTarget, at: insertAt)
                    preferredIdx = insertAt
                }
            } else if let matchedIdx = firstRemainingIndex(ofPointsAheadIn: keepRuntime ? activeWps : []) {
                preferredIdx = matchedIdx
            } else {
                preferredIdx = activeWps.count >= 2 ? 1 : 0
            }
            nextState = FlightPlanState(
                uncheckedWaypoints: activeWps,
                activeWaypointIndex: activeWps.isEmpty ? 0 : min(max(preferredIdx, 0), activeWps.count - 1),
                destinationRunway: updated.navExtensions.destinationRunway,
                activeDepartureProcedure: activeRoute.departureProcedure,
                activeArrivalProcedure: activeRoute.arrivalProcedure,
                activeApproachProcedure: activeRoute.approachProcedure,
                directToOrigin: keepDirectTo ? flightPlanState.directToOrigin : nil,
                directToInterceptDeg: keepDirectTo ? flightPlanState.directToInterceptDeg : nil,
                sequencingSuspended: keepRuntime ? flightPlanState.sequencingSuspended : false,
                activeHold: keepRuntime ? flightPlanState.activeHold : nil,
                parallelOffsetNm: keepRuntime ? flightPlanState.parallelOffsetNm : 0.0,
                unread: activeRoute.unread,
                routeRevision: flightPlanState.routeRevision &+ 1,
                bodyRadiusMeters: max(bodyParameters.renderRadiusMeters, 1_000.0)
            )
        }

        compiledFlightPlan = CompiledFlightPlan(
            recordId: updated.id,
            active: activeRoute,
            standby: compiledRaw.standby,
            alternate1: compiledRaw.alternate1,
            alternate2: compiledRaw.alternate2
        )

        isApplyingAuthoritativeCommit = true
        defer { isApplyingAuthoritativeCommit = false }

        if flightPlanState.bodyRadiusMeters != bodyParameters.renderRadiusMeters {
            flightPlanState.bodyRadiusMeters = max(bodyParameters.renderRadiusMeters, 1_000.0)
        }
        flightPlanState = nextState
        flightPlanWaypoints = nextState.waypoints
        activeWaypointIndex = nextState.activeWaypointIndex
        destinationRunway = nextState.destinationRunway
        activeDepartureProcedure = nextState.activeDepartureProcedure
        activeArrivalProcedure = nextState.activeArrivalProcedure
        activeApproachProcedure = nextState.activeApproachProcedure
        standbyPreviewWaypoints = compiledRaw.standby?.waypoints ?? []
        applyCruiseFromIcaoPlan(updated.plan)
        syncFlightPlanToSession()
        if recordingRouteCause == "local", flightPlanRouteSummary != previousRouteSummary {
            evaluatePanelRouteChangePrompt()
        }
        if activePlanHasUnfiledLocalChanges || activeCockpitFplPrompt != nil {
            evaluateCockpitFplPhasePrompts()
        }
        if let routesBefore { noteRouteEdit(since: routesBefore) }
    }

    /// Where the active point is in `waypoints`, or the next point after it that is still there.
    private func firstRemainingIndex(ofPointsAheadIn waypoints: [FlightPlanWaypoint]) -> Int? {
        guard flightPlanWaypoints.indices.contains(activeWaypointIndex) else { return nil }
        for (index, ahead) in flightPlanWaypoints.enumerated().dropFirst(activeWaypointIndex) {
            let visits = waypoints.indices.filter {
                (waypoints[$0].icaoDefinition ?? waypoints[$0].ident) == (ahead.icaoDefinition ?? ahead.ident)
            }
            // A route may pass the same point twice.
            if let nearest = visits.min(by: { abs($0 - index) < abs($1 - index) }) { return nearest }
        }
        return nil
    }

    /// Whether the plan `record` has the active point while `waypoints` does not.
    private func hasActiveTarget(in record: FlightPlanRecord, but waypoints: [FlightPlanWaypoint]) -> Bool {
        guard let target = flightPlanState.activeWaypoint else { return false }
        let isTarget = { (waypoint: FlightPlanWaypoint) in
            waypoint.id == target.id
                || (waypoint.icaoDefinition ?? waypoint.ident) == (target.icaoDefinition ?? target.ident)
        }
        return !waypoints.contains(where: isTarget)
            && compileFlightPlan(record: record).active.waypoints.contains(where: isTarget)
    }

    /// Writes the route of `state` with its ends as ICAO text into `plan`.
    func write(_ state: FlightPlanState, into plan: inout IcaoFlightPlan) {
        let formatted = FlightPlanRustBridge.formatIcaoRoute(
            waypoints: state.waypoints,
            depProc: state.activeDepartureProcedure,
            arrProc: state.activeArrivalProcedure,
            unread: state.unread
        )
        plan.departure = Self.aerodrome(formatted.departure, before: plan.departure)
        plan.destination = Self.aerodrome(formatted.destination, before: plan.destination)
        plan.routeRaw = state.waypoints.isEmpty ? "" : formatted.routeRaw
    }

    /// Converts a reduced `FlightPlanState` from map/FPL actions into an authoritative `FlightPlanRecord` commit.
    internal func commitPlanFromReducedState(_ state: FlightPlanState, recordUndo: Bool) {
        let nowUnix = Int64(Date().timeIntervalSince1970)
        var record = ensureOrBuildAuthoritativeRecord(nowUnix: nowUnix)
        let before = record.plan
        write(state, into: &record.plan)
        applyCruisePerf(into: &record, before: before, distanceNm: computeTotalDistanceNm(waypoints: state.waypoints))

        record.navExtensions.destinationRunway = state.destinationRunway
        record.navExtensions.sid = state.activeDepartureProcedure.map(Self.toProcedureIntent)
        record.navExtensions.star = state.activeArrivalProcedure.map(Self.toProcedureIntent)
        record.navExtensions.approach = state.activeApproachProcedure.map(Self.toProcedureIntent)
        record.navExtensions.waypointOverrides = FlightPlanRustBridge.extractWaypointOverrides(from: state.waypoints)
        record.updatedAtUnix = nowUnix

        let shouldPreserveRuntime = state.activeWaypointIndex != (state.waypoints.count >= 2 ? 1 : 0)
        commitAuthoritativePlan(
            record,
            recordUndo: recordUndo,
            preserveRuntimeActiveId: shouldPreserveRuntime,
            precompiledActiveState: state
        )
    }

    /// Applies any Rust `FlightPlanFormAction` directly onto `authoritativePlanRecord` via the single commit funnel.
    @discardableResult
    public func applyFormAction(
        _ action: FlightPlanFormAction,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) -> FlightPlanFormState? {
        let record = ensureOrBuildAuthoritativeRecord(nowUnix: nowUnix)
        guard let state = try? FplBridge.planFormInit(record: record, authGate: authSessionGate, nowUnix: nowUnix),
              let reduced = try? planForm(state, after: action, nowUnix: nowUnix) else {
            return nil
        }
        commitAuthoritativePlan(reduced.record, recordUndo: true, preserveRuntimeActiveId: true)
        return reduced
    }

    /// Edits the route of `slot`. An edit does the same to every slot.
    @discardableResult
    public func applyFlightPlanAction(_ action: FlightPlanAction, to slot: PlanSlotId) -> Bool {
        guard slot != .active else { return applyFlightPlanAction(action) }
        let compiled = compiledRoute(for: slot)
        let route = FlightPlanState(
            route: compiled?.waypoints ?? [],
            unread: compiled?.unread ?? UnreadRouteText(),
            bodyRadiusMeters: bodyParameters.renderRadiusMeters
        )
        let edited = FlightPlanReducer.reduce(route, action: action)
        guard edited.mutated else { return false }
        write(edited.state, to: slot)
        return true
    }

    /// Turns the route of `slot` around. Returns the badges of the procedures that it does not have
    /// any more, because they are flown one way only.
    @discardableResult
    public func reverseRoute(of slot: PlanSlotId) -> [String] {
        let badges = waypoints(for: slot).map(\.airwayOrProcedureTag)
        guard applyFlightPlanAction(.reverseRoute, to: slot) else { return [] }
        var kept = Set(waypoints(for: slot).map(\.airwayOrProcedureTag)).union([""])
        return badges.filter { kept.insert($0).inserted }
    }

    /// Writes an edited route as ICAO text into the standby plan or an alternate.
    private func write(_ route: FlightPlanState, to slot: PlanSlotId) {
        let nowUnix = Int64(Date().timeIntervalSince1970)
        var record = ensureOrBuildAuthoritativeRecord(nowUnix: nowUnix)
        let formatted = FlightPlanRustBridge.formatIcaoRoute(waypoints: route.waypoints, unread: route.unread)
        let alternate = { (known: AerodromeLocation?, old: AlternateRoutePlan?) -> AlternateRoutePlan? in
            guard let destination = Self.aerodrome(formatted.destination, before: known) ?? known ?? old?.destination
            else { return nil }
            return AlternateRoutePlan(
                destination: destination,
                routeRaw: formatted.routeRaw,
                cruisingLevel: old?.cruisingLevel,
                cruisingSpeed: old?.cruisingSpeed
            )
        }

        switch slot {
        case .active:
            return
        case .standby:
            var standby = record.standby ?? StandbyPlanSlot(
                plan: record.plan,
                source: .pilotDraft,
                label: "Standby Route",
                note: nil,
                updatedAtUnix: nowUnix
            )
            standby.plan.departure = Self.aerodrome(formatted.departure, before: standby.plan.departure)
            standby.plan.destination = Self.aerodrome(formatted.destination, before: standby.plan.destination)
            standby.plan.routeRaw = formatted.routeRaw
            standby.updatedAtUnix = nowUnix
            record.standby = standby
            showStandbyOnMap = !route.waypoints.isEmpty
        case .alternate1:
            guard let edited = alternate(record.plan.alternate1, record.alternate1Route) else { return }
            record.plan.alternate1 = edited.destination
            record.alternate1Route = edited
            showAlternatesOnMap = true
        case .alternate2:
            guard let edited = alternate(record.plan.alternate2, record.alternate2Route) else { return }
            record.plan.alternate2 = edited.destination
            record.alternate2Route = edited
            showAlternatesOnMap = true
        }
        record.updatedAtUnix = nowUnix
        commitAuthoritativePlan(record, recordUndo: true, preserveRuntimeActiveId: true)
    }

    /// Reads typed `tokens` into the route of `slot` before its point at `index`, or at its end.
    @discardableResult
    public func appendTokens(_ tokens: [String], to slot: PlanSlotId, at index: Int? = nil) -> RouteReading {
        let isAlternate = slot == .alternate1 || slot == .alternate2
        let reading = readRoute(.typed(
            tokens,
            into: slot == .active ? flightPlanWaypoints : waypoints(for: slot),
            at: index,
            departure: isAlternate ? authoritativePlanRecord?.plan.destination?.icaoString : nil
        ))
        replaceWaypoints(of: slot, with: reading.waypoints)
        return reading
    }

    /// Replaces the points of `slot` and keeps the words of its text that no point stands for.
    public func replaceWaypoints(of slot: PlanSlotId, with waypoints: [FlightPlanWaypoint]) {
        if slot == .active {
            replaceFlightPlanWaypoints(waypoints)
        } else {
            applyFlightPlanAction(.setWaypoints(waypoints), to: slot)
        }
    }

    /// Stages a diversion to `alternate1` or `alternate2` into `standby` without overwriting the active plan.
    /// Uses airborne present position (`PPOS`) when ownship is valid and airborne (or `GS >= 25 kt`),
    /// otherwise originates the diversion from the primary destination.
    public func divertToAlternate(_ slot: PlanSlotId) {
        guard slot == .alternate1 || slot == .alternate2 else { return }
        let fromPpos: String?
        if let own = latestFrame?.ownship,
           let lat = own.latitudeDeg,
           let lon = own.longitudeDeg,
           (isOwnshipAirborne || (own.groundSpeedKt ?? 0.0) >= 25.0) {
            fromPpos = FlightPlanRustBridge.icaoCoordinate(latDeg: lat, lonDeg: lon)
        } else {
            fromPpos = nil
        }
        _ = applyFormAction(.divertToAlternate(slot, fromPpos: fromPpos))
        showStandbyOnMap = true
        bumpRouteOverlayRevision()
    }

    /// True when `record` is filed and carries unfiled local operational changes vs. its synced snapshot.
    public func hasUnfiledLocalChanges(for record: FlightPlanRecord) -> Bool {
        // Views ask while they are drawn, and the form reads the keychain.
        guard record.filing != .draft else { return false }
        return (try? FplBridge.planFormInit(record: record, authGate: authSessionGate))?.hasUnfiledLocalChanges ?? false
    }

    /// True when the active flight plan record is filed and has unfiled local operational changes.
    public var activePlanHasUnfiledLocalChanges: Bool {
        guard let record = activeFlightPlanRecord else { return false }
        return hasUnfiledLocalChanges(for: record)
    }

    /// Concise diff summary between the active plan's last synced filed snapshot and current local edits.
    public var activePlanFiledDiffSummary: [String] {
        guard let record = activeFlightPlanRecord, record.filing != .draft else { return [] }
        return (try? FplBridge.planFormInit(record: record, authGate: authSessionGate))?.filedDiffSummary ?? []
    }

    /// Estimates an IANA fixed-offset timezone identifier for `code` from its longitude when available.
    public func estimatedDepartureTimezoneIdentifier(forAirport code: String) -> String? {
        guard let apt = lookupAirport(code), apt.longitudeDeg.isFinite else { return nil }
        let offsetHours = min(max(Int((apt.longitudeDeg / 15.0).rounded()), -12), 14)
        return TimeZone(secondsFromGMT: offsetHours * 3600)?.identifier
    }

    /// Suspends or resumes automatic waypoint sequencing on the active flight plan.
    public func setSequencingSuspended(_ suspended: Bool) {
        _ = applyFlightPlanAction(.setSequencingSuspended(suspended), recordUndo: false)
    }

    /// Sets or clears the active holding pattern guidance overlay.
    public func setHoldPattern(_ hold: ActiveHoldPattern?) {
        _ = applyFlightPlanAction(.setHoldPattern(hold), recordUndo: false)
        if let hold {
            noteWayToFly(to: MapPlace(latitudeDeg: hold.latitudeDeg, longitudeDeg: hold.longitudeDeg))
        }
    }

    /// Sets the lateral parallel offset in nautical miles (`-20.0...20.0`; `0.0` disables offset).
    public func setParallelOffset(nm: Double) {
        _ = applyFlightPlanAction(.setParallelOffset(nm: nm), recordUndo: false)
    }

    /// Activates the first missed-approach leg, clearing sequencing suspend and any active Direct-To.
    public func activateMissedApproach() {
        if applyFlightPlanAction(.activateMissedApproach, recordUndo: false),
           let wp = flightPlanState.activeWaypoint {
            gcsState.activeGuidanceMode = "MAP \(wp.ident)"
        }
    }

    // MARK: - Record Activation & Standby Convenience API

    /// Returns the currently bound `FlightPlanRecord`, or creates and commits a new Draft if none exists.
    @discardableResult
    public func ensureActiveFlightPlanRecord(
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        if let existing = activeFlightPlanRecord {
            if authoritativePlanRecord?.id != existing.id {
                commitAuthoritativePlan(existing, recordUndo: false, preserveRuntimeActiveId: true)
            }
            return existing
        }
        let created = try createFlightPlanDraftFromActiveRoute(nowUnix: nowUnix)
        commitAuthoritativePlan(created, recordUndo: false, preserveRuntimeActiveId: true)
        return created
    }

    /// Binds and loads a `FlightPlanRecord` by ID through the single commit funnel.
    public func activateFlightPlanRecord(id: String) {
        guard let record = flightPlanRecords.first(where: { $0.id == id }) else { return }
        activateFlightPlanRecord(record)
    }

    /// Binds and loads `record` through the single commit funnel.
    public func activateFlightPlanRecord(_ record: FlightPlanRecord) {
        commitAuthoritativePlan(record, recordUndo: false, preserveRuntimeActiveId: false)
        noteOpenedRoute()
    }

    /// Updates cruise speed, level, and EET on `authoritativePlanRecord`. A level of `VFR` gives way
    /// only to an altitude that the pilot has just chosen.
    public func syncCruisePerformanceToActiveRecord(isAltitudeChosen: Bool = false) {
        guard primaryBody == .earth, var record = authoritativePlanRecord else { return }
        applyCruisePerf(
            into: &record, before: record.plan, distanceNm: totalFlightPlanDistanceNm, isAltitudeChosen: isAltitudeChosen
        )
        record.updatedAtUnix = Int64(Date().timeIntervalSince1970)
        commitAuthoritativePlan(record, recordUndo: true, preserveRuntimeActiveId: true)
    }

    /// Copies the active flight plan into `standby` and displays it on the map.
    public func duplicateActiveToStandby(label: String = "Standby Route") {
        _ = applyFormAction(.duplicateActiveToStandby(label: label))
        showStandbyOnMap = true
        bumpRouteOverlayRevision()
    }

    /// Stages an arbitrary route (e.g. an ATC amendment) into the record's `standby` slot.
    public func stageStandbyRoute(
        departure: String?,
        routeRaw: String,
        destination: String?,
        cruisingLevel: CruisingLevel? = nil,
        cruisingSpeed: CruisingSpeed? = nil,
        source: StandbySlotSource = .atcAmendment,
        label: String = "ATC Amended Route",
        note: String? = nil
    ) {
        guard let record = try? ensureActiveFlightPlanRecord() else { return }
        var standbyPlan = record.plan
        if let dep = Self.parseAerodromeLocation(departure) {
            standbyPlan.departure = dep
        }
        if let dest = Self.parseAerodromeLocation(destination) {
            standbyPlan.destination = dest
        }
        let trimmedRoute = routeRaw.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        standbyPlan.routeRaw = trimmedRoute.isEmpty ? "DCT" : trimmedRoute
        if let cruisingLevel {
            standbyPlan.cruisingLevel = cruisingLevel
        }
        if let cruisingSpeed {
            standbyPlan.cruisingSpeed = cruisingSpeed
        }
        _ = applyFormAction(.stageStandby(plan: standbyPlan, source: source, label: label, note: note))
        showStandbyOnMap = true
        bumpRouteOverlayRevision()
    }

    /// Promotes the standby plan into active (enforcing C-18 flight-rules lock when filed) and clears standby.
    public func promoteStandbyToActive() {
        guard activeFlightPlanRecord?.standby != nil else { return }
        activeFplEditingSlot = .active
        _ = applyFormAction(.promoteStandbyToActive)
        bumpRouteOverlayRevision()
    }

    /// Swaps active and standby plans (enforcing C-18 flight-rules lock when filed).
    public func swapActiveAndStandby() {
        guard activeFlightPlanRecord?.standby != nil else { return }
        _ = applyFormAction(.swapActiveAndStandby)
        bumpRouteOverlayRevision()
    }

    /// Discards the staged standby slot without modifying the active flight plan.
    public func discardStandby() {
        guard activeFlightPlanRecord?.standby != nil else { return }
        activeFplEditingSlot = .active
        _ = applyFormAction(.discardStandby)
        bumpRouteOverlayRevision()
    }

    // MARK: - Private Helpers

    private func ensureOrBuildAuthoritativeRecord(nowUnix: Int64) -> FlightPlanRecord {
        if let existing = activeFlightPlanRecord {
            return existing
        }
        if let draft = try? FplBridge.draftFromProfile(
            planId: UUID().uuidString,
            userId: activeUserId,
            vehicle: selectedUserVehicle,
            pilot: pilotProfile,
            nowUnix: nowUnix
        ) {
            return draft
        }
        let fallbackPlan = IcaoFlightPlan(
            aircraftId: .registration(selectedUserVehicle.identity.registration.isEmpty ? "N172SP" : selectedUserVehicle.identity.registration),
            flightRules: selectedUserVehicle.performance.defaultFlightRules,
            aircraftType: selectedUserVehicle.identity.aircraftType,
            wakeTurbulence: selectedUserVehicle.identity.wakeTurbulence,
            equipment10a: selectedUserVehicle.avionics.comNav,
            surveillance10b: selectedUserVehicle.avionics.surveillance,
            cruisingSpeed: selectedUserVehicle.performance.cruiseSpeed,
            cruisingLevel: selectedUserVehicle.performance.defaultLevel,
            routeRaw: ""
        )
        return FlightPlanRecord(
            id: UUID().uuidString,
            ownerUserId: activeUserId,
            aircraftId: selectedUserVehicle.id,
            plan: fallbackPlan,
            filing: .draft,
            createdAtUnix: nowUnix,
            updatedAtUnix: nowUnix
        )
    }

    /// Puts a loaded procedure into `route` and says which of its points have no position. Returns nil
    /// when it is not published any more.
    private func spliceProcedureIntent(
        _ intent: ProcedureIntent,
        kind: CifpProcedureKind,
        into route: inout FlightPlanState,
        using db: CifpProcedureDatabase
    ) -> (loaded: LoadedProcedureSelection, missingPointsNote: String?)? {
        guard let proc = db.procedures(forAirport: intent.airportIdent, kind: kind).first(where: {
            $0.procedureIdent.caseInsensitiveCompare(intent.procedureIdent) == .orderedSame
        }) else {
            return nil
        }
        let assembled = db.assembleProcedure(
            for: proc,
            runwayTransitionIdent: intent.runwayTransition,
            enrouteOrFeederTransitionIdent: intent.isVectorsToFinal ? nil : intent.enrouteTransition,
            isVectorsToFinal: intent.isVectorsToFinal,
            includeMissedApproach: intent.includeMissedApproach
        )
        guard !assembled.waypoints.isEmpty else { return nil }
        let spliced = CifpRustBridge.spliceProcedureWaypoints(
            currentWaypoints: route.waypoints,
            procedure: proc,
            rawLegs: assembled.waypoints,
            airportWaypoint: nil,
            keepsEnds: true
        )
        route = FlightPlanReducer.reduce(route, action: .setWaypoints(spliced.waypoints)).state
        let loaded = LoadedProcedureSelection(
            kind: proc.kind,
            airportIdent: proc.airportIdent,
            procedureIdent: proc.procedureIdent,
            humanTitle: proc.humanTitle,
            shortBadge: proc.shortBadge,
            runwayTransitionIdent: intent.runwayTransition,
            enrouteOrFeederTransitionIdent: intent.isVectorsToFinal ? nil : intent.enrouteTransition,
            isVectorsToFinal: assembled.isVectorsToFinal,
            includeMissedApproach: intent.includeMissedApproach,
            isPartial: assembled.isPartial,
            hasVectorLegs: assembled.hasVectorLegs,
            vtfFafIdent: assembled.vtfFafIdent,
            vtfFafLatDeg: assembled.vtfFafLatDeg,
            vtfFafLonDeg: assembled.vtfFafLonDeg,
            vtfInboundCourseTrueDeg: assembled.vtfInboundCourseTrueDeg
        )
        return (loaded, assembled.missingPointsNote)
    }

    private static func toProcedureIntent(_ sel: LoadedProcedureSelection) -> ProcedureIntent {
        ProcedureIntent(
            airportIdent: sel.airportIdent,
            procedureIdent: sel.procedureIdent,
            runwayTransition: sel.runwayTransitionIdent,
            enrouteTransition: sel.enrouteOrFeederTransitionIdent,
            isVectorsToFinal: sel.isVectorsToFinal,
            includeMissedApproach: sel.includeMissedApproach
        )
    }

    func computeTotalDistanceNm(waypoints: [FlightPlanWaypoint]) -> Double {
        let primary = waypoints.prefix(while: { !$0.isMissedApproach })
        let wps = primary.count >= 2 ? Array(primary) : waypoints
        guard wps.count >= 2 else { return 0.0 }
        let r = bodyParameters.renderRadiusMeters
        var sumM = 0.0
        for i in 1..<wps.count {
            sumM += RouteLegMetrics.between(
                lat1Deg: wps[i - 1].latitudeDeg,
                lon1Deg: wps[i - 1].longitudeDeg,
                lat2Deg: wps[i].latitudeDeg,
                lon2Deg: wps[i].longitudeDeg,
                radiusMeters: r
            ).distanceMeters
        }
        return sumM / 1_852.0
    }

    /// Files speed and level as planned. The time en route is estimated again when the flight has
    /// changed, and is otherwise left as it is, because the pilot may have entered it.
    func applyCruisePerf(
        into record: inout FlightPlanRecord, before: IcaoFlightPlan, distanceNm: Double, isAltitudeChosen: Bool = false
    ) {
        PlannedCruise(knots: plannedCruiseKtas, altitudeFt: plannedCruiseAltitudeFt)
            .write(into: &record.plan, isAltitudeChosen: isAltitudeChosen)
        if case let .filed(meta) = record.filing, record.plan.isSameFlight(as: meta.lastSyncedSnapshot) {
            // Going back to the flight that was filed also goes back to its time.
            if !record.plan.isSameFlight(as: before) { record.plan.totalEet = meta.lastSyncedSnapshot.totalEet }
        } else if !record.plan.isSameFlight(as: before) || record.plan.totalEet == nil {
            estimateTimeEnRoute(of: &record, distanceNm: distanceNm)
        }
    }

    /// Enters the still-air time until the planned one, which takes the winds into account, is known.
    func estimateTimeEnRoute(of record: inout FlightPlanRecord, distanceNm: Double) {
        guard let time = stillAirTime(distanceNm: distanceNm) else { return }
        record.plan.totalEet = time
        estimatedTimeEnRoute = (record.id, time)
    }

    private func stillAirTime(distanceNm: Double) -> DurationHm? {
        guard distanceNm > 0.1 else { return nil }
        let minutes = distanceNm / max(plannedCruiseKtas, 1) * 60
        return DurationHm(totalMinutes: UInt16(clamping: max(Int(minutes.rounded()), 1)))
    }

    /// Replaces an estimated time en route with the planned one. A time that the pilot entered stays,
    /// and so does the time of a flight as it was filed.
    func adoptPlannedTimeEnRoute(seconds: Double) {
        guard var record = authoritativePlanRecord, let entered = record.plan.totalEet else { return }
        if case let .filed(meta) = record.filing, record.plan.isSameFlight(as: meta.lastSyncedSnapshot) { return }
        // After a launch nothing says any more that a time was an estimate, except the time itself.
        let estimate = estimatedTimeEnRoute.flatMap { $0.planId == record.id ? $0.time : nil }
            ?? stillAirTime(distanceNm: computeTotalDistanceNm(waypoints: flightPlanWaypoints))
        let planned = DurationHm(totalMinutes: UInt16(clamping: max(Int((seconds / 60).rounded()), 1)))
        guard entered == estimate, planned != entered else { return }
        record.plan.totalEet = planned
        estimatedTimeEnRoute = (record.id, planned)
        commitAuthoritativePlan(record, recordUndo: false)
    }

    /// Takes over what an imported flight plan says besides its route, which is in the plan already.
    /// Both belong to one step, so one undo takes them back.
    func takeImportedFlight(_ flight: ImportedFlight, plannedBefore before: IcaoFlightPlan?) {
        guard let record = authoritativePlanRecord,
              let state = try? planForm(of: record),
              var updated = try? planForm(state, after: .takeImportedFlight(flight)).record else { return }
        applyCruiseFromIcaoPlan(updated.plan)
        applyCruisePerf(
            into: &updated, before: before ?? record.plan,
            distanceNm: computeTotalDistanceNm(waypoints: flightPlanWaypoints)
        )
        commitAuthoritativePlan(updated, recordUndo: false, precompiledActiveState: flightPlanState)
    }

    private func applyCruiseFromIcaoPlan(_ plan: IcaoFlightPlan) {
        guard let written = PlannedCruise(writtenIn: plan) else { return }
        plannedCruiseKtas = written.knots
        if let altitude = written.altitudeFt { plannedCruiseAltitudeFt = altitude }
    }

    /// The aerodrome that an edited route starts or ends at: the one from before when the text for it
    /// is still the same.
    private static func aerodrome(_ text: String?, before: AerodromeLocation?) -> AerodromeLocation? {
        before?.icaoString == text ? before : parseAerodromeLocation(text)
    }

    private static func parseAerodromeLocation(_ raw: String?) -> AerodromeLocation? {
        guard let trimmed = raw?.trimmingCharacters(in: .whitespacesAndNewlines).uppercased(),
              !trimmed.isEmpty else {
            return nil
        }
        if trimmed == "AFIL" { return .afil }
        if trimmed == "ZZZZ" { return .zzzz }
        if !FlightPlanRustBridge.isRefusedInFlightPlan(trimmed),
           let typed = FlightPlanRustBridge.parseCoordinate(trimmed, isEarth: true) {
            return .latLon(typed.isRouteText
                ? trimmed
                : FlightPlanRustBridge.icaoCoordinate(latDeg: typed.latitudeDeg, lonDeg: typed.longitudeDeg))
        }
        if trimmed.count >= 8 && trimmed.count <= 12 && trimmed.suffix(6).allSatisfy({ $0.isASCII && $0.isNumber }) {
            return .frd(trimmed)
        }
        return .airportIdentifier(trimmed)
    }
}
