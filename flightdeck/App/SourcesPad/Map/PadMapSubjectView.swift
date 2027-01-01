import FlightDeckKit
import SwiftUI

/// What a card asks of the map and the app around it.
struct PadMapSubjectActions {
    /// What the pilot looks at. Nil closes the card.
    @Binding var visit: PadMapVisit?
    let moveMap: (PadMapCameraMove) -> Void
    let showPlate: (PresentedPlateRequest) -> Void
    let pinPlate: (PinnedMapPlate) -> Void
    /// Says what was done, where it is seen without the card.
    let say: (String) -> Void

    /// Goes on to another subject, with a way back to this one.
    func open(_ subject: PadMapSubject) { visit = visit?.going(to: subject) ?? PadMapVisit(subject) }

    func goBack() { visit = visit?.back }

    /// Shows this subject with something about it changed.
    func update(_ subject: PadMapSubject) { visit?.subject = subject }

    func close() { visit = nil }

    /// Closes the card and says what was done.
    func finish(_ text: String) {
        close()
        say(text)
    }
}

/// The card of whatever the pilot looks at on the map, on its own or in the plan.
struct PadMapSubjectView: View {
    let controller: FlightDeckController
    let visit: PadMapVisit
    var isInPlan = false
    let actions: PadMapSubjectActions
    /// Brings a leg of this length over the point into view beside the card.
    var onShowLeg: (Double) -> Void = { _ in }

    var body: some View {
        Group {
            switch visit.subject {
            case let .point(point):
                PadPointCard(controller: controller, point: point, back: back, isInPlan: isInPlan, actions: actions)
            case let .airspace(airspace):
                PadAirspaceCard(airspace: airspace, back: back, isInPlan: isInPlan, actions: actions)
            case let .spot(spot):
                PadSpotCard(controller: controller, spot: spot, back: back, isInPlan: isInPlan, actions: actions)
            case let .insertion(insertion):
                PadLegInsertCard(controller: controller, insertion: insertion, isInPlan: isInPlan, actions: actions)
            case let .crossing(crossing):
                PadCrossPointCard(
                    controller: controller, target: crossing.target, back: back, onShowLeg: onShowLeg
                ) { note in
                    if let note { actions.finish(note) } else { actions.close() }
                }
            }
        }
        // What is typed or opened on a card belongs to its subject.
        .id(visit.subject.identity)
    }

    private var back: (name: String, action: () -> Void)? {
        visit.back.map { (name: $0.subject.name, action: actions.goBack) }
    }
}

/// The sheet on the map that shows one thing after the other, and the briefing while there is nothing else.
struct PadMapCardSheet<Briefing: View>: View {
    private enum Shown {
        case visit(PadMapVisit), briefing
    }

    let controller: FlightDeckController
    let visit: PadMapVisit?
    let isBriefingShown: Bool
    let actions: PadMapSubjectActions
    let onShowLeg: (Double) -> Void
    @ViewBuilder let briefing: Briefing
    /// What the sheet still shows while it goes away.
    @State private var last: Shown?

    var body: some View {
        Group {
            switch shown ?? last {
            case let .visit(visit):
                PadMapSubjectView(controller: controller, visit: visit, actions: actions, onShowLeg: onShowLeg)
            case .briefing: briefing
            case nil: Color.clear
            }
        }
        .onChange(of: visit, initial: true) { _, _ in remember() }
        .onChange(of: isBriefingShown) { _, _ in remember() }
    }

    private var shown: Shown? { visit.map(Shown.visit) ?? (isBriefingShown ? .briefing : nil) }

    private func remember() {
        if let shown { last = shown }
    }
}
