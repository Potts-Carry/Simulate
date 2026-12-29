import FlightDeckKit
import SwiftUI

/// What is done less often with a held spot.
struct PadSpotMenu: View {
    let controller: FlightDeckController
    let spot: PadHeldSpot
    let actions: PadMapSubjectActions

    @Environment(PadPointTools.self) private var tools: PadPointTools?
    @Environment(\.isPadCardStrip) private var isRound
    @State private var asksForCourse = false
    @State private var course = ""
    @State private var isMagnetic = true
    @State private var asksForName = false
    @State private var asksForTime = false

    private var point: NavigationPoint { spot.point }

    var body: some View {
        menu
            .popover(isPresented: $asksForCourse) {
                PadRouteInterceptView(
                    ident: point.identifier,
                    magneticPlace: controller.magneticPlace(
                        latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg
                    ),
                    course: $course, isMagnetic: $isMagnetic, onCancel: { asksForCourse = false },
                    onGo: { trueDeg, words in
                        controller.directToNavigationPoint(point, interceptCourseTrueDeg: trueDeg)
                        actions.finish("Flying direct to \(point.identifier) on course \(words)")
                    }
                )
            }
            .popover(isPresented: $asksForName) {
                PadMapSaveWaypoint(controller: controller, point: point, onDone: actions.finish)
            }
            .popover(isPresented: $asksForTime) {
                let visit = controller.routeVisit(to: point)
                PadTimeOnTargetEditor(
                    ident: point.identifier, utcS: visit?.totUtcS, isNewToRoute: visit == nil,
                    onCancel: { asksForTime = false },
                    onSet: { actions.finish(controller.setTimeOnTarget(at: point, utcS: $0)) }
                )
            }
    }

    private var menu: some View {
        Menu {
            Button("Details", systemImage: "info.circle") { actions.open(.point(point)) }
            Button("Show in 3D", systemImage: "cube.transparent") {
                actions.moveMap(PadMapCameraMove(
                    latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg, zoom: 12, pitchDeg: 65
                ))
            }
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
            if isRound {
                Image(systemName: "ellipsis").padRoundButton(diameter: PadMetrics.mapButtonSize)
            } else {
                Image(systemName: "ellipsis")
                    .font(.padBody)
                    .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                    .contentShape(Rectangle())
            }
        }
        .foregroundStyle(isRound ? AnyShapeStyle(.primary) : AnyShapeStyle(PadTheme.accent))
        .accessibilityLabel("More")
    }

    /// The standby route starts as a copy of the active one, so that the spot is a change to it.
    private func addToStandby() {
        let token = point.kind == .coordinate
            ? FlightPlanRustBridge.icaoCoordinate(latDeg: point.latitudeDeg, lonDeg: point.longitudeDeg)
            : point.identifier
        if controller.waypoints(for: .standby).isEmpty, !controller.flightPlanWaypoints.isEmpty {
            controller.duplicateActiveToStandby()
        }
        controller.appendTokens([token], to: .standby)
        controller.showStandbyOnMap = true
        actions.finish("Added \(token) to the standby route")
    }
}

/// Asks for the name under which a held spot is saved.
private struct PadMapSaveWaypoint: View {
    let controller: FlightDeckController
    let point: NavigationPoint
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
        let metres = point.elevationDatumM
        guard let saved = controller.saveUserWaypoint(
            identifier: ident, name: name.isEmpty ? "User Waypoint" : name,
            latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg,
            elevationDatumM: metres.isFinite ? metres : 0
        ) else {
            problem = PadUserWaypointFields.rule
            return
        }
        if addsToRoute { controller.appendFlightPlanPoint(saved.asNavigationPoint) }
        onDone(addsToRoute ? "Saved \(saved.identifier) and added it to the end of the route" : "Saved \(saved.identifier)")
    }
}
