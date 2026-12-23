import FlightDeckKit

extension PadFilingModel {
    /// Sorts every issue to its row and decides which of them the pilot sees.
    ///
    /// A new form would be all errors, because nothing is filled in. Until the pilot tries to use
    /// the plan, an empty row that was never edited is only an open item.
    func refreshProblems() {
        guard let state else { return }
        var found = issuesByPlace(state)
        for (field, draft) in drafts where field != focused {
            guard let text = problem(in: draft, for: field) else { continue }
            // Whatever the plan says about its own value is about an older one.
            found[.field(field)] = [PadProblem(status: .stop, text: text)]
            touched.insert(.field(field))
        }
        if needsLandingPlace, text(of: .landingPlace).isEmpty {
            found[.field(.landingPlace)] = [PadProblem(status: .stop, text: "Say where you landed.")]
        }

        var shown: [PadFilingPlace: [PadProblem]] = [:]
        var open: [PadFilingPlace] = []
        for (place, list) in found {
            if isRelevant(place, in: state) {
                shown[place] = list
            } else if list.contains(where: { $0.status == .stop }) {
                open.append(place)
            }
        }
        if let focused, drafts[focused] != nil, problems[.field(focused)] == nil {
            // Half-written text is not a mistake yet.
            shown[.field(focused)] = nil
        }
        if shown != problems { problems = shown }
        if open != openItems { openItems = open }
    }

    private func issuesByPlace(_ state: FlightPlanFormState) -> [PadFilingPlace: [PadProblem]] {
        var found: [PadFilingPlace: [PadProblem]] = [:]
        for issue in state.issues {
            found[PadFilingPlace(issue.field), default: []].append(PadProblem(issue))
        }
        // The standby plan is a copy, so it repeats problems that its route has nothing to do with.
        for issue in state.standbyIssues {
            let place = PadFilingPlace(standby: issue.field)
            if place == .head(.standby), state.issues.contains(issue) { continue }
            found[place, default: []].append(PadProblem(issue))
        }
        return found
    }

    private func isRelevant(_ place: PadFilingPlace, in state: FlightPlanFormState) -> Bool {
        hasTried || filedMeta != nil || touched.contains(place) || !place.isEmpty(in: state.record)
    }

    func problems(in group: PadFilingGroup) -> [PadProblem] {
        guard let state else { return [] }
        return problems.filter { $0.key.group(in: state) == group }.flatMap(\.value)
    }

    func count(of status: PadStatus) -> Int {
        problems.values.joined().count { $0.status == status }
    }

    // MARK: Leading to a row

    func showFirstProblem() {
        guard let state else { return }
        let stops = problems.filter { $0.value.contains { $0.status == .stop } }.keys
        let cautions = problems.filter { $0.value.contains { $0.status == .caution } }.keys
        let places = stops.isEmpty ? cautions : stops
        if let place = PadFilingGroup.first(of: Array(places), in: state) { go(to: place) }
    }

    /// Makes every problem visible, because the pilot wants to use the plan now.
    func revealProblems() {
        hasTried = true
        refreshProblems()
    }

    func go(to place: PadFilingPlace) {
        guard let state else { return }
        openGroups.insert(place.group(in: state))
        jump = place
    }

    func arrive(at place: PadFilingPlace) {
        guard jump == place else { return }
        jump = nil
        arrival = PadFilingArrival(place: place, count: (arrival?.count ?? 0) + 1)
    }
}
