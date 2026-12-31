import Foundation

/// One flight's local annotations. Gap numbers preserve the order of repeated visits.
struct PanelTransferState {
    struct Confirmation {
        let message: String
        let mode: PanelFlightPlanTransferMode
    }

    /// Exact geometry for the top undo record. ICAO text can round a user point or omit its name.
    struct Clear {
        let state: FlightPlanState
        let aside: [FlightPlanWaypoint]
        let gaps: [Int]
    }

    var aside: [FlightPlanWaypoint] = []
    var gaps: [Int] = []
    var matchNote: String?
    var waiting = false
    var choice = false
    var available = false
    var confirmation: Confirmation?
    var clear: Clear?
}

private struct PanelArchive: Codable {
    let points: [FlightPlanRustBridge.WireWaypoint]
    let gaps: [Int]
}

extension FlightDeckController {
    /// Points removed from this plan by the panel, in visit order.
    public var panelSetAside: [FlightPlanWaypoint] { panelTransfer.aside }
    /// The panel has yet to report a change after sending.
    public var waitingForPanel: Bool { panelTransfer.waiting }
    /// The pilot can end a long wait.
    public var panelChoice: Bool { panelTransfer.choice }
    /// This connection has reported a route, including an explicit clear.
    public var panelAnswerAvailable: Bool { panelTransfer.available }
    /// What a send would replace on the panel.
    public var panelSendWarning: String? { panelTransfer.confirmation?.message }
    /// The most recent undoable edit is a ground clear.
    public var canUndoPanelClear: Bool { panelTransfer.clear != nil && canUndoFlightPlan }

    private func archiveKey(_ id: String) -> String { "\(activeUserId):\(id)" }

    func saveSetAside(_ points: [FlightPlanWaypoint], gaps: [Int]) {
        panelTransfer.aside = points
        panelTransfer.gaps = gaps
        guard let id = activeFlightPlanRecordId, startingPlan == .lastUsed else { return }
        let saved = PanelArchive(points: points.map(FlightPlanRustBridge.WireWaypoint.init), gaps: gaps)
        if let data = try? JSONEncoder().encode(saved) {
            userLocalStatePut(namespace: "panel-set-aside", key: archiveKey(id), data: data)
        }
    }

    func restoreSetAside(for id: String) {
        guard startingPlan == .lastUsed,
              let data = userLocalStateGet(namespace: "panel-set-aside", key: archiveKey(id)),
              let saved = try? JSONDecoder().decode(PanelArchive.self, from: data),
              saved.gaps.count == saved.points.count else { return }
        panelTransfer.aside = saved.points.map { $0.toSwift() }
        panelTransfer.gaps = saved.gaps
    }

    func endPanelPlan() {
        if !panelSetAside.isEmpty { saveSetAside([], gaps: []) }
        _ = panelDecision(local: [], history: [], manual: false, automatic: false, options: ["new_plan": true])
        endPanelWait()
        withdrawPanelMatch()
        panelTransfer = PanelTransferState()
        comparePanelRoute()
        pendingPanelImportBaselineRx = nil
    }

    func panelPlanEdited() {
        defer { comparePanelRoute() }
        panelTransfer.confirmation = nil
        panelTransfer.clear = nil
        guard waitingForPanel else { return }
        _ = panelDecision(local: [], history: [], manual: false, automatic: false, options: ["edited": true])
        endPanelWait()
    }

    func endPanelWait() {
        pendingPanelSendFollowUpPollTask?.cancel()
        pendingPanelSendFollowUpPollTask = nil
        panelWaitTask?.cancel()
        panelWaitTask = nil
        panelTransfer.waiting = false
        panelTransfer.choice = false
        panelTransfer.available = false
        if panelSyncNote == "Waiting for panel" { panelSyncNote = "" }
    }

    func startPanelWait() {
        endPanelWait()
        withdrawPanelMatch()
        panelComparison = nil
        panelTransfer.waiting = true
        panelSyncNote = "Waiting for panel"
        panelWaitTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(120))
            guard let self, !Task.isCancelled else { return }
            self.checkPanelWait(at: RecordingInstant.sessionNowMs)
        }
    }

    func checkPanelWait(at now: UInt64) {
        guard waitingForPanel else { return }
        applyPanelDecision(from: panelStatus, manual: false, now: now)
    }

    /// Leave this plan in place until a different route arrives. No write is issued.
    public func keepMyRoute() {
        guard panelChoice else { return }
        applyPanelDecision(from: panelStatus, manual: false, answer: "mine")
    }

    /// Choose the panel's latest complete route.
    public func usePanelRoute() {
        guard panelChoice, panelAnswerAvailable else { return }
        applyPanelDecision(from: panelStatus, manual: false, answer: "panel")
    }

    /// Cancel a proposed replacement without transmitting it.
    public func cancelPanelSend() {
        panelTransfer.confirmation = nil
    }

    /// Check the proposed loss again immediately before sending.
    @discardableResult
    public func confirmPanelSend() -> [[UInt8]] {
        guard let confirmation = panelTransfer.confirmation else { return [] }
        return sendPanelRoute(mode: confirmation.mode, approved: confirmation.message)
    }
}
