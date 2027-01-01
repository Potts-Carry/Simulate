import Foundation

extension FlightDeckController {
    /// A read-only preview avoids database lookups on every identical poll. All
    /// plan reads and the final commit share one synchronous main-actor turn.
    @discardableResult
    func applyPanelDecision(
        from status: PanelAndSurveillanceStatus, manual: Bool,
        answer: String? = nil, now: UInt64 = RecordingInstant.sessionNowMs
    ) -> PanelSyncDecision.Action? {
        let connected = isGarminAccessoryConnected || isConnextConnected
            || (status.panelAuthenticated && sourceMode == .connextLiveTcp)
        let automatic = autoSyncPanelRoute && connected && !isPreviewingTrack && celestialBody.isEarthWgs84
        guard manual || automatic || waitingForPanel else { return nil }
        let rx = status.panelRouteRxCount &+ status.panelActiveLegRxCount
        let revision = routeRevision
        let local = flightPlanWaypoints
        let aside = panelSetAside
        var options: [String: Any] = [
            "rx": rx, "revision": status.panelRevision, "gaps": panelTransfer.gaps,
            "now_ms": now, "preview": true,
        ]
        if let answer { options["answer"] = answer }
        guard let preview = panelDecision(
            local: local, history: aside, manual: manual, automatic: automatic, options: options
        ) else { return nil }
        let resolved = preview.action == .load ? resolvePanelRoute(status) : []
        guard revision == routeRevision, local == flightPlanWaypoints, aside == panelSetAside else {
            return applyPanelDecision(from: status, manual: manual, answer: answer)
        }
        options["preview"] = false
        guard let decision = panelDecision(
            local: local, history: aside, manual: manual, automatic: automatic, resolved: resolved, options: options
        ) else { return nil }
        if decision.action == .retry {
            lastPanelSyncRx = nil
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.refreshPanelAndSurveillanceStatus(includeDiscovery: false)
                if manual || (answer != nil && self.panelChoice) {
                    self.applyPanelDecision(from: self.panelStatus, manual: manual, answer: answer)
                }
            }
            return .retry
        }
        lastPanelSyncRx = status.panelRevision
        recordingRouteCause = manual ? "panel_manual" : "panel_auto"
        defer { recordingRouteCause = "local" }
        applyPanelAction(decision, status: status, resolved: resolved, sources: local + aside, manual: manual)
        return decision.action
    }

    private func applyPanelAction(
        _ decision: PanelSyncDecision, status: PanelAndSurveillanceStatus,
        resolved: [FlightPlanWaypoint], sources: [FlightPlanWaypoint], manual: Bool
    ) {
        if decision.action == .waiting || decision.action == .choice {
            panelTransfer.waiting = true
            panelTransfer.choice = decision.action == .choice
            panelTransfer.available = decision.available == true
            panelSyncNote = "Waiting for panel"
            return
        }
        let wasWaiting = waitingForPanel
        endPanelWait()
        defer {
            if wasWaiting, panelComparison == nil { comparePanelRoute() }
        }
        switch decision.action {
        case .kept:
            comparePanelRoute()
            panelSyncNote = "Kept your route."
        case .confirmed:
            comparePanelRoute()
            panelMatchNote("Panel confirmed route (\(flightPlanRouteSummary))")
        case .clear:
            guard !flightPlanWaypoints.isEmpty else { return }
            cancelPanelSend()
            let undo = PanelTransferState.Clear(state: flightPlanState, aside: panelSetAside, gaps: panelTransfer.gaps)
            procedurePreview = nil
            verticalProfileTerrainSamples = []
            guard applyFlightPlanAction(.clearAll) else { return }
            comparePanelRoute(resolved: [])
            panelTransfer.clear = undo
            updateSetAside(decision, sources: sources)
            panelSyncNote = "Panel cleared active flight plan."
        case .emptyAirborne:
            panelSyncNote = "Panel has no flight plan"
        case .empty:
            panelSyncNote = "Panel has no active flight plan."
        case .load, .seed:
            applyPanelRows(decision, status: status, resolved: resolved, sources: sources, manual: manual)
        case .activate:
            if let index = decision.index {
                _ = applyFlightPlanAction(.activateLegAtIndex(index), recordUndo: false)
            }
            if let line = status.panelGuidance.text { panelSyncNote = line }
            return
        case .keep:
            if let line = status.panelGuidance.text { panelSyncNote = line }
            return
        case .waiting, .choice, .retry:
            return
        }
        if !manual, panelSyncNote != status.panelGuidance.text { publishAutoSyncBanner(panelSyncNote) }
    }

    func resolvePanelRoute(_ status: PanelAndSurveillanceStatus) -> [FlightPlanWaypoint] {
        var resolved: [FlightPlanWaypoint] = []
        for item in status.panelWaypoints {
            var wp = resolvePanelWaypointItem(
                ident: item.ident, latitudeDeg: item.latitudeDeg, longitudeDeg: item.longitudeDeg,
                hasCoords: item.hasCoords, near: resolved.last
            )
            if let raw = item.altitudeConstraintRaw, let alt = WaypointAltitudeConstraint.parse(raw) {
                wp.altitudeConstraint = alt
                wp.altitudeConstraintTag = alt.conciseLabel
            }
            resolved.append(wp)
        }
        return resolved
    }

    private func updateSetAside(_ decision: PanelSyncDecision, sources: [FlightPlanWaypoint]) {
        guard let aside = decision.aside, let gaps = decision.gaps, gaps.count == aside.count,
              aside.allSatisfy(sources.indices.contains) else { return }
        saveSetAside(aside.map { sources[$0] }, gaps: gaps)
    }

    private func applyPanelRows(
        _ decision: PanelSyncDecision, status: PanelAndSurveillanceStatus,
        resolved: [FlightPlanWaypoint], sources: [FlightPlanWaypoint], manual: Bool
    ) {
        var route: [FlightPlanWaypoint] = []
        if decision.action == .seed, let target = status.panelGuidance.to {
            route.append(resolvePanelWaypointItem(
                ident: target.ident, latitudeDeg: target.lat, longitudeDeg: target.lon, near: nil
            ))
        } else {
            guard let rows = decision.panels, let retained = decision.sources, let altitude = decision.localAltitude,
                  let labels = decision.labels, rows.count == retained.count, altitude.count == rows.count,
                  labels.count == resolved.count else { return }
            var panel = resolved
            hydratePublishedCifpMetadataFromPanel(status: status, waypoints: &panel)
            for (index, item) in rows.enumerated() {
                if let source = retained[index], sources.indices.contains(source) {
                    var wp = sources[source]
                    if !altitude[index], let item, panel.indices.contains(item) {
                        wp.altitudeConstraint = panel[item].altitudeConstraint
                        wp.altitudeConstraintTag = panel[item].altitudeConstraintTag
                    }
                    route.append(wp)
                } else if let item, panel.indices.contains(item) {
                    var wp = panel[item]
                    if let label = labels[item] {
                        wp.ident = label.ident
                        wp.name = label.name
                    }
                    route.append(wp)
                } else { return }
            }
        }
        guard !route.isEmpty else { return }
        let unshown = unshownRouteEdit
        panelTransfer.clear = nil
        cancelPanelSend()
        _ = applyFlightPlanAction(.setWaypoints(
            route, destinationRunway: nil, preferredActiveId: nil, preferredActiveIndex: decision.index,
            resetProcedures: false
        ))
        updateSetAside(decision, sources: sources)
        comparePanelRoute(resolved: decision.action == .load ? resolved : nil)
        if manual {
            panelSyncNote = "Imported \(route.count) wpts from panel (\(flightPlanRouteSummary))"
        } else {
            unshownRouteEdit = unshown
            if let guidance = status.panelGuidance.text, decision.action == .seed || panelComparison?.same == true {
                panelSyncNote = guidance
            } else {
                panelMatchNote("Synced \(route.count) wpts from the panel (\(flightPlanRouteSummary))")
            }
        }
    }

    func restoreLocalIdentity(of waypoint: inout FlightPlanWaypoint, from previous: [FlightPlanWaypoint]) {
        let decision = panelDecision(local: previous, history: [], manual: false, automatic: false, lookup: waypoint)
        guard let index = decision?.matches?.first ?? nil, previous.indices.contains(index) else { return }
        waypoint = previous[index]
    }
}
