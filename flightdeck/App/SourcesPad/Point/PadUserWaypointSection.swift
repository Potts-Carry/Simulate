import FlightDeckKit
import SwiftUI

/// Saves a place under a name of the pilot's own, or changes and deletes a saved one.
struct PadUserWaypointSection: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let onSaved: (NavigationPoint) -> Void
    let onDeleted: () -> Void

    @State private var ident = ""
    @State private var name = ""
    @State private var problem: String?
    @State private var asksToDelete = false

    var body: some View {
        PadSection(point.isUserWaypoint ? "Your waypoint" : "Save as your waypoint") {
            PadUserWaypointFields(ident: $ident, name: $name, problem: problem)
                .padding(PadStyle.Space.large)
            PadDivider()
            PadActionRow(title: "Save", action: save)
            if point.isUserWaypoint {
                PadDivider()
                PadActionRow(title: "Delete \(point.identifier)", role: .destructive) { asksToDelete = true }
            }
        }
        .onChange(of: point.key, initial: true) { _, _ in fill() }
        .alert("Delete \(point.identifier)?", isPresented: $asksToDelete) {
            Button("Delete", role: .destructive) {
                _ = controller.deleteUserWaypoint(identifier: point.identifier)
                onDeleted()
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("A route that already uses it keeps the place.")
        }
    }

    private func fill() {
        problem = nil
        if point.isUserWaypoint {
            (ident, name) = (point.identifier, point.pointName)
        } else {
            (ident, name) = (PadUserWaypointFields.freeIdent(on: controller.primaryBody), "")
        }
    }

    private func save() {
        guard let saved = controller.saveUserWaypoint(
            identifier: ident, name: name.isEmpty ? "User Waypoint" : name,
            latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg, elevationDatumM: point.elevationDatumM
        ) else {
            problem = PadUserWaypointFields.rule
            return
        }
        problem = nil
        onSaved(saved.asNavigationPoint)
    }
}

/// Identifier and name of a waypoint of the pilot's own.
struct PadUserWaypointFields: View {
    @Binding var ident: String
    @Binding var name: String
    /// What is wrong with the identifier.
    var problem: String?

    static let rule = "The identifier needs 2 to 12 letters or digits, such as VP001."

    /// First identifier of the series that no saved waypoint has.
    static func freeIdent(on celestialBody: PrimaryCelestialBody) -> String {
        let taken = Set(UserWaypointStore.shared.waypoints(for: celestialBody).map(\.identifier))
        let number = (1...taken.count + 1).first { !taken.contains(String(format: "VP%03d", $0)) } ?? taken.count + 1
        return String(format: "VP%03d", number)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: PadStyle.Space.medium) {
                    identField.frame(width: 120)
                    nameField.frame(minWidth: 170)
                }
                VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                    identField
                    nameField
                }
            }
            if let problem { PadStatusLabel(status: .caution, text: problem) }
        }
        .onChange(of: problem) { _, problem in
            if let problem { AccessibilityNotification.Announcement(problem).post() }
        }
    }

    private var identField: some View {
        field("Identifier") {
            TextField("VP001", text: $ident)
                .textInputAutocapitalization(.characters)
                .font(.padValue)
                .accessibilityLabel("Identifier")
        }
    }

    private var nameField: some View {
        field("Name or remark") {
            TextField("Optional", text: $name).font(.padBody).accessibilityLabel("Name or remark")
        }
    }

    private func field(_ label: String, @ViewBuilder content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            Text(label).font(.padNote).foregroundStyle(.secondary).accessibilityHidden(true)
            content()
                .autocorrectionDisabled()
                .padding(.horizontal, PadStyle.Space.medium)
                .frame(minHeight: PadStyle.target)
                .padField()
        }
    }
}
