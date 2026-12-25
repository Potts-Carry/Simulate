import Foundation

extension FlightDeckController {
    /// Reads a clearance or amendment that ATC sent for `record`, with the open airway data.
    public func atcAmendment(
        in text: String, for record: FlightPlanRecord
    ) throws -> (reading: AtcAmendmentReading, action: FlightPlanFormAction) {
        let reading = try FplBridge.readAtcAmendment(text, for: record, airways: activeCifpDatabase)
        return (reading, .stageStandby(
            plan: reading.plan, source: .atcAmendment, label: "ATC amendment", note: reading.note
        ))
    }

    /// Puts what ATC sent into the standby slot of the active plan and draws it on the map. The
    /// active route stays. Throws when the text amends nothing.
    @discardableResult
    public func stageAtcAmendment(_ text: String) throws -> AtcAmendmentReading {
        let (reading, action) = try atcAmendment(in: text, for: ensureActiveFlightPlanRecord())
        _ = applyFormAction(action)
        showStandbyOnMap = true
        activeFplEditingSlot = .standby
        bumpRouteOverlayRevision()
        return reading
    }
}
