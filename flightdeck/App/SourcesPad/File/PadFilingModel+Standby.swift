import FlightDeckKit

extension PadFilingModel {
    func copyToStandby() {
        send(.duplicateActiveToStandby(label: "Standby route"))
        showStandby()
    }

    /// Puts a route received from ATC into standby. Returns false when `text` is empty.
    func stageAmendment(_ text: String) -> Bool {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let record else { return false }
        let amendment = FplBridge.parseAtcAmendment(
            raw: text, activeDeparture: record.plan.departure?.icaoString,
            activeDestination: record.plan.destination?.icaoString
        )
        var plan = record.plan
        plan.routeRaw = amendment?.routeRaw ?? text.uppercased()
        if let level = amendment?.cruisingLevel { plan.cruisingLevel = level }
        send(.stageStandby(
            plan: plan, source: .atcAmendment, label: "ATC amendment", note: "Pasted from the clipboard"
        ))
        if let departure = amendment?.departure { send(.setStandbyDeparture(departure)) }
        if let destination = amendment?.destination { send(.setStandbyDestination(destination)) }
        showStandby()
        return true
    }

    /// Plans the way to an alternate as the standby route, so the active route stays in use.
    func divert(to slot: PlanSlotId) {
        if isAuthoritative {
            controller.divertToAlternate(slot)
            follow(controller.authoritativePlanRecord)
        } else {
            send(.divertToAlternate(slot, fromPpos: nil))
        }
        showStandby()
    }

    func activateStandby() { changeStandby(.promoteStandbyToActive, controller.promoteStandbyToActive) }

    func swapStandby() { changeStandby(.swapActiveAndStandby, controller.swapActiveAndStandby) }

    func discardStandby() { changeStandby(.discardStandby, controller.discardStandby) }

    /// The controller also redraws the routes on the map, which show only the active plan.
    private func changeStandby(_ action: FlightPlanFormAction, _ onMap: () -> Void) {
        guard isAuthoritative else { return send(action) }
        onMap()
        follow(controller.authoritativePlanRecord)
    }

    func showStandby() {
        guard record?.standby != nil else { return }
        if isAuthoritative {
            controller.showStandbyOnMap = true
            controller.activeFplEditingSlot = .standby
        }
        go(to: .head(.standby))
    }
}
