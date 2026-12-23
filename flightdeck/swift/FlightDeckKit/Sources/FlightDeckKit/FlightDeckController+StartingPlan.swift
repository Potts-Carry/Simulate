import Foundation

/// The flight plan a controller opens with.
public enum StartingPlan: Sendable {
    /// The plan that was open last, unless its flight is over. Without one, no plan is open.
    case lastUsed
    /// A short route to try things out on, kept as a new draft.
    case example
}

extension FlightPlanRecord {
    /// Whether the flight was closed or cancelled at Flight Service.
    public var isFlightOver: Bool {
        guard case let .filed(meta) = filing else { return false }
        return switch meta.status {
        case .closed, .cancelled: true
        case .proposed, .active, .overdue: false
        }
    }
}

extension FlightDeckController {
    private static let openPlanNamespace = "plans"
    private var openPlanKey: String { "open:\(activeUserId)" }

    /// Opens the plan to begin with, or brings back the open one after a visit to another body.
    func openStartingPlan() {
        if let open = authoritativePlanRecord {
            activateFlightPlanRecord(open)
            return
        }
        switch startingPlan {
        case .lastUsed:
            guard let last = lastOpenPlan, !last.isFlightOver else { return }
            activateFlightPlanRecord(last)
        case .example:
            setFlightPlanCodes(["KEWR", "N51"], destinationRunway: "22")
        }
    }

    func rememberOpenPlan(id: String) {
        guard startingPlan == .lastUsed else { return }
        _ = userLocalStatePut(namespace: Self.openPlanNamespace, key: openPlanKey, data: Data(id.utf8))
    }

    /// Leaves no plan open. Undo cannot bring the closed one back into the store.
    func closeOpenPlan() {
        authoritativePlanRecord = nil
        activeFlightPlanRecordId = nil
        compiledFlightPlan = nil
        authoritativeUndoStack.removeAll()
        authoritativeRedoStack.removeAll()
        flightPlanUndoStack.removeAll()
        flightPlanRedoStack.removeAll()
        activeRouteUnresolvedTokens = []
        standbyUnresolvedTokens = []
        standbyPreviewWaypoints = []
        procedurePreview = nil
        verticalProfileTerrainSamples = []
        isApplyingAuthoritativeCommit = true
        defer { isApplyingAuthoritativeCommit = false }
        applyFlightPlanAction(.clearAll, recordUndo: false)
    }

    private var lastOpenPlan: FlightPlanRecord? {
        guard let data = userLocalStateGet(namespace: Self.openPlanNamespace, key: openPlanKey) else { return nil }
        let id = String(decoding: data, as: UTF8.self)
        return flightPlanRecords.first { $0.id == id }
    }

    /// Drafts other than the open plan.
    public var otherDrafts: [FlightPlanRecord] {
        flightPlanRecords.filter { $0.filing == .draft && $0.id != activeFlightPlanRecord?.id }
    }

    /// Removes every draft except the open plan.
    public func removeOtherDrafts() throws {
        for draft in otherDrafts { try removeFlightPlanRecord(id: draft.id) }
    }
}
