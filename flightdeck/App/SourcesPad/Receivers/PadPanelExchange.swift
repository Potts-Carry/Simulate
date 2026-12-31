import FlightDeckKit

/// Exchange of the active route with the panel, with its outcome in words.
extension FlightDeckController {
    var isPanelConnected: Bool { isGarminAccessoryConnected || isConnextConnected }

    func sendRouteToPanel(_ mode: PanelFlightPlanTransferMode) -> PadRouteNotice {
        let packets = sendPlanToPanel(mode: mode)
        if packets.isEmpty {
            return .caution("This route cannot be sent to the panel.")
        }
        if !isPanelConnected {
            return .caution("Not sent. Connect the panel and try again.")
        }
        if !panelStatus.panelAuthenticated {
            return .caution("The panel has not accepted this \(PadDevice.name) yet. Reconnect and send again.")
        }
        let staysHere = flightPlanWaypoints.contains {
            $0.altitudeConstraint.isAssigned || $0.turnType != .flyBy || $0.turnDirection != .auto
        }
        return .note(
            "Sent to the panel. Waiting for it to confirm the route."
                + (staysHere ? " Altitudes and turns stay on this \(PadDevice.name)." : "")
        )
    }

    func askPanelForRoute() -> (isReceived: Bool, notice: PadRouteNotice) {
        if getPlanFromPanel() { return (true, .good("Loaded the route from the panel.")) }
        if !isPanelConnected { return (false, .caution("No route from the panel yet. Connect it and try again.")) }
        return panelStatus.panelAuthenticated
            ? (false, .note("Asked the panel for its route."))
            : (false, .caution("The panel has not accepted this \(PadDevice.name) yet."))
    }
}

extension PadRouteNotice {
    /// Answer of the panel, which comes seconds after a route was sent or asked for. The controller
    /// reports it only as text, so other reports have to be told apart by their words.
    static func panelAnswer(_ report: String) -> Self? {
        if report.hasPrefix("Panel confirmed") {
            .good("The panel confirmed the route.")
        } else if report.hasPrefix("Imported"), report.contains(" from panel ") {
            .good("Loaded the route from the panel.")
        } else if report.hasPrefix("Synced "), report.contains(" from the panel") {
            .good("Synced the route from the panel.")
        } else if report.hasPrefix("Panel Direct-To ") {
            .good(report)
        } else if report.hasPrefix("Panel has no active flight plan") {
            .caution("The panel has no active flight plan.")
        } else if report.hasPrefix("Panel sent an unrecognized route") {
            .caution(report)
        } else if report.hasPrefix("Panel did not reply") {
            .caution("The panel did not reply with a route. Check Receivers for panel status.")
        } else {
            nil
        }
    }
}
