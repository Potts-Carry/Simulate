import Foundation

/// One snapshot of the active plan compared with a complete report on this link.
struct PanelRouteComparison {
    let version: UInt64
    let same: Bool
    let difference: String?
}

extension FlightDeckController {
    /// A quiet line for the active plan. Reading it does no route work.
    public var panelRouteDifference: String? {
        guard isGarminAccessoryConnected || isConnextConnected, !waitingForPanel else { return nil }
        return panelComparison?.difference
    }

    /// A repeated unreadable report remains visible until the next good report or disconnect.
    public var panelRouteProblem: String? {
        guard isGarminAccessoryConnected || isConnextConnected else { return nil }
        return panelStatus.panelRouteProblem
    }

    /// Only edits, changed panel visits and transfer boundaries can invalidate the comparison.
    func comparePanelRoute(resolved: [FlightPlanWaypoint]? = nil) {
        defer {
            if panelComparison?.same != true || panelRouteProblem != nil {
                withdrawPanelMatch()
            }
        }
        guard let version = panelStatus.panelRouteVersion, !waitingForPanel,
              isGarminAccessoryConnected || isConnextConnected else {
            panelComparison = nil
            return
        }
        let decision = panelDecision(
            local: flightPlanWaypoints, history: [], manual: false, automatic: false,
            resolved: resolved ?? resolvePanelRoute(panelStatus),
            options: ["compare": true, "route_version": version]
        )
        guard let decision, let same = decision.same else {
            // The next status with the newer route version supplies fresh resolutions.
            panelComparison = nil
            return
        }
        panelComparison = PanelRouteComparison(version: version, same: same, difference: decision.difference)
    }

    func panelMatchNote(_ message: String) {
        guard panelComparison?.same == true else {
            panelSyncNote = "Merged with the panel route"
            return
        }
        panelTransfer.matchNote = message
        panelSyncNote = message
    }

    func withdrawPanelMatch() {
        guard let previous = panelTransfer.matchNote else { return }
        if panelSyncNote == previous { panelSyncNote = "" }
        if lastAutoSyncedBanner == previous { lastAutoSyncedBanner = nil }
        panelTransfer.matchNote = nil
    }
}
