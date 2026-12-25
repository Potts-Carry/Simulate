import FlightDeckKit
import SwiftUI

/// Departure, arrival and approach of the active route, and the charts of its airports. With
/// `onlyAirport` it shows those of one airport, whether it is on the route or not.
///
/// The rows open in place, so that the map behind the sheet keeps showing the procedure being chosen.
struct PadProcedurePickerCard: View {
    private enum Row: CaseIterable, Identifiable {
        case departure, arrival, approach, charts

        var id: Self { self }

        var title: String {
            switch self {
            case .departure: "Departure"
            case .arrival: "Arrival"
            case .approach: "Approach"
            case .charts: "Charts"
            }
        }

        var kind: CifpProcedureKind? {
            switch self {
            case .departure: .sid
            case .arrival: .star
            case .approach: .approach
            case .charts: nil
            }
        }
    }

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @Bindable var controller: FlightDeckController
    /// Airport whose procedures another part of the screen asks for. Taken once, then cleared.
    @Binding var focusedAirportCode: String?
    let onInspectPlate: (PresentedPlateRequest) -> Void
    let onPinnedPlateToMap: (PinnedMapPlate) -> Void
    var onlyAirport: String?

    @State private var openRow: Row?
    /// Airport chosen instead of the one the route gives.
    @State private var chosenAirport: String?
    @State private var choice = PadProcedureChoice()
    @State private var pinsChart = true
    @State private var notice: PadRouteNotice?

    var body: some View {
        PadSection("Procedures", note: PadProcedureWords.cycle(controller.cifpValidity)) {
            content
        } accessory: {
            chartSourceMenu
        }
        .onAppear(perform: showPreview)
        .onDisappear { controller.setProcedurePreview(nil) }
        .onChange(of: controller.flightPlanWaypoints.map(\.ident)) { _, _ in
            keepValidChoice()
        }
        .onChange(of: focusedAirportCode, initial: true) { _, code in
            openRequestedAirport(code)
        }
        .onChange(of: choice) { _, _ in showPreview() }
        .onChange(of: openRow) { _, _ in showPreview() }
        .onChange(of: notice) { _, notice in
            guard let notice else { return }
            AccessibilityNotification.Announcement(notice.text).post()
        }
    }

    @ViewBuilder
    private var content: some View {
        if let provider = unlinkedProvider {
            PadStatusLabel(status: .note, text: "\(provider.shortTitle) is not linked. These are FAA charts.")
                .padRow()
            PadDivider()
        }
        if !controller.isCifpUsable {
            PadStatusLabel(
                status: .stop,
                text: "Procedures and charts \(PadRouteWords.problem(controller.cifpValidity)). "
                    + "Get the current cycle in Downloads."
            )
            .padRow()
        } else if airports.isEmpty {
            PadPlaceholder(
                kind: .empty, title: "No airport on the route",
                message: "Add a departure or destination to choose its procedures and charts."
            )
        } else {
            ForEach(Row.allCases) { row in
                if row != .departure { PadDivider() }
                header(row)
                if openRow == row { details(row) }
            }
        }
        if let notice {
            PadDivider()
            PadStatusLabel(status: notice.status, text: notice.text).padRow()
        }
    }

    // MARK: - Chart source

    private var unlinkedProvider: ProcedureChartProviderDescriptor? {
        let sources = controller.chartProviders
        return sources.providers.first { $0.id == sources.preferredProviderId && !$0.status.isOperational }
    }

    private var chartSourceMenu: some View {
        Menu {
            Picker(
                "Preferred source",
                selection: Binding(
                    get: { controller.chartProviders.preferredProviderId },
                    set: { controller.chartProviders.selectPreferredProvider($0) }
                )
            ) {
                ForEach(controller.chartProviders.providers) { provider in
                    Text("\(provider.shortTitle) (\(Self.words(provider.status)))").tag(provider.id)
                }
            }
            .pickerStyle(.inline)
            Section("Use charts from") {
                ForEach(controller.chartProviders.providers) { provider in
                    Toggle(
                        provider.fullName,
                        isOn: Binding(
                            get: { controller.chartProviders.enabledProviderIds.contains(provider.id) },
                            set: { _ in controller.chartProviders.toggleProviderEnabled(provider.id) }
                        )
                    )
                }
            }
        } label: {
            if typeSize.isAccessibilitySize {
                PadRouteHeaderSymbol(name: "books.vertical")
            } else {
                HStack(spacing: PadStyle.Space.tight) {
                    Text(controller.chartProviders.activeSummaryLabel)
                    Image(systemName: "chevron.up.chevron.down").font(.caption2)
                }
                .font(.padDetail)
                .frame(minHeight: PadStyle.target)
                .contentShape(Rectangle())
                .padding(.vertical, -PadStyle.Space.medium)
            }
        }
        .tint(PadTheme.accent)
        .accessibilityLabel("Chart source, \(controller.chartProviders.activeSummaryLabel)")
    }

    private static func words(_ status: ProcedureChartProviderStatus) -> String {
        switch status {
        case .activeOffline(let cycle): cycle
        case .subscriptionStub: "not linked"
        }
    }

    // MARK: - Airports

    private var departureAirport: String? { controller.departureAirportWaypoint?.ident }

    private var arrivalAirport: String? {
        controller.flightPlanWaypoints.last { $0.kind == .airport }?.ident
    }

    private func airport(for row: Row) -> String? {
        if let onlyAirport { return onlyAirport }
        if let chosenAirport, openRow == row { return chosenAirport }
        return switch row {
        case .departure: departureAirport ?? arrivalAirport
        case .arrival, .approach, .charts: arrivalAirport ?? departureAirport
        }
    }

    /// Airports of the route in order, and the one that was asked for.
    private var airports: [String] {
        if let onlyAirport { return [onlyAirport] }
        let onRoute = controller.flightPlanWaypoints.filter { $0.kind == .airport }.map(\.ident)
        return (onRoute + [chosenAirport].compactMap { $0 }).reduce(into: []) { list, ident in
            if !list.contains(ident) { list.append(ident) }
        }
    }

    private func procedures(for row: Row) -> [CifpProcedureSummary] {
        guard let kind = row.kind, let airport = airport(for: row) else { return [] }
        return controller.availableCifpProcedures(forAirport: airport, kind: kind)
    }

    private func loaded(for row: Row) -> LoadedProcedureSelection? {
        let loaded: LoadedProcedureSelection? = switch row {
        case .departure: controller.activeDepartureProcedure
        case .arrival: controller.activeArrivalProcedure
        case .approach: controller.activeApproachProcedure
        case .charts: nil
        }
        return onlyAirport == nil || loaded?.airportIdent == onlyAirport ? loaded : nil
    }

    // MARK: - Rows

    private func header(_ row: Row) -> some View {
        let loaded = loaded(for: row)
        let isOpen = openRow == row
        return Button { toggle(row) } label: {
            PadRouteOpenerRow(
                label: row.title,
                detail: loaded.map(PadProcedureWords.detail) ?? (onlyAirport == nil ? airport(for: row) : nil),
                value: loaded?.humanTitle ?? available(for: row),
                isOpen: isOpen
            )
        }
        .buttonStyle(.plain)
        .accessibilityHint(isOpen ? "Closes the choices" : "Shows the choices")
    }

    private func available(for row: Row) -> String {
        let count = row == .charts
            ? airport(for: row).map { controller.availablePlates(forAirport: $0).count } ?? 0
            : procedures(for: row).count
        if count > 0 { return "\(count) available" }
        return hasChart(for: row) ? "On the chart only" : "None"
    }

    /// Some departures are only drawn or described on a chart and have no points to load.
    private func hasChart(for row: Row) -> Bool {
        let plate: ProcedurePlateKind? = switch row {
        case .departure: .departure
        case .arrival: .arrival
        case .approach: .approach
        case .charts: nil
        }
        guard let plate, let airport = airport(for: row) else { return false }
        return controller.availablePlates(forAirport: airport).contains { $0.kind == plate }
    }

    @ViewBuilder
    private func details(_ row: Row) -> some View {
        if airports.count > 1 {
            PadMenuRow(label: "Airport", selection: airportChoice(for: row)) {
                ForEach(airports, id: \.self) { Text($0).tag($0) }
            }
        }
        if row == .charts {
            let airport = airport(for: row)
            PadProcedureChartList(
                airport: airport,
                charts: airport.map { controller.availablePlates(forAirport: $0) } ?? [],
                isLibraryEmpty: controller.plateLibrary.isEmpty,
                isOnMap: { controller.shownMapPlate($0) != nil },
                onOpen: { openChart($0) },
                onPin: { pin($0) }
            )
        } else {
            procedureDetails(row)
        }
    }

    @ViewBuilder
    private func procedureDetails(_ row: Row) -> some View {
        let list = procedures(for: row)
        if let procedure = selected(in: list) {
            PadMenuRow(label: row.title, selection: procedureChoice(in: list, showing: procedure)) {
                ForEach(groups(of: list), id: \.title) { group in
                    if group.title.isEmpty {
                        options(group.procedures)
                    } else {
                        Section(group.title) { options(group.procedures) }
                    }
                }
            }
            PadProcedureOptions(
                controller: controller,
                procedure: procedure,
                choice: $choice,
                pinsChart: $pinsChart,
                onOpenChart: { openChart($0, of: procedure) },
                onPinChart: { pin($0, of: procedure) },
                onAdd: { add(procedure, chart: $0) }
            )
        } else {
            PadPlaceholder(kind: .empty, title: "None published for \(airport(for: row) ?? "this airport")")
        }
        if let loaded = loaded(for: row), let kind = row.kind {
            PadDivider()
            PadActionRow(title: "Remove \(loaded.humanTitle) from route", role: .destructive) {
                controller.clearLoadedProcedure(kind: kind)
                notice = nil
            }
        }
    }

    private func options(_ procedures: [CifpProcedureSummary]) -> some View {
        ForEach(procedures) { Text($0.humanTitle).tag($0.id) }
    }

    /// Approaches by the runway they lead to; the other kinds serve several runways and stay together.
    private func groups(
        of procedures: [CifpProcedureSummary]
    ) -> [(title: String, procedures: [CifpProcedureSummary])] {
        guard procedures.contains(where: { $0.associatedRunwayDesignator != nil }) else {
            return [("", procedures)]
        }
        var order: [String] = []
        var groups: [String: [CifpProcedureSummary]] = [:]
        for procedure in procedures {
            let title = procedure.associatedRunwayDesignator.map { "Runway \($0)" } ?? "Circling and others"
            if groups[title] == nil { order.append(title) }
            groups[title, default: []].append(procedure)
        }
        return order.map { ($0, groups[$0] ?? []) }
    }

    // MARK: - Choosing

    private func selected(in list: [CifpProcedureSummary]) -> CifpProcedureSummary? {
        list.first { $0.id == choice.procedureId } ?? list.first
    }

    private func procedureChoice(
        in list: [CifpProcedureSummary], showing procedure: CifpProcedureSummary
    ) -> Binding<String> {
        Binding(get: { procedure.id }, set: { id in
            if let chosen = list.first(where: { $0.id == id }) { choice.select(chosen) }
        })
    }

    private func airportChoice(for row: Row) -> Binding<String> {
        Binding(get: { airport(for: row) ?? "" }, set: { code in
            chosenAirport = code
            startChoice(for: row)
        })
    }

    private func toggle(_ row: Row) {
        notice = nil
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.2)) {
            if openRow == row {
                openRow = nil
                chosenAirport = nil
            } else {
                open(row, at: nil)
            }
        }
    }

    private func open(_ row: Row, at airport: String?) {
        openRow = row
        chosenAirport = airport ?? loaded(for: row)?.airportIdent
        startChoice(for: row)
    }

    /// Begins with what is on the route already, or with the first procedure in the list.
    private func startChoice(for row: Row) {
        var fresh = PadProcedureChoice()
        fresh.includesMissedApproach = choice.includesMissedApproach
        let list = procedures(for: row)
        if let loaded = loaded(for: row),
           let same = list.first(where: {
               $0.procedureIdent == loaded.procedureIdent && $0.airportIdent == loaded.airportIdent
           }) {
            fresh.restore(loaded, as: same)
        } else if let first = list.first {
            fresh.select(first)
        }
        choice = fresh
    }

    /// Opens the row that has the most use at the airport: departures where the flight begins,
    /// approaches elsewhere.
    private func openRequestedAirport(_ code: String?) {
        guard let airport = code?.trimmingCharacters(in: .whitespacesAndNewlines).uppercased(),
              !airport.isEmpty else { return }
        focusedAirportCode = nil
        func has(_ kind: CifpProcedureKind) -> Bool {
            !controller.availableCifpProcedures(forAirport: airport, kind: kind).isEmpty
        }
        let row: Row = if airport == departureAirport, airport != arrivalAirport, has(.sid) {
            .departure
        } else if has(.approach) {
            .approach
        } else if has(.star) {
            .arrival
        } else if has(.sid) {
            .departure
        } else {
            openRow ?? .approach
        }
        notice = nil
        open(row, at: airport)
    }

    /// A change of the route can take away the airport or the procedure being chosen.
    private func keepValidChoice() {
        guard let openRow, let procedure = selected(in: procedures(for: openRow)) else { return }
        if procedure.id != choice.procedureId { choice.select(procedure) }
    }

    private func showPreview() {
        guard let openRow, let procedure = selected(in: procedures(for: openRow)) else {
            controller.setProcedurePreview(nil)
            return
        }
        controller.setProcedurePreview(
            procedure,
            runwayTransitionIdent: choice.runway,
            enrouteOrFeederTransitionIdent: choice.flownTransition,
            isVectorsToFinal: procedure.kind == .approach && choice.isVectorsToFinal,
            partialStartFixIdent: procedure.kind == .sid ? choice.joinAt : nil,
            partialExitFixIdent: procedure.kind == .sid ? choice.leaveAt : nil,
            includeMissedApproach: choice.includesMissedApproach
        )
    }

    // MARK: - Charts and route

    private func openChart(_ chart: ProcedurePlateDescriptor, of procedure: CifpProcedureSummary? = nil) {
        onInspectPlate(
            PresentedPlateRequest(
                descriptor: chart,
                procedure: procedure,
                runwayTransitionIdent: procedure == nil ? nil : choice.runway,
                enrouteOrFeederTransitionIdent: procedure == nil ? nil : choice.flownTransition
            )
        )
    }

    private func pin(_ chart: ProcedurePlateDescriptor, of procedure: CifpProcedureSummary? = nil) {
        // The list of charts names no procedure; a chart on the map for one must not lose it.
        let shown = procedure == nil ? controller.shownMapPlate(chart) : nil
        if let pinned = shown ?? pinned(chart, of: procedure) {
            notice = .good("\(chart.title) is on the map.")
            onPinnedPlateToMap(pinned)
        } else {
            notice = .caution(controller.platePinProblem?.words ?? "\(chart.title) cannot be placed on the map.")
        }
    }

    private func pinned(_ chart: ProcedurePlateDescriptor, of procedure: CifpProcedureSummary?) -> PinnedMapPlate? {
        controller.pinPlateToMap(
            chart,
            procedure: procedure,
            runwayTransitionIdent: procedure == nil ? nil : choice.runway,
            enrouteOrFeederTransitionIdent: procedure == nil ? nil : choice.flownTransition
        )
    }

    private func add(_ procedure: CifpProcedureSummary, chart: ProcedurePlateDescriptor?) {
        let count = controller.applyCifpProcedure(
            procedure,
            runwayTransitionIdent: choice.runway,
            enrouteOrFeederTransitionIdent: choice.flownTransition,
            isVectorsToFinal: procedure.kind == .approach && choice.isVectorsToFinal,
            partialStartFixIdent: procedure.kind == .sid ? choice.joinAt : nil,
            partialExitFixIdent: procedure.kind == .sid ? choice.leaveAt : nil,
            includeMissedApproach: choice.includesMissedApproach
        )
        guard count > 0 else {
            notice = .caution("\(procedure.humanTitle) has no points to add with these choices.")
            return
        }
        let missing = controller.activeCifpDatabase?.assemble(procedure, with: choice).missingPointsNote
        let points = "Added \(procedure.humanTitle) at \(procedure.airportIdent), \(PadRouteWords.points(count))."
        let added = [points, missing].compactMap { $0 }.joined(separator: " ")
        let status: PadStatus = missing == nil ? .good : .caution
        var chartOnMap: PinnedMapPlate?
        if pinsChart, let chart, chart.supportsMapOverlay {
            chartOnMap = pinned(chart, of: procedure)
            notice = chartOnMap == nil
                ? .caution("\(added) \(controller.platePinProblem?.words ?? "Its chart cannot be placed on the map.")")
                : PadRouteNotice(status: status, text: "\(added) Its chart is on the map.")
        } else {
            notice = PadRouteNotice(status: status, text: added)
        }
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.2)) {
            openRow = nil
            chosenAirport = nil
        }
        if let chartOnMap { onPinnedPlateToMap(chartOnMap) }
    }
}
