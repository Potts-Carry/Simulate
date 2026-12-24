import FlightDeckKit
import Foundation

extension PadFilingModel {
    func capability(of action: PadFilingAction) -> ActionCapability? {
        state?.capability(for: action.rawValue)
    }

    /// Why `action` is not possible at all now. Nil when it is, and also when only something the
    /// pilot can put right here is missing: then a tap leads to it.
    func blocker(of action: PadFilingAction) -> String? {
        guard let state, let capability = capability(of: action), !capability.enabled else { return nil }
        if capability.refused { return capability.disabledReason }
        if state.authBlockedReason != nil || leadsToProblem(action, state) { return nil }
        return capability.disabledReason
    }

    private func leadsToProblem(_ action: PadFilingAction, _ state: FlightPlanFormState) -> Bool {
        switch action {
        case .brief: missingEndpoint(state) != nil
        case .file, .amend: capability(of: action)?.disabledReason == state.issues.first?.message
        case .activate, .cancel, .close: false
        }
    }

    private func missingEndpoint(_ state: FlightPlanFormState) -> PadFilingPlace? {
        if state.record.plan.departure == nil { return .field(.departure) }
        return state.record.plan.destination == nil ? .field(.destination) : nil
    }

    /// Does `action`, asks about it first, or leads to what prevents it.
    func perform(_ action: PadFilingAction) {
        finishAll()
        guard work == nil, let state, let capability = capability(of: action), !capability.refused else { return }
        failure = nil
        if action == .brief {
            revealProblems()
            if let place = missingEndpoint(state) { return go(to: place) }
        }
        let hasErrors = state.issues.contains { $0.severity == .error && $0.field != .authentication }
        if action.sendsPlan, hasUnusableDraft || (hasErrors && action != .activate) {
            revealProblems()
            return showFirstProblem()
        }
        if state.authBlockedReason != nil {
            if controller.isOidcFilingConfigured { presented = .account } else { go(to: .signIn) }
            return
        }
        guard capability.enabled else { return }
        if action == .close, filedMeta?.status == .overdue {
            suggestLandingPlace()
            needsLandingPlace = true
            refreshProblems()
            if text(of: .landingPlace).isEmpty { return go(to: .field(.landingPlace)) }
        }
        confirmation = PadFilingConfirmation(action, record: state.record, landingPlace: text(of: .landingPlace))
        if confirmation == nil { carryOut(action) }
    }

    func carryOut(_ action: PadFilingAction) {
        guard work == nil, let record else { return }
        let landingPlace = text(of: .landingPlace).trimmingCharacters(in: .whitespacesAndNewlines)
        let request: FilingAction
        switch action {
        case .brief:
            return brief()
        case .file: request = .file(providerPlanId: "", beaconCode: nil)
        case .amend: request = .amend(proposedPlan: record.plan)
        case .activate: request = .activate(departureUtcUnix: Int64(activationTime.timeIntervalSince1970))
        case .cancel: request = .cancel
        case .close: request = .close(arrivalLocation: landingPlace.isEmpty ? nil : landingPlace)
        }
        work = .transmit
        failure = nil
        Task {
            defer { work = nil }
            do {
                let updated = try await controller.applyFlightPlanLifecycle(record: record, action: request)
                try commit(updated, undoable: false)
                report(Self.result(of: action, updated))
            } catch {
                failure = error.localizedDescription
            }
        }
    }

    private func brief() {
        work = .brief
        failure = nil
        Task {
            defer { work = nil }
            guard let briefing = await controller.requestCurrentRouteBriefing() else {
                failure = controller.briefingErrorMessage ?? "The briefing did not arrive. Try again."
                return
            }
            let count = briefing.attentionItems.count
            report("Briefing loaded, \(count) \(count == 1 ? "item" : "items") to look at")
            onBriefingLoaded?(briefing)
        }
    }

    private static func result(of action: PadFilingAction, _ record: FlightPlanRecord) -> String {
        switch action {
        case .file:
            guard case let .filed(meta) = record.filing, !meta.providerPlanId.isEmpty else { return "Filed" }
            return "Filed. Flight Service number \(meta.providerPlanId)"
        case .amend: return "Flight Service accepted the changes"
        case .activate: return "Activated. Close the plan after landing"
        case .cancel: return "Flight plan cancelled"
        case .close: return "Closed. Search and rescue is off"
        case .brief: return "Briefing loaded"
        }
    }

    /// Fetches what Flight Service holds. An amendment by ATC arrives in the standby route.
    func syncIfFiled() async {
        guard work == nil, let record, filedMeta != nil, controller.filingAuthStatus.isAuthenticated else { return }
        work = .sync
        defer { work = nil }
        do {
            let updated = try await controller.syncFlightPlanFromRelay(record: record)
            // The pilot may have edited the plan while the answer was on its way.
            guard self.record == record else { return }
            try commit(updated, undoable: false)
            report("Up to date with Flight Service at \(PadFormat.zulu(Date()))")
        } catch {
            failure = "Flight Service could not be reached, so this may be out of date: \(error.localizedDescription)"
        }
    }

    /// An overdue plan is closed with the place of landing. The nearest airport is a good guess.
    func suggestLandingPlace() {
        guard filedMeta?.status == .overdue, text(of: .landingPlace).isEmpty,
              let ownship = controller.latestFrame?.ownship,
              let latitude = ownship.latitudeDeg, let longitude = ownship.longitudeDeg,
              let nearest = controller.nearestAirportIdent(nearLatitudeDeg: latitude, longitudeDeg: longitude)
        else { return }
        drafts[.landingPlace] = nearest
    }
}
