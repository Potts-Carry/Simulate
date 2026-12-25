import Foundation

extension FlightDeckController {
    /// Runs `read` with the session, once it has the navigation data that is current.
    private func withCurrentNavdata<T>(_ read: (OpaquePointer?) throws -> T) throws -> T {
        syncNavdataPackToRust()
        let result = sessionHandle.withSession { session in Result { try read(session) } }
        return try (result ?? Result { try read(nil) }).get()
    }

    /// `desk` after `event`, read with the open airway data.
    public func clearanceDesk(
        _ desk: ClearanceDeskState, applying event: ClearanceEvent
    ) throws -> ClearanceDeskState {
        try withCurrentNavdata { try desk.applying(event, session: $0, airways: activeCifpDatabase) }
    }

    /// Reads a clearance or amendment that ATC sent for `record`, with the open airway data.
    public func atcAmendment(
        in text: String, for record: FlightPlanRecord
    ) throws -> (reading: AtcAmendmentReading, action: FlightPlanFormAction) {
        let reading = try withCurrentNavdata {
            try FplBridge.readAtcAmendment(text, for: record, session: $0, airways: activeCifpDatabase)
        }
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
