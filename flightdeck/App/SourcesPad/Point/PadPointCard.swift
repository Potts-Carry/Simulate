import FlightDeckKit
import SwiftUI

/// Everything about one point: what it is, what it means for the flight, and what can be done with it.
struct PadPointCard: View {
    /// Parts of an airport's details. Other points have too little for parts.
    private enum Part: String, CaseIterable, Identifiable {
        case overview = "Weather", runways = "Runways", radio = "Radio", procedures = "Procedures"

        var id: Self { self }
    }

    let controller: FlightDeckController
    let point: NavigationPoint
    let back: (name: String, action: () -> Void)?
    let isInPlan: Bool
    let actions: PadMapSubjectActions

    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @State private var part = Part.overview
    @State private var airport: ResolvedAirport?
    @State private var nearest: NearbyNavigationCandidate?
    @State private var conditions = PadPointConditions()
    @State private var notice: PadRouteNotice?
    @State private var noFocusedAirport: String?

    private var isEarthAirport: Bool { point.kind == .airport && controller.primaryBody == .earth }

    var body: some View {
        let passes = controller.passes(over: point)
        PadMapCard(isInPlan: isInPlan, actions: buttons(isOnRoute: !passes.isEmpty), onClose: actions.close) {
            PadCardTitle(symbol: point.pointSymbol, name: point.shownName, detail: kind, back: back)
            // Above what scrolls, because it answers buttons anywhere on the card.
            if let notice { PadStatusLabel(status: notice.status, text: notice.text) }
        } content: {
            PadPointFacts(controller: controller, point: point, airport: airport)
            if !passes.isEmpty { PadPointOnRouteSection(passes: passes) }
            if isEarthAirport { airportParts } else { placeParts }
            PadPointActions(controller: controller, point: point, isOnRoute: !passes.isEmpty, onAct: act)
        }
        .onChange(of: point.key, initial: true) { _, _ in lookUp() }
        .task(id: point.key) { await conditions.load(isEarthAirport ? point.identifier : nil, from: controller) }
        .onChange(of: notice) { _, notice in
            guard let notice else { return }
            AccessibilityNotification.Announcement(notice.text).post()
        }
        .onDisappear { controller.leaveNoticeFacility(point.identifier) }
    }

    /// Its full name, and below that what it is.
    private var kind: String {
        let kind = if point.isUserWaypoint {
            "Your waypoint"
        } else if let airport {
            airport.towered ? "Airport with a control tower" : "Airport without a control tower"
        } else {
            point.kind.routeTitle
        }
        return point.pointName.isEmpty ? kind : "\(point.pointName)\n\(kind)"
    }

    private func buttons(isOnRoute: Bool) -> [PadCardAction] {
        // The plan can show another route than the one that is flown, which this one changes.
        let route = controller.activeFplEditingSlot == .active ? "route" : "active route"
        let addTitle = if isOnRoute {
            "Add again"
        } else {
            point.isPilotsOwn ? "Add to end of \(route)" : "Add to \(route)"
        }
        return .route(
            for: point.shownName, leadsDirect: controller.isOwnshipAirborne || isOnRoute, addTitle: addTitle,
            add: { act(.addToRoute) }, direct: { act(.directTo) }
        )
    }

    // MARK: - Airports

    @ViewBuilder
    private var airportParts: some View {
        Picker("Part of the airport details", selection: $part) {
            ForEach(Part.allCases) { Text($0.rawValue).tag($0) }
        }
        .pickerStyle(.segmented)
        switch part {
        case .overview:
            let outlooks = outlooks
            ForEach(outlooks, id: \.role) { outlook in
                PadPlanAirportWeather(role: outlook.role, outlook: outlook.outlook, daylight: outlook.daylight)
            }
            PadPointWeatherSection(conditions: conditions, ident: point.identifier, hasOutlook: !outlooks.isEmpty)
            PadPointNoticesSection(
                ident: point.identifier, summary: conditions.notices, isLoading: conditions.isLoadingNotices
            )
            PadPointDaylightSection(point: point)
        case .runways:
            PadPointRunwaysSection(
                controller: controller, point: point, airport: airport, report: conditions.weather,
                outlook: outlooks.last?.outlook, closureCount: conditions.notices?.closures.count ?? 0,
                onOpenNotices: { part = .overview }, onChoose: arrive
            )
        case .radio:
            PadSection("Frequencies", note: frequencyNote) {
                if let frequencies = airport?.frequencies, !frequencies.isEmpty {
                    PadFrequencyRows(frequencies: frequencies)
                } else {
                    PadPlaceholder(
                        kind: .empty, title: "No frequencies known for \(point.identifier)", message: airportDataProblem
                    )
                }
            }
        case .procedures:
            PadProcedurePickerCard(
                controller: controller, focusedAirportCode: $noFocusedAirport, onInspectPlate: actions.showPlate,
                onPinnedPlateToMap: actions.pinPlate, onlyAirport: point.identifier
            )
        }
    }

    private var airportDataProblem: String? {
        guard !controller.isEarthNavdataUsable else { return nil }
        return "Airport data \(PadRouteWords.problem(controller.earthNavdataValidity)). Get it in Downloads."
    }

    /// Weather for the times at which the flight is here. The arrival comes last, as in the flight.
    private var outlooks: [(role: String, outlook: AirportOutlook, daylight: Daylight?)] {
        guard let evaluation = controller.planEvaluation(for: .active) else { return [] }
        let all: [(String, AirportOutlook?, Daylight?)] = [
            ("Departure", evaluation.departure, nil), ("Alternate", evaluation.alternate, nil),
            ("Destination", evaluation.destination, evaluation.arrivalDaylight),
        ]
        return all.compactMap { role, outlook, daylight in
            outlook.flatMap { $0.ident == point.identifier ? (role, $0, daylight) : nil }
        }
    }

    // MARK: - Other points

    @ViewBuilder
    private var placeParts: some View {
        if let nearest {
            PadPointNearestAirportSection(nearest: nearest) { actions.open(.point(nearest.point)) }
        }
        if controller.primaryBody == .earth { PadPointDaylightSection(point: point) }
        if point.isPilotsOwn {
            PadUserWaypointSection(
                controller: controller, point: point,
                onSaved: { saved in
                    actions.update(.point(saved))
                    notice = .good("Saved \(saved.identifier).")
                },
                onDeleted: { actions.finish("Deleted \(point.identifier)") }
            )
        }
    }

    // MARK: - Doing

    /// These searches read large tables, so they run once for each point.
    private func lookUp() {
        airport = isEarthAirport ? controller.lookupAirport(point.identifier) : nil
        nearest = point.kind == .airport ? nil : controller.nearbyNavigationCandidates(
            latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg, maxRadiusNm: 35, limit: 12
        ).first { $0.point.kind == .airport }
    }

    private func act(_ action: PadPointAction) {
        switch action {
        case .directTo:
            controller.directToNavigationPoint(point)
            actions.finish("Flying direct to \(point.identifier)")
        case .addToRoute:
            if point.isPilotsOwn {
                controller.appendFlightPlanPoint(point)
                actions.finish("Added \(point.identifier) to the end of the route")
            } else {
                actions.finish(controller.insertFlightPlanPointOptimally(point).note)
            }
        case .setDeparture:
            controller.setOriginPoint(point)
            actions.finish("\(point.identifier) is the departure")
        case .setDestination:
            controller.setDestinationPoint(point)
            actions.finish("\(point.identifier) is the destination")
        case .crossAtBearing:
            tools?.startCrossing(controller.routeVisit(to: point) ?? FlightPlanWaypoint(point: point))
        case let .setTime(utcS):
            notice = .good("\(controller.setTimeOnTarget(at: point, utcS: utcS)).")
        case .showOnMap:
            show(zoom: point.kind == .airport ? 12.2 : 10.8, pitch: 0, bearing: 0)
        case .showIn3D:
            show(zoom: point.kind == .airport ? 13 : 11.6, pitch: 58, bearing: 35)
        }
    }

    /// The basic airport data has one frequency per service and none for clearance delivery.
    private var frequencyNote: String? {
        guard let frequencies = airport?.frequencies, !frequencies.isEmpty,
              frequencies.allSatisfy({ $0.callsign.isEmpty && $0.sector.isEmpty && $0.bucket != .clearance })
        else { return nil }
        return "Main frequencies only. Others, such as clearance delivery, are on the airport diagram or in the chart supplement."
    }

    private func show(zoom: Double, pitch: Double, bearing: Double) {
        actions.moveMap(PadMapCameraMove(
            latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg,
            zoom: zoom, bearingDeg: bearing, pitchDeg: pitch
        ))
    }

    private func arrive(on runway: PadPointRunway) {
        let route = controller.flightPlanWaypoints.filter { !$0.isMissedApproach }
        if route.count < 2 || route.last?.ident != point.identifier { controller.setDestinationPoint(point) }
        controller.selectDestinationRunway(runway.ident)
        notice = .good("Arriving at \(point.identifier) on runway \(runway.ident).")
    }
}
