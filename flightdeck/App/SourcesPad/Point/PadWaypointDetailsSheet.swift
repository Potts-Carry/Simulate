import FlightDeckKit
import SwiftUI

/// Everything about one point: what it is, what it means for the flight, and what can be done with it.
struct PadWaypointDetailsSheet: View {
    /// Parts of an airport's details. Other points have too little for parts.
    private enum Part: String, CaseIterable, Identifiable {
        case overview = "Weather", runways = "Runways", radio = "Radio", procedures = "Procedures"

        var id: Self { self }
    }

    let controller: FlightDeckController
    @Binding var primaryMode: PadPrimaryViewMode
    let onMoveMap: (PadMapCameraMove) -> Void
    let onInspectPlate: (PresentedPlateRequest) -> Void
    let onPinnedPlateToMap: (PinnedMapPlate) -> Void
    let onBanner: (String) -> Void
    let embeddedInParentStack: Bool

    @Environment(\.dismiss) private var dismiss
    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @State private var point: NavigationPoint
    /// Points left for the airport nearest to them.
    @State private var earlier: [NavigationPoint] = []
    @State private var part = Part.overview
    @State private var airport: ResolvedAirport?
    @State private var nearest: NearbyNavigationCandidate?
    @State private var conditions = PadPointConditions()
    @State private var notice: PadRouteNotice?
    @State private var noFocusedAirport: String?

    init(
        controller: FlightDeckController,
        point: NavigationPoint,
        primaryMode: Binding<PadPrimaryViewMode>,
        onMoveMap: @escaping (PadMapCameraMove) -> Void,
        onInspectPlate: @escaping (PresentedPlateRequest) -> Void,
        onPinnedPlateToMap: @escaping (PinnedMapPlate) -> Void,
        onBanner: @escaping (String) -> Void,
        embeddedInParentStack: Bool = false
    ) {
        self.controller = controller
        _point = State(initialValue: point)
        _primaryMode = primaryMode
        self.onMoveMap = onMoveMap
        self.onInspectPlate = onInspectPlate
        self.onPinnedPlateToMap = onPinnedPlateToMap
        self.onBanner = onBanner
        self.embeddedInParentStack = embeddedInParentStack
    }

    private var isEarthAirport: Bool { point.kind == .airport && controller.primaryBody == .earth }

    var body: some View {
        Group {
            if embeddedInParentStack {
                content
            } else {
                NavigationStack {
                    content.toolbar {
                        ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
                    }
                }
            }
        }
        .preferredColorScheme(.dark)
        .onChange(of: point.key, initial: true) { _, _ in lookUp() }
        .task(id: point.key) { await conditions.load(isEarthAirport ? point.identifier : nil, from: controller) }
        .onChange(of: notice) { _, notice in
            guard let notice else { return }
            AccessibilityNotification.Announcement(notice.text).post()
        }
        .onDisappear { controller.setInspectedNoticeFacility(nil) }
    }

    private var content: some View {
        let passes = controller.passes(over: point)
        return ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                if let last = earlier.last {
                    Button { open(last, isReturn: true) } label: {
                        Label("Back to \(last.identifier)", systemImage: "chevron.left")
                            .font(.padBody)
                            .frame(minHeight: PadStyle.target)
                            .contentShape(Rectangle())
                    }
                    .padding(.horizontal, PadStyle.Space.large)
                    .padding(.vertical, -PadStyle.Space.medium)
                }
                PadPointHeading(controller: controller, point: point, airport: airport)
                PadPointActions(controller: controller, point: point, isOnRoute: !passes.isEmpty, onAct: act)
                if let notice {
                    PadStatusLabel(status: notice.status, text: notice.text).padding(.horizontal, PadStyle.Space.large)
                }
                if !passes.isEmpty { PadPointOnRouteSection(passes: passes) }
                if isEarthAirport { airportParts } else { placeParts }
            }
            .padding(PadStyle.Space.large)
        }
        .tint(PadTheme.accent)
        .background(PadTheme.background)
        .navigationTitle(point.identifier)
        .navigationBarTitleDisplayMode(.inline)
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
            PadPointPositionSection(controller: controller, point: point)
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
                controller: controller, focusedAirportCode: $noFocusedAirport, onInspectPlate: openPlate,
                onPinnedPlateToMap: { plate in
                    onPinnedPlateToMap(plate)
                    dismiss()
                },
                onlyAirport: point.identifier
            )
            // The card keeps its choices, which belong to one airport.
            .id(point.key)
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
        if let nearest { PadPointNearestAirportSection(nearest: nearest) { open(nearest.point) } }
        PadPointPositionSection(controller: controller, point: point)
        if point.isPilotsOwn {
            PadUserWaypointSection(
                controller: controller, point: point,
                onSaved: { saved in
                    point = saved
                    report("Saved \(saved.identifier).")
                },
                onDeleted: { finish("Deleted \(point.identifier)") }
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

    private func open(_ other: NavigationPoint, isReturn: Bool = false) {
        if isReturn { earlier.removeLast() } else { earlier.append(point) }
        notice = nil
        part = .overview
        point = other
    }

    /// Says on the sheet what was done, for what leaves the sheet open.
    private func report(_ text: String) {
        notice = .good(text)
        onBanner(text)
    }

    private func finish(_ text: String) {
        onBanner(text)
        dismiss()
    }

    private func act(_ action: PadPointAction) {
        switch action {
        case .directTo:
            controller.directToNavigationPoint(point)
            finish("Flying direct to \(point.identifier)")
        case .addToRoute:
            if point.isPilotsOwn {
                controller.appendFlightPlanPoint(point)
                finish("Added \(point.identifier) to the end of the route")
            } else {
                finish(controller.insertFlightPlanPointOptimally(point).note)
            }
        case .setDeparture:
            controller.setOriginPoint(point)
            finish("\(point.identifier) is the departure")
        case .setDestination:
            controller.setDestinationPoint(point)
            finish("\(point.identifier) is the destination")
        case .crossAtBearing:
            tools?.startCrossing(controller.routeVisit(to: point) ?? FlightPlanWaypoint(point: point))
            dismiss()
        case let .setTime(utcS):
            report("\(controller.setTimeOnTarget(at: point, utcS: utcS)).")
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
        onMoveMap(PadMapCameraMove(
            latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg,
            zoom: zoom, bearingDeg: bearing, pitchDeg: pitch
        ))
        primaryMode = .map
        dismiss()
    }

    private func arrive(on runway: PadPointRunway) {
        let route = controller.flightPlanWaypoints.filter { !$0.isMissedApproach }
        if route.count < 2 || route.last?.ident != point.identifier { controller.setDestinationPoint(point) }
        controller.selectDestinationRunway(runway.ident)
        report("Arriving at \(point.identifier) on runway \(runway.ident).")
    }

    private func openPlate(_ request: PresentedPlateRequest) {
        dismiss()
        // The chart covers the whole screen, which only works once this sheet is gone.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { onInspectPlate(request) }
    }
}
