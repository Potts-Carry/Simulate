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

        let resolved = resolveIcaoRouteToWaypoints(departure: dep, routeRaw: routeRaw, destination: dest)
        var wps = resolved.waypoints
        var depProc: LoadedProcedureSelection?
        var arrProc: LoadedProcedureSelection?
        var appProc: LoadedProcedureSelection?

        if slot == .active {
            let ext = record.navExtensions
            if let db = activeCifpDatabase {
                if let intent = ext.sid {
                    let applied = spliceProcedureIntent(intent, kind: .sid, onto: wps, using: db)
                    wps = applied.waypoints
                    depProc = applied.selection
                }
                if let intent = ext.star {
                    let applied = spliceProcedureIntent(intent, kind: .star, onto: wps, using: db)
                    wps = applied.waypoints
                    arrProc = applied.selection
                }
                if let intent = ext.approach {
                    let applied = spliceProcedureIntent(intent, kind: .approach, onto: wps, using: db)
                    wps = applied.waypoints
                    appProc = applied.selection
                }
            }
            if !ext.waypointOverrides.isEmpty {
                wps = applyWaypointOverrides(ext.waypointOverrides, onto: wps)
            }
        }

        let distanceNm = computeTotalDistanceNm(waypoints: wps)
        let ktas = max(Self.approxKnots(from: speed), 1.0)
        _ = level
        let eteMins: Int? = distanceNm > 0.01 ? max(Int((distanceNm / ktas * 60.0).rounded()), 1) : nil
        let fuelGal: Double? = (eteMins != nil && plannedFuelFlowGph > 0.0)
            ? (Double(eteMins ?? 0) / 60.0) * plannedFuelFlowGph
            : nil

        return CompiledRoute(
            slot: slot,
            waypoints: wps,
            unresolvedTokens: resolved.unresolved,
            expandedNote: resolved.expandedNote,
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
            authoritativeUndoStack.append(prev)
            if authoritativeUndoStack.count > 50 {
                authoritativeUndoStack.removeFirst(authoritativeUndoStack.count - 50)
            }
            authoritativeRedoStack.removeAll()
        }

        let isSameRecord = authoritativePlanRecord?.id == updated.id
        let previousRouteSummary = flightPlanRouteSummary

        authoritativePlanRecord = updated
        activeFlightPlanRecordId = updated.id
        try? saveFlightPlanRecord(updated)
        if !isSameRecord { rememberOpenPlan(id: updated.id) }

        let compiledRaw = compileFlightPlan(record: updated)
        let activeRoute: CompiledRoute
        let nextState: FlightPlanState

        if let pre = precompiledActiveState {
            let activeDistance = computeTotalDistanceNm(waypoints: pre.waypoints)
            let ktas = max(Self.approxKnots(from: updated.plan.cruisingSpeed), 1.0)
            let eteMins: Int? = activeDistance > 0.01 ? max(Int((activeDistance / ktas * 60.0).rounded()), 1) : nil
            let fuelGal: Double? = (eteMins != nil && plannedFuelFlowGph > 0.0)
                ? (Double(eteMins ?? 0) / 60.0) * plannedFuelFlowGph
                : nil
            activeRoute = CompiledRoute(
                slot: .active,
                waypoints: pre.waypoints,
                unresolvedTokens: [],
                expandedNote: nil,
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
            let previousActiveKey: String? = (keepRuntime
                && activeWaypointIndex >= 0
                && activeWaypointIndex < flightPlanWaypoints.count)
                ? (flightPlanWaypoints[activeWaypointIndex].icaoDefinition ?? flightPlanWaypoints[activeWaypointIndex].ident)
                : nil

            var activeWps = activeRoute.waypoints
            let preferredIdx: Int
            let hasActiveDto = flightPlanState.directToOrigin != nil
                || flightPlanState.directToInterceptDeg != nil
                || (activeDirectToWaypointId != nil && flightPlanState.activeWaypoint?.id == activeDirectToWaypointId)
            if !keepRuntime {
                activeDirectToWaypointId = nil
            }
            if keepRuntime,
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
            } else if let previousActiveKey,
                      let matchedIdx = activeWps.firstIndex(where: { ($0.icaoDefinition ?? $0.ident) == previousActiveKey }) {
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
                directToOrigin: keepRuntime ? flightPlanState.directToOrigin : nil,
                directToInterceptDeg: keepRuntime ? flightPlanState.directToInterceptDeg : nil,
                sequencingSuspended: keepRuntime ? flightPlanState.sequencingSuspended : false,
                activeHold: keepRuntime ? flightPlanState.activeHold : nil,
                parallelOffsetNm: keepRuntime ? flightPlanState.parallelOffsetNm : 0.0,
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
        activeRouteUnresolvedTokens = activeRoute.unresolvedTokens
        standbyPreviewWaypoints = compiledRaw.standby?.waypoints ?? []
        standbyUnresolvedTokens = compiledRaw.standby?.unresolvedTokens ?? []
        applyCruiseFromIcaoPlan(updated.plan)
        syncFlightPlanToSession()
        if flightPlanRouteSummary != previousRouteSummary {
            evaluatePanelRouteChangePrompt()
        }
        if activePlanHasUnfiledLocalChanges || activeCockpitFplPrompt != nil {
            evaluateCockpitFplPhasePrompts()
        }
    }

    /// Converts a reduced `FlightPlanState` from map/FPL actions into an authoritative `FlightPlanRecord` commit.
    internal func commitPlanFromReducedState(_ state: FlightPlanState, recordUndo: Bool) {
        let nowUnix = Int64(Date().timeIntervalSince1970)
        var record = ensureOrBuildAuthoritativeRecord(nowUnix: nowUnix)
        let before = record.plan
        let formatted = FlightPlanRustBridge.formatIcaoRoute(
            waypoints: state.waypoints,
            depProc: state.activeDepartureProcedure,
            arrProc: state.activeArrivalProcedure
        )
        record.plan.departure = Self.parseAerodromeLocation(formatted.departure)
        record.plan.destination = Self.parseAerodromeLocation(formatted.destination)
        record.plan.routeRaw = state.waypoints.isEmpty ? "" : formatted.routeRaw
        applyCruisePerf(into: &record, before: before, distanceNm: computeTotalDistanceNm(waypoints: state.waypoints))

        record.navExtensions.destinationRunway = state.destinationRunway
        record.navExtensions.sid = state.activeDepartureProcedure.map(Self.toProcedureIntent)
        record.navExtensions.star = state.activeArrivalProcedure.map(Self.toProcedureIntent)
        record.navExtensions.approach = state.activeApproachProcedure.map(Self.toProcedureIntent)
        record.navExtensions.waypointOverrides = Self.extractWaypointOverrides(from: state.waypoints)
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
              let reduced = try? FplBridge.planFormReduce(state, action: action, nowUnix: nowUnix) else {
            return nil
        }
        commitAuthoritativePlan(reduced.record, recordUndo: true, preserveRuntimeActiveId: true)
        return reduced
    }

    /// Replaces waypoints for `slot`, formatting back to canonical ICAO Item 15 text on `authoritativePlanRecord`.
    public func mutateSlot(_ slot: PlanSlotId, waypoints: [FlightPlanWaypoint]) {
        let nowUnix = Int64(Date().timeIntervalSince1970)
        var record = ensureOrBuildAuthoritativeRecord(nowUnix: nowUnix)
        let formatted = FlightPlanRustBridge.formatIcaoRoute(waypoints: waypoints)

        switch slot {
        case .active:
            record.plan.departure = Self.parseAerodromeLocation(formatted.departure)
            record.plan.destination = Self.parseAerodromeLocation(formatted.destination)
            record.plan.routeRaw = waypoints.isEmpty ? "" : formatted.routeRaw
            record.navExtensions.waypointOverrides = Self.extractWaypointOverrides(from: waypoints)
        case .standby:
            var slotObj = record.standby ?? StandbyPlanSlot(
                plan: record.plan,
                source: .pilotDraft,
                label: "Standby Route",
                note: nil,
                updatedAtUnix: nowUnix
            )
            slotObj.plan.departure = Self.parseAerodromeLocation(formatted.departure)
            slotObj.plan.destination = Self.parseAerodromeLocation(formatted.destination)
            slotObj.plan.routeRaw = formatted.routeRaw
            slotObj.updatedAtUnix = nowUnix
            record.standby = slotObj
            showStandbyOnMap = !waypoints.isEmpty
        case .alternate1:
            let dest = Self.parseAerodromeLocation(formatted.destination)
                ?? record.plan.alternate1
                ?? record.alternate1Route?.destination
            guard let dest else { return }
            record.plan.alternate1 = dest
            record.alternate1Route = AlternateRoutePlan(
                destination: dest,
                routeRaw: formatted.routeRaw,
                cruisingLevel: record.alternate1Route?.cruisingLevel,
                cruisingSpeed: record.alternate1Route?.cruisingSpeed
            )
            showAlternatesOnMap = true
        case .alternate2:
            let dest = Self.parseAerodromeLocation(formatted.destination)
                ?? record.plan.alternate2
                ?? record.alternate2Route?.destination
            guard let dest else { return }
            record.plan.alternate2 = dest
            record.alternate2Route = AlternateRoutePlan(
                destination: dest,
                routeRaw: formatted.routeRaw,
                cruisingLevel: record.alternate2Route?.cruisingLevel,
                cruisingSpeed: record.alternate2Route?.cruisingSpeed
            )
            showAlternatesOnMap = true
        }
        record.updatedAtUnix = nowUnix
        commitAuthoritativePlan(record, recordUndo: true, preserveRuntimeActiveId: true)
    }

    /// Resolves and inserts `tokens` into `slot` (appending when `index` is `nil`).
    public func appendTokens(_ tokens: [String], to slot: PlanSlotId, at index: Int? = nil) {
        let base = waypoints(for: slot)
        let depHint: String?
        let destHint: String?
        if slot == .alternate1 || slot == .alternate2 {
            depHint = authoritativePlanRecord?.plan.destination?.icaoString
            destHint = nil
        } else {
            depHint = nil
            destHint = nil
        }
        if let index, index >= 0, index < base.count {
            let prefix = Array(base[..<index])
            let suffix = Array(base[index...])
            let res = resolveRouteTokensInternal(tokens, onto: prefix, departureHint: depHint, destinationHint: destHint)
            mutateSlot(slot, waypoints: res.updated + suffix)
            if slot == .standby {
                standbyUnresolvedTokens = res.unresolved
            } else if slot == .active {
                activeRouteUnresolvedTokens = res.unresolved
            }
        } else {
            let res = resolveRouteTokensInternal(tokens, onto: base, departureHint: depHint, destinationHint: destHint)
            mutateSlot(slot, waypoints: res.updated)
            if slot == .standby {
                standbyUnresolvedTokens = res.unresolved
            } else if slot == .active {
                activeRouteUnresolvedTokens = res.unresolved
            }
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
            fromPpos = Self.formatIcaoPpos(latDeg: lat, lonDeg: lon)
        } else {
            fromPpos = nil
        }
        _ = applyFormAction(.divertToAlternate(slot, fromPpos: fromPpos))
        showStandbyOnMap = true
        bumpRouteOverlayRevision()
    }

    /// Formats WGS-84 coordinates as compact ICAO `DDMM[N|S]DDDMM[E|W]` (e.g. `"4041N07410W"`).
    public static func formatIcaoPpos(latDeg: Double, lonDeg: Double) -> String {
        let clampedLat = min(max(latDeg, -90.0), 90.0)
        let clampedLon = min(max(lonDeg, -180.0), 180.0)
        let latHemi = clampedLat >= 0.0 ? "N" : "S"
        let lonHemi = clampedLon >= 0.0 ? "E" : "W"
        let latTotalMin = Int((abs(clampedLat) * 60.0).rounded())
        let lonTotalMin = Int((abs(clampedLon) * 60.0).rounded())
        return String(
            format: "%02d%02d%@%03d%02d%@",
            latTotalMin / 60,
            latTotalMin % 60,
            latHemi,
            lonTotalMin / 60,
            lonTotalMin % 60,
            lonHemi
        )
    }

    /// True when `record` is filed and carries unfiled local operational changes vs. its synced snapshot.
    public func hasUnfiledLocalChanges(for record: FlightPlanRecord) -> Bool {
        (try? FplBridge.planFormInit(record: record, authGate: authSessionGate))?.hasUnfiledLocalChanges ?? false
    }

    /// True when the active flight plan record is filed and has unfiled local operational changes.
    public var activePlanHasUnfiledLocalChanges: Bool {
        guard let record = activeFlightPlanRecord else { return false }
        return hasUnfiledLocalChanges(for: record)
    }

    /// Concise diff summary between the active plan's last synced filed snapshot and current local edits.
    public var activePlanFiledDiffSummary: [String] {
        guard let record = activeFlightPlanRecord else { return [] }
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
    }

    /// Updates cruise speed, level, and EET on `authoritativePlanRecord`.
    public func syncCruisePerformanceToActiveRecord() {
        guard primaryBody == .earth, var record = authoritativePlanRecord else { return }
        applyCruisePerf(into: &record, before: record.plan, distanceNm: totalFlightPlanDistanceNm)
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

    /// Replaces standby waypoints (convenience wrapper over `mutateSlot(.standby, waypoints:)`).
    public func updateStandbyWaypoints(_ waypoints: [FlightPlanWaypoint]) {
        mutateSlot(.standby, waypoints: waypoints)
    }

    /// Resolves and inserts `tokens` into standby (convenience wrapper over `appendTokens(_:to:at:)`).
    public func appendTokensToStandby(_ tokens: [String], at index: Int? = nil) {
        appendTokens(tokens, to: .standby, at: index)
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

    // MARK: - Complete ICAO Item 15 Route Resolution

    /// Resolves an ICAO flight-plan triple `(departure, routeRaw, destination)` into ordered waypoints,
    /// preserving canonical FRD, crossing-radial, ICAO/ARINC coordinate, speed/level, and modifier tokens.
    public func resolveIcaoRouteToWaypoints(
        departure: String?,
        routeRaw: String,
        destination: String?
    ) -> (waypoints: [FlightPlanWaypoint], unresolved: [String], expandedNote: String?) {
        var rawTokens: [String] = []
        let depTrim = departure?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !depTrim.isEmpty && depTrim.uppercased() != "ZZZZ" && depTrim.uppercased() != "AFIL" {
            rawTokens.append(depTrim)
        }
        rawTokens.append(contentsOf: routeRaw.split(whereSeparator: { $0.isWhitespace }).map(String.init))
        let destTrim = destination?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !destTrim.isEmpty && destTrim.uppercased() != "ZZZZ" && destTrim.uppercased() != "AFIL" {
            rawTokens.append(destTrim)
        }
        let result = resolveRouteTokensInternal(
            rawTokens,
            onto: [],
            departureHint: depTrim.isEmpty ? nil : depTrim.uppercased(),
            destinationHint: destTrim.isEmpty ? nil : destTrim.uppercased()
        )
        return (result.updated, result.unresolved, result.expandedNote)
    }

    internal func resolveRouteTokensInternal(
        _ rawTokens: [String],
        onto existing: [FlightPlanWaypoint],
        departureHint: String?,
        destinationHint: String?
    ) -> (updated: [FlightPlanWaypoint], unresolved: [String], expandedNote: String?) {
        let flatTokens = CifpRustBridge.tokenizeRouteTokens(rawTokens)
        var updated = existing
        var unresolved: [String] = []
        var expandedSummaries: [String] = []
        var pendingModifier: String?
        let cifpDb = activeCifpDatabase

        var idx = 0
        while idx < flatTokens.count {
            let rawToken = flatTokens[idx]
            let altSplit = RouteAsciiInput.splitWaypointAndAltitude(rawToken)
            let tokenBody = altSplit.baseIdent
            let parsedToken = (try? FplBridge.parseIcaoRoute(tokenBody))?.tokens.first

            if let parsedToken {
                switch parsedToken {
                case .direct:
                    pendingModifier = appendModifier(pendingModifier, "DCT")
                    idx += 1
                    continue
                case .flightRuleChange, .stay:
                    let mod = parsedToken.canonical
                    if !updated.isEmpty {
                        let lastIdx = updated.count - 1
                        updated[lastIdx].routeModifier = appendModifier(updated[lastIdx].routeModifier, mod)
                    } else {
                        pendingModifier = appendModifier(pendingModifier, mod)
                    }
                    idx += 1
                    continue
                default:
                    break
                }
            } else if tokenBody.uppercased() == "DCT" {
                pendingModifier = appendModifier(pendingModifier, "DCT")
                idx += 1
                continue
            }

            if let db = cifpDb,
               let entryWp = updated.last,
               idx + 1 < flatTokens.count,
               db.lookupAirway(tokenBody) != nil {
                let nextRaw = flatTokens[idx + 1]
                let nextAltSplit = RouteAsciiInput.splitWaypointAndAltitude(nextRaw)
                let nextParsed = (try? FplBridge.parseIcaoRoute(nextAltSplit.baseIdent))?.tokens.first
                let nextIsAirway = db.lookupAirway(nextAltSplit.baseIdent) != nil

                if nextIsAirway,
                   let junction = db.findAirwayJunction(
                       airwayA: tokenBody,
                       airwayB: nextAltSplit.baseIdent,
                       near: (entryWp.latitudeDeg, entryWp.longitudeDeg)
                   ),
                   let expanded = db.expandAirway(routeIdent: tokenBody, from: entryWp.ident, to: junction, includeEntry: false),
                   !expanded.isEmpty {
                    let enriched = expanded.map { enrichCifpWaypoint($0) }
                    updated.append(contentsOf: enriched)
                    expandedSummaries.append("\(tokenBody) (\(enriched.count) fixes → \(junction))")
                    pendingModifier = nil
                    idx += 1
                    continue
                }

                let exitParts = extractBasePointAndSlc(parsed: nextParsed, fallback: nextAltSplit.baseIdent)
                if let expanded = db.expandAirway(routeIdent: tokenBody, from: entryWp.ident, to: exitParts.baseIdent, includeEntry: false),
                   !expanded.isEmpty {
                    var enriched = expanded.map { enrichCifpWaypoint($0) }
                    if let lastIdx = enriched.indices.last {
                        if let slc = exitParts.speedLevelChange {
                            enriched[lastIdx].speedLevelChange = slc
                        }
                        if let alt = nextAltSplit.constraint {
                            enriched[lastIdx].altitudeConstraint = alt
                            enriched[lastIdx].altitudeConstraintTag = alt.conciseLabel
                            recordPanelWaypointMetadata(enriched[lastIdx])
                        }
                    }
                    updated.append(contentsOf: enriched)
                    expandedSummaries.append("\(tokenBody) (\(enriched.count) fixes → \(exitParts.baseIdent))")
                    pendingModifier = nil
                    idx += 2
                    continue
                }
            }

            if let db = cifpDb {
                let depCode = departureHint ?? updated.first(where: { $0.kind == .airport })?.ident
                if let depCode,
                   let sidMatch = db.procedures(forAirport: depCode, kind: .sid).first(where: {
                       $0.procedureIdent.caseInsensitiveCompare(tokenBody) == .orderedSame
                   }) {
                    let nextCandidate = (idx + 1 < flatTokens.count) ? flatTokens[idx + 1].uppercased() : nil
                    let validTrans = nextCandidate.flatMap { cand in
                        sidMatch.enrouteOrFeederTransitions.first { $0.ident.uppercased() == cand }?.ident
                    }
                    let assembled = db.assembleProcedure(for: sidMatch, enrouteOrFeederTransitionIdent: validTrans)
                    if !assembled.waypoints.isEmpty {
                        let spliced = CifpRustBridge.spliceProcedureWaypoints(
                            currentWaypoints: updated,
                            procedure: sidMatch,
                            rawLegs: assembled.waypoints,
                            airportWaypoint: nil
                        )
                        updated = spliced.waypoints
                        expandedSummaries.append("SID \(sidMatch.procedureIdent)")
                        pendingModifier = nil
                        idx += (validTrans != nil ? 2 : 1)
                        continue
                    }
                }
                if let destCode = destinationHint,
                   let starMatch = db.procedures(forAirport: destCode, kind: .star).first(where: {
                       $0.procedureIdent.caseInsensitiveCompare(tokenBody) == .orderedSame
                   }) {
                    let prevIdent = updated.last?.ident.uppercased()
                    let validTrans = prevIdent.flatMap { prev in
                        starMatch.enrouteOrFeederTransitions.first { $0.ident.uppercased() == prev }?.ident
                    }
                    let assembled = db.assembleProcedure(for: starMatch, enrouteOrFeederTransitionIdent: validTrans)
                    if !assembled.waypoints.isEmpty {
                        let spliced = CifpRustBridge.spliceProcedureWaypoints(
                            currentWaypoints: updated,
                            procedure: starMatch,
                            rawLegs: assembled.waypoints,
                            airportWaypoint: nil
                        )
                        updated = spliced.waypoints
                        expandedSummaries.append("STAR \(starMatch.procedureIdent)")
                        pendingModifier = nil
                        idx += 1
                        continue
                    }
                }
            }

            let ref = updated.last
            if var wp = resolveParsedPointToken(
                rawToken: rawToken,
                baseBody: tokenBody,
                parsed: parsedToken,
                altitudeConstraint: altSplit.constraint,
                near: ref
            ) {
                if let mod = pendingModifier {
                    wp.routeModifier = appendModifier(wp.routeModifier, mod)
                    pendingModifier = nil
                }
                let prevKey = updated.last?.icaoDefinition ?? updated.last?.ident
                let nextKey = wp.icaoDefinition ?? wp.ident
                if prevKey != nextKey {
                    updated.append(wp)
                }
            } else {
                unresolved.append(rawToken)
            }
            idx += 1
        }

        let note = expandedSummaries.isEmpty ? nil : "Expanded " + expandedSummaries.joined(separator: ", ")
        return (updated, unresolved, note)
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

    private func resolveParsedPointToken(
        rawToken: String,
        baseBody: String,
        parsed: ParsedIcaoRouteToken?,
        altitudeConstraint: WaypointAltitudeConstraint?,
        near reference: FlightPlanWaypoint?
    ) -> FlightPlanWaypoint? {
        guard let parsed else {
            return resolveSingleWaypointToken(rawToken, near: reference)
        }
        let parts = extractBasePointAndSlc(parsed: parsed, fallback: baseBody)
        guard var wp = resolveSingleWaypointToken(parts.baseIdent, near: reference) else {
            return nil
        }
        if parts.preservesIcaoDefinition || (wp.kind == .coordinate && wp.region == "COORD") {
            wp.ident = parts.baseIdent
            wp.icaoDefinition = parts.baseIdent
        }
        if let slc = parts.speedLevelChange {
            wp.speedLevelChange = slc
        }
        if let alt = altitudeConstraint {
            wp.altitudeConstraint = alt
            wp.altitudeConstraintTag = alt.conciseLabel
            recordPanelWaypointMetadata(wp)
        }
        return wp
    }

    private func extractBasePointAndSlc(
        parsed: ParsedIcaoRouteToken?,
        fallback: String
    ) -> (baseIdent: String, speedLevelChange: String?, preservesIcaoDefinition: Bool) {
        guard let parsed else {
            return (fallback, nil, false)
        }
        switch parsed {
        case let .speedLevelChange(point, speed, level):
            let inner = extractBasePointAndSlc(parsed: point, fallback: point.canonical)
            return (inner.baseIdent, "\(speed.icaoString)\(level.icaoString)", inner.preservesIcaoDefinition)
        case let .cruiseClimb(point, speed, lowerLevel, upperLevel):
            let inner = extractBasePointAndSlc(parsed: point, fallback: point.canonical)
            let upper = upperLevel?.icaoString ?? "PLUS"
            return (inner.baseIdent, "C/\(speed.icaoString)\(lowerLevel.icaoString)\(upper)", inner.preservesIcaoDefinition)
        case .frd, .crossingRadials, .latLonDegMin, .latLonOptMin, .latLonDms:
            return (parsed.canonical, nil, true)
        default:
            return (parsed.canonical, nil, false)
        }
    }

    private func spliceProcedureIntent(
        _ intent: ProcedureIntent,
        kind: CifpProcedureKind,
        onto waypoints: [FlightPlanWaypoint],
        using db: CifpProcedureDatabase
    ) -> (waypoints: [FlightPlanWaypoint], selection: LoadedProcedureSelection?) {
        guard let proc = db.procedures(forAirport: intent.airportIdent, kind: kind).first(where: {
            $0.procedureIdent.caseInsensitiveCompare(intent.procedureIdent) == .orderedSame
        }) else {
            return (waypoints, nil)
        }
        let assembled = db.assembleProcedure(
            for: proc,
            runwayTransitionIdent: intent.runwayTransition,
            enrouteOrFeederTransitionIdent: intent.isVectorsToFinal ? nil : intent.enrouteTransition,
            isVectorsToFinal: intent.isVectorsToFinal,
            includeMissedApproach: intent.includeMissedApproach
        )
        guard !assembled.waypoints.isEmpty else { return (waypoints, nil) }
        let spliced = CifpRustBridge.spliceProcedureWaypoints(
            currentWaypoints: waypoints,
            procedure: proc,
            rawLegs: assembled.waypoints,
            airportWaypoint: nil
        )
        let sel = LoadedProcedureSelection(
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
        return (spliced.waypoints, sel)
    }

    private func applyWaypointOverrides(
        _ overrides: [WaypointNavOverride],
        onto waypoints: [FlightPlanWaypoint]
    ) -> [FlightPlanWaypoint] {
        var result = waypoints
        for ov in overrides {
            let key = ov.ident.uppercased()
            guard let idx = result.firstIndex(where: { ($0.icaoDefinition ?? $0.ident).uppercased() == key }) else {
                continue
            }
            if let altRaw = ov.altitudeConstraintRaw,
               let parsed = WaypointAltitudeConstraint.parse(altRaw) {
                result[idx].altitudeConstraint = parsed
                if result[idx].altitudeConstraintTag.isEmpty {
                    result[idx].altitudeConstraintTag = parsed.conciseLabel
                }
            }
            if ov.flyOver {
                result[idx].turnType = .flyOver
            }
            if let dirRaw = ov.turnDirection, let dir = WaypointTurnDirection(rawValue: dirRaw) {
                result[idx].turnDirection = dir
            }
        }
        return result
    }

    private static func extractWaypointOverrides(from waypoints: [FlightPlanWaypoint]) -> [WaypointNavOverride] {
        waypoints.compactMap { wp in
            let hasAlt = wp.altitudeConstraint.isAssigned
            let flyOver = wp.turnType == .flyOver
            let hasDir = wp.turnDirection != .auto
            guard hasAlt || flyOver || hasDir else { return nil }
            return WaypointNavOverride(
                ident: wp.icaoDefinition ?? wp.ident,
                altitudeConstraintRaw: hasAlt ? wp.altitudeConstraint.conciseLabel : nil,
                flyOver: flyOver,
                turnDirection: hasDir ? wp.turnDirection.rawValue : nil
            )
        }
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

    private func appendModifier(_ existing: String?, _ addition: String) -> String {
        guard let existing = existing?.trimmingCharacters(in: .whitespacesAndNewlines), !existing.isEmpty else {
            return addition
        }
        let tokens = existing.split(whereSeparator: { $0.isWhitespace }).map(String.init)
        if tokens.last == addition {
            return existing
        }
        return "\(existing) \(addition)"
    }

    /// Files speed and level as planned. The time en route is estimated again when the flight has
    /// changed, and is otherwise left as it is, because the pilot may have entered it.
    private func applyCruisePerf(into record: inout FlightPlanRecord, before: IcaoFlightPlan, distanceNm: Double) {
        record.plan.cruisingSpeed = .knots(UInt16(clamping: max(Int(plannedCruiseKtas.rounded()), 1)))
        let altFt = max(plannedCruiseAltitudeFt, 0)
        if altFt >= 18_000 {
            record.plan.cruisingLevel = .flightLevel(UInt16(clamping: altFt / 100))
        } else if altFt > 0 {
            record.plan.cruisingLevel = .altitudeHundredsFt(UInt16(clamping: max(altFt / 100, 1)))
        }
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

    private func applyCruiseFromIcaoPlan(_ plan: IcaoFlightPlan) {
        plannedCruiseKtas = Self.approxKnots(from: plan.cruisingSpeed)
        switch plan.cruisingLevel {
        case let .altitudeHundredsFt(h), let .flightLevel(h), let .vfrAltitudeHundredsFt(h):
            plannedCruiseAltitudeFt = Int(h) * 100
        case let .metricTens(m), let .standardMetricTens(m):
            plannedCruiseAltitudeFt = Int((Double(m) * 32.8084).rounded())
        case .vfr:
            break
        }
    }

    private static func approxKnots(from speed: CruisingSpeed) -> Double {
        switch speed {
        case let .knots(kt): return Double(kt)
        case let .kilometersPerHour(kph): return (Double(kph) / 1.852).rounded()
        case let .mach(mach): return Double(mach) * 5.76
        }
    }

    private static func parseAerodromeLocation(_ raw: String?) -> AerodromeLocation? {
        guard let trimmed = raw?.trimmingCharacters(in: .whitespacesAndNewlines).uppercased(),
              !trimmed.isEmpty else {
            return nil
        }
        if trimmed == "AFIL" { return .afil }
        if trimmed == "ZZZZ" { return .zzzz }
        if RouteAsciiInput.parseCoordinate(trimmed) != nil {
            return .latLon(trimmed)
        }
        if trimmed.count >= 8 && trimmed.count <= 12 && trimmed.suffix(6).allSatisfy({ $0.isASCII && $0.isNumber }) {
            return .frd(trimmed)
        }
        return .airportIdentifier(trimmed)
    }
}
