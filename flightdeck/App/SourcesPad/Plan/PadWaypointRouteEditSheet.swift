import FlightDeckKit
import SwiftUI

/// The point of the route to edit.
struct EditedRouteWaypointItem: Identifiable {
    let waypointId: UUID
    var id: UUID { waypointId }
}

/// Changes how the route passes one point. Nothing changes until it is saved.
struct PadWaypointRouteEditSheet: View {
    let controller: FlightDeckController
    let waypointId: UUID

    @Environment(\.dismiss) private var dismiss
    @State private var draft: PadRoutePointDraft?
    /// What the draft began with.
    @State private var original: PadRoutePointDraft?
    @State private var asksForCourse = false
    @State private var course = ""
    @State private var isMagnetic = true

    private var waypoint: FlightPlanWaypoint? { controller.flightPlanWaypoints.first { $0.id == waypointId } }

    var body: some View {
        let waypoint = waypoint
        NavigationStack {
            PadPage {
                if let waypoint, let draft = Binding($draft) {
                    sections(waypoint, draft)
                } else if waypoint == nil {
                    PadSection {
                        PadPlaceholder(
                            kind: .empty, title: "This point is no longer on the route",
                            message: "It was removed while this page was open."
                        )
                    }
                }
            }
            .navigationTitle(waypoint.map { "Edit \($0.ident)" } ?? "Edit point")
            .navigationBarTitleDisplayMode(.inline)
            .padFormBar()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        save()
                        dismiss()
                    }
                    .disabled(waypoint == nil || !isIdentValid)
                }
            }
        }
        .padSheet()
        // A swipe would drop the changes without a word. Cancel says so.
        .interactiveDismissDisabled(draft != original && waypoint != nil)
        .onAppear(perform: begin)
    }

    @ViewBuilder
    private func sections(_ waypoint: FlightPlanWaypoint, _ draft: Binding<PadRoutePointDraft>) -> some View {
        PadSection {
            heading(waypoint)
            PadCopyableCoordinate(
                controller: controller, name: waypoint.ident,
                latitudeDeg: waypoint.latitudeDeg, longitudeDeg: waypoint.longitudeDeg
            )
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.small)
        }
        PadRouteLimitSection(draft: draft)
        PadSection(note: "The time stays on this \(PadDevice.name). The panel does not receive it.") {
            PadTimeOnTargetRow(ident: waypoint.ident, utcS: draft.wrappedValue.totUtcS) {
                draft.wrappedValue.totUtcS = $0
            }
        }
        PadSection("Turn", note: "The aircraft's panel receives the point, but not its altitude limit or turn.") {
            PadMenuRow(
                label: "Passing the point",
                detail: draft.wrappedValue.turnType == .flyOver
                    ? "Turns after it has flown over the point" : "Turns early, to join the next leg smoothly",
                selection: draft.turnType
            ) {
                Text("Fly by").tag(WaypointTurnType.flyBy)
                Text("Fly over").tag(WaypointTurnType.flyOver)
            }
            PadDivider()
            PadMenuRow(label: "Direction", selection: draft.turnDirection) {
                Text("Automatic").tag(WaypointTurnDirection.auto)
                Text("Left").tag(WaypointTurnDirection.left)
                Text("Right").tag(WaypointTurnDirection.right)
            }
        }
        if Self.canRename(waypoint) { nameSection(waypoint, draft) }
        PadSection {
            PadActionRow(title: "Direct to on a course…", detail: "Saves the changes, then flies to \(waypoint.ident)") {
                asksForCourse = true
            }
            .disabled(!isIdentValid)
            .popover(isPresented: $asksForCourse) { coursePopover(waypoint) }
        }
    }

    private func heading(_ waypoint: FlightPlanWaypoint) -> some View {
        let facts = [
            waypoint.kind.routeTitle, waypoint.airwayOrProcedureTag, PadRouteWords.roles(waypoint.procedureRoleTag),
        ].filter { !$0.isEmpty }
        let name = PadRouteWords.name(of: waypoint)
        return HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            Image(systemName: waypoint.kind.routeSymbol)
                .font(.title3)
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(name.isEmpty ? waypoint.ident : name).font(.padTitle)
                Text(facts.joined(separator: ", ")).font(.padDetail).foregroundStyle(.secondary)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }

    // MARK: - Name of a point of the pilot's own

    /// Published points keep their published names.
    private static func canRename(_ waypoint: FlightPlanWaypoint) -> Bool {
        waypoint.kind == .coordinate || waypoint.pointKey.hasPrefix("usr:") || waypoint.pointKey.hasPrefix("panel:")
    }

    /// The identifier the point already has always counts, such as one that holds degree signs.
    private var isIdentValid: Bool {
        guard let draft else { return false }
        return draft.ident == original?.ident || draft.hasUsableIdent
    }

    private func nameSection(_ waypoint: FlightPlanWaypoint, _ draft: Binding<PadRoutePointDraft>) -> some View {
        PadSection("Name on the route") {
            PadTextRow(
                label: "Identifier", detail: isIdentValid ? nil : "1 to 24 letters or digits",
                prompt: "Required", text: draft.ident
            )
            .padCodeKeyboard()
            PadDivider()
            PadMenuRow(label: "Drawn as", selection: draft.kind) {
                ForEach(Self.kinds(with: waypoint.kind), id: \.self) { Text($0.routeTitle).tag($0) }
            }
        }
    }

    private static func kinds(with current: WaypointKind) -> [WaypointKind] {
        let usual: [WaypointKind] = [.coordinate, .vfrWaypoint, .fix, .vor, .ndb]
        return usual.contains(current) ? usual : [current] + usual
    }

    // MARK: - Doing

    private func begin() {
        guard draft == nil, let waypoint else { return }
        draft = PadRoutePointDraft(waypoint, cruiseFeet: controller.plannedCruiseAltitudeFt)
        original = draft
        course = courseOfLeg(to: waypoint)
    }

    /// The course of the leg to the point, as a start for typing another. Empty for the first point.
    private func courseOfLeg(to waypoint: FlightPlanWaypoint) -> String {
        let route = controller.flightPlanWaypoints
        guard let index = route.firstIndex(where: { $0.id == waypoint.id }), index > 0 else { return "" }
        let leg = RouteLegMetrics.between(
            lat1Deg: route[index - 1].latitudeDeg, lon1Deg: route[index - 1].longitudeDeg,
            lat2Deg: waypoint.latitudeDeg, lon2Deg: waypoint.longitudeDeg,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        let trueDeg = leg.initialBearingTrueDeg
        let degrees = magneticPlace(of: waypoint)?.magneticDeg(fromTrue: trueDeg) ?? trueDeg
        return String(format: "%03d", Int(degrees.rounded()) % 360)
    }

    private func magneticPlace(of waypoint: FlightPlanWaypoint) -> MagneticPlace? {
        controller.magneticPlace(latitudeDeg: waypoint.latitudeDeg, longitudeDeg: waypoint.longitudeDeg)
    }

    private func coursePopover(_ waypoint: FlightPlanWaypoint) -> some View {
        PadRouteInterceptView(
            ident: waypoint.ident, magneticPlace: magneticPlace(of: waypoint), course: $course, isMagnetic: $isMagnetic,
            onCancel: { asksForCourse = false },
            onGo: { trueDeg, _ in
                save()
                controller.directToNavigationPoint(
                    (self.waypoint ?? waypoint).routeNavigationPoint, interceptCourseTrueDeg: trueDeg
                )
                dismiss()
            }
        )
    }

    private func save() {
        guard let waypoint, let draft, let original, draft != original else { return }
        if draft.totUtcS != original.totUtcS {
            controller.setTimeOnTarget(waypointId: waypointId, utcS: draft.totUtcS)
        }
        var otherChanges = draft
        otherChanges.totUtcS = original.totUtcS
        guard otherChanges != original else { return }
        let canRename = Self.canRename(waypoint)
        controller.updateFlightPlanWaypoint(
            id: waypointId, altitudeConstraint: draft.constraint,
            turnType: draft.turnType, turnDirection: draft.turnDirection,
            customIdent: canRename ? draft.ident : nil, customKind: canRename ? draft.kind : nil
        )
    }
}
