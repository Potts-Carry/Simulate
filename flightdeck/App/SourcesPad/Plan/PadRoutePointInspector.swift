import FlightDeckKit
import SwiftUI

/// What is known about the selected route point and what can be done with it.
struct PadRoutePointInspector: View {
    @Bindable var controller: FlightDeckController
    let waypoint: FlightPlanWaypoint
    /// The point before this one, whose leg gives the first proposal for an intercept course.
    let previous: FlightPlanWaypoint?
    /// Guidance, altitudes and turns exist on the active route only.
    let isOnActiveRoute: Bool
    let state: PadRouteChipState
    @Binding var interceptIsMagnetic: Bool
    let onNotice: (PadRouteNotice) -> Void
    let onShowOnMap: () -> Void
    let onRemove: () -> Void
    let onEdit: () -> Void
    let onInspectPlate: ((PresentedPlateRequest) -> Void)?
    let onPinnedPlateToMap: ((PinnedMapPlate) -> Void)?
    let onInspectDetails: ((NavigationPoint) -> Void)?
    let onFocusProcedures: ((String) -> Void)?

    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @State private var isAltitudeOpen = false
    @State private var isInterceptShown = false
    @State private var interceptCourse = ""

    private var isEarthAirport: Bool {
        waypoint.kind == .airport && controller.primaryBody == .earth
    }

    var body: some View {
        heading
        actions
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.medium)
        if isOnActiveRoute {
            altitudeAndTurn
            PadDivider()
            PadLiveTimeOnTargetRow(controller: controller, waypoint: waypoint)
            if let tools {
                PadDivider()
                opener("Cross point at bearing") { tools.startCrossing(waypoint) }
            }
        }
        publishedRows
        airportRows
        if let onInspectDetails {
            PadDivider()
            opener("Details") { onInspectDetails(waypoint.routeNavigationPoint) }
        }
    }

    // MARK: - Heading

    private var heading: some View {
        VStack(alignment: .leading, spacing: 2) {
            VStack(alignment: .leading, spacing: 2) {
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.small) {
                        identifier
                        Spacer(minLength: PadStyle.Space.small)
                        progress
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        identifier
                        progress
                    }
                }
                Text(kindAndName)
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
            }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            PadCopyableCoordinate(
                controller: controller, name: waypoint.ident,
                latitudeDeg: waypoint.latitudeDeg, longitudeDeg: waypoint.longitudeDeg
            )
        }
        .padding(.top, PadStyle.Space.medium)
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.bottom, PadStyle.Space.tight)
        .onChange(of: waypoint.id) { _, _ in
            isAltitudeOpen = false
        }
    }

    private var identifier: some View {
        Text(waypoint.icaoDefinition ?? waypoint.ident)
            .font(.padSection)
    }

    @ViewBuilder
    private var progress: some View {
        if state.isActive {
            Label("Flying to this point", systemImage: "arrow.right")
                .font(.padDetail)
                .foregroundStyle(PadTheme.plan)
        } else if state.isPassed {
            Text("Passed")
                .font(.padDetail)
                .foregroundStyle(.secondary)
        }
    }

    private var kindAndName: String {
        [PadRouteWords.name(of: waypoint), waypoint.kind.routeTitle, waypoint.region]
            .filter { !$0.isEmpty }
            .joined(separator: " · ")
    }

    // MARK: - Actions

    @ViewBuilder
    private var actions: some View {
        if isOnActiveRoute {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.small) {
                    directTo
                    interceptCourseButton
                    showOnMap
                    remove
                }
                VStack(spacing: PadStyle.Space.small) {
                    HStack(spacing: PadStyle.Space.small) {
                        directTo
                        interceptCourseButton
                    }
                    HStack(spacing: PadStyle.Space.small) {
                        showOnMap
                        remove
                    }
                }
                VStack(spacing: PadStyle.Space.small) {
                    directTo
                    interceptCourseButton
                    showOnMap
                    remove
                }
            }
        } else {
            HStack(spacing: PadStyle.Space.small) {
                showOnMap
                remove
            }
        }
    }

    private var directTo: some View {
        PadRouteActionTile(title: "Direct to", symbol: "arrow.right") {
            controller.activateDirectTo(waypointId: waypoint.id)
            onNotice(.good("Flying direct to \(waypoint.ident)."))
        }
        .accessibilityLabel("Direct to \(waypoint.ident)")
    }

    private var interceptCourseButton: some View {
        PadRouteActionTile(title: "Course", symbol: "arrow.triangle.merge") {
            interceptCourse = proposedCourse()
            isInterceptShown = true
        }
        .accessibilityLabel("Direct to \(waypoint.ident) on a course")
        .popover(isPresented: $isInterceptShown, arrowEdge: .top) {
            intercept
        }
    }

    private var showOnMap: some View {
        PadRouteActionTile(title: "Map", symbol: "map", action: onShowOnMap)
            .accessibilityLabel("Show \(waypoint.ident) on the map")
    }

    private var remove: some View {
        PadRouteActionTile(title: "Remove", symbol: "trash", isDestructive: true, action: onRemove)
            .accessibilityLabel("Remove \(waypoint.ident) from the route")
    }

    private var intercept: some View {
        PadRouteInterceptView(
            ident: waypoint.ident,
            magneticPlace: magneticPlace,
            course: $interceptCourse,
            isMagnetic: $interceptIsMagnetic,
            onCancel: { isInterceptShown = false },
            onGo: { trueDeg, words in
                controller.directToNavigationPoint(
                    waypoint.routeNavigationPoint, interceptCourseTrueDeg: trueDeg
                )
                isInterceptShown = false
                onNotice(.good("Flying direct to \(waypoint.ident) on course \(words)."))
            }
        )
    }

    /// Course of the planned leg to this point, or nothing for the first point.
    private func proposedCourse() -> String {
        guard let previous else { return "" }
        let leg = RouteLegMetrics.between(
            lat1Deg: previous.latitudeDeg,
            lon1Deg: previous.longitudeDeg,
            lat2Deg: waypoint.latitudeDeg,
            lon2Deg: waypoint.longitudeDeg,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        let trueDeg = leg.initialBearingTrueDeg
        let course = interceptIsMagnetic ? magneticPlace?.magneticDeg(fromTrue: trueDeg) ?? trueDeg : trueDeg
        return String(format: "%03d", Int(course.rounded()) % 360)
    }

    private var magneticPlace: MagneticPlace? {
        controller.magneticPlace(latitudeDeg: waypoint.latitudeDeg, longitudeDeg: waypoint.longitudeDeg)
    }

    // MARK: - Altitude and turn

    @ViewBuilder
    private var altitudeAndTurn: some View {
        PadDivider()
        Button {
            withAnimation(.easeInOut(duration: 0.16)) { isAltitudeOpen.toggle() }
        } label: {
            PadRouteOpenerRow(
                label: waypoint.altitudeConstraint.isAssigned ? "Altitude and turn · EFB only" : "Altitude and turn",
                value: PadRouteWords.altitudeAndTurn(waypoint),
                isOpen: isAltitudeOpen
            )
        }
        .buttonStyle(.plain)
        .accessibilityHint(isAltitudeOpen ? "Closes the choices" : "Shows the choices")
        if isAltitudeOpen {
            PadRouteAltitudeRows(controller: controller, waypoint: waypoint, onEdit: onEdit)
        }
    }

    // MARK: - Published information

    @ViewBuilder
    private var publishedRows: some View {
        if !waypoint.airwayOrProcedureTag.isEmpty {
            PadDivider()
            PadValueRow(label: "Airway or procedure", value: waypoint.airwayOrProcedureTag)
        }
        if !waypoint.procedureRoleTag.isEmpty {
            PadDivider()
            PadValueRow(label: "Role", value: PadRouteWords.roles(waypoint.procedureRoleTag))
        }
        if !waypoint.altitudeConstraint.isAssigned, !waypoint.altitudeConstraintTag.isEmpty {
            PadDivider()
            PadValueRow(label: "Published limit", value: waypoint.altitudeConstraintTag)
        }
        if let modifier = waypoint.routeModifier, !modifier.isEmpty {
            PadDivider()
            PadValueRow(label: "Route instruction", value: modifier == "DCT" ? "Direct" : modifier)
        }
        if let change = waypoint.speedLevelChange, !change.isEmpty {
            PadDivider()
            PadValueRow(label: "Speed and level change", value: change)
        }
    }

    // MARK: - Airport

    @ViewBuilder
    private var airportRows: some View {
        if isEarthAirport {
            let procedures = controller.availableCifpProcedures(forAirport: waypoint.ident).count
            if let onFocusProcedures, procedures > 0 {
                PadDivider()
                opener("Procedures", value: "\(procedures)") { onFocusProcedures(waypoint.ident) }
            }
            let plates = controller.availablePlates(forAirport: waypoint.ident)
            if !plates.isEmpty {
                PadDivider()
                chartMenu(plates)
            }
        }
    }

    private func chartMenu(_ plates: [ProcedurePlateDescriptor]) -> some View {
        Menu {
            let mapPlates = plates.filter(\.supportsMapOverlay)
            if !mapPlates.isEmpty {
                Menu {
                    ForEach(mapPlates.groupedBySource()) { source in
                        Section(source.name) {
                            ForEach(source.charts) { plate in
                                Button(plate.title) { pin(plate) }
                            }
                        }
                    }
                } label: {
                    Label("Show on map", systemImage: "map")
                }
            }
            ForEach(plates.groupedBySource()) { source in
                Section(source.name) {
                    ForEach(source.charts) { plate in
                        Button(plate.title) { open(plate) }
                    }
                }
            }
        } label: {
            PadRouteOpenerRow(label: "Charts", value: "\(plates.count)", symbol: "chevron.up.chevron.down")
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Charts for \(waypoint.ident), \(plates.count)")
    }

    private func open(_ plate: ProcedurePlateDescriptor) {
        onInspectPlate?(
            PresentedPlateRequest(
                descriptor: plate, procedure: nil, runwayTransitionIdent: nil, enrouteOrFeederTransitionIdent: nil
            )
        )
    }

    private func pin(_ plate: ProcedurePlateDescriptor) {
        if let pinned = controller.pinPlateToMap(plate) {
            onPinnedPlateToMap?(pinned)
        } else {
            onNotice(.caution(controller.platePinProblem?.words ?? "\(plate.title) cannot be shown on the map."))
        }
    }

    private func opener(_ label: String, value: String = "", action: @escaping () -> Void) -> some View {
        Button(action: action) {
            PadRouteOpenerRow(label: label, value: value)
        }
        .buttonStyle(.plain)
    }
}

/// Row that opens something. The value moves below the label when both do not fit.
struct PadRouteOpenerRow: View {
    let label: String
    var detail: String?
    var value: String = ""
    /// Set for rows that open in place.
    var isOpen = false
    /// Replaces the chevron, for rows that open a menu.
    var symbol: String?

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.medium) {
                    title
                    Spacer(minLength: PadStyle.Space.medium)
                    valueText.multilineTextAlignment(.trailing)
                }
                VStack(alignment: .leading, spacing: 2) {
                    title
                    valueText
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let symbol {
                Image(systemName: symbol)
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.tertiary)
                    .accessibilityHidden(true)
            } else {
                PadDisclosure(isOpen: isOpen)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    private var title: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label).font(.padBody)
            if let detail {
                Text(detail).font(.padNote).foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private var valueText: some View {
        if !value.isEmpty {
            Text(value).font(.padValue).foregroundStyle(.secondary)
        }
    }
}

/// Altitude limit and turn of one point.
struct PadRouteAltitudeRows: View {
    @Bindable var controller: FlightDeckController
    let waypoint: FlightPlanWaypoint
    let onEdit: () -> Void

    private enum Limit: Hashable {
        case none, at, atOrAbove, atOrBelow, between
    }

    var body: some View {
        PadDivider()
        PadMenuRow(label: "Altitude limit", selection: limit) {
            Text("None").tag(Limit.none)
            Text("At").tag(Limit.at)
            Text("At or above").tag(Limit.atOrAbove)
            Text("At or below").tag(Limit.atOrBelow)
            Text("Between…").tag(Limit.between)
        }
        if waypoint.altitudeConstraint.isAssigned {
            PadAdjustRow(
                label: "Altitude",
                value: PadRouteWords.shortLimit(waypoint.altitudeConstraint),
                onEdit: onEdit,
                onStep: { step in
                    update(altitude: stepped(waypoint.altitudeConstraint, by: step))
                }
            )
        }
        PadMenuRow(
            label: "Passing the point",
            selection: Binding(get: { waypoint.turnType }, set: { update(turnType: $0) })
        ) {
            Text("Fly by").tag(WaypointTurnType.flyBy)
            Text("Fly over").tag(WaypointTurnType.flyOver)
        }
        PadMenuRow(
            label: "Turn direction",
            selection: Binding(get: { waypoint.turnDirection }, set: { update(turnDirection: $0) })
        ) {
            Text("Automatic").tag(WaypointTurnDirection.auto)
            Text("Left").tag(WaypointTurnDirection.left)
            Text("Right").tag(WaypointTurnDirection.right)
        }
        PadDivider()
        PadActionRow(title: "Edit point…", action: onEdit)
    }

    private var limit: Binding<Limit> {
        Binding {
            switch waypoint.altitudeConstraint {
            case .none: .none
            case .at: .at
            case .atOrAbove: .atOrAbove
            case .atOrBelow: .atOrBelow
            case .between: .between
            }
        } set: { chosen in
            let feet = baseFeet
            switch chosen {
            case .none: update(altitude: WaypointAltitudeConstraint.none)
            case .at: update(altitude: .at(feet: feet))
            case .atOrAbove: update(altitude: .atOrAbove(feet: feet))
            case .atOrBelow: update(altitude: .atOrBelow(feet: feet))
            case .between:
                update(altitude: .between(lowerFeet: feet, upperFeet: feet + 2_000))
                onEdit()
            }
        }
    }

    /// Altitude to start from when only the kind of limit changes.
    private var baseFeet: Int {
        waypoint.altitudeConstraint.primaryFeet ?? max(controller.plannedCruiseAltitudeFt, 1_500)
    }

    private func update(
        altitude: WaypointAltitudeConstraint? = nil,
        turnType: WaypointTurnType? = nil,
        turnDirection: WaypointTurnDirection? = nil
    ) {
        controller.updateFlightPlanWaypoint(
            id: waypoint.id,
            altitudeConstraint: altitude ?? waypoint.altitudeConstraint,
            turnType: turnType ?? waypoint.turnType,
            turnDirection: turnDirection ?? waypoint.turnDirection
        )
    }

    private func stepped(_ current: WaypointAltitudeConstraint, by direction: Int) -> WaypointAltitudeConstraint {
        func next(_ feet: Int) -> Int { PadRouteFeet.stepped(feet, by: direction) }
        return switch current {
        case .none: .at(feet: next(baseFeet))
        case .at(let feet): .at(feet: next(feet))
        case .atOrAbove(let feet): .atOrAbove(feet: next(feet))
        case .atOrBelow(let feet): .atOrBelow(feet: next(feet))
        case .between(let low, let high): .between(lowerFeet: next(low), upperFeet: next(high))
        }
    }
}
