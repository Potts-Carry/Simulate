import FlightDeckKit

extension PadFilingModel {
    func copyToStandby() {
        send(.duplicateActiveToStandby(label: "Standby route"))
        showStandby()
    }

    /// Puts what ATC sent into standby. Returns why it could not, or nil.
    func stageAmendment(_ text: String) -> String? {
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, let record else {
            return "Copy the amended route first, then paste it here."
        }
        do {
            send(try controller.atcAmendment(in: text, for: record).action)
        } catch {
            return error.localizedDescription
        }
        showStandby()
        return nil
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
