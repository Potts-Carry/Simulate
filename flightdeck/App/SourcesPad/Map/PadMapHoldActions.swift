import FlightDeckKit
import SwiftUI

/// What can be done with a held spot. The two things done most are buttons, the others are in a menu.
struct PadMapHoldActions: View {
    let controller: FlightDeckController
    let selection: MapHoldSelection
    let onInspectDetails: () -> Void
    let onFocus3D: () -> Void
    /// Closes the card and says what was done.
    let onDone: (String) -> Void

    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @State private var asksForCourse = false
    @State private var course = ""
    @State private var isMagnetic = true
    @State private var asksForName = false
    @State private var asksForTime = false

    private var point: NavigationPoint { selection.heldPoint }
    private var isAirborne: Bool { (controller.latestFrame?.ownship.groundSpeedKt ?? 0) >= 35 }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.small) { buttons }
            VStack(spacing: PadStyle.Space.small) { buttons }
        }
        .controlSize(.large)
        .popover(isPresented: $asksForCourse) {
            PadRouteInterceptView(
                ident: point.identifier,
                magneticPlace: controller.magneticPlace(
                    latitudeDeg: selection.latitudeDeg, longitudeDeg: selection.longitudeDeg
                ),
                course: $course, isMagnetic: $isMagnetic, onCancel: { asksForCourse = false },
                onGo: { trueDeg, words in
                    controller.directToNavigationPoint(point, interceptCourseTrueDeg: trueDeg)
                    onDone("Flying direct to \(point.identifier) on course \(words)")
                }
            )
        }
        .popover(isPresented: $asksForName) {
            PadMapSaveWaypoint(controller: controller, selection: selection, onDone: onDone)
        }
        .popover(isPresented: $asksForTime) {
            let visit = controller.routeVisit(to: point)
            PadTimeOnTargetEditor(
                ident: point.identifier, utcS: visit?.totUtcS, isNewToRoute: visit == nil,
                onCancel: { asksForTime = false },
                onSet: { onDone(controller.setTimeOnTarget(at: point, utcS: $0)) }
            )
        }
    }

    @ViewBuilder
    private var buttons: some View {
        if isAirborne {
            directTo.buttonStyle(.borderedProminent)
            addToRoute.buttonStyle(.bordered)
        } else {
            addToRoute.buttonStyle(.borderedProminent)
            directTo.buttonStyle(.bordered)
        }
        menu
    }

    private var addToRoute: some View {
        Button {
            controller.appendFlightPlanPoint(point)
            onDone("Added \(point.identifier) to the end of the route")
        } label: {
            Text("Add to route").fixedSize().frame(maxWidth: .infinity)
        }
        .accessibilityHint("Adds this spot at the end of the route")
    }

    private var directTo: some View {
        Button {
            controller.directToNavigationPoint(point)
            onDone("Flying direct to \(point.identifier)")
        } label: {
            Text("Direct to").fixedSize().frame(maxWidth: .infinity)
        }
    }

    private var menu: some View {
        Menu {
            Button("Details", systemImage: "info.circle", action: onInspectDetails)
            Button("Show in 3D", systemImage: "cube.transparent", action: onFocus3D)
            Button("Direct to on a course…", systemImage: "arrow.triangle.merge") { asksForCourse = true }
            if let tools {
                Button("Cross point at bearing…", systemImage: "arrow.down.forward.and.arrow.up.backward.circle") {
                    tools.startCrossing(controller.routeVisit(to: point) ?? FlightPlanWaypoint(point: point))
                }
            }
            Button("Set time on target…", systemImage: "clock") { asksForTime = true }
            Button("Add to standby route", systemImage: "square.stack", action: addToStandby)
            Button("Save as your waypoint…", systemImage: "mappin.and.ellipse") { asksForName = true }
        } label: {
            Image(systemName: "ellipsis")
                .font(.padBody)
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .contentShape(Rectangle())
        }
        .foregroundStyle(PadTheme.accent)
        .accessibilityLabel("More")
    }

    /// The standby route starts as a copy of the active one, so that the spot is a change to it.
    private func addToStandby() {
        let token = point.kind == .coordinate
            ? FlightPlanRustBridge.icaoCoordinate(latDeg: selection.latitudeDeg, lonDeg: selection.longitudeDeg)
            : point.identifier
        if controller.waypoints(for: .standby).isEmpty, !controller.flightPlanWaypoints.isEmpty {
            controller.duplicateActiveToStandby()
        }
        controller.appendTokens([token], to: .standby)
        controller.showStandbyOnMap = true
        onDone("Added \(token) to the standby route")
    }
}

/// Asks for the name under which a held spot is saved.
private struct PadMapSaveWaypoint: View {
    let controller: FlightDeckController
    let selection: MapHoldSelection
    let onDone: (String) -> Void

    @State private var ident = ""
    @State private var name = ""
    @State private var problem: String?

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            Text("Save as your waypoint")
                .font(.padSection)
                .accessibilityAddTraits(.isHeader)
            PadUserWaypointFields(ident: $ident, name: $name, problem: problem)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.large) { buttons }
                VStack(alignment: .leading, spacing: 0) { buttons }
            }
            .tint(PadTheme.accent)
        }
        .padding(PadStyle.Space.large)
        .frame(minWidth: 300, maxWidth: 380)
        .presentationCompactAdaptation(.popover)
        .onAppear { ident = PadUserWaypointFields.freeIdent(on: controller.primaryBody) }
    }

    @ViewBuilder
    private var buttons: some View {
        button("Save", addsToRoute: false)
        button("Save and add to route", addsToRoute: true)
    }

    private func button(_ title: String, addsToRoute: Bool) -> some View {
        Button { save(addsToRoute: addsToRoute) } label: {
            Text(title)
                .font(.padBody)
                .fixedSize()
                .frame(minHeight: PadStyle.target)
                .contentShape(Rectangle())
        }
    }

    private func save(addsToRoute: Bool) {
        let metres = selection.groundElevationMeters
        guard let saved = controller.saveUserWaypoint(
            identifier: ident, name: name.isEmpty ? "User Waypoint" : name,
            latitudeDeg: selection.latitudeDeg, longitudeDeg: selection.longitudeDeg,
            elevationDatumM: metres.isFinite ? metres : 0
        ) else {
            problem = PadUserWaypointFields.rule
            return
        }
        if addsToRoute { controller.appendFlightPlanPoint(saved.asNavigationPoint) }
        onDone(addsToRoute ? "Saved \(saved.identifier) and added it to the end of the route" : "Saved \(saved.identifier)")
    }
}
